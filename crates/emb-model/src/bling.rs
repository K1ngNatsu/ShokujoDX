//! Rhinestone (bling) objects (ADR 0039): stones of one size and color,
//! as single stones, a run along a path, or a fill of a closed shape.

use emb_geom::region::{self, Join, Region};
use emb_geom::{BBox, Path, Point, Transform, math};
use serde::{Deserialize, Serialize};

use crate::stone_font::StoneText;
use crate::stone_shape::{self, StoneShape};
use crate::{Design, ObjectId, ObjectKind, Rgb};
use std::collections::HashMap;
use std::sync::Arc;

/// The stone sizes: the SS number and the diameter in mm.
pub const STONE_SIZES: [(u32, f64); 8] = [
    (6, 2.0),
    (8, 2.4),
    (10, 2.8),
    (12, 3.1),
    (16, 3.9),
    (20, 4.7),
    (30, 6.4),
    (34, 7.1),
];

/// Common stone colors.
pub const STONE_COLORS: [(&str, Rgb); 12] = [
    ("Crystal", Rgb(225, 232, 238)),
    ("Black", Rgb(30, 30, 35)),
    ("Gold", Rgb(212, 170, 60)),
    ("Hematite", Rgb(110, 112, 118)),
    ("Red", Rgb(190, 20, 40)),
    ("Pink", Rgb(235, 130, 170)),
    ("Blue", Rgb(30, 70, 170)),
    ("Light blue", Rgb(120, 175, 225)),
    ("Green", Rgb(30, 140, 70)),
    ("Purple", Rgb(110, 50, 150)),
    ("Orange", Rgb(240, 130, 30)),
    ("Yellow", Rgb(245, 215, 50)),
];

/// The gap between the edges of two stones next to each other, by default.
pub const DEFAULT_GAP_MM: f64 = 0.5;
/// Two stones whose edges are nearer than this overlap.
pub const MIN_CLEAR_MM: f64 = 0.2;
/// Flattening tolerance of the paths, mm.
const FLAT_MM: f64 = 0.05;

/// One kind of stone: a shape, a size and a color.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stone {
    /// The SS number of the size of a round stone.
    pub ss: u32,
    pub color: Rgb,
    pub name: String,
    /// The shape (ADR 0362).
    #[serde(default, skip_serializing_if = "StoneShape::is_round")]
    pub shape: StoneShape,
    /// The width of a stone that is not round, mm.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub width_mm: f64,
    /// Its length, mm; a shape with one size does not use it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub length_mm: f64,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Default for Stone {
    fn default() -> Self {
        Stone {
            ss: 10,
            color: STONE_COLORS[0].1,
            name: STONE_COLORS[0].0.into(),
            shape: StoneShape::Round,
            width_mm: 0.0,
            length_mm: 0.0,
        }
    }
}

impl Stone {
    /// The diameter in mm: from the table, or about 0.2 mm for each SS step
    /// for a size that is not in it.
    pub fn diameter_mm(&self) -> f64 {
        STONE_SIZES
            .iter()
            .find(|(ss, _)| *ss == self.ss)
            .map_or(1.0 + 0.19 * f64::from(self.ss), |s| s.1)
    }

    /// "SS10 Crystal", "Navette 3 × 6 mm Crystal".
    pub fn label(&self) -> String {
        self.label_with(self.shape.name(), "×")
    }

    /// The label in English and plain letters, for the layers and the groups
    /// of a cutter file.
    pub fn file_label(&self) -> String {
        self.label_with(self.shape.id(), "x")
    }

    fn label_with(&self, shape: &str, times: &str) -> String {
        if self.shape.is_round() {
            return format!("SS{} {}", self.ss, self.name);
        }
        format!("{shape} {} {}", self.size_text(times), self.name)
    }

    fn size_text(&self, times: &str) -> String {
        let (w, l) = self.size_mm();
        let num = |v: f64| {
            let t = format!("{v:.2}");
            t.trim_end_matches('0').trim_end_matches('.').to_string()
        };
        if self.shape.has_one_size() {
            format!("{} mm", num(w))
        } else {
            format!("{} {times} {} mm", num(w), num(l))
        }
    }

    /// The width and the length, mm.
    pub fn size_mm(&self) -> (f64, f64) {
        if self.shape.is_round() {
            let d = self.diameter_mm();
            return (d, d);
        }
        let o = self.shape.outline(self.width_mm, self.length_mm, 64);
        BBox::from_points(o).map_or((0.0, 0.0), |b| (b.width(), b.height()))
    }

    /// The same stone in another shape. A shape with no size gets its usual
    /// one.
    pub fn with_shape(&self, shape: StoneShape) -> Stone {
        let mut s = self.clone();
        s.shape = shape;
        if !shape.is_round() && (s.width_mm <= 0.0 || s.length_mm <= 0.0 || self.shape != shape) {
            (s.width_mm, s.length_mm) = shape.usual_size();
        }
        s
    }

    /// The outline of the stone, upright round (0, 0).
    pub fn outline(&self) -> Vec<Point> {
        self.outline_of(64)
    }

    fn outline_of(&self, n: usize) -> Vec<Point> {
        if self.shape.is_round() {
            let r = self.diameter_mm() / 2.0;
            return (0..n)
                .map(|i| {
                    let (s, c) = math::sin_cos_deg(360.0 * i as f64 / n as f64);
                    Point::new(r * s, -r * c)
                })
                .collect();
        }
        self.shape.outline(self.width_mm, self.length_mm, n)
    }

    /// The radius of the circle round its middle that covers the stone.
    pub fn reach_mm(&self) -> f64 {
        if self.shape.is_round() {
            return self.diameter_mm() / 2.0;
        }
        self.outline_of(32).iter().map(|p| p.length()).fold(0.0, f64::max)
    }

    /// The sides of the stone turned by `deg`, along X and along Y.
    fn extents(&self, deg: f64) -> (f64, f64) {
        if self.shape.is_round() {
            let d = self.diameter_mm();
            return (d, d);
        }
        BBox::from_points(turned(&self.outline_of(64), Point::ZERO, deg))
            .map_or((0.0, 0.0), |b| (b.width(), b.height()))
    }
}

/// The same angle from −180 to 180, with no noise of the calculation.
fn near_zero(deg: f64) -> f64 {
    let d = ((deg + 180.0).rem_euclid(360.0) - 180.0) * 1e6;
    d.round() / 1e6 + 0.0
}

/// `ring` turned by `deg` and moved to `at`.
fn turned(ring: &[Point], at: Point, deg: f64) -> Vec<Point> {
    let (s, c) = math::sin_cos_deg(deg);
    (ring.iter())
        .map(|p| Point::new(at.x + p.x * c - p.y * s, at.y + p.x * s + p.y * c))
        .collect()
}

/// A change of one stone of an object (ADR 0363). The stone is the one that
/// the layout puts nearest to `at`, so the change stays with its stone when the
/// layout changes a little.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoneEdit {
    /// Where the layout puts the stone.
    pub at: Point,
    /// The stone is this far from there.
    #[serde(default, skip_serializing_if = "at_zero")]
    pub by: Point,
    /// Another kind of stone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stone: Option<Stone>,
    /// Turned by this many degrees more than the others.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turn_deg: f64,
    /// There is no stone.
    #[serde(default, skip_serializing_if = "is_no")]
    pub removed: bool,
    /// The user put this single stone here: it stays, also over another one.
    #[serde(default, skip_serializing_if = "is_no")]
    pub placed: bool,
}

fn at_zero(p: &Point) -> bool {
    *p == Point::ZERO
}

fn is_no(v: &bool) -> bool {
    !*v
}

impl StoneEdit {
    fn new(at: Point) -> StoneEdit {
        StoneEdit {
            at,
            by: Point::ZERO,
            stone: None,
            turn_deg: 0.0,
            removed: false,
            placed: false,
        }
    }

    /// `true` if it changes nothing.
    fn is_none(&self) -> bool {
        !self.changes() && !self.placed
    }

    /// `true` if the stone is not as the layout puts it.
    fn changes(&self) -> bool {
        self.by != Point::ZERO || self.stone.is_some() || self.turn_deg != 0.0 || self.removed
    }
}

/// What [`Bling::edit_stones`] does with stones.
#[derive(Debug, Clone, PartialEq)]
pub enum StoneChange {
    Move(Point),
    /// Another stone.
    Stone(Stone),
    /// Turn by this many degrees.
    Turn(f64),
    Remove,
    /// The stones are again as the layout puts them.
    Reset,
}

/// A stone where the layout and the changes put it, before the overlap
/// removal.
#[derive(Debug, Clone, PartialEq)]
pub struct LaidStone {
    /// Where the layout puts it.
    pub laid: Point,
    pub at: Point,
    /// The angle of the stone, degrees clockwise from upright.
    pub angle_deg: f64,
    pub stone: Arc<Stone>,
    /// Its change in [`Bling::edits`].
    pub edit: Option<usize>,
}

/// Points by their place, to find the ones near a point quickly.
struct Near {
    cell: f64,
    map: HashMap<(i64, i64), Vec<usize>>,
}

impl Near {
    fn new(cell: f64, points: impl Iterator<Item = Point>) -> Near {
        let mut n = Near {
            cell,
            map: HashMap::new(),
        };
        for (i, p) in points.enumerate() {
            n.map.entry(n.key(p)).or_default().push(i);
        }
        n
    }

    fn key(&self, p: Point) -> (i64, i64) {
        ((p.x / self.cell).floor() as i64, (p.y / self.cell).floor() as i64)
    }

    /// The points that can be nearer to `p` than a cell.
    fn at(&self, p: Point) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = self.key(p);
        (-1..=1)
            .flat_map(move |dy| (-1..=1).map(move |dx| (x.saturating_add(dx), y.saturating_add(dy))))
            .filter_map(|k| self.map.get(&k))
            .flatten()
            .copied()
    }
}

/// How a fill puts its stones.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "pattern", rename_all = "snake_case")]
pub enum BlingFill {
    /// Rows at an angle; each other row moves half a step (a honeycomb).
    Rows { angle_deg: f64 },
    /// Rings that follow the outline, from the outside in, a stone apart.
    Rings,
}

impl Default for BlingFill {
    fn default() -> Self {
        BlingFill::Rows { angle_deg: 0.0 }
    }
}

