//! DXF artwork (P34 Milestone 1, ADR 0361): the reader and the writer.
//!
//! The reader takes the text form of the public DXF reference: LINE, ARC,
//! CIRCLE, ELLIPSE, LWPOLYLINE and POLYLINE (with bulges), SPLINE, SOLID,
//! TRACE, HATCH (its outlines, as a filled shape), and blocks (INSERT, also in
//! rows and columns, and the picture of a DIMENSION). Lines and arcs that
//! meet become one path. Colors come from the entity or its layer; layers
//! that are off are left out. Texts, pictures and solids are not imported
//! (warnings).
//!
//! `$INSUNITS` gives the unit; with none, one unit is one mm and a warning
//! says so. The y axis of a DXF goes up; the result has y down.
//!
//! The writer makes the R12 form, which most programs read: closed and open
//! `POLYLINE` entities in mm (curves as short lines, 0.01 mm from the curve
//! at most), on a layer for each color with the nearest color of the
//! numbered list. R12 has no fills: a filled shape is its outline.
//!
//! The sketch mode has its own reader (`emb_sketch::import`), which keeps the
//! lines and arcs as curves of the sketch.

use std::collections::{BTreeMap, HashMap};

use emb_geom::{Path, Point, Transform, math, text};
use emb_model::{Rgb, VectorStyle};

use crate::drawing::{Drawing, HAIRLINE_MM, Spline, arc_to, bulge_to, chain, ellipse, turn};
use crate::svg::{SvgError, SvgImport};

/// Blocks can have blocks: no deeper than this.
const MAX_DEPTH: usize = 12;
/// The most entities that the blocks draw in all.
const MAX_DRAWN: usize = if cfg!(test) { 20_000 } else { 300_000 };
/// The most copies in one direction of an INSERT with rows and columns.
const MAX_COPIES: f64 = 1000.0;

/// One entity: its kind, its group codes, and the vertices of a POLYLINE.
struct Entity<'a> {
    kind: &'a str,
    codes: &'a [(i32, &'a str)],
    vertices: Vec<&'a [(i32, &'a str)]>,
}

impl Entity<'_> {
    fn text(&self, code: i32) -> Option<&str> {
        self.codes.iter().find(|c| c.0 == code).map(|c| c.1)
    }

    fn num(&self, code: i32) -> Option<f64> {
        value_of(self.codes, code)
    }

    fn int(&self, code: i32) -> i64 {
        self.num(code).unwrap_or(0.0) as i64
    }

    fn point(&self, code: i32) -> Option<Point> {
        Some(Point::new(self.num(code)?, self.num(code + 10)?))
    }
}

fn number(s: &str) -> f64 {
    s.parse().unwrap_or(0.0)
}

fn value_of(codes: &[(i32, &str)], code: i32) -> Option<f64> {
    codes.iter().find(|c| c.0 == code).map(|c| number(c.1))
}

/// The pairs of a code and a value.
fn pairs(text: &str) -> Vec<(i32, &str)> {
    let mut lines = text.lines();
    let mut out = Vec::new();
    while let (Some(code), Some(value)) = (lines.next(), lines.next()) {
        // One line that is not a number: the file is out of step.
        let Ok(code) = code.trim().parse() else { break };
        out.push((code, value.trim()));
    }
    out
}

/// The entities of `p` (a section or a block).
fn entities<'a>(p: &'a [(i32, &'a str)]) -> Vec<Entity<'a>> {
    let mut out: Vec<Entity> = Vec::new();
    let mut i = 0;
    while i < p.len() {
        let mut j = i + 1;
        while j < p.len() && p[j].0 != 0 {
            j += 1;
        }
        if p[i].0 == 0 {
            match (p[i].1, out.last_mut()) {
                ("VERTEX", Some(e)) if e.kind == "POLYLINE" => e.vertices.push(&p[i + 1..j]),
                ("SEQEND" | "ATTRIB", _) => {}
                (kind, _) => out.push(Entity {
                    kind,
                    codes: &p[i + 1..j],
                    vertices: Vec::new(),
                }),
            }
        }
        i = j;
    }
    out
}

/// The RGB color of a number of the DXF list: 1 to 9 are named colors, 10 to
/// 249 are 24 hues with 10 shades each, 250 to 255 are grays. The number 7
/// is black on white paper.
fn numbered(i: i64) -> Rgb {
    match i {
        1 => Rgb(255, 0, 0),
        2 => Rgb(255, 255, 0),
        3 => Rgb(0, 255, 0),
        4 => Rgb(0, 255, 255),
        5 => Rgb(0, 0, 255),
        6 => Rgb(255, 0, 255),
        8 => Rgb(128, 128, 128),
        9 => Rgb(192, 192, 192),
        10..=249 => {
            let top = [255.0, 165.0, 127.0, 76.0, 38.0][(i % 10 / 2) as usize];
            let low = if i % 2 == 1 { top / 2.0 } else { 0.0 };
            let hue = (i / 10 - 1) as f64 * 15.0 / 60.0;
            let ch = |shift: f64| {
                let h = (hue + shift).rem_euclid(6.0);
                let k = (2.0 - (h - 3.0).abs()).clamp(0.0, 1.0);
                (low + (top - low) * (1.0 - k)).floor() as u8
            };
            // Each channel is full round its own hue: red 0, green 2, blue 4.
            Rgb(ch(0.0), ch(4.0), ch(2.0))
        }
        250..=255 => {
            let v = [51, 91, 132, 173, 214, 255][(i - 250) as usize];
            Rgb(v, v, v)
        }
        _ => Rgb(0, 0, 0),
    }
}

/// The number of the DXF list with the color nearest to `c`.
fn nearest_number(c: Rgb) -> i64 {
    let d = |a: Rgb| {
        let s = |x: u8, y: u8| (i64::from(x) - i64::from(y)).pow(2);
        s(a.0, c.0) + s(a.1, c.1) + s(a.2, c.2)
    };
    (1..=255).min_by_key(|i| d(numbered(*i))).unwrap_or(7)
}

struct Layer {
    color: Rgb,
    hidden: bool,
}

struct Block<'a> {
    base: Point,
    entities: Vec<Entity<'a>>,
}

/// What a block gives to its entities: the color BYBLOCK and its layer.
#[derive(Clone, Copy)]
struct Parent<'a> {
    color: Rgb,
    layer: &'a str,
}

