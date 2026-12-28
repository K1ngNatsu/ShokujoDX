//! CGM artwork (computer graphics metafile, ISO/IEC 8632), the binary form
//! (P34 Milestone 1, ADR 0361), from the public standard.
//!
//! The reader runs the elements of the first picture that draw: polylines,
//! polygons and polygon sets, rectangles, circles, ellipses and their arcs,
//! Bézier curves, B-splines, and figures of these. It reads the colors
//! (listed or direct), the widths of lines and edges, the fill style and the
//! precisions of the numbers. Text and pictures are not imported
//! (warnings). The text forms of CGM are not read.
//!
//! A picture with a metric scale has a real size. Another one has none: its
//! longer side becomes [`NO_SIZE_MM`], and a warning says so.

use emb_geom::{Path, Point, math, text};
use emb_model::Rgb;

use crate::drawing::{Drawing, HAIRLINE_MM, Spline, arc_through, arc_to, ellipse, turn};
use crate::svg::{SvgError, SvgImport};

/// The longer side of a picture that has no real size, in mm.
pub const NO_SIZE_MM: f64 = 100.0;

/// A form of real numbers.
#[derive(Clone, Copy, PartialEq)]
enum Real {
    /// Floating point with this number of bytes (4 or 8).
    Float(usize),
    /// A whole part and a fraction with these numbers of bytes (2 or 4).
    Fixed(usize),
}

/// How a width is given.
#[derive(Clone, Copy, PartialEq)]
enum Width {
    /// In the units of the picture.
    Units,
    /// Times the width of a normal line.
    Times,
    /// Part of the picture.
    Part,
    Mm,
}

fn width_mode(v: i64) -> Width {
    match v {
        0 => Width::Units,
        2 => Width::Part,
        3 => Width::Mm,
        _ => Width::Times,
    }
}

/// The parameters of one element.
struct Args<'a> {
    data: &'a [u8],
    at: usize,
}

impl Args<'_> {
    fn left(&self) -> usize {
        self.data.len() - self.at
    }

    fn bytes(&mut self, n: usize) -> Option<&[u8]> {
        let b = self.data.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(b)
    }

    fn unsigned(&mut self, n: usize) -> Option<u64> {
        Some(self.bytes(n)?.iter().fold(0, |v, b| v << 8 | u64::from(*b)))
    }

    fn signed(&mut self, n: usize) -> Option<i64> {
        let shift = 64 - 8 * n as u32;
        Some((self.unsigned(n)? << shift).cast_signed() >> shift)
    }

    fn enumerated(&mut self) -> Option<i64> {
        self.signed(2)
    }

    fn real(&mut self, r: Real) -> Option<f64> {
        let v = match r {
            Real::Float(4) => f64::from(f32::from_bits(self.unsigned(4)? as u32)),
            Real::Float(_) => f64::from_bits(self.unsigned(8)?),
            Real::Fixed(n) => {
                let whole = self.signed(n)? as f64;
                whole + self.unsigned(n)? as f64 / if n == 2 { 65_536.0 } else { 4_294_967_296.0 }
            }
        };
        v.is_finite().then_some(v)
    }

    /// The form of real numbers that an element sets.
    fn real_form(&mut self, int: usize) -> Option<Real> {
        let fixed = self.enumerated()? == 1;
        let (a, b) = (self.signed(int)?, self.signed(int)?);
        match (fixed, a, b) {
            (false, 9, 23) => Some(Real::Float(4)),
            (false, 12, 52) => Some(Real::Float(8)),
            (true, 16, 16) => Some(Real::Fixed(2)),
            (true, 32, 32) => Some(Real::Fixed(4)),
            _ => None,
        }
    }
}