/// Where the stones are.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "layout", rename_all = "snake_case")]
pub enum BlingLayout {
    /// Single stones at these centers.
    Stones { points: Vec<Point> },
    /// Stones along the subpaths, from end to end (evenly round a closed
    /// subpath).
    Run { path: Path },
    /// Stones inside a closed shape (even-odd: the inner subpaths and the
    /// holes are holes).
    Fill {
        outer: Path,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        holes: Vec<Path>,
        #[serde(default)]
        fill: BlingFill,
    },
    /// Letters that are made for stones (ADR 0365).
    Text(StoneText),
}

/// A rhinestone object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bling {
    pub stone: Stone,
    pub layout: BlingLayout,
    /// The gap between the edges of two stones next to each other, mm.
    #[serde(default = "default_gap")]
    pub gap_mm: f64,
    /// Leave out the stones that overlap stones placed before them.
    #[serde(default = "yes")]
    pub remove_overlaps: bool,
    /// The turn of the stones, degrees (ADR 0362). At 0 a stone of a run or a
    /// ring points along the line, and a stone of a row stands across the
    /// row. A round stone does not use it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turn_deg: f64,
    /// The changes of single stones (ADR 0363).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<StoneEdit>,
    /// The place of the rows of a fill. A fill with no changed stones has its
    /// rows at (0, 0) of the design, and it goes over them when it moves. With
    /// changed stones the rows go with the shape, so each change stays with
    /// its stone (ADR 0363).
    #[serde(default, skip_serializing_if = "at_zero")]
    pub rows_at: Point,
    /// The turn of the rings of a fill since they started, and if they are
    /// mirrored. The first stone of a ring is at the corner that the outline
    /// starts with, and that is another one after a turn. So a fill with
    /// changed stones, or with stones that have a direction, lays its rings as
    /// before the turn.
    #[serde(default, skip_serializing_if = "RingsTurn::is_none")]
    pub rings_turn: RingsTurn,
}

/// See [`Bling::rings_turn`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct RingsTurn {
    #[serde(default, skip_serializing_if = "is_zero")]
    pub deg: f64,
    /// Mirrored left to right, before the turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mirrored: bool,
}

impl RingsTurn {
    fn is_none(&self) -> bool {
        *self == RingsTurn::default()
    }

    fn transform(self) -> Transform {
        let mirror = if self.mirrored {
            Transform::scale(-1.0, 1.0)
        } else {
            Transform::IDENTITY
        };
        mirror.then(Transform::rotate_deg(self.deg))
    }

    /// The turn after `t` (a scale has no turn).
    fn then(self, t: &Transform) -> RingsTurn {
        let x = t.apply_vector(self.transform().apply_vector(Point::new(1.0, 0.0)));
        let mirrored = self.mirrored != (t.a * t.d - t.b * t.c < 0.0);
        let x = if mirrored { x * -1.0 } else { x };
        if x.length_sq() == 0.0 {
            return self;
        }
        let deg = math::to_degrees(math::atan2(x.y, x.x));
        RingsTurn {
            deg: (deg * 1e9).round() / 1e9,
            mirrored,
        }
    }
}

fn default_gap() -> f64 {
    DEFAULT_GAP_MM
}

fn yes() -> bool {
    true
}

/// The point at length `s` along the polyline `pts`, and the direction of
/// the line there (degrees).
fn at_length(pts: &[Point], s: f64) -> (Point, f64) {
    let dir = |a: Point, b: Point| {
        let d = b - a;
        math::to_degrees(math::atan2(d.y, d.x))
    };
    let mut left = s.max(0.0);
    let mut last = 0.0;
    for w in pts.windows(2) {
        let d = w[0].distance(w[1]);
        if d > 0.0 {
            last = dir(w[0], w[1]);
        }
        if left <= d {
            return (w[0].lerp(w[1], if d > 0.0 { left / d } else { 0.0 }), last);
        }
        left -= d;
    }
    (pts[pts.len() - 1], last)
}

/// Stones `step` apart along a polyline: from end to end, or evenly round
/// a closed one.
fn along(points: &[Point], closed: bool, step: f64, out: &mut Vec<(Point, f64)>) {
    let mut pts = points.to_vec();
    if closed && pts.len() > 1 && pts.first() != pts.last() {
        pts.push(pts[0]);
    }
    let len: f64 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    if pts.is_empty() {
        return;
    }
    if closed {
        let n = (len / step).floor() as usize;
        if n < 2 {
            return;
        }
        out.extend((0..n).map(|k| at_length(&pts, len * k as f64 / n as f64)));
    } else {
        let n = (len / step).floor() as usize + 1;
        if n == 1 {
            out.push((pts[0], at_length(&pts, 0.0).1));
            return;
        }
        out.extend((0..n).map(|k| at_length(&pts, len * k as f64 / (n - 1) as f64)));
    }
}

/// The area of a closed shape and its holes (even-odd) as regions.
pub fn fill_regions(outer: &Path, holes: &[Path]) -> Vec<Region> {
    let subs: Vec<Path> = Path::joined(std::iter::once(outer).chain(holes))
        .subpaths()
        .into_iter()
        .map(Path::closed)
        .collect();
    let flat = |p: &Path| -> Vec<Point> { p.flatten(FLAT_MM).into_iter().flat_map(|pl| pl.points).collect() };
    region::nest(&subs)
        .iter()
        .map(|(o, hs)| Region::new(flat(o), hs.iter().map(flat).collect()))
        .collect()
}

fn turned_regions(regions: &[Region], t: &Transform) -> Vec<Region> {
    let ring = |r: &[Point]| r.iter().map(|p| t.apply(*p)).collect::<Vec<_>>();
    (regions.iter())
        .map(|r| Region::new(ring(&r.outer), r.holes.iter().map(|h| ring(h)).collect()))
        .collect()
}

impl Bling {
    pub fn new(stone: Stone, layout: BlingLayout) -> Bling {
        Bling {
            stone,
            layout,
            gap_mm: DEFAULT_GAP_MM,
            remove_overlaps: true,
            turn_deg: 0.0,
            edits: Vec::new(),
            rows_at: Point::ZERO,
            rings_turn: RingsTurn::default(),
        }
    }

    /// The radius of the circle that covers a stone of the object.
    pub fn radius(&self) -> f64 {
        self.stone.reach_mm()
    }

    /// The turn of the stones to the line of a run or a ring, or to a row.
    fn turn_to_line(&self) -> f64 {
        match &self.layout {
            BlingLayout::Run { .. }
            | BlingLayout::Fill {
                fill: BlingFill::Rings, ..
            } => 90.0 + self.turn_deg,
            _ => self.turn_deg,
        }
    }

    /// The distance between the centers of two stones next to each other on
    /// a line.
    pub fn step(&self) -> f64 {
        // The strokes of a letter go in each direction.
        if matches!(self.layout, BlingLayout::Text(_)) {
            return 2.0 * self.radius() + self.gap_mm.max(0.0);
        }
        self.stone.extents(self.turn_to_line()).0 + self.gap_mm.max(0.0)
    }

    /// The distance between two rows of a fill.
    fn row_step(&self) -> f64 {
        if self.stone.shape.is_round() {
            self.step() * 3f64.sqrt() / 2.0
        } else {
            self.stone.extents(self.turn_to_line()).1 + self.gap_mm.max(0.0)
        }
    }

    /// The height of a capital letter with its stones, mm: the listed height.
    pub fn text_height_mm(&self) -> Option<f64> {
        match &self.layout {
            BlingLayout::Text(t) => Some(self.height_of_rows(t.rows)),
            _ => None,
        }
    }

    /// The height of a letter of `rows` rows with the stone and the gap of
    /// the object, mm.
    pub fn height_of_rows(&self, rows: u32) -> f64 {
        f64::from(rows.max(1) - 1) * self.step() + 2.0 * self.radius()
    }

    /// The centers of the stones of the object as the layout puts them, with
    /// no changes of single stones.
    pub fn centers(&self) -> Vec<Point> {
        self.lay().into_iter().map(|s| s.0).collect()
    }

    /// The place of each stone of the layout, and the direction of its line
    /// there (degrees).
    fn lay(&self) -> Vec<(Point, f64)> {
        let step = self.step();
        let round = self.stone.shape.is_round();
        // The room of a stone across the line, and the least distance from
        // its middle to its edge.
        let across = self.stone.extents(self.turn_to_line()).1;
        let mut out = Vec::new();
        match &self.layout {
            BlingLayout::Stones { points } => out.extend(points.iter().map(|p| (*p, 0.0))),
            BlingLayout::Text(t) => out.extend(t.centers(step).into_iter().map(|p| (p, t.angle_deg))),
            BlingLayout::Run { path } => {
                for pl in path.flatten(FLAT_MM) {
                    along(&pl.points, pl.closed, step, &mut out);
                }
            }
            BlingLayout::Fill { outer, holes, fill } => {
                let area = fill_regions(outer, holes);
                // The centers stay a radius inside the edge (a stone that is
                // not round: nearer, and each stone has a check).
                let rings = matches!(fill, BlingFill::Rings);
                let near = if round {
                    self.radius()
                } else if rings {
                    across / 2.0
                } else {
                    let o = self.stone.outline_of(32);
                    (0..o.len())
                        .map(|i| Point::ZERO.distance_to_segment(o[i], o[(i + 1) % o.len()]))
                        .fold(f64::INFINITY, f64::min)
                };
                let inside = region::offset(&area, -near, Join::Round);
                let size: f64 = inside.iter().map(Region::area).sum();
                if size / (step * step.min(across)).max(1e-9) > MAX_STONES {
                    return out;
                }
                match *fill {
                    BlingFill::Rows { angle_deg } => {
                        rows(&inside, angle_deg, step, self.row_step(), self.rows_at, &mut out);
                    }
                    BlingFill::Rings => {
                        // Rings a step apart, so the stones of two rings do
                        // not touch; a small middle part gets one stone.
                        let turn = self.rings_turn.transform();
                        let mut ring = match turn.inverse() {
                            Some(back) if !self.rings_turn.is_none() => {
                                region::offset(&turned_regions(&area, &back), -near, Join::Round)
                            }
                            _ => inside,
                        };
                        let mut k = 0;
                        while !ring.is_empty() && k < 500 {
                            for r in &ring {
                                let before = out.len();
                                along(&r.outer, true, step, &mut out);
                                if out.len() == before
                                    && let Some(c) = BBox::from_points(r.outer.iter().copied()).map(|b| b.center())
                                    && r.contains(c)
                                {
                                    out.push((c, 0.0));
                                }
                                for h in &r.holes {
                                    along(h, true, step, &mut out);
                                }
                            }
                            let apart = if round { step } else { across + self.gap_mm.max(0.0) };
                            ring = region::offset(&ring, -apart, Join::Round);
                            k += 1;
                        }
                        if !self.rings_turn.is_none() {
                            for (at, line) in &mut out {
                                *at = turn.apply(*at);
                                let (s, c) = math::sin_cos_deg(*line);
                                let v = turn.apply_vector(Point::new(c, s));
                                *line = math::to_degrees(math::atan2(v.y, v.x));
                            }
                        }
                    }
                }
                if !round {
                    self.keep_inside(&area, &mut out);
                }
            }
        }
        out
    }