struct Reader<'a> {
    /// By name in capitals: a name is the same in small letters.
    layers: HashMap<String, Layer>,
    /// By name in capitals. A block that draws now is `None`.
    blocks: HashMap<String, Option<Block<'a>>>,
    drawing: Drawing,
    /// The open lines, by layer, color and width: they join at the end.
    lines: Vec<(String, Rgb, f64, Vec<Path>)>,
    line_of: HashMap<(String, [u8; 3], u64), usize>,
    drawn: usize,
    texts: usize,
    images: usize,
    left_out: BTreeMap<String, usize>,
}

impl<'a> Reader<'a> {
    fn color(&self, e: &Entity, parent: Parent) -> Rgb {
        if let Some(c) = e.num(420) {
            let v = c as i64 & 0xFF_FFFF;
            return Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
        }
        match e.num(62).map(|c| c as i64) {
            Some(0) => parent.color,
            Some(i @ 1..=255) => numbered(i.abs()),
            _ => {
                let layer = e.text(8).unwrap_or("0");
                // The layer 0 in a block is the layer of the block.
                let layer = if layer == "0" { parent.layer } else { layer };
                self.layers.get(&key(layer)).map_or(Rgb(0, 0, 0), |l| l.color)
            }
        }
    }

    /// Adds a path in mm: closed paths are shapes, open ones join later.
    fn line(&mut self, layer: &str, color: Rgb, width: f64, path: Path) {
        if path.is_closed() {
            self.drawing
                .add(vec![path], None, Some((color, width)), Some(layer.to_string()));
            return;
        }
        let key = (layer.to_string(), [color.0, color.1, color.2], width.to_bits());
        let k = *self.line_of.entry(key).or_insert_with(|| {
            self.lines.push((layer.to_string(), color, width, Vec::new()));
            self.lines.len() - 1
        });
        self.lines[k].3.push(path);
    }