struct Reader {
    drawing: Drawing,
    // The forms of the numbers.
    int: usize,
    index: usize,
    color: usize,
    color_index: usize,
    real: Real,
    /// A REAL PRECISION with a floating form came: the metric scale has it.
    float: Real,
    vdc_real: bool,
    vdc_int: usize,
    vdc_float: Real,
    // The picture.
    direct: bool,
    range: ([f64; 3], [f64; 3]),
    table: Vec<Rgb>,
    extent: Option<(Point, Point)>,
    metric: Option<f64>,
    line_mode: Width,
    edge_mode: Width,
    // The look.
    line: (Rgb, Option<f64>),
    edge: (Rgb, Option<f64>),
    edge_on: bool,
    fill: Rgb,
    /// 0 hollow, 1 solid, 2 pattern, 3 hatch, 4 empty.
    interior: i64,
    /// The figure that is open.
    figure: Option<Vec<Path>>,
    texts: usize,
    images: usize,
    /// Elements that draw and that the reader does not know.
    others: usize,
}

impl Reader {
    /// mm for one unit of the picture, and the origin and direction of its
    /// axes: the first corner of the extent is at the bottom left.
    fn place(&self) -> (f64, Point, Point) {
        let (a, b) = self.extent.unwrap_or(if self.vdc_real {
            (Point::ZERO, Point::new(1.0, 1.0))
        } else {
            (Point::ZERO, Point::new(32_767.0, 32_767.0))
        });
        let side = (b.x - a.x).abs().max((b.y - a.y).abs());
        let k = match self.metric {
            Some(k) if k > 0.0 => k,
            _ if side > 0.0 => NO_SIZE_MM / side,
            _ => 1.0,
        };
        let dir = Point::new(if b.x < a.x { -1.0 } else { 1.0 }, if b.y < a.y { -1.0 } else { 1.0 });
        (k, a, dir)
    }

    fn mm(&self, path: &Path) -> Path {
        let (k, a, dir) = self.place();
        let t = emb_geom::Transform::translate(-a.x, -a.y).then(emb_geom::Transform::scale(k * dir.x, -k * dir.y));
        path.transformed(&t)
    }

    fn vdc(&self, a: &mut Args) -> Option<f64> {
        if self.vdc_real {
            a.real(self.vdc_float)
        } else {
            a.signed(self.vdc_int).map(|v| v as f64)
        }
    }

    fn point(&self, a: &mut Args) -> Option<Point> {
        Some(Point::new(self.vdc(a)?, self.vdc(a)?))
    }

    fn points(&self, a: &mut Args) -> Vec<Point> {
        std::iter::from_fn(|| self.point(a)).collect()
    }

    fn direct_color(&self, a: &mut Args) -> Option<Rgb> {
        let mut c = [0u8; 3];
        for (k, c) in c.iter_mut().enumerate() {
            let v = a.unsigned(self.color)? as f64;
            let (lo, hi) = (self.range.0[k], self.range.1[k]);
            *c = if hi > lo {
                ((v - lo) / (hi - lo) * 255.0).round().clamp(0.0, 255.0) as u8
            } else {
                0
            };
        }
        Some(Rgb(c[0], c[1], c[2]))
    }

    fn color(&self, a: &mut Args) -> Option<Rgb> {
        if self.direct {
            self.direct_color(a)
        } else {
            let i = a.unsigned(self.color_index)? as usize;
            Some(self.table.get(i).copied().unwrap_or(Rgb(0, 0, 0)))
        }
    }

    /// A width in mm.
    fn width(&self, a: &mut Args, mode: Width) -> Option<f64> {
        let (k, ..) = self.place();
        Some(match mode {
            Width::Units => self.vdc(a)? * k,
            Width::Times => a.real(self.real)? * HAIRLINE_MM,
            Width::Part => {
                let (p, q) = self.extent.unwrap_or((Point::ZERO, Point::ZERO));
                a.real(self.real)? * (q.x - p.x).abs().max((q.y - p.y).abs()) * k
            }
            Width::Mm => a.real(self.real)?,
        })
    }

    fn stroke(&mut self, path: Path) {
        if let Some(f) = &mut self.figure {
            // The lines of a figure go on from each other.
            let end = f.last().and_then(|p| p.points().last());
            let start = path.points().next();
            match (f.last_mut(), end, start) {
                (Some(last), Some(e), Some(s)) if !last.is_closed() && e.distance(s) < 1e-9 => {
                    last.cmds.extend(path.cmds.into_iter().skip(1));
                }
                _ => f.push(path),
            }
            return;
        }
        let p = self.mm(&path);
        let look = (self.line.0, self.line.1.unwrap_or(HAIRLINE_MM));
        self.drawing.add(vec![p], None, Some(look), None);
    }