    /// Takes out the stones that go over an edge of `area`.
    fn keep_inside(&self, area: &[Region], stones: &mut Vec<(Point, f64)>) {
        let sure = region::offset(area, -self.radius(), Join::Round);
        let outline = self.stone.outline_of(32);
        // The corners of the area, to find one that is in a stone.
        let corners: Vec<Point> = (area.iter())
            .flat_map(|r| std::iter::once(&r.outer).chain(&r.holes))
            .flatten()
            .copied()
            .collect();
        let reach = self.radius();
        stones.retain(|(at, line)| {
            if sure.iter().any(|r| r.contains(*at)) {
                return true;
            }
            let ring = turned(&outline, *at, line + self.turn_to_line());
            let holds = |p: Point| area.iter().any(|r| r.contains(p));
            // A little smaller, for a stone that touches the edge.
            ring.iter().all(|p| holds(at.lerp(*p, 0.99)))
                && ring
                    .iter()
                    .zip(ring.iter().cycle().skip(1))
                    .all(|(a, b)| holds(at.lerp(a.midpoint(*b), 0.99)))
                && !(corners.iter()).any(|c| c.distance(*at) < reach && stone_shape::contains(&ring, at.lerp(*c, 1.02)))
        });
    }

    /// The stones of the object with the changes of single stones, before the
    /// overlap removal of [`Design::stones`].
    pub fn laid(&self) -> Vec<LaidStone> {
        let stone = Arc::new(self.stone.clone());
        let base = self.turn_to_line();
        let mut out: Vec<LaidStone> = (self.lay().into_iter())
            .map(|(at, line)| LaidStone {
                laid: at,
                at,
                angle_deg: line + base,
                stone: stone.clone(),
                edit: None,
            })
            .collect();
        if self.edits.is_empty() {
            return out;
        }
        // The nearest stone with no change yet, in half a step. In a fill each
        // place has a stone in this distance.
        let tol = match self.layout {
            BlingLayout::Stones { .. } => 0.01,
            BlingLayout::Fill { .. } => (Point::new(self.step(), self.row_step()).length() / 2.0).max(0.01),
            _ => (self.step() / 2.0).max(0.01),
        };
        let cells = Near::new(tol, out.iter().map(|s| s.laid));
        for (e, edit) in self.edits.iter().enumerate() {
            let near = (cells.at(edit.at))
                .filter(|i| out[*i].edit.is_none())
                .map(|i| (out[i].laid.distance(edit.at), i))
                .filter(|(d, _)| *d <= tol)
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let Some((_, i)) = near else { continue };
            let s = &mut out[i];
            s.edit = Some(e);
            s.at = s.laid + edit.by;
            s.angle_deg += edit.turn_deg;
            if let Some(other) = &edit.stone {
                s.stone = Arc::new(other.clone());
            }
        }
        out.retain(|s| s.edit.is_none_or(|e| !self.edits[e].removed));
        out
    }

    /// Changes the stones that the layout puts at `places` (the `laid` of
    /// [`PlacedStone`]). Returns the number of stones that it found.
    pub fn edit_stones(&mut self, places: &[Point], change: &StoneChange) -> usize {
        let laid = self.laid();
        let mut n = 0;
        let mut gone: Vec<Point> = Vec::new();
        let by_place = Near::new(1e-3, laid.iter().map(|s| s.laid));
        let single = match &self.layout {
            BlingLayout::Stones { points } => Near::new(1e-3, points.iter().copied()),
            _ => Near::new(1e-3, std::iter::empty()),
        };
        for place in places {
            let found = (by_place.at(*place))
                .filter(|i| laid[*i].laid.distance(*place) < 1e-6)
                .min();
            let Some(s) = found.map(|i| &laid[i]) else {
                continue;
            };
            n += 1;
            // Single stones have their places in the layout.
            if let BlingLayout::Stones { points } = &mut self.layout {
                match change {
                    StoneChange::Move(by) => {
                        if let Some(i) = single.at(s.laid).filter(|i| points[*i] == s.laid).min() {
                            points[i] += *by;
                        }
                        // The user put it there, so no other stone takes it
                        // away.
                        match s.edit {
                            Some(e) => {
                                self.edits[e].at += *by;
                                self.edits[e].placed = true;
                            }
                            None => self.edits.push(StoneEdit {
                                placed: true,
                                ..StoneEdit::new(s.laid + *by)
                            }),
                        }
                        continue;
                    }
                    StoneChange::Remove => {
                        gone.push(s.laid);
                        continue;
                    }
                    _ => {}
                }
            }
            let e = match s.edit {
                Some(e) => e,
                None => {
                    self.edits.push(StoneEdit::new(s.laid));
                    self.edits.len() - 1
                }
            };
            let edit = &mut self.edits[e];
            match change {
                StoneChange::Move(by) => edit.by += *by,
                StoneChange::Stone(stone) => edit.stone = (*stone != self.stone).then(|| stone.clone()),
                StoneChange::Turn(deg) => {
                    let t = (edit.turn_deg + deg).rem_euclid(360.0);
                    edit.turn_deg = if t > 180.0 { t - 360.0 } else { t };
                }
                StoneChange::Remove => edit.removed = true,
                StoneChange::Reset => {
                    *edit = StoneEdit {
                        placed: edit.placed,
                        ..StoneEdit::new(edit.at)
                    }
                }
            }
        }
        if let BlingLayout::Stones { points } = &mut self.layout {
            let near = Near::new(0.01, gone.iter().copied());
            points.retain(|p| !near.at(*p).any(|i| gone[i] == *p));
            self.edits
                .retain(|e| !near.at(e.at).any(|i| gone[i].distance(e.at) < 0.01));
        }
        self.edits.retain(|e| !e.is_none());
        n
    }

    /// The number of stones that are not as the layout puts them.
    pub fn changed_stones(&self) -> usize {
        self.edits.iter().filter(|e| e.changes()).count()
    }

    /// All stones are again as the layout puts them.
    pub fn put_all_back(&mut self) {
        self.edits.retain(|e| e.placed);
        for e in &mut self.edits {
            *e = StoneEdit {
                placed: true,
                ..StoneEdit::new(e.at)
            };
        }
    }

    /// The object as single stones at the places of `stones`. A stone that
    /// is another one, or that stands at another angle, keeps that.
    pub fn set_single_stones(&mut self, stones: &[&PlacedStone]) {
        let shaped = stones.iter().any(|s| !s.stone.shape.is_round());
        self.turn_deg = match stones.first() {
            Some(s) if shaped => near_zero(s.angle_deg),
            _ => 0.0,
        };
        self.edits = (stones.iter())
            .map(|s| StoneEdit {
                stone: (*s.stone != self.stone).then(|| (*s.stone).clone()),
                turn_deg: if s.stone.shape.is_round() {
                    0.0
                } else {
                    near_zero(s.angle_deg - self.turn_deg)
                },
                ..StoneEdit::new(s.at)
            })
            .filter(|e| !e.is_none())
            .collect();
        self.layout = BlingLayout::Stones {
            points: stones.iter().map(|s| s.at).collect(),
        };
        // A stone that the user put over another one stays. Its place is in
        // the layout now, so the object must keep each stone.
        if stones.iter().any(|s| s.edited && s.overlaps) {
            self.remove_overlaps = false;
        }
    }

    /// Gives single stones new places. The changes of the stones go with them
    /// if the number of the stones is the same.
    pub fn set_points(&mut self, new: Vec<Point>) {
        let BlingLayout::Stones { points } = &mut self.layout else {
            return;
        };
        let old = std::mem::replace(points, new);
        if old.len() == points.len() {
            for e in &mut self.edits {
                let i = (0..old.len()).min_by(|a, b| old[*a].distance(e.at).total_cmp(&old[*b].distance(e.at)));
                if let Some(i) = i {
                    e.at = points[i];
                }
            }
        } else {
            self.edits.retain(|e| points.iter().any(|p| p.distance(e.at) < 0.01));
        }
    }

    /// Takes out the changes that no stone has (after a part of the layout
    /// went to another object).
    pub fn drop_unused_edits(&mut self) {
        let mut used = vec![false; self.edits.len()];
        // A removed stone is not in `laid`: count it as it was.
        let mut all = self.clone();
        for e in &mut all.edits {
            e.removed = false;
        }
        for s in all.laid() {
            if let Some(e) = s.edit {
                used[e] = true;
            }
        }
        let mut k = 0;
        self.edits.retain(|_| {
            k += 1;
            used[k - 1]
        });
    }

    /// `true` if version 0.9.0 shows other stones or cannot read the object
    /// (ADR 0281).
    pub(crate) fn needs_version_2(&self) -> bool {
        !self.stone.shape.is_round()
            || !self.edits.is_empty()
            || self.rows_at != Point::ZERO
            || !self.rings_turn.is_none()
            || matches!(self.layout, BlingLayout::Text(_))
    }

    /// The paths of the layout (none for single stones and letters).
    pub fn paths(&self) -> Vec<&Path> {
        match &self.layout {
            BlingLayout::Stones { .. } | BlingLayout::Text(_) => Vec::new(),
            BlingLayout::Run { path } => vec![path],
            BlingLayout::Fill { outer, holes, .. } => std::iter::once(outer).chain(holes.iter()).collect(),
        }
    }

    pub fn paths_mut(&mut self) -> Vec<&mut Path> {
        match &mut self.layout {
            BlingLayout::Stones { .. } | BlingLayout::Text(_) => Vec::new(),
            BlingLayout::Run { path } => vec![path],
            BlingLayout::Fill { outer, holes, .. } => std::iter::once(outer).chain(holes.iter_mut()).collect(),
        }
    }