    /// Draws the entity `e`; `t` brings its coordinates to mm.
    fn draw(&mut self, e: &Entity<'a>, t: &Transform, parent: Parent<'_>, depth: usize) {
        // A long entity counts as more: a block can draw it many times.
        self.drawn += 1 + (e.codes.len() + 8 * e.vertices.len()) / 64;
        if self.drawn > MAX_DRAWN || self.drawing.is_full() || e.int(67) == 1 || e.int(60) == 1 {
            return;
        }
        let layer = e.text(8).unwrap_or("0");
        if self.layers.get(&key(layer)).is_some_and(|l| l.hidden) {
            return;
        }
        let color = self.color(e, parent);
        let scale = (t.a * t.d - t.b * t.c).abs().sqrt();
        // A line width in 1/100 mm.
        let mut width = match e.num(370) {
            Some(w) if w > 0.0 => w / 100.0,
            _ => HAIRLINE_MM,
        };
        // An entity seen from below has x to the left.
        let ocs = if e.num(230).is_some_and(|z| z < 0.0) {
            Transform::scale(-1.0, 1.0).then(*t)
        } else {
            *t
        };
        let mut path: Option<(Path, Transform)> = None;
        match e.kind {
            "LINE" => {
                if let (Some(a), Some(b)) = (e.point(10), e.point(11)) {
                    path = Some((Path::new().move_to(a).line_to(b), *t));
                }
            }
            "CIRCLE" => {
                if let (Some(c), Some(r)) = (e.point(10), e.num(40)) {
                    path = Some((ellipse(c, Point::new(r, 0.0), Point::new(0.0, r)), ocs));
                }
            }
            "ARC" => {
                if let (Some(c), Some(r), Some(a), Some(b)) = (e.point(10), e.num(40), e.num(50), e.num(51)) {
                    let (a, b) = (math::to_radians(a), math::to_radians(b));
                    let arc = arc_to(Path::new(), c, Point::new(r, 0.0), Point::new(0.0, r), a, turn(a, b));
                    path = Some((arc, ocs));
                }
            }
            "ELLIPSE" => {
                if let (Some(c), Some(u), Some(ratio)) = (e.point(10), e.point(11), e.num(40)) {
                    let up = if e.num(230).is_some_and(|z| z < 0.0) { -1.0 } else { 1.0 };
                    let v = u.perp() * (ratio * up);
                    let (a, b) = (e.num(41).unwrap_or(0.0), e.num(42).unwrap_or(std::f64::consts::TAU));
                    let sweep = turn(a, b);
                    let p = if sweep > std::f64::consts::TAU - 1e-6 {
                        ellipse(c, u, v)
                    } else {
                        arc_to(Path::new(), c, u, v, a, sweep)
                    };
                    path = Some((p, *t));
                }
            }
            "LWPOLYLINE" => {
                let mut v: Vec<(Point, f64)> = Vec::new();
                for (code, value) in e.codes {
                    match (code, v.last_mut()) {
                        (10, _) => v.push((Point::new(number(value), 0.0), 0.0)),
                        (20, Some(l)) => l.0.y = number(value),
                        (42, Some(l)) => l.1 = number(value),
                        _ => {}
                    }
                }
                let w = e.num(43).or(e.num(40)).unwrap_or(0.0) * scale;
                if w > 0.0 {
                    width = w;
                }
                path = polyline(&v, e.int(70) & 1 == 1).map(|p| (p, ocs));
            }
            "POLYLINE" => {
                let flags = e.int(70);
                if flags & (16 | 64) != 0 {
                    *self.left_out.entry("MESH".into()).or_default() += 1;
                    return;
                }
                let v: Vec<(Point, f64)> = (e.vertices.iter())
                    // The frame of a smooth line is not the line.
                    .filter(|g| value_of(g, 70).unwrap_or(0.0) as i64 & 16 == 0)
                    .map(|g| {
                        let at = |c| value_of(g, c).unwrap_or(0.0);
                        (Point::new(at(10), at(20)), at(42))
                    })
                    .collect();
                let w = e.num(40).unwrap_or(0.0) * scale;
                if w > 0.0 {
                    width = w;
                }
                path = polyline(&v, flags & 1 == 1).map(|p| (p, ocs));
            }
            "SPLINE" => path = spline(e).map(|p| (p, *t)),
            "SOLID" | "TRACE" => {
                // The third and the fourth corner are the other way round.
                let c: Vec<Point> = [10, 11, 13, 12].into_iter().filter_map(|k| e.point(k)).collect();
                if c.len() >= 3 {
                    let p = Path::polygon(&c).transformed(&ocs);
                    self.drawing.add(vec![p], Some(color), None, Some(layer.to_string()));
                }
                return;
            }
            "HATCH" => {
                let subs: Vec<Path> = hatch(e).iter().map(|p| p.transformed(&ocs)).collect();
                self.drawing.add(subs, Some(color), None, Some(layer.to_string()));
                return;
            }
            "INSERT" | "DIMENSION" => {
                self.insert(e, &ocs, color, parent, depth);
                return;
            }
            "TEXT" | "MTEXT" | "ATTDEF" => {
                self.texts += 1;
                return;
            }
            "IMAGE" | "WIPEOUT" | "OLE2FRAME" => {
                self.images += 1;
                return;
            }
            // Things that draw nothing.
            "VIEWPORT" | "POINT" | "ENDBLK" => return,
            other => {
                *self.left_out.entry(other.to_string()).or_default() += 1;
                return;
            }
        }
        match path {
            Some((p, t)) => self.line(layer, color, width, p.transformed(&t)),
            None => *self.left_out.entry(e.kind.to_string()).or_default() += 1,
        }
    }

    /// Draws the block of an INSERT, or the picture of a DIMENSION.
    fn insert(&mut self, e: &Entity<'a>, t: &Transform, color: Rgb, parent: Parent<'_>, depth: usize) {
        let name = key(e.text(2).unwrap_or(""));
        // The block goes out while it draws, so it cannot draw itself.
        let block = match self.blocks.get_mut(&name) {
            Some(b) if depth < MAX_DEPTH => b.take(),
            Some(_) => return,
            None => {
                *self.left_out.entry(e.kind.to_string()).or_default() += 1;
                return;
            }
        };
        let Some(block) = block else { return };
        let layer = match e.text(8) {
            Some("0") | None => parent.layer,
            Some(l) => l,
        };
        let layer = layer.to_string();
        let inner = Parent { color, layer: &layer };
        if e.kind == "DIMENSION" {
            for x in &block.entities {
                self.draw(x, t, inner, depth + 1);
            }
        } else if !block.entities.is_empty() {
            // (A block with nothing in it, a million times, took a long time.)
            let at = e.point(10).unwrap_or(Point::ZERO);
            let size = |c| e.num(c).filter(|v| *v != 0.0).unwrap_or(1.0);
            let copies = |c| e.num(c).unwrap_or(1.0).clamp(1.0, MAX_COPIES) as usize;
            let (dx, dy) = (e.num(44).unwrap_or(0.0), e.num(45).unwrap_or(0.0));
            let turn = Transform::rotate_deg(e.num(50).unwrap_or(0.0));
            'copies: for row in 0..copies(71) {
                for col in 0..copies(70) {
                    if self.drawn > MAX_DRAWN || self.drawing.is_full() {
                        break 'copies;
                    }
                    let place = Transform::translate(-block.base.x, -block.base.y)
                        .then(Transform::scale(size(41), size(42)))
                        .then(Transform::translate(dx * col as f64, dy * row as f64))
                        .then(turn)
                        .then(Transform::translate(at.x, at.y))
                        .then(*t);
                    for x in &block.entities {
                        self.draw(x, &place, inner, depth + 1);
                    }
                }
            }
        }
        self.blocks.insert(name, Some(block));
    }
}