    /// A shape with the fill and the edge of the picture; `edges`: the edge
    /// lines, if they are not the outline itself.
    fn area(&mut self, subs: Vec<Path>) {
        if let Some(f) = &mut self.figure {
            f.extend(subs);
            return;
        }
        let subs: Vec<Path> = subs.iter().map(|p| self.mm(p).closed()).collect();
        let edge = (self.edge.0, self.edge.1.unwrap_or(HAIRLINE_MM));
        // A hollow area is its outline in the fill color.
        let (fill, stroke) = match self.interior {
            0 => (None, Some(if self.edge_on { edge } else { (self.fill, HAIRLINE_MM) })),
            4 => (None, self.edge_on.then_some(edge)),
            _ => (Some(self.fill), self.edge_on.then_some(edge)),
        };
        if fill.is_some() || stroke.is_some() {
            self.drawing.add(subs, fill, stroke, None);
        }
    }

    /// The ends of an arc, as angles in the axes `u` and `v`.
    fn angles(&self, a: &mut Args, u: Point, v: Point) -> Option<(f64, f64)> {
        let (p, q) = (self.point(a)?, self.point(a)?);
        let k = u.cross(v);
        let ang = |d: Point| math::atan2(u.cross(d) / k, d.cross(v) / k);
        (k != 0.0).then(|| (ang(p), turn(ang(p), ang(q))))
    }