    /// Applies the transform to the layout. The stones keep their size.
    pub fn transform(&mut self, t: &Transform) {
        let flips = t.a * t.d - t.b * t.c < 0.0;
        for e in &mut self.edits {
            e.at = t.apply(e.at);
            e.by = t.apply_vector(e.by);
            if flips {
                e.turn_deg = -e.turn_deg;
            }
        }
        // The turn is relative to the line of a run or a ring, and for rows
        // and single stones to the upright of the design: their tips turn.
        let lines = matches!(
            self.layout,
            BlingLayout::Run { .. }
                | BlingLayout::Fill {
                    fill: BlingFill::Rings,
                    ..
                }
        );
        let row = match &self.layout {
            BlingLayout::Fill {
                fill: BlingFill::Rows { angle_deg },
                ..
            } => *angle_deg,
            BlingLayout::Text(x) => x.angle_deg,
            _ => 0.0,
        };
        let shaped = !self.stone.shape.is_round()
            || (self.edits.iter()).any(|e| e.stone.as_ref().is_some_and(|s| !s.shape.is_round()));
        let old_turn = self.turn_deg;
        if lines && flips && self.turn_deg != 0.0 {
            self.turn_deg = -self.turn_deg;
        }
        match &mut self.layout {
            BlingLayout::Stones { points } => {
                for p in points {
                    *p = t.apply(*p);
                }
            }
            BlingLayout::Text(x) => x.transform(t),
            BlingLayout::Run { path } => *path = path.transformed(t),
            BlingLayout::Fill { outer, holes, fill } => {
                *outer = outer.transformed(t);
                for h in holes {
                    *h = h.transformed(t);
                }
                if let BlingFill::Rows { angle_deg } = fill {
                    *angle_deg = crate::edit::transform_angle(*angle_deg, t);
                }
            }
        }
        if !lines && shaped {
            let (s, c) = math::sin_cos_deg(old_turn + row);
            let tip = t.apply_vector(Point::new(s, -c));
            if tip.length_sq() > 0.0 {
                let now = match &self.layout {
                    BlingLayout::Fill {
                        fill: BlingFill::Rows { angle_deg },
                        ..
                    } => *angle_deg,
                    BlingLayout::Text(x) => x.angle_deg,
                    _ => 0.0,
                };
                let deg = math::to_degrees(math::atan2(tip.x, -tip.y)) - now;
                let deg = (deg * 1e9).round() / 1e9;
                self.turn_deg = if deg <= -180.0 { deg + 360.0 } else { deg };
            }
        }
        if !self.edits.is_empty() || self.rows_at != Point::ZERO {
            self.move_rows(t);
        }
        let rings = matches!(
            self.layout,
            BlingLayout::Fill {
                fill: BlingFill::Rings,
                ..
            }
        );
        if rings && (shaped || !self.edits.is_empty() || !self.rings_turn.is_none()) {
            self.rings_turn = self.rings_turn.then(t);
        }
    }

    /// The rows of a fill go with its shape (the shape has moved already).
    fn move_rows(&mut self, t: &Transform) {
        let BlingLayout::Fill {
            outer,
            fill: BlingFill::Rows { angle_deg },
            ..
        } = &self.layout
        else {
            self.rows_at = Point::ZERO;
            return;
        };
        let Some(b) = outer.control_bbox() else { return };
        let (s, c) = math::sin_cos_deg(*angle_deg);
        // The same rows from a place near the shape: a scale from a far place
        // makes no large numbers.
        let (step, two) = (self.step(), 2.0 * self.row_step());
        let d = b.center() - t.apply(self.rows_at);
        let (x, y) = (d.x * c + d.y * s, d.y * c - d.x * s);
        let (x, y) = (x - (x / step).round() * step, y - (y / two).round() * two);
        self.rows_at = b.center() - Point::new(x * c - y * s, x * s + y * c);
    }

    /// The box of the stones and the paths.
    pub fn bbox(&self) -> Option<BBox> {
        let r = self.radius();
        // The stones of a fill are inside its outline: its box needs no
        // stones (a fill of 100 m has a thousand million of them).
        if let BlingLayout::Fill { outer, .. } = &self.layout {
            // Only a stone that the user moved can be out of it.
            let moved = (self.edits.iter())
                .filter(|e| e.by != Point::ZERO || e.stone.is_some())
                .map(|e| {
                    let r = e.stone.as_ref().map_or(r, Stone::reach_mm);
                    BBox::from_center_size(e.at + e.by, 2.0 * r, 2.0 * r)
                });
            return moved.chain(outer.control_bbox()).reduce(BBox::union);
        }
        let stones = if self.edits.is_empty() {
            BBox::from_points(self.centers()).map(|b| b.expand(r))
        } else {
            (self.laid().iter())
                .map(|s| {
                    let r = s.stone.reach_mm();
                    BBox::from_center_size(s.at, 2.0 * r, 2.0 * r)
                })
                .reduce(BBox::union)
        };
        let paths = self
            .paths()
            .into_iter()
            .filter_map(Path::control_bbox)
            .reduce(BBox::union);
        match (stones, paths) {
            (Some(a), Some(b)) => Some(a.union(b)),
            (a, b) => a.or(b),
        }
    }

    /// `true` if `p` is on a stone, near a path, or inside a fill.
    pub fn hit_test(&self, p: Point, tol: f64) -> bool {
        let r = self.radius();
        if let BlingLayout::Fill { outer, holes, .. } = &self.layout {
            // The stones of a fill are inside its outline.
            let near = |ring: &[Point]| {
                let n = ring.len();
                (0..n).any(|i| p.distance_to_segment(ring[i], ring[(i + 1) % n]) <= tol)
            };
            if (fill_regions(outer, holes).iter())
                .any(|r| r.contains(p) || near(&r.outer) || r.holes.iter().any(|h| near(h)))
            {
                return true;
            }
            return (self.edits.iter())
                .any(|e| !e.removed && e.by != Point::ZERO && (e.at + e.by).distance(p) <= r + tol);
        }
        if self.laid().iter().any(|s| s.at.distance(p) <= s.stone.reach_mm() + tol) {
            return true;
        }
        match &self.layout {
            BlingLayout::Stones { .. } | BlingLayout::Text(_) => false,
            BlingLayout::Run { path } => path
                .flatten(FLAT_MM)
                .iter()
                .any(|pl| pl.segments().any(|(a, b)| p.distance_to_segment(a, b) <= tol)),
            BlingLayout::Fill { .. } => false,
        }
    }
}

/// The most stones of one fill: a larger one is an error of the scale, and
/// its stones would fill the memory. It has no stones.
const MAX_STONES: f64 = 1e6;
/// The most places in the box of one fill: more than 15 m × 15 m of the
/// smallest stones.
const MAX_PLACES: f64 = 5e7;

/// The places that [`rows`] looks at. A thin shape of a kilometer has few
/// stones, but no end of places in its box.
fn places_in(b: BBox, step: f64, h: f64) -> f64 {
    (b.width() / step + 1.0) * (b.height() / h + 1.0)
}

/// Rows of points `step` apart at `angle_deg` inside the regions; each
/// other row moves half a step, and the rows are `h` apart (for round stones
/// `step`·√3/2, a honeycomb). `from`: a point of an even row.
fn rows(area: &[Region], angle_deg: f64, step: f64, h: f64, from: Point, out: &mut Vec<(Point, f64)>) {
    let (s, c) = math::sin_cos_deg(angle_deg);
    let (u, v) = (Point::new(c, s), Point::new(-s, c));
    let Some(b) = BBox::from_points(
        area.iter()
            .flat_map(|r| (r.outer.iter()).map(|p| Point::new((*p - from).dot(u), (*p - from).dot(v)))),
    ) else {
        return;
    };
    if places_in(b, step, h) > MAX_PLACES {
        return;
    }
    let (j0, j1) = ((b.min.y / h).floor() as i64, (b.max.y / h).ceil() as i64);
    for j in j0..=j1 {
        let shift = if j.rem_euclid(2) == 1 { step / 2.0 } else { 0.0 };
        let (i0, i1) = (
            ((b.min.x - shift) / step).floor() as i64,
            ((b.max.x - shift) / step).ceil() as i64,
        );
        for i in i0..=i1 {
            let (x, y) = (i as f64 * step + shift, j as f64 * h);
            let p = from + u * x + v * y;
            if area.iter().any(|r| r.contains(p)) {
                out.push((p, angle_deg));
            }
        }
    }
}

/// One stone in the design.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedStone {
    pub at: Point,
    /// The radius of the circle that covers it.
    pub radius: f64,
    pub object: ObjectId,
    pub color: Rgb,
    /// It overlaps another stone (its object keeps overlaps, or the user put
    /// it there).
    pub overlaps: bool,
    pub stone: Arc<Stone>,
    /// Degrees clockwise from upright.
    pub angle_deg: f64,
    /// Where the layout of its object puts it: the name of the stone for
    /// [`Bling::edit_stones`].
    pub laid: Point,
    /// The user changed this stone, or put it here.
    pub edited: bool,
    /// The stone is not as the layout puts it.
    pub changed: bool,
}

impl PlacedStone {
    /// The outline of the stone in the design.
    pub fn outline(&self) -> Vec<Point> {
        self.outline_of(64)
    }

    /// As [`Self::outline`], with `n` points on a round line: a small stone on
    /// the screen needs a few only.
    pub fn outline_of(&self, n: usize) -> Vec<Point> {
        turned(&self.stone.outline_of(n), self.at, self.angle_deg)
    }

    /// `true` if the space between the stones is less than
    /// [`MIN_CLEAR_MM`]. `a` and `b` are their outlines with 32 points.
    fn too_near(&self, a: &[Point], o: &PlacedStone, b: &[Point]) -> bool {
        let d = self.at.distance(o.at);
        let near = d < o.radius + self.radius + MIN_CLEAR_MM - 1e-9;
        match (self.stone.shape.is_round(), o.stone.shape.is_round()) {
            (true, true) => near,
            _ if !near => false,
            // A round stone is a circle here, not its outline.
            (true, false) => stone_shape::distance_to(b, self.at) < self.radius + MIN_CLEAR_MM - 1e-9,
            (false, true) => stone_shape::distance_to(a, o.at) < o.radius + MIN_CLEAR_MM - 1e-9,
            (false, false) => stone_shape::distance(a, b) < MIN_CLEAR_MM - 1e-9,
        }
    }
}