/// The name of a layer or a block, to find it.
fn key(name: &str) -> String {
    name.to_uppercase()
}

/// The path of vertices with bulges.
fn polyline(v: &[(Point, f64)], closed: bool) -> Option<Path> {
    let (first, _) = *v.first()?;
    if v.len() < 2 {
        return None;
    }
    let mut p = Path::new().move_to(first);
    for w in v.windows(2) {
        p = bulge_to(p, w[0].0, w[1].0, w[0].1);
    }
    if closed {
        let (last, bulge) = v[v.len() - 1];
        if bulge.abs() > 1e-9 {
            p = bulge_to(p, last, first, bulge);
        }
        p = p.close();
    }
    Some(p)
}

fn points(codes: &[(i32, &str)], code: i32) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    for (c, v) in codes {
        if *c == code {
            out.push(Point::new(number(v), 0.0));
        } else if *c == code + 10
            && let Some(l) = out.last_mut()
        {
            l.y = number(v);
        }
    }
    out
}

fn spline(e: &Entity) -> Option<Path> {
    let all = |code: i32| -> Vec<f64> { (e.codes.iter()).filter(|c| c.0 == code).map(|c| number(c.1)).collect() };
    let s = Spline {
        degree: usize::try_from(e.int(71)).ok()?,
        knots: all(40),
        points: points(e.codes, 10),
        weights: all(41),
    };
    let closed = e.int(70) & 1 == 1;
    let path = s.path().or_else(|| {
        // Only the points that the curve goes through.
        let fit: Vec<(Point, bool)> = points(e.codes, 11).into_iter().map(|p| (p, true)).collect();
        (fit.len() >= 2).then(|| Path::through_points(&fit, false))
    })?;
    Some(if closed { path.closed() } else { path })
}

/// The outlines of a HATCH.
fn hatch(e: &Entity) -> Vec<Path> {
    let c = e.codes;
    let Some(mut i) = c.iter().position(|x| x.0 == 91) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    // The next value of `code`, before the next outline.
    let next = |i: &mut usize, code: i32| -> Option<f64> {
        let k = (*i..c.len()).take_while(|k| c[*k].0 != 92).find(|k| c[*k].0 == code)?;
        *i = k + 1;
        Some(number(c[k].1))
    };
    while let Some(k) = (i..c.len()).find(|k| c[*k].0 == 92) {
        i = k + 1;
        let flags = number(c[k].1) as i64;
        if flags & 2 != 0 {
            let end = (i..c.len())
                .find(|k| matches!(c[*k].0, 92 | 97 | 75))
                .unwrap_or(c.len());
            let mut v: Vec<(Point, f64)> = Vec::new();
            for (code, value) in &c[i..end] {
                match (code, v.last_mut()) {
                    (10, _) => v.push((Point::new(number(value), 0.0), 0.0)),
                    (20, Some(l)) => l.0.y = number(value),
                    (42, Some(l)) => l.1 = number(value),
                    _ => {}
                }
            }
            out.extend(polyline(&v, true));
            i = end;
            continue;
        }
        let edges = next(&mut i, 93).unwrap_or(0.0);
        let mut path = Path::new();
        for _ in 0..(edges.clamp(0.0, 1e6) as usize) {
            let Some(kind) = next(&mut i, 72) else { break };
            let mut missing = false;
            let mut n = |code| {
                next(&mut i, code).unwrap_or_else(|| {
                    missing = true;
                    0.0
                })
            };
            match kind as i64 {
                1 => {
                    let a = Point::new(n(10), n(20));
                    let b = Point::new(n(11), n(21));
                    path = if path.is_empty() { path.move_to(a) } else { path }.line_to(b);
                }
                2 | 3 => {
                    let center = Point::new(n(10), n(20));
                    let (u, v) = if kind as i64 == 2 {
                        let r = n(40);
                        (Point::new(r, 0.0), Point::new(0.0, r))
                    } else {
                        let u = Point::new(n(11), n(21));
                        (u, u.perp() * n(40))
                    };
                    let (a, b) = (math::to_radians(n(50)), math::to_radians(n(51)));
                    // A clockwise arc has its angles on the other side.
                    path = if n(73) != 0.0 {
                        arc_to(path, center, u, v, a, turn(a, b))
                    } else {
                        arc_to(path, center, u, v, -a, -turn(a, b))
                    };
                }
                4 => {
                    let degree = n(94) as usize;
                    let start = i;
                    let end = (start..c.len())
                        .find(|k| matches!(c[*k].0, 72 | 92 | 97))
                        .unwrap_or(c.len());
                    let part = &c[start..end];
                    let all =
                        |code: i32| -> Vec<f64> { part.iter().filter(|x| x.0 == code).map(|x| number(x.1)).collect() };
                    let s = Spline {
                        degree,
                        knots: all(40),
                        points: points(part, 10),
                        weights: all(42),
                    };
                    i = end;
                    if let Some(p) = s.path() {
                        if path.is_empty() {
                            path = p;
                        } else {
                            path.cmds.extend(p.cmds.into_iter().skip(1));
                        }
                    }
                }
                _ => break,
            }
            if missing {
                break;
            }
        }
        if path.cmds.len() > 1 {
            out.push(path.close());
        }
    }
    out
}