    /// Runs one element. `None`: its parameters are not complete.
    fn element(&mut self, class: u8, id: u8, a: &mut Args) -> Option<()> {
        match (class, id) {
            // Metafile elements.
            (1, 3) => self.vdc_real = a.enumerated()? == 1,
            (1, 4) => self.int = bytes_of(a.signed(2)?)?,
            (1, 5) => {
                self.real = a.real_form(self.int)?;
                if let Real::Float(_) = self.real {
                    self.float = self.real;
                }
            }
            (1, 6) => self.index = bytes_of(a.signed(self.int)?)?,
            (1, 7) => {
                self.color = bytes_of(a.signed(self.int)?)?;
                let top = 256f64.powi(self.color as i32) - 1.0;
                self.range = ([0.0; 3], [top; 3]);
            }
            (1, 8) => self.color_index = bytes_of(a.signed(self.int)?)?,
            (1, 10) => {
                let mut v = [0.0; 6];
                for x in &mut v {
                    *x = a.unsigned(self.color)? as f64;
                }
                self.range = ([v[0], v[1], v[2]], [v[3], v[4], v[5]]);
            }
            // Standard settings of the metafile: elements in an element.
            (1, 12) => {
                let mut inner = Elements {
                    data: &a.data[a.at..],
                    at: 0,
                };
                while let Some((c, i, d)) = inner.next() {
                    if (c, i) != (1, 12) {
                        let _ = self.element(c, i, &mut Args { data: &d, at: 0 });
                    }
                }
            }
            // The picture.
            (2, 1) => {
                let metric = a.enumerated()? == 1;
                self.metric = if metric { Some(a.real(self.float)?) } else { None };
            }
            (2, 2) => self.direct = a.enumerated()? == 1,
            (2, 3) => self.line_mode = width_mode(a.enumerated()?),
            (2, 5) => self.edge_mode = width_mode(a.enumerated()?),
            (2, 6) => self.extent = Some((self.point(a)?, self.point(a)?)),
            // Control.
            (3, 1) => self.vdc_int = bytes_of(a.signed(self.int)?)?,
            (3, 2) => self.vdc_float = a.real_form(self.int)?,
            (3, 10) => {
                if let Some(f) = &mut self.figure {
                    // A new part of the figure.
                    if let Some(p) = f.pop() {
                        f.push(p.closed());
                    }
                }
            }
            // The figures.
            (0, 8) => self.figure = Some(Vec::new()),
            (0, 9) => {
                if let Some(f) = self.figure.take() {
                    self.area(f);
                }
            }
            // Lines and shapes.
            (4, 1) => {
                let p = self.points(a);
                if let Some(path) = line_of(&p) {
                    self.stroke(path);
                }
            }
            (4, 2) => {
                for w in self.points(a).as_chunks::<2>().0 {
                    self.stroke(Path::new().move_to(w[0]).line_to(w[1]));
                }
            }
            (4, 4..=6) => self.texts += 1,
            (4, 7) => {
                let p = self.points(a);
                if p.len() >= 3 {
                    self.area(vec![Path::polygon(&p)]);
                }
            }
            (4, 8) => {
                let (mut subs, mut p) = (Vec::new(), Vec::new());
                while a.left() > 0 {
                    p.push(self.point(a)?);
                    if a.enumerated()? >= 2 {
                        if p.len() >= 3 {
                            subs.push(Path::polygon(&p));
                        }
                        p.clear();
                    }
                }
                if p.len() >= 3 {
                    subs.push(Path::polygon(&p));
                }
                self.area(subs);
            }
            (4, 9 | 28 | 29) => self.images += 1,
            (4, 11) => {
                let (p, q) = (self.point(a)?, self.point(a)?);
                let r = [p, Point::new(q.x, p.y), q, Point::new(p.x, q.y)];
                self.area(vec![Path::polygon(&r)]);
            }
            (4, 12) => {
                let c = self.point(a)?;
                let r = self.vdc(a)?;
                self.area(vec![ellipse(c, Point::new(r, 0.0), Point::new(0.0, r))]);
            }
            (4, 13 | 14) => {
                let (p, q, r) = (self.point(a)?, self.point(a)?, self.point(a)?);
                let arc = match arc_through(p, q, r) {
                    Some((c, rad, a0, sweep)) => {
                        let (u, v) = (Point::new(rad, 0.0), Point::new(0.0, rad));
                        self.part(a, id == 14, c, u, v, a0, sweep)?
                    }
                    None => Path::new().move_to(p).line_to(q).line_to(r),
                };
                self.arc(arc, id == 14);
            }
            (4, 15 | 16) => {
                let c = self.point(a)?;
                let (x, y) = (Point::new(1.0, 0.0), Point::new(0.0, 1.0));
                let (a0, sweep) = self.angles(a, x, y)?;
                let r = self.vdc(a)?;
                let arc = self.part(a, id == 16, c, x * r, y * r, a0, sweep)?;
                self.arc(arc, id == 16);
            }
            // The same arc, but the other way round.
            (4, 20) => {
                let c = self.point(a)?;
                let (x, y) = (Point::new(1.0, 0.0), Point::new(0.0, 1.0));
                let (a0, sweep) = self.angles(a, x, y)?;
                let r = self.vdc(a)?;
                let left = std::f64::consts::TAU - sweep;
                let sweep = if left < 1e-9 { std::f64::consts::TAU } else { left };
                self.stroke(arc_to(Path::new(), c, x * r, y * r, a0, -sweep));
            }
            // Markers, drawing elements of one program, and curves of the
            // third part of the standard.
            (4, 3 | 10 | 22 | 23 | 27) => self.others += 1,
            (4, 17..=19) => {
                let c = self.point(a)?;
                let (u, v) = (self.point(a)? - c, self.point(a)? - c);
                if id == 17 {
                    self.area(vec![ellipse(c, u, v)]);
                } else {
                    let (a0, sweep) = self.angles(a, u, v)?;
                    let arc = self.part(a, id == 19, c, u, v, a0, sweep)?;
                    self.arc(arc, id == 19);
                }
            }
            (4, 24 | 25) => {
                let degree = usize::try_from(a.signed(self.int)?).ok()?.checked_sub(1)?;
                let n = usize::try_from(a.signed(self.int)?).ok()?;
                let mut points = Vec::new();
                for _ in 0..n {
                    points.push(self.point(a)?);
                }
                let mut knots = Vec::new();
                for _ in 0..n.checked_add(degree)?.checked_add(1)? {
                    knots.push(a.real(self.real)?);
                }
                let (from, to) = (a.real(self.real)?, a.real(self.real)?);
                let _ = (from, to);
                let mut weights = Vec::new();
                if id == 25 {
                    for _ in 0..n {
                        weights.push(a.real(self.real)?);
                    }
                }
                let s = Spline {
                    degree,
                    knots,
                    points,
                    weights,
                };
                if let Some(p) = s.path() {
                    self.stroke(p);
                }
            }
            (4, 26) => {
                // 1: each curve has its four points; 2: a curve starts where
                // the one before ends.
                let joined = a.signed(self.index)? == 2;
                let p = self.points(a);
                let mut path = Path::new();
                if joined {
                    let first = *p.first()?;
                    path = path.move_to(first);
                    for c in p[1..].as_chunks::<3>().0 {
                        path = path.cubic_to(c[0], c[1], c[2]);
                    }
                    self.stroke(path);
                } else {
                    for c in p.as_chunks::<4>().0 {
                        self.stroke(Path::new().move_to(c[0]).cubic_to(c[1], c[2], c[3]));
                    }
                }
            }
            // The look.
            (5, 3) => self.line.1 = Some(self.width(a, self.line_mode)?),
            (5, 4) => self.line.0 = self.color(a)?,
            (5, 22) => self.interior = a.enumerated()?,
            (5, 23) => self.fill = self.color(a)?,
            (5, 28) => self.edge.1 = Some(self.width(a, self.edge_mode)?),
            (5, 29) => self.edge.0 = self.color(a)?,
            (5, 30) => self.edge_on = a.enumerated()? == 1,
            (5, 34) => {
                let mut i = a.unsigned(self.color_index)? as usize;
                while let Some(c) = self.direct_color(a) {
                    if i >= 65_536 {
                        break;
                    }
                    if i >= self.table.len() {
                        self.table.resize(i + 1, Rgb(0, 0, 0));
                    }
                    self.table[i] = c;
                    i += 1;
                }
            }
            _ => {}
        }
        Some(())
    }