/// A grid of buckets for the overlap search.
struct Buckets {
    cell: f64,
    map: std::collections::HashMap<(i64, i64), Vec<usize>>,
}

impl Buckets {
    fn key(&self, p: Point) -> (i64, i64) {
        ((p.x / self.cell).floor() as i64, (p.y / self.cell).floor() as i64)
    }

    fn near(&self, p: Point) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = self.key(p);
        (-1..=1)
            .flat_map(move |dy| (-1..=1).map(move |dx| (x + dx, y + dy)))
            .filter_map(|k| self.map.get(&k))
            .flatten()
            .copied()
    }
}

impl Design {
    /// All stones of the rhinestone objects, in sew order (ADR 0039). A
    /// stone of an object with `remove_overlaps` that overlaps a stone
    /// before it is left out; other overlaps are marked.
    pub fn stones(&self) -> Vec<PlacedStone> {
        let max_d = self
            .objects()
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Bling(b) => Some(b),
                _ => None,
            })
            .flat_map(|b| std::iter::once(&b.stone).chain(b.edits.iter().filter_map(|e| e.stone.as_ref())))
            .map(|s| 2.0 * s.reach_mm())
            .fold(0.0, f64::max);
        if max_d == 0.0 {
            return Vec::new();
        }
        let mut b = Buckets {
            cell: max_d + MIN_CLEAR_MM,
            map: Default::default(),
        };
        let mut out: Vec<PlacedStone> = Vec::new();
        // The outlines of the stones that are not round.
        let mut rings: Vec<Vec<Point>> = Vec::new();
        for o in self.objects() {
            let ObjectKind::Bling(bl) = &o.kind else { continue };
            // The outline and the radius of the last kind of stone.
            let mut kind: Option<(Arc<Stone>, Vec<Point>, f64)> = None;
            for l in bl.laid() {
                if !kind.as_ref().is_some_and(|k| Arc::ptr_eq(&k.0, &l.stone)) {
                    let ring = if l.stone.shape.is_round() {
                        Vec::new()
                    } else {
                        l.stone.outline_of(32)
                    };
                    kind = Some((l.stone.clone(), ring, l.stone.reach_mm()));
                }
                let Some((_, upright, radius)) = &kind else { continue };
                let ring = turned(upright, l.at, l.angle_deg);
                let mut s = PlacedStone {
                    at: l.at,
                    radius: *radius,
                    object: o.id,
                    color: l.stone.color,
                    overlaps: false,
                    stone: l.stone,
                    angle_deg: l.angle_deg,
                    laid: l.laid,
                    edited: l.edit.is_some(),
                    changed: l.edit.is_some_and(|e| bl.edits[e].changes()),
                };
                let hits: Vec<usize> = b
                    .near(s.at)
                    .filter(|&i| s.too_near(&ring, &out[i], &rings[i]))
                    .collect();
                // A stone that the user changed stays, and it does not take a
                // stone of its object away: they get their marks.
                let by_hand = |i: &usize| out[*i].edited && out[*i].object == o.id;
                if bl.remove_overlaps && !s.edited && !hits.iter().all(by_hand) {
                    continue;
                }
                for &i in &hits {
                    out[i].overlaps = true;
                }
                s.overlaps = !hits.is_empty();
                let k = b.key(s.at);
                b.map.entry(k).or_default().push(out.len());
                out.push(s);
                rings.push(ring);
            }
        }
        out
    }
}

/// The hole of a template is this much larger than the stone, by default
/// (mm, on the diameter), so the stone falls in and stays.
pub const DEFAULT_CLEARANCE_MM: f64 = 0.3;
/// The registration marks are this far outside the box of the stones, mm.
pub const MARK_MARGIN_MM: f64 = 8.0;
/// The half length of the arms of a registration mark, mm.
pub const MARK_ARM_MM: f64 = 3.0;

/// One hole of a rhinestone template.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateHole {
    pub at: Point,
    /// The diameter of a round hole, or of the circle that covers the hole.
    pub diameter_mm: f64,
    /// The stone that goes in it.
    pub stone: Stone,
    /// The outline of a hole that is not round.
    pub outline: Option<Vec<Point>>,
}

impl TemplateHole {
    /// The outline of the hole.
    pub fn ring(&self) -> Vec<Point> {
        let round = || {
            let r = self.diameter_mm / 2.0;
            (0..48)
                .map(|i| {
                    let (s, c) = math::sin_cos_deg(7.5 * f64::from(i));
                    self.at + Point::new(r * c, r * s)
                })
                .collect()
        };
        self.outline.clone().unwrap_or_else(round)
    }
}

/// How a template goes into files (ADR 0364).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateFiles {
    /// All stones in one file.
    #[default]
    One,
    /// A file for each color.
    Colors,
    /// A file for each kind of stone.
    Stones,
}

/// A rhinestone template (P9 Milestone 4): a hole for each stone, and
/// registration marks (crosses) at the corners, in design mm (the design
/// rotation applied, as on the canvas; Y down).
#[derive(Debug, Clone, PartialEq)]
pub struct StoneTemplate {
    pub holes: Vec<TemplateHole>,
    /// The centers of the registration crosses.
    pub marks: Vec<Point>,
    /// The box of the whole template, for a template with a part of its
    /// stones: all files of a design have the same page.
    pub page: Option<BBox>,
}

impl StoneTemplate {
    /// The parts of the template, each with the text for its file name (empty
    /// for all stones in one file). Each part has all marks and the page of
    /// the whole template, so the templates lie on each other.
    pub fn parts(&self, how: TemplateFiles) -> Vec<(String, StoneTemplate)> {
        let name = |s: &Stone| match how {
            TemplateFiles::One => String::new(),
            TemplateFiles::Colors => s.name.clone(),
            TemplateFiles::Stones => s.file_label(),
        };
        let same = |a: &Stone, b: &Stone| match how {
            TemplateFiles::One => true,
            TemplateFiles::Colors => a.color == b.color && a.name == b.name,
            TemplateFiles::Stones => a == b,
        };
        let page = self.bbox();
        let mut out: Vec<(String, Stone, StoneTemplate)> = Vec::new();
        for h in &self.holes {
            let k = out.iter().position(|(_, s, _)| same(s, &h.stone)).unwrap_or_else(|| {
                // A name one time only: two colors can have the same name.
                let base = file_word(&name(&h.stone));
                let taken = |n: &String| out.iter().any(|(x, _, _)| x.eq_ignore_ascii_case(n));
                let mut n = base.clone();
                let mut i = 2;
                while taken(&n) {
                    n = format!("{base} {i}");
                    i += 1;
                }
                let empty = StoneTemplate {
                    holes: Vec::new(),
                    marks: self.marks.clone(),
                    page,
                };
                out.push((n, h.stone.clone(), empty));
                out.len() - 1
            });
            out[k].2.holes.push(h.clone());
        }
        out.into_iter().map(|(n, _, t)| (n, t)).collect()
    }

    /// The number of holes that run into another hole: the stones are nearer to
    /// each other than the clearance of the holes.
    pub fn crossing_holes(&self) -> usize {
        let most = self.holes.iter().map(|h| h.diameter_mm).fold(0.0, f64::max);
        if most <= 0.0 {
            return 0;
        }
        let near = Near::new(most, self.holes.iter().map(|h| h.at));
        let cross = |a: &TemplateHole, b: &TemplateHole| {
            let room = a.at.distance(b.at) - (a.diameter_mm + b.diameter_mm) / 2.0;
            if room > -1e-6 {
                return false;
            }
            match (&a.outline, &b.outline) {
                (None, None) => true,
                (Some(o), None) => stone_shape::distance_to(o, b.at) < b.diameter_mm / 2.0 - 1e-6,
                (None, Some(o)) => stone_shape::distance_to(o, a.at) < a.diameter_mm / 2.0 - 1e-6,
                (Some(o), Some(p)) => stone_shape::distance(o, p) <= 0.0,
            }
        };
        (self.holes.iter().enumerate())
            .filter(|(i, h)| near.at(h.at).any(|k| k != *i && cross(h, &self.holes[k])))
            .count()
    }

    /// The box of the holes and the marks.
    pub fn bbox(&self) -> Option<BBox> {
        if self.page.is_some() {
            return self.page;
        }
        let holes = self
            .holes
            .iter()
            .map(|h| BBox::from_center_size(h.at, h.diameter_mm, h.diameter_mm));
        let marks = self
            .marks
            .iter()
            .map(|m| BBox::from_center_size(*m, 2.0 * MARK_ARM_MM, 2.0 * MARK_ARM_MM));
        holes.chain(marks).reduce(BBox::union)
    }

    /// The kinds of stone in the template, in the order they first come,
    /// with the number of holes of each.
    pub fn counts(&self) -> Vec<(Stone, usize)> {
        let mut out: Vec<(Stone, usize)> = Vec::new();
        for h in &self.holes {
            match out.iter_mut().find(|(s, _)| *s == h.stone) {
                Some((_, n)) => *n += 1,
                None => out.push((h.stone.clone(), 1)),
            }
        }
        out
    }
}