/// The parts of the file `p` between `SECTION` with `name` and `ENDSEC`.
fn section<'a>(p: &'a [(i32, &'a str)], name: &str) -> &'a [(i32, &'a str)] {
    let start = p
        .windows(2)
        .position(|w| w[0] == (0, "SECTION") && w[1] == (2, name))
        .map_or(p.len(), |i| i + 2);
    let rest = &p[start..];
    let end = rest.iter().position(|x| *x == (0, "ENDSEC")).unwrap_or(rest.len());
    &rest[..end]
}

/// Reads the artwork of a DXF drawing in text form. `vectors`: one vector
/// object for each path, else fills and running lines (as the SVG import).
pub fn import_dxf(data: &[u8], vectors: bool) -> Result<SvgImport, SvgError> {
    if data.starts_with(b"AutoCAD Binary DXF") {
        return Err(SvgError::Parse(
            text::tr("this DXF file has the binary form: save it as a DXF file in text form (ASCII)").into(),
        ));
    }
    // Before 2007 the text of a DXF file is not UTF-8: only names have such
    // letters.
    let text_of: std::borrow::Cow<str> = match std::str::from_utf8(data) {
        Ok(s) => s.into(),
        Err(_) => data.iter().map(|b| char::from(*b)).collect::<String>().into(),
    };
    let p = pairs(text_of.trim_start_matches('\u{feff}'));
    if !p.contains(&(0, "SECTION")) {
        return Err(SvgError::Parse(text::tr("not a DXF drawing").into()));
    }
    let header = section(&p, "HEADER");
    let unit = header
        .iter()
        .position(|x| *x == (9, "$INSUNITS"))
        .and_then(|i| header.get(i + 1))
        .map_or(0, |x| number(x.1) as i64);
    let mm = match unit {
        1 => Some(25.4),
        2 => Some(304.8),
        3 => Some(1_609_344.0),
        4 => Some(1.0),
        5 => Some(10.0),
        6 => Some(1000.0),
        7 => Some(1e6),
        8 => Some(25.4e-6),
        9 => Some(0.0254),
        10 => Some(914.4),
        11 => Some(1e-7),
        12 => Some(1e-6),
        13 => Some(1e-3),
        14 => Some(100.0),
        15 => Some(1e4),
        16 => Some(1e5),
        // The feet, inches, yards and miles of the survey of the USA.
        21 => Some(1_200_000.0 / 3937.0),
        22 => Some(100_000.0 / 3937.0),
        23 => Some(3_600_000.0 / 3937.0),
        24 => Some(5280.0 * 1_200_000.0 / 3937.0),
        _ => None,
    };
    let mut layers = HashMap::new();
    for e in entities(section(&p, "TABLES")).iter().filter(|e| e.kind == "LAYER") {
        let number = e.num(62).unwrap_or(7.0) as i64;
        let color = match e.num(420) {
            Some(c) => {
                let v = c as i64 & 0xFF_FFFF;
                Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
            }
            None => numbered(number.abs()),
        };
        let name = e.codes.iter().find(|c| c.0 == 2).map(|c| c.1);
        if let Some(name) = name {
            // Off: a color below 0; frozen: the first bit.
            let hidden = number < 0 || e.int(70) & 1 == 1;
            layers.insert(key(name), Layer { color, hidden });
        }
    }
    let mut blocks: HashMap<String, Option<Block>> = HashMap::new();
    let mut open: Option<(&str, Block)> = None;
    for e in entities(section(&p, "BLOCKS")) {
        match e.kind {
            "BLOCK" => {
                let name = e.codes.iter().find(|c| c.0 == 2).map_or("", |c| c.1);
                let base = e.point(10).unwrap_or(Point::ZERO);
                open = Some((
                    name,
                    Block {
                        base,
                        entities: Vec::new(),
                    },
                ));
            }
            "ENDBLK" => {
                if let Some((name, b)) = open.take() {
                    blocks.insert(key(name), Some(b));
                }
            }
            _ => {
                if let Some((_, b)) = &mut open {
                    b.entities.push(e);
                }
            }
        }
    }
    let hidden = layers.values().filter(|l| l.hidden).count();
    let mut r = Reader {
        layers,
        blocks,
        drawing: Drawing::new(vectors),
        lines: Vec::new(),
        line_of: HashMap::new(),
        drawn: 0,
        texts: 0,
        images: 0,
        left_out: BTreeMap::new(),
    };
    let k = mm.unwrap_or(1.0);
    let t = Transform::scale(k, -k);
    let top = Parent {
        color: Rgb(0, 0, 0),
        layer: "0",
    };
    for e in entities(section(&p, "ENTITIES")) {
        r.draw(&e, &t, top, 0);
    }
    for (layer, color, width, subs) in std::mem::take(&mut r.lines) {
        for path in chain(subs) {
            r.drawing
                .add(vec![path], None, Some((color, width)), Some(layer.clone()));
        }
    }
    let too_many = r.drawn > MAX_DRAWN && !r.drawing.is_full();
    let mut out = r.drawing.finish();
    if mm.is_none() && !out.objects.is_empty() {
        out.warnings
            .push(text::tr("The drawing does not say its unit: one unit is one millimetre. Check the size.").into());
    }
    if r.texts > 0 {
        out.warnings.push(text::fill(
            "{} text object(s) not imported. Convert text to outlines first.",
            &[&r.texts],
        ));
    }
    if r.images > 0 {
        out.warnings.push(text::fill("{} image(s) not imported.", &[&r.images]));
    }
    if hidden > 0 {
        out.warnings
            .push(text::fill("{} hidden layer(s) not imported.", &[&hidden]));
    }
    if !r.left_out.is_empty() {
        let list: Vec<String> = r.left_out.iter().map(|(k, n)| format!("{k} ({n})")).collect();
        out.warnings.push(text::fill(
            "Not imported from the DXF drawing: {}.",
            &[&list.join(", ")],
        ));
    }
    if too_many {
        out.warnings
            .push(text::tr("The drawing has too many parts in each other: some of them are not imported.").into());
    }
    Ok(out)
}

/// The shapes as a DXF drawing in mm (see the module notes): each path with
/// its style and its name.
pub fn write_dxf(shapes: &[(Path, VectorStyle, String)]) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let mut g = |code: i32, value: &str| {
        let _ = write!(s, "{code:>3}\r\n{value}\r\n");
    };
    let f = |v: f64| format!("{v:.4}");
    let color = |st: &VectorStyle| st.stroke.or(st.fill).unwrap_or(Rgb(0, 0, 0));
    let layer = |c: Rgb| format!("C_{}", c.to_hex()[1..].to_ascii_uppercase());
    let lines: Vec<(Rgb, Vec<emb_geom::Polyline>)> =
        (shapes.iter()).map(|(p, st, _)| (color(st), p.flatten(0.01))).collect();
    let all = lines.iter().flat_map(|l| &l.1).flat_map(|l| l.points.iter().copied());
    let b = emb_geom::BBox::from_points(all).unwrap_or(emb_geom::BBox::new(Point::ZERO, Point::ZERO));
    for (code, value) in [(0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1009")] {
        g(code, value);
    }
    for (code, value) in [(9, "$INSUNITS"), (70, "4"), (9, "$MEASUREMENT"), (70, "1")] {
        g(code, value);
    }
    g(9, "$EXTMIN");
    g(10, &f(b.min.x));
    g(20, &f(-b.max.y));
    g(9, "$EXTMAX");
    g(10, &f(b.max.x));
    g(20, &f(-b.min.y));
    g(0, "ENDSEC");
    // The layers, one for each color.
    let mut colors: Vec<Rgb> = Vec::new();
    for (c, _) in &lines {
        if !colors.contains(c) {
            colors.push(*c);
        }
    }
    for (code, value) in [(0, "SECTION"), (2, "TABLES"), (0, "TABLE"), (2, "LAYER")] {
        g(code, value);
    }
    g(70, &(colors.len() + 1).to_string());
    for (name, number) in
        std::iter::once(("0".to_string(), 7)).chain(colors.iter().map(|c| (layer(*c), nearest_number(*c))))
    {
        g(0, "LAYER");
        g(2, &name);
        g(70, "0");
        g(62, &number.to_string());
        g(6, "CONTINUOUS");
    }
    g(0, "ENDTAB");
    g(0, "ENDSEC");
    g(0, "SECTION");
    g(2, "ENTITIES");
    for (c, polylines) in &lines {
        let name = layer(*c);
        for l in polylines {
            let mut pts = l.points.clone();
            if l.closed && pts.len() > 1 && pts[0].distance(pts[pts.len() - 1]) < 1e-9 {
                pts.pop();
            }
            if pts.len() < 2 {
                continue;
            }
            g(0, "POLYLINE");
            g(8, &name);
            g(66, "1");
            g(10, "0.0");
            g(20, "0.0");
            g(30, "0.0");
            g(70, if l.closed { "1" } else { "0" });
            for q in &pts {
                g(0, "VERTEX");
                g(8, &name);
                g(10, &f(q.x));
                g(20, &f(-q.y));
                g(30, "0.0");
            }
            g(0, "SEQEND");
            g(8, &name);
        }
    }
    g(0, "ENDSEC");
    g(0, "EOF");
    s
}

#[cfg(test)]
mod tests {
    use emb_model::ObjectKind;

    use super::*;

    /// A drawing with this unit, tables, blocks and entities: each word is a
    /// code or a value.
    fn dxf(unit: i32, layers: &str, blocks: &str, entities: &str) -> String {
        let all = format!(
            "0 SECTION 2 HEADER 9 $INSUNITS 70 {unit} 0 ENDSEC 0 SECTION 2 TABLES 0 TABLE 2 LAYER {layers} 0 ENDTAB \
             0 ENDSEC 0 SECTION 2 BLOCKS {blocks} 0 ENDSEC 0 SECTION 2 ENTITIES {entities} 0 ENDSEC 0 EOF"
        );
        all.split_whitespace().collect::<Vec<_>>().join("\n") + "\n"
    }

    fn vectors(s: &str) -> (Vec<(Path, VectorStyle)>, Vec<String>) {
        let r = import_dxf(s.as_bytes(), true).unwrap();
        let v = (r.objects.into_iter())
            .map(|o| match o.kind {
                ObjectKind::Vector { path, style } => (path, style),
                _ => panic!("not a vector"),
            })
            .collect();
        (v, r.warnings)
    }

    fn size(p: &Path) -> (f64, f64) {
        let l = p.flatten(0.001);
        let b = emb_geom::BBox::from_points(l.iter().flat_map(|l| l.points.iter().copied())).unwrap();
        (b.width(), b.height())
    }

    #[test]
    fn lines_join_and_colors_come_from_the_layer() {
        let (v, w) = vectors(&dxf(
            1,
            "0 LAYER 2 cut 62 1 70 0 0 LAYER 2 off 62 -3 70 0",
            "",
            "0 LINE 8 cut 10 0 20 0 11 2 21 0 0 LINE 8 cut 10 2 20 1 11 2 21 0 0 LINE 8 cut 10 2 20 1 11 0 21 0 \
             0 LINE 8 off 10 0 20 0 11 9 21 9 0 CIRCLE 8 cut 62 5 10 5 20 5 40 0.5 0 TEXT 8 cut 1 hello 10 0 20 0",
        ));
        assert_eq!(v.len(), 2, "{v:?}");
        // The triangle: 2 × 1 inch, closed, red.
        let line = v.iter().find(|x| x.1.stroke == Some(Rgb(255, 0, 0))).unwrap();
        assert!(line.0.is_closed());
        let (a, b) = size(&line.0);
        assert!((a - 50.8).abs() < 1e-9 && (b - 25.4).abs() < 1e-9);
        let c = v.iter().find(|x| x.1.stroke == Some(Rgb(0, 0, 255))).unwrap();
        assert!((size(&c.0).0 - 25.4).abs() < 0.001);
        assert_eq!(w.len(), 2, "the text and the layer that is off: {w:?}");
    }

    /// An entity seen from below (code 230 is -1) has x to the left.
    #[test]
    fn an_entity_from_below_is_mirrored() {
        let circle = |z: &str| format!("0 CIRCLE 8 0 10 5 20 3 40 1 {z} ");
        let line = "0 LINE 8 0 10 0 20 0 11 1 21 0 ";
        let x = |z: &str| {
            let (v, _) = vectors(&dxf(4, "", "", &(line.to_string() + &circle(z))));
            let middle = |closed: bool| {
                let p = &v.iter().find(|x| x.0.is_closed() == closed).unwrap().0;
                let l = p.flatten(0.001);
                emb_geom::BBox::from_points(l.iter().flat_map(|l| l.points.iter().copied()))
                    .unwrap()
                    .center()
            };
            middle(true).x - (middle(false).x - 0.5)
        };
        for (z, want) in [("", 5.0), ("230 1", 5.0), ("230 -1", -5.0)] {
            assert!((x(z) - want).abs() < 0.01, "{z}: {}", x(z));
        }
    }

    #[test]
    fn blocks_hatches_and_splines() {
        let block = "0 BLOCK 2 dot 10 1 20 1 0 ARC 8 0 10 1 20 1 40 1 50 0 51 180 0 LINE 8 0 10 0 20 1 11 2 21 1 0 ENDBLK \
                     0 BLOCK 2 self 10 0 20 0 0 INSERT 2 self 10 1 20 1 0 INSERT 2 dot 10 0 20 0 0 ENDBLK";
        let (v, w) = vectors(&dxf(
            4,
            "0 LAYER 2 blue 62 5 70 0",
            block,
            // Three copies, 10 mm apart, twice as large and turned by 90°.
            "0 INSERT 8 blue 2 dot 10 50 20 0 41 2 42 2 50 90 70 3 44 10 \
             0 INSERT 8 blue 2 self 10 0 20 0 \
             0 HATCH 8 blue 2 SOLID 70 1 71 0 91 2 92 1 93 4 72 1 10 0 20 0 11 10 21 0 72 1 10 10 20 0 11 10 21 10 \
             72 1 10 10 20 10 11 0 21 10 72 1 10 0 20 10 11 0 21 0 97 0 92 1 93 1 72 2 10 5 20 5 40 2 50 0 51 360 73 1 97 0 75 0 \
             0 SPLINE 8 blue 70 8 71 3 72 8 73 4 40 0 40 0 40 0 40 0 40 1 40 1 40 1 40 1 10 0 20 0 10 0 20 9 10 9 20 9 10 9 20 0 \
             0 REGION 8 blue",
        ));
        assert_eq!(w.len(), 1, "the region: {w:?}");
        let fills: Vec<_> = v.iter().filter(|x| x.1.fill.is_some()).collect();
        assert_eq!(fills.len(), 1);
        assert_eq!(fills[0].0.subpaths().len(), 2, "the hatch with its hole");
        assert!((size(&fills[0].0).0 - 10.0).abs() < 1e-6);
        let half: Vec<_> = v.iter().filter(|x| x.0.is_closed() && x.1.fill.is_none()).collect();
        // Three copies and the one in the block that has itself.
        assert_eq!(half.len(), 4, "{v:?}");
        assert!(
            half.iter().all(|x| x.1.stroke == Some(Rgb(0, 0, 255))),
            "layer 0 of a block is its layer"
        );
        let (a, b) = size(&half[0].0);
        assert!((a - 2.0).abs() < 1e-3 && (b - 4.0).abs() < 1e-3, "{a} {b}");
        assert_eq!(v.len(), 6);
    }

    #[test]
    fn what_we_write_reads_back_at_the_size() {
        let red = VectorStyle::stroked(Rgb(255, 0, 0));
        let ring = Path::joined([
            &Path::ellipse(Point::new(0.0, 0.0), 20.0, 10.0),
            &Path::ellipse(Point::new(0.0, 0.0), 5.0, 5.0),
        ]);
        let line = Path::new()
            .move_to(Point::new(0.0, 0.0))
            .line_to(Point::new(30.0, 40.0));
        let s = write_dxf(&[
            (ring, VectorStyle::filled(Rgb(0, 0, 255)), "ring".into()),
            (line, red, "line".into()),
        ]);
        let (v, w) = vectors(&s);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(v.len(), 3);
        let (a, b) = size(&v.iter().find(|x| x.0.is_closed()).unwrap().0);
        assert!((a - 40.0).abs() < 0.03 && (b - 20.0).abs() < 0.03, "{a} {b}");
        let open = v.iter().find(|x| !x.0.is_closed()).unwrap();
        assert_eq!(open.1.stroke, Some(Rgb(255, 0, 0)));
        assert_eq!(open.0.points().last(), Some(Point::new(30.0, 40.0)), "y down again");
    }

    #[test]
    fn a_drawing_with_no_unit_says_so_and_other_files_are_errors() {
        let (v, w) = vectors(&dxf(0, "", "", "0 LINE 8 0 10 0 20 0 11 7 21 0"));
        assert!((size(&v[0].0).0 - 7.0).abs() < 1e-9);
        assert_eq!(w.len(), 1);
        assert!(import_dxf(b"hello", true).is_err());
        assert!(
            import_dxf(b"AutoCAD Binary DXF\r\n\x1a\0", true)
                .unwrap_err()
                .to_string()
                .contains("ASCII")
        );
    }

    #[test]
    fn blocks_that_make_too_much_stop() {
        // Ten blocks, each with 1000 × 1000 copies of the next.
        let mut blocks = String::from("0 BLOCK 2 b10 10 0 20 0 0 LINE 8 0 10 0 20 0 11 1 21 0 0 ENDBLK ");
        for k in 0..10 {
            blocks += &format!(
                "0 BLOCK 2 b{k} 10 0 20 0 0 INSERT 2 b{} 10 0 20 0 70 1000 71 1000 44 1 45 1 0 ENDBLK ",
                k + 1
            );
        }
        let (_, w) = vectors(&dxf(4, "", &blocks, "0 INSERT 2 b0 10 0 20 0"));
        assert!(!w.is_empty());
    }

    /// The review of P34: two blocks took a file of 20 kB more than a minute,
    /// and a block that is not there went with no word.
    #[test]
    fn empty_and_missing_blocks() {
        let many = "0 INSERT 2 none 10 0 20 0 70 1000 71 1000 44 1 45 1 ".repeat(100);
        let blocks = format!("0 BLOCK 2 none 10 0 20 0 0 ENDBLK 0 BLOCK 2 Many 10 0 20 0 {many} 0 ENDBLK");
        let start = std::time::Instant::now();
        let (v, w) = vectors(&dxf(4, "", &blocks, &"0 INSERT 2 MANY 10 0 20 0 ".repeat(100)));
        assert!(v.is_empty() && w.is_empty(), "{w:?}");
        assert!(start.elapsed().as_secs() < 20);
        // A name in small letters is the same name.
        let dot = "0 BLOCK 2 DOT 10 0 20 0 0 LINE 8 CUT 10 0 20 0 11 5 21 0 0 ENDBLK";
        let (v, w) = vectors(&dxf(
            4,
            "0 LAYER 2 Cut 62 1 70 0",
            dot,
            "0 INSERT 2 dot 10 0 20 0 0 INSERT 2 gone 10 0 20 0",
        ));
        assert_eq!((v.len(), v[0].1.stroke), (1, Some(Rgb(255, 0, 0))));
        assert!(w.len() == 1 && w[0].contains("INSERT (1)"), "{w:?}");
    }

    #[test]
    fn a_box_with_round_corners_in_inches_is_closed() {
        let (v, w) = vectors(&dxf(
            1,
            "",
            "",
            "0 LINE 8 0 10 0.25 20 0 11 1.875 21 0 0 ARC 8 0 10 1.875 20 0.125 40 0.125 50 270 51 0 \
             0 LINE 8 0 10 2 20 0.125 11 2 21 0.875 0 ARC 8 0 10 1.875 20 0.875 40 0.125 50 0 51 90 \
             0 LINE 8 0 10 1.875 20 1 11 0.25 21 1 0 ARC 8 0 10 0.25 20 0.875 40 0.125 50 90 51 180 \
             0 LINE 8 0 10 0.125 20 0.875 11 0.125 21 0.125 0 ARC 8 0 10 0.25 20 0.125 40 0.125 50 180 51 270",
        ));
        assert!(w.is_empty() && v.len() == 1 && v[0].0.is_closed(), "{v:?}");
    }

    #[test]
    fn the_numbered_colors() {
        assert_eq!(numbered(10), Rgb(255, 0, 0));
        assert_eq!(numbered(30), Rgb(255, 127, 0));
        assert_eq!(numbered(90), Rgb(0, 255, 0));
        assert_eq!(numbered(170), Rgb(0, 0, 255));
        assert_eq!(numbered(11), Rgb(255, 127, 127));
        for i in [1, 30, 94, 171, 253] {
            assert_eq!(numbered(nearest_number(numbered(i))), numbered(i));
        }
    }
}