    /// An arc, closed by its chord or over its center.
    #[allow(clippy::too_many_arguments)]
    fn part(&self, a: &mut Args, close: bool, c: Point, u: Point, v: Point, a0: f64, sweep: f64) -> Option<Path> {
        let arc = arc_to(Path::new(), c, u, v, a0, sweep);
        Some(match close {
            false => arc,
            true if a.enumerated()? == 0 => arc.line_to(c).close(),
            true => arc.close(),
        })
    }

    fn arc(&mut self, path: Path, closed: bool) {
        if closed {
            self.area(vec![path.closed()]);
        } else {
            self.stroke(path);
        }
    }
}

/// The bytes of a number with this number of bits.
fn bytes_of(bits: i64) -> Option<usize> {
    matches!(bits, 8 | 16 | 24 | 32).then_some(bits as usize / 8)
}

fn line_of(p: &[Point]) -> Option<Path> {
    let (first, rest) = p.split_first()?;
    let path = rest.iter().fold(Path::new().move_to(*first), |x, q| x.line_to(*q));
    let round = p.len() > 3 && first.distance(p[p.len() - 1]) < 1e-9;
    (!rest.is_empty()).then(|| if round { path.close() } else { path })
}

/// Goes over the elements of a file: the class, the number and the
/// parameters.
struct Elements<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Elements<'a> {
    fn word(&mut self) -> Option<usize> {
        let b = self.data.get(self.at..self.at + 2)?;
        self.at += 2;
        Some(usize::from(b[0]) << 8 | usize::from(b[1]))
    }

    fn next(&mut self) -> Option<(u8, u8, std::borrow::Cow<'a, [u8]>)> {
        let head = self.word()?;
        let (class, id) = ((head >> 12) as u8, (head >> 5 & 0x7f) as u8);
        let mut len = head & 0x1f;
        if len < 31 {
            let d = self.data.get(self.at..self.at + len)?;
            self.at += len + len % 2;
            return Some((class, id, d.into()));
        }
        // The long form: parts with their own lengths.
        let mut all: std::borrow::Cow<[u8]> = (&[][..]).into();
        loop {
            let w = self.word()?;
            len = w & 0x7fff;
            let d = self.data.get(self.at..self.at + len)?;
            self.at += len + len % 2;
            if all.is_empty() {
                all = d.into();
            } else {
                all.to_mut().extend_from_slice(d);
            }
            if w & 0x8000 == 0 {
                return Some((class, id, all));
            }
        }
    }
}