/// A text as a part of a file name: no characters that a file name cannot have.
fn file_word(s: &str) -> String {
    let t: String = (s.chars())
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*#".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The thread of the sewn template marks: a color that is easy to see and
/// to pull out.
pub const MARK_THREAD: (&str, Rgb) = ("Template marks (pull out)", Rgb(230, 0, 120));

/// A registration cross centered on `c`, as one line that sews with no
/// trim: across, back to the middle, then up and down.
pub fn mark_path(c: Point) -> Path {
    let a = MARK_ARM_MM;
    Path::new()
        .move_to(Point::new(c.x - a, c.y))
        .line_to(Point::new(c.x + a, c.y))
        .line_to(c)
        .line_to(Point::new(c.x, c.y - a))
        .line_to(Point::new(c.x, c.y + a))
}

/// The centers of the crosses of a marks path: the middle of the box of
/// each subpath.
pub fn mark_centers(path: &Path) -> Vec<Point> {
    path.subpaths()
        .iter()
        .filter_map(|p| p.control_bbox())
        .map(|b| b.center())
        .collect()
}

impl Design {
    /// The centers of the sewn template marks (design mm, no rotation), if
    /// the design has its marks object.
    pub fn sewn_mark_centers(&self) -> Option<Vec<Point>> {
        let o = self.object(self.template_marks?)?;
        match &o.kind {
            ObjectKind::Running { path, .. } => Some(mark_centers(path)).filter(|c| !c.is_empty()),
            _ => None,
        }
    }

    /// Adds the object that sews the template marks: a running-stitch
    /// cross at each corner, [`MARK_MARGIN_MM`] outside the box of the
    /// stones, at the end of the sew order, in its own thread. If the
    /// design has its marks object, the crosses go to the new corners.
    /// Returns the object, or `None` if the design has no stones.
    pub fn add_template_marks(&mut self) -> Option<ObjectId> {
        let b = self
            .stones()
            .iter()
            .map(|s| BBox::from_center_size(s.at, 2.0 * s.radius, 2.0 * s.radius))
            .reduce(BBox::union)?
            .expand(MARK_MARGIN_MM);
        let corners = [b.min, Point::new(b.max.x, b.min.y), b.max, Point::new(b.min.x, b.max.y)];
        let path = Path::joined(&corners.map(mark_path));
        if let Some(id) = self.template_marks
            && let Some(ObjectKind::Running { path: p, .. }) = self.object_mut(id).map(|o| &mut o.kind)
        {
            *p = path;
            return Some(id);
        }
        let thread = match self.threads.iter().find(|t| t.name == MARK_THREAD.0) {
            Some(t) => t.id,
            None => self.add_thread(MARK_THREAD.0, MARK_THREAD.1),
        };
        let id = self.add_object(
            thread,
            ObjectKind::Running {
                path,
                params: crate::RunningParams {
                    stitch_length_mm: 1.5,
                    ..crate::RunningParams::default()
                },
            },
        );
        if let Some(o) = self.object_mut(id) {
            o.name = Some("Template marks".into());
        }
        self.template_marks = Some(id);
        Some(id)
    }

    /// The rhinestone template of the design: a hole `clearance_mm` larger
    /// than each stone of [`Design::stones`], and the registration marks
    /// (the sewn marks if the design has them). `None` if the design has
    /// no stones.
    pub fn stone_template(&self, clearance_mm: f64) -> Option<StoneTemplate> {
        let rot = self.rotation_transform();
        let stones = self.stones();
        let more = clearance_mm.max(0.0);
        let holes: Vec<TemplateHole> = stones
            .iter()
            .map(|s| {
                let outline = (!s.stone.shape.is_round()).then(|| {
                    let ring: Vec<Point> = s.outline().into_iter().map(|p| rot.apply(p)).collect();
                    // The corners stay corners, but a tip gets a round hole: with
                    // a sharp one the tip of a heart had a cut of 2 mm.
                    let area = [Region::new(ring.clone(), Vec::new())];
                    let with = |join| region::offset(&area, more / 2.0, join);
                    let hole = region::union(&with(Join::ShortMiter), &with(Join::Round));
                    match hole.into_iter().next() {
                        Some(r) if more > 0.0 => r.outer,
                        _ => ring,
                    }
                });
                let at = rot.apply(s.at);
                let diameter_mm = match &outline {
                    None => 2.0 * s.radius + more,
                    Some(o) => 2.0 * o.iter().map(|p| p.distance(at)).fold(0.0, f64::max),
                };
                TemplateHole {
                    at,
                    diameter_mm,
                    stone: (*s.stone).clone(),
                    outline,
                }
            })
            .collect();
        let b = holes
            .iter()
            .map(|h| BBox::from_center_size(h.at, h.diameter_mm, h.diameter_mm))
            .reduce(BBox::union)?
            .expand(MARK_MARGIN_MM);
        let marks = match self.sewn_mark_centers() {
            Some(c) => c.into_iter().map(|p| rot.apply(p)).collect(),
            None => vec![b.min, Point::new(b.max.x, b.min.y), b.max, Point::new(b.min.x, b.max.y)],
        };
        Some(StoneTemplate {
            holes,
            marks,
            page: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// The review of P34: the rows of a fill stay at their places when the fill
    /// moves, so the changes of its stones went to other stones or to none.
    #[test]
    fn changes_go_with_a_fill_that_moves() {
        let outer = Path::rect(BBox::from_center_size(p(3.0, 4.0), 41.3, 33.7));
        for shape in [StoneShape::Round, StoneShape::Navette] {
            let mut b = Bling::new(
                Stone::default().with_shape(shape),
                BlingLayout::Fill {
                    outer: outer.clone(),
                    holes: Vec::new(),
                    fill: BlingFill::Rows { angle_deg: 0.0 },
                },
            );
            let plain = b.clone();
            let all = b.laid();
            let pick = |k: usize| -> Vec<Point> { all.iter().skip(k).step_by(9).map(|s| s.laid).collect() };
            b.edit_stones(&pick(0), &StoneChange::Remove);
            b.edit_stones(&pick(3), &StoneChange::Move(p(0.4, 1.0)));
            assert_eq!(b.laid().len(), all.len() - pick(0).len());
            let mut now = b.clone();
            let mut to = Transform::IDENTITY;
            for t in [
                Transform::translate(1.7, 1.1),
                Transform::rotate_deg(37.0),
                Transform::scale(-1.0, 1.0),
                Transform::translate(-4e3, 9e3),
                Transform::rotate_deg(-11.0),
            ] {
                now.transform(&t);
                to = to.then(t);
                let places = now.laid();
                assert_eq!(places.len(), b.laid().len(), "{shape:?}");
                for s in b.laid() {
                    let want = to.apply(s.at);
                    let near = places.iter().map(|q| q.at.distance(want)).fold(f64::MAX, f64::min);
                    assert!(near < 1e-6, "{shape:?} {near}");
                }
            }
            assert!(now.rows_at.distance(to.apply(p(3.0, 4.0))) < 20.0);
            // Another size: each change still has a stone.
            now.transform(&Transform::scale(1.13, 1.13));
            let mut with = now.clone();
            with.edits.clear();
            let gone = with.laid().len() - now.laid().len();
            assert!(gone + 3 >= pick(0).len(), "{gone} of {}", pick(0).len());
            // A fill with no changes is as it was.
            let mut old = plain.clone();
            old.transform(&Transform::translate(1.7, 1.1));
            assert_eq!(old.rows_at, Point::ZERO);
        }
    }

    /// The review of P34: with a clearance larger than the gap, the holes ran
    /// into each other with no word.
    #[test]
    fn holes_that_run_into_each_other_are_counted() {
        for shape in [StoneShape::Round, StoneShape::Square, StoneShape::Drop] {
            let mut d = Design::new("t");
            let t = d.add_thread("Stones", Rgb(0, 0, 0));
            let path = Path::new().move_to(p(0.0, 0.0)).line_to(p(60.0, 0.0));
            let b = Bling::new(Stone::default().with_shape(shape), BlingLayout::Run { path });
            d.add_object(t, ObjectKind::Bling(Box::new(b)));
            let n = d.stones().len();
            assert_eq!(d.stone_template(0.3).unwrap().crossing_holes(), 0, "{shape:?}");
            assert_eq!(d.stone_template(1.0).unwrap().crossing_holes(), n, "{shape:?}");
        }
    }

    #[test]
    fn a_thin_shape_of_a_kilometer_ends() {
        let far = 9e5;
        let outer = Path::polygon(&[p(0.0, 0.0), p(far, far), p(far, far + 8.0), p(0.0, 8.0)]);
        let fill = BlingFill::Rows { angle_deg: 0.0 };
        let thin = |outer| {
            Bling::new(
                Stone::default(),
                BlingLayout::Fill {
                    outer,
                    holes: Vec::new(),
                    fill,
                },
            )
        };
        let b = thin(outer);
        // The number of its stones is no reason to stop: only its places are.
        let b_step = (b.step(), b.row_step());
        assert!(far * 8.0 / (b_step.0 * b_step.1) < MAX_STONES);
        let places = places_in(BBox::new(p(0.0, 0.0), p(far, far)), b_step.0, b_step.1);
        assert!(places > 500.0 * MAX_PLACES, "{places:e}");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(b.centers().len()));
        let n = rx.recv_timeout(std::time::Duration::from_secs(20));
        assert_eq!(n, Ok(0), "the fill does not end");
        // A thin shape of 10 m has its stones.
        let m = 7e3;
        let b = thin(Path::polygon(&[p(0.0, 0.0), p(m, m), p(m, m + 8.0), p(0.0, 8.0)]));
        assert!(b.centers().len() > 1000);
    }

    #[test]
    fn the_template_has_a_larger_hole_for_each_stone() {
        let mut d = Design::new("t");
        let th = d.add_thread("Stones", Rgb(0, 0, 0));
        let red = Stone {
            ss: 20,
            name: "Red".into(),
            ..Stone::default()
        };
        d.add_object(
            th,
            ObjectKind::Bling(Box::new(Bling::new(
                Stone::default(),
                BlingLayout::Stones {
                    points: vec![p(0.0, 0.0), p(10.0, 0.0)],
                },
            ))),
        );
        d.add_object(
            th,
            ObjectKind::Bling(Box::new(Bling::new(
                red.clone(),
                BlingLayout::Stones {
                    points: vec![p(0.0, 20.0)],
                },
            ))),
        );
        let t = d.stone_template(0.3).unwrap();
        assert_eq!(t.holes.len(), 3);
        assert!((t.holes[0].diameter_mm - 3.1).abs() < 1e-9);
        assert!((t.holes[2].diameter_mm - 5.0).abs() < 1e-9);
        assert_eq!(t.counts(), vec![(Stone::default(), 2), (red, 1)]);
        // The marks: 8 mm outside the box of the holes (the large hole at
        // x = 0 sets the left side).
        assert_eq!(t.marks.len(), 4);
        assert!(
            t.marks[0].distance(p(-2.5 - 8.0, -1.55 - 8.0)) < 1e-9,
            "{:?}",
            t.marks[0]
        );
        assert!(Design::new("e").stone_template(0.3).is_none());
    }

    #[test]
    fn sewn_marks_and_template_marks_are_the_same_points() {
        let mut d = Design::new("t");
        let th = d.add_thread("Stones", Rgb(0, 0, 0));
        d.add_object(
            th,
            ObjectKind::Bling(Box::new(Bling::new(
                Stone::default(),
                BlingLayout::Stones {
                    points: vec![p(0.0, 0.0), p(20.0, 10.0)],
                },
            ))),
        );
        d.rotation = crate::Rotation::Deg90;
        let id = d.add_template_marks().unwrap();
        assert_eq!(d.objects().last().map(|o| o.id), Some(id), "the marks sew last");
        let sewn = d.sewn_mark_centers().unwrap();
        assert_eq!(sewn.len(), 4);
        assert!(sewn[0].distance(p(-1.4 - 8.0, -1.4 - 8.0)) < 1e-9, "{:?}", sewn[0]);
        // The template has the sewn marks (with the design rotation).
        let t = d.stone_template(0.3).unwrap();
        let rot = d.rotation_transform();
        for (a, b) in t.marks.iter().zip(&sewn) {
            assert!(a.distance(rot.apply(*b)) < 1e-9);
        }
        // A moved mark moves the template mark too.
        let moved = Path::joined(&[
            mark_path(p(-30.0, -30.0)),
            mark_path(p(40.0, -9.4)),
            mark_path(p(40.0, 30.0)),
            mark_path(p(-9.4, 30.0)),
        ]);
        if let Some(ObjectKind::Running { path, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
            *path = moved;
        }
        let t = d.stone_template(0.3).unwrap();
        assert!(t.marks[0].distance(rot.apply(p(-30.0, -30.0))) < 1e-9);
        // Adding them again puts the crosses back at the corners; one object, one thread.
        assert_eq!(d.add_template_marks(), Some(id));
        assert_eq!(d.objects().len(), 2);
        assert_eq!(d.threads.iter().filter(|t| t.name == MARK_THREAD.0).count(), 1);
        assert!(d.sewn_mark_centers().unwrap()[0].distance(p(-9.4, -9.4)) < 1e-9);
    }

    #[test]
    fn sizes_and_labels() {
        let s = Stone::default();
        assert!((s.diameter_mm() - 2.8).abs() < 1e-9);
        assert_eq!(s.label(), "SS10 Crystal");
    }

    #[test]
    fn a_run_goes_from_end_to_end() {
        // A 30 mm line, SS10 (2.8 mm) with a 0.5 mm gap: a step of 3.3 mm,
        // so 10 stones, the first and last at the ends.
        let b = Bling::new(
            Stone::default(),
            BlingLayout::Run {
                path: Path::new().move_to(p(0.0, 0.0)).line_to(p(30.0, 0.0)),
            },
        );
        let c = b.centers();
        assert_eq!(c.len(), 10);
        assert_eq!(c[0], p(0.0, 0.0));
        assert!(c[9].distance(p(30.0, 0.0)) < 1e-9);
        let gap = c[1].distance(c[0]) - 2.8;
        assert!(gap >= 0.5 - 1e-9, "{gap}");
    }

    #[test]
    fn a_closed_run_is_even_all_round() {
        let b = Bling::new(
            Stone::default(),
            BlingLayout::Run {
                path: Path::ellipse(p(0.0, 0.0), 20.0, 20.0),
            },
        );
        let c = b.centers();
        let d: Vec<f64> = (0..c.len()).map(|i| c[i].distance(c[(i + 1) % c.len()])).collect();
        let (lo, hi) = d.iter().fold((f64::MAX, 0.0_f64), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(hi - lo < 0.05, "{lo} {hi}");
        assert!(lo >= 3.3 - 0.05);
    }

    #[test]
    fn a_fill_keeps_stones_inside_and_apart() {
        for fill in [BlingFill::Rows { angle_deg: 15.0 }, BlingFill::Rings] {
            let outer = Path::rect(BBox::new(p(0.0, 0.0), p(40.0, 30.0)));
            let hole = Path::ellipse(p(20.0, 15.0), 6.0, 6.0);
            let b = Bling::new(
                Stone::default(),
                BlingLayout::Fill {
                    outer,
                    holes: vec![hole],
                    fill,
                },
            );
            let c = b.centers();
            assert!(c.len() > 60, "{fill:?}: {}", c.len());
            let r = b.radius();
            for q in &c {
                // Inside the box and out of the hole, with the whole stone.
                assert!(q.x >= r - 0.05 && q.x <= 40.0 - r + 0.05 && q.y >= r - 0.05 && q.y <= 30.0 - r + 0.05);
                assert!(q.distance(p(20.0, 15.0)) >= 6.0 + r - 0.05, "{fill:?} {q:?}");
            }
            if matches!(fill, BlingFill::Rows { .. }) {
                // Rows: no two stones nearer than a step.
                for i in 0..c.len() {
                    for j in i + 1..c.len() {
                        assert!(c[i].distance(c[j]) >= b.step() - 1e-6);
                    }
                }
            }
        }
    }

    #[test]
    fn overlaps_are_removed_or_marked() {
        let mut d = Design::new("t");
        let t = d.add_thread("Stones", Rgb(0, 0, 0));
        let line = |y: f64| BlingLayout::Run {
            path: Path::new().move_to(p(0.0, y)).line_to(p(30.0, y)),
        };
        let a = d.add_object(t, ObjectKind::Bling(Box::new(Bling::new(Stone::default(), line(0.0)))));
        // A second run 1 mm lower: all its stones overlap the first run.
        let mut second = Bling::new(Stone::default(), line(1.0));
        d.add_object(t, ObjectKind::Bling(Box::new(second.clone())));
        let s = d.stones();
        assert_eq!(s.len(), 10, "the second run is left out");
        assert!(s.iter().all(|x| x.object == a && !x.overlaps));
        // With overlaps kept: 20 stones, all marked.
        second.remove_overlaps = false;
        let id = d.objects()[1].id;
        d.object_mut(id).unwrap().kind = ObjectKind::Bling(Box::new(second));
        let s = d.stones();
        assert_eq!(s.len(), 20);
        assert!(s.iter().all(|x| x.overlaps));
    }

    #[test]
    fn transforms_keep_the_stone_size() {
        let mut b = Bling::new(
            Stone::default(),
            BlingLayout::Run {
                path: Path::new().move_to(p(0.0, 0.0)).line_to(p(10.0, 0.0)),
            },
        );
        b.transform(&Transform::scale(3.0, 3.0));
        assert!((b.radius() - 1.4).abs() < 1e-9);
        assert_eq!(b.centers().len(), 10);
        assert!(b.hit_test(p(30.0, 0.5), 0.1));
    }

    #[test]
    fn saved_form_reads_back() {
        let b = Bling::new(
            Stone::default(),
            BlingLayout::Fill {
                outer: Path::rect(BBox::new(p(0.0, 0.0), p(10.0, 10.0))),
                holes: Vec::new(),
                fill: BlingFill::Rings,
            },
        );
        let json = serde_json::to_string(&b).unwrap();
        assert!(
            json.contains(r#""layout":"fill""#) && json.contains(r#""pattern":"rings""#),
            "{json}"
        );
        let back: Bling = serde_json::from_str(&json).unwrap();
        assert_eq!(back, b);
    }

    #[test]
    fn a_new_line_is_not_the_deleted_template_marks() {
        let mut d = Design::new("t");
        let th = d.add_thread("Stones", Rgb(0, 0, 0));
        d.add_object(
            th,
            ObjectKind::Bling(Box::new(Bling::new(
                Stone::default(),
                BlingLayout::Stones {
                    points: vec![p(0.0, 0.0), p(20.0, 10.0)],
                },
            ))),
        );
        let marks = d.add_template_marks().unwrap();
        d.remove_object(marks);
        let line = d.add_object(
            th,
            ObjectKind::Running {
                path: Path::new().move_to(p(0.0, 0.0)).line_to(p(5.0, 0.0)),
                params: crate::RunningParams::default(),
            },
        );
        assert_ne!(d.template_marks, Some(line));
    }

    fn shaped(shape: StoneShape) -> Stone {
        Stone::default().with_shape(shape)
    }

    fn one(b: Bling) -> Design {
        let mut d = Design::new("t");
        let t = d.add_thread("Stones", Rgb(0, 0, 0));
        d.add_object(t, ObjectKind::Bling(Box::new(b)));
        d
    }

    fn bling(d: &mut Design) -> &mut Bling {
        let id = d.objects()[0].id;
        match d.object_mut(id).map(|o| &mut o.kind) {
            Some(ObjectKind::Bling(b)) => b,
            _ => panic!("rhinestones"),
        }
    }

    /// The least space between the stones of a design, from their outlines.
    fn least_gap(s: &[PlacedStone]) -> f64 {
        let rings: Vec<Vec<Point>> = s.iter().map(PlacedStone::outline).collect();
        let mut least = f64::INFINITY;
        for i in 0..s.len() {
            for j in i + 1..s.len() {
                if s[i].at.distance(s[j].at) < s[i].radius + s[j].radius + 1.0 {
                    least = least.min(stone_shape::distance(&rings[i], &rings[j]));
                }
            }
        }
        least
    }

    #[test]
    fn stones_of_each_shape_lie_apart_and_inside() {
        let outer = Path::rect(BBox::new(p(0.0, 0.0), p(50.0, 40.0)));
        let hole = Path::ellipse(p(25.0, 20.0), 7.0, 5.0);
        for shape in StoneShape::ALL {
            for layout in [
                BlingLayout::Run {
                    path: Path::ellipse(p(20.0, 20.0), 25.0, 18.0),
                },
                BlingLayout::Fill {
                    outer: outer.clone(),
                    holes: vec![hole.clone()],
                    fill: BlingFill::Rows { angle_deg: 20.0 },
                },
                BlingLayout::Fill {
                    outer: outer.clone(),
                    holes: vec![hole.clone()],
                    fill: BlingFill::Rings,
                },
            ] {
                for turn in [0.0, 35.0] {
                    let fill = matches!(layout, BlingLayout::Fill { .. });
                    let d = one(Bling {
                        turn_deg: turn,
                        ..Bling::new(shaped(shape), layout.clone())
                    });
                    let s = d.stones();
                    assert!(s.len() >= 12, "{shape:?} {layout:?}: {}", s.len());
                    assert!(s.iter().all(|x| !x.overlaps));
                    let gap = least_gap(&s);
                    assert!(gap >= MIN_CLEAR_MM - 0.02, "{shape:?} {turn} {gap}");
                    if fill {
                        let area = fill_regions(&outer, std::slice::from_ref(&hole));
                        for q in s
                            .iter()
                            .flat_map(|x| x.outline().into_iter().map(|q| x.at.lerp(q, 0.97)))
                        {
                            assert!(area.iter().any(|r| r.contains(q)), "{shape:?} {q:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_stone_of_a_run_points_along_the_line() {
        let path = Path::new().move_to(p(0.0, 0.0)).line_to(p(0.0, 30.0));
        let mut d = one(Bling::new(shaped(StoneShape::Drop), BlingLayout::Run { path }));
        // The tip of each stone is down, as the line goes.
        let tip = |s: &PlacedStone| (s.outline()[0] - s.at).normalized().unwrap();
        assert!(d.stones().iter().all(|s| tip(s).distance(p(0.0, 1.0)) < 1e-9));
        // Six stones of 6 mm, 0.5 mm apart, fit in 30 mm: 5 steps of 6.
        assert_eq!(d.stones().len(), 5);
        bling(&mut d).turn_deg = 30.0;
        let before = d.stones();
        // Each move of the design: the outlines go with it.
        for t in [
            Transform::rotate_deg(33.0),
            Transform::scale(-1.0, 1.0),
            Transform::scale(1.0, -1.0).then(Transform::rotate_deg(70.0)),
        ] {
            let mut e = d.clone();
            bling(&mut e).transform(&t);
            for (a, b) in before.iter().zip(e.stones()) {
                assert!(b.at.distance(t.apply(a.at)) < 1e-6);
                assert!(tip(&b).distance(t.apply_vector(tip(a))) < 1e-6);
            }
        }
    }

    #[test]
    fn a_turned_fill_keeps_the_angle_of_its_stones() {
        let outer = Path::rect(BBox::new(p(0.0, 0.0), p(40.0, 30.0)));
        for layout in [
            BlingLayout::Stones {
                points: vec![p(1.0, 2.0), p(15.0, 8.0)],
            },
            BlingLayout::Fill {
                outer,
                holes: Vec::new(),
                fill: BlingFill::Rows { angle_deg: 20.0 },
            },
        ] {
            let d = one(Bling {
                turn_deg: 10.0,
                ..Bling::new(shaped(StoneShape::Drop), layout)
            });
            let a = d.stones()[0].clone();
            for t in [
                Transform::rotate_deg(33.0),
                Transform::rotate_deg(200.0),
                Transform::scale(-1.0, 1.0),
                Transform::scale(1.0, -1.0),
            ] {
                let mut e = d.clone();
                bling(&mut e).transform(&t);
                let want = t.apply_vector(a.outline()[0] - a.at);
                for b in e.stones() {
                    assert!((b.outline()[0] - b.at).distance(want) < 1e-6, "{t:?}");
                }
            }
        }
    }

    #[test]
    fn changes_of_single_stones_stay_with_them() {
        let path = Path::new().move_to(p(0.0, 0.0)).line_to(p(30.0, 0.0));
        let mut d = one(Bling::new(Stone::default(), BlingLayout::Run { path }));
        let plain = d.clone();
        let laid: Vec<Point> = d.stones().iter().map(|s| s.laid).collect();
        let red = Stone {
            name: "Red".into(),
            color: Rgb(190, 20, 40),
            ..Stone::default()
        };
        let b = bling(&mut d);
        assert_eq!(b.edit_stones(&laid[2..3], &StoneChange::Move(p(0.0, 5.0))), 1);
        assert_eq!(b.edit_stones(&laid[4..6], &StoneChange::Stone(red.clone())), 2);
        assert_eq!(b.edit_stones(&laid[7..8], &StoneChange::Remove), 1);
        assert_eq!(b.edit_stones(&[p(99.0, 0.0)], &StoneChange::Remove), 0);
        let s = d.stones();
        assert_eq!(s.len(), 9);
        assert!(s[2].at.distance(laid[2] + p(0.0, 5.0)) < 1e-9 && s[2].edited);
        assert_eq!((&*s[4].stone, &*s[5].stone, s[4].color), (&red, &red, red.color));
        assert!(!s.iter().any(|x| x.laid == laid[7]));
        // It goes with a turn, a mirror and a copy.
        let t = Transform::scale(-1.0, 1.0).then(Transform::rotate_deg(40.0));
        let mut e = d.clone();
        bling(&mut e).transform(&t);
        let r = e.stones();
        assert_eq!(r.len(), 9);
        for (a, b) in s.iter().zip(&r) {
            assert!(b.at.distance(t.apply(a.at)) < 1e-6 && a.stone == b.stone);
        }
        // A small change of the gap keeps the changes on their stones.
        bling(&mut e).gap_mm = 0.45;
        assert_eq!(e.stones().len(), 9);
        assert_eq!(e.stones().iter().filter(|s| *s.stone == red).count(), 2);
        // Single stones look the same.
        let id = d.objects()[0].id;
        let mut e = d.clone();
        assert_eq!(e.to_single_stones(&[id]), 1);
        let r = e.stones();
        assert!(s.iter().zip(&r).all(|(a, b)| a.at == b.at && a.stone == b.stone) && r.len() == 9);
        // Put back: as before the changes, also in the file.
        let all: Vec<Point> = s.iter().map(|x| x.laid).collect();
        let b = bling(&mut d);
        b.edit_stones(&all, &StoneChange::Reset);
        assert_eq!(b.edits.len(), 1, "a removed stone is not in the list");
        b.edits.clear();
        assert_eq!(
            serde_json::to_string(&d.objects()[0].kind).unwrap(),
            serde_json::to_string(&plain.objects()[0].kind).unwrap()
        );
    }

    #[test]
    fn a_stone_moved_on_another_one_gets_its_mark() {
        let path = Path::new().move_to(p(0.0, 0.0)).line_to(p(30.0, 0.0));
        let mut d = one(Bling::new(Stone::default(), BlingLayout::Run { path }));
        let laid: Vec<Point> = d.stones().iter().map(|s| s.laid).collect();
        for (k, by) in [(1, 2.0), (1, -2.0)] {
            let mut e = d.clone();
            bling(&mut e).edit_stones(&laid[k..=k], &StoneChange::Move(p(by, 0.0)));
            let s = e.stones();
            assert_eq!(s.len(), 10, "no stone goes away");
            assert_eq!(s.iter().filter(|x| x.overlaps).count(), 2, "{by}");
        }
        // Single stones: the place is in the layout, and a turn goes along.
        let id = d.objects()[0].id;
        d.to_single_stones(&[id]);
        let drop = shaped(StoneShape::Drop);
        let b = bling(&mut d);
        b.edit_stones(&laid[3..4], &StoneChange::Stone(drop.clone()));
        b.edit_stones(&laid[3..4], &StoneChange::Turn(400.0));
        b.edit_stones(&laid[3..4], &StoneChange::Move(p(0.0, 9.0)));
        b.edit_stones(&laid[..2], &StoneChange::Remove);
        let s = d.stones();
        assert_eq!(s.len(), 8);
        let x = s.iter().find(|x| *x.stone == drop).unwrap();
        assert!(x.at.distance(laid[3] + p(0.0, 9.0)) < 1e-9 && (x.angle_deg - 40.0).abs() < 1e-9);
        // Reshape moves the stones one by one.
        let b = bling(&mut d);
        let BlingLayout::Stones { points } = &b.layout else {
            panic!()
        };
        let moved: Vec<Point> = points.iter().map(|q| *q + p(3.0, 4.0)).collect();
        b.set_points(moved);
        let s = d.stones();
        assert!(
            s.iter()
                .any(|x| *x.stone == drop && x.at.distance(laid[3] + p(3.0, 13.0)) < 1e-9)
        );
    }

    #[test]
    fn a_hole_fits_its_stone() {
        for shape in StoneShape::ALL {
            let mut d = one(Bling {
                turn_deg: 25.0,
                ..Bling::new(
                    shaped(shape),
                    BlingLayout::Stones {
                        points: vec![p(3.0, 4.0)],
                    },
                )
            });
            d.rotation = crate::Rotation::Deg90;
            let rot = d.rotation_transform();
            let t = d.stone_template(0.3).unwrap();
            let stone: Vec<Point> = d.stones()[0].outline().iter().map(|q| rot.apply(*q)).collect();
            let hole = t.holes[0].ring();
            // The stone is in the hole, 0.15 mm from its edge all round.
            for q in &stone {
                assert!(stone_shape::contains(&hole, *q), "{shape:?}");
                let gap = (0..hole.len())
                    .map(|i| q.distance_to_segment(hole[i], hole[(i + 1) % hole.len()]))
                    .fold(f64::INFINITY, f64::min);
                // More room in the notch of a heart and between the
                // points of a star.
                let most = if matches!(shape, StoneShape::Heart | StoneShape::Star) {
                    0.5
                } else {
                    0.16
                };
                assert!((0.14..most).contains(&gap), "{shape:?} {gap}");
            }
        }
    }

    #[test]
    fn the_files_of_a_template_lie_on_each_other() {
        let gold = Stone {
            name: "Gold".into(),
            color: Rgb(212, 170, 60),
            ..Stone::default()
        };
        let mut d = one(Bling::new(
            Stone::default(),
            BlingLayout::Stones {
                points: vec![p(0.0, 0.0), p(10.0, 0.0)],
            },
        ));
        let t = d.threads[0].id;
        for (stone, x) in [
            (gold.clone(), 20.0),
            (Stone { ss: 20, ..gold }, 30.0),
            (shaped(StoneShape::Star), 40.0),
        ] {
            d.add_object(
                t,
                ObjectKind::Bling(Box::new(Bling::new(
                    stone,
                    BlingLayout::Stones {
                        points: vec![p(x, 0.0)],
                    },
                ))),
            );
        }
        let all = d.stone_template(0.3).unwrap();
        for (how, names) in [
            (TemplateFiles::One, vec![""]),
            (TemplateFiles::Colors, vec!["Crystal", "Gold"]),
            (
                TemplateFiles::Stones,
                vec!["SS10 Crystal", "SS10 Gold", "SS20 Gold", "Star 4 mm Crystal"],
            ),
        ] {
            let parts = all.parts(how);
            assert_eq!(parts.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), names);
            assert_eq!(parts.iter().map(|x| x.1.holes.len()).sum::<usize>(), 5);
            for (_, x) in parts {
                assert_eq!((x.bbox(), &x.marks), (all.bbox(), &all.marks));
            }
        }
        assert_eq!(file_word("a/b: c*\n"), "a b c");
    }
}