/// Reads the artwork of the first picture of a binary CGM file. `vectors`:
/// one vector object for each shape, else fills and running lines (as the
/// SVG import).
pub fn import_cgm(data: &[u8], vectors: bool) -> Result<SvgImport, SvgError> {
    let head = String::from_utf8_lossy(&data[..data.len().min(64)]).to_ascii_uppercase();
    if head.trim_start().starts_with("BEGMF") || head.trim_start().starts_with("BEG METAFILE") {
        return Err(SvgError::Parse(
            text::tr("this CGM file has the text form: save it as a binary CGM file, or as SVG or PDF").into(),
        ));
    }
    let mut e = Elements { data, at: 0 };
    if !matches!(e.next(), Some((0, 1, _))) {
        return Err(SvgError::Parse(text::tr("not a binary CGM file").into()));
    }
    let black = Rgb(0, 0, 0);
    let mut r = Reader {
        drawing: Drawing::new(vectors),
        int: 2,
        index: 2,
        color: 1,
        color_index: 1,
        real: Real::Fixed(2),
        float: Real::Float(4),
        vdc_real: false,
        vdc_int: 2,
        vdc_float: Real::Fixed(2),
        direct: false,
        range: ([0.0; 3], [255.0; 3]),
        table: vec![Rgb(255, 255, 255), black],
        extent: None,
        metric: None,
        line_mode: Width::Times,
        edge_mode: Width::Times,
        line: (black, None),
        edge: (black, None),
        edge_on: false,
        fill: black,
        interior: 0,
        figure: None,
        texts: 0,
        images: 0,
        others: 0,
    };
    let mut pictures = 0usize;
    while let Some((class, id, d)) = e.next() {
        match (class, id) {
            (0, 2) => break,
            (0, 3) => pictures += 1,
            // Only the first picture; the others are counted.
            _ if pictures > 1 => {}
            _ => {
                let _ = r.element(class, id, &mut Args { data: &d, at: 0 });
            }
        }
        if r.drawing.is_full() {
            break;
        }
    }
    let sized = r.metric.is_some_and(|k| k > 0.0);
    let mut out = r.drawing.finish();
    if !sized && !out.objects.is_empty() {
        out.warnings.push(text::fill(
            "The CGM file has no real size: its longer side is {} mm now. Set the size that you need.",
            &[&NO_SIZE_MM],
        ));
    }
    if pictures > 1 {
        out.warnings
            .push(text::fill("Only the first of {} pages imported.", &[&pictures]));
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
    if r.others > 0 {
        out.warnings.push(text::fill(
            "{} part(s) of the drawing are of a kind that the program does not read.",
            &[&r.others],
        ));
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use emb_model::ObjectKind;

    use super::*;

    /// One element with its parameters.
    fn el(out: &mut Vec<u8>, class: u16, id: u16, data: &[u8]) {
        if data.len() < 31 {
            out.extend((class << 12 | id << 5 | data.len() as u16).to_be_bytes());
        } else {
            out.extend((class << 12 | id << 5 | 31).to_be_bytes());
            out.extend((data.len() as u16).to_be_bytes());
        }
        out.extend(data);
        if data.len() % 2 == 1 {
            out.push(0);
        }
    }

    fn ints(v: &[i16]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_be_bytes()).collect()
    }

    /// A picture of 100 × 50 mm, 0.01 mm to the unit: a red box of 40 × 20
    /// mm with a hole, a blue circle of 10 mm, a green arc and a curve.
    pub(crate) fn picture(metric: bool) -> Vec<u8> {
        let mut o = Vec::new();
        el(&mut o, 0, 1, b"\x04test");
        el(&mut o, 1, 1, &ints(&[1]));
        el(&mut o, 1, 2, b"\x03our");
        el(&mut o, 1, 11, &ints(&[1, -1, 1]));
        el(&mut o, 0, 3, b"\x01p");
        let mut scale = ints(&[i16::from(metric)]);
        scale.extend(0.01f32.to_be_bytes());
        el(&mut o, 2, 1, &scale);
        el(&mut o, 2, 2, &ints(&[1]));
        el(&mut o, 2, 3, &ints(&[0]));
        el(&mut o, 2, 6, &ints(&[0, 0, 10_000, 5_000]));
        el(&mut o, 0, 4, &[]);
        el(&mut o, 5, 22, &ints(&[1]));
        el(&mut o, 5, 23, &[200, 0, 0]);
        el(
            &mut o,
            4,
            8,
            &ints(&[
                1000, 1000, 1, 5000, 1000, 1, 5000, 3000, 1, 1000, 3000, 3, 2000, 1500, 1, 3000, 1500, 1, 3000, 2500,
                1, 2000, 2500, 3,
            ]),
        );
        el(&mut o, 5, 23, &[0, 0, 200]);
        el(&mut o, 4, 12, &ints(&[7000, 2000, 500]));
        el(&mut o, 5, 4, &[0, 150, 0]);
        el(&mut o, 5, 3, &ints(&[100]));
        // A half circle over the point (8000, 3000), radius 10 mm.
        el(&mut o, 4, 15, &ints(&[8000, 3000, 1000, 0, -1000, 0, 1000]));
        el(&mut o, 4, 26, &ints(&[2, 0, 0, 0, 1000, 1000, 1000, 1000, 0]));
        el(&mut o, 0, 5, &[]);
        el(&mut o, 0, 2, &[]);
        o
    }

    #[test]
    fn shapes_colors_and_the_real_size() {
        let r = import_cgm(&picture(true), true).unwrap();
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        let v: Vec<_> = (r.objects.iter())
            .map(|o| match &o.kind {
                ObjectKind::Vector { path, style } => (path, style),
                _ => panic!("not a vector"),
            })
            .collect();
        assert_eq!(v.len(), 4);
        let b = v[0].0.control_bbox().unwrap();
        assert!(
            (b.width() - 40.0).abs() < 1e-4 && (b.height() - 20.0).abs() < 1e-4,
            "{b:?}"
        );
        assert!((b.max.y + 10.0).abs() < 1e-4, "y goes up in the file");
        assert_eq!(v[0].0.subpaths().len(), 2);
        assert_eq!(v[0].1.fill, Some(Rgb(200, 0, 0)));
        assert_eq!(v[1].1.fill, Some(Rgb(0, 0, 200)));
        assert!((v[1].0.control_bbox().unwrap().width() - 10.0).abs() < 1e-4);
        assert_eq!(v[2].1.stroke, Some(Rgb(0, 150, 0)));
        assert!((v[2].1.stroke_mm - 1.0).abs() < 1e-6);
        let arc = v[2].0.flatten(0.01);
        let top = arc[0].points.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
        assert!((top + 40.0).abs() < 0.02, "the arc goes over the top: {top}");
    }

    /// The review of P34: this arc was lost, and so were markers, with no word.
    #[test]
    fn an_arc_the_other_way_and_parts_that_are_not_read() {
        let mut o = picture(true);
        o.truncate(o.len() - 4);
        el(&mut o, 4, 20, &ints(&[2000, 2000, 1000, 0, 0, 1000, 1000]));
        el(&mut o, 4, 3, &ints(&[0, 0]));
        el(&mut o, 0, 5, &[]);
        let r = import_cgm(&o, true).unwrap();
        assert_eq!((r.objects.len(), r.warnings.len()), (5, 1), "{:?}", r.warnings);
        // Three quarters of a circle, through its bottom.
        let ObjectKind::Vector { path, .. } = &r.objects[4].kind else {
            panic!()
        };
        let line = path.flatten(0.01);
        let b = emb_geom::BBox::from_points(line[0].points.iter().copied()).unwrap();
        assert!(
            (b.max.y + 10.0).abs() < 0.02 && (b.width() - 20.0).abs() < 0.04,
            "{b:?}"
        );
    }

    #[test]
    fn a_picture_with_no_size_says_so() {
        let r = import_cgm(&picture(false), true).unwrap();
        assert_eq!(r.warnings.len(), 1);
        // The extent is 10,000 units wide: 100 mm.
        let b = r.objects[0].kind.control_bbox().unwrap();
        assert!((b.width() - 40.0).abs() < 1e-9);
        assert!(
            import_cgm(b"BegMF \"x\";", true)
                .unwrap_err()
                .to_string()
                .contains("binary")
        );
        assert!(import_cgm(b"no", true).is_err());
    }
}
