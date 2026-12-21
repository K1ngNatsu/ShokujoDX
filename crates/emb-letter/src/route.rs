//! The route of the needle through a letter (P17 Milestone 5, ADR 0113):
//! the order and the direction of its parts, and travel runs that go
//! from the end of one part to the start of the next one under the parts
//! that sew later, so the letter needs few trims.
//!
//! A person who digitizes a letter does the same: the travel stitches go
//! where a column covers them. The stitch engine alone can hide only a
//! straight travel from the needle to the next part; a routed letter has
//! its travel as a run that follows the middle of the columns.
//!
//! The search (over all orders and both directions of each column, as in
//! `emb_stitch` for the closest order, ADR 0018) takes the route with the
//! fewest trims, then the fewest columns that end on top of a column sewn
//! before them (P21 Milestone 5: a column that ends in another column sews
//! first, so the other covers its end), then the shortest travel. A routed letter is fixed
//! (`EmbLetter::fixed`): the stitch engine sews it as it is.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::rc::Rc;

use emb_geom::{BBox, Path, Point, Transform};
use emb_model::{ObjectKind, PartTuning, RunningParams, SatinGeometry};

use crate::embfont::EmbLetter;
use crate::grid::{self, Grid};

/// The cells of the grid for each capital height.
const CELLS: f64 = 100.0;
/// A gap up to this (a part of the capital height) needs no run: the
/// stitch engine joins the parts with one stitch.
const NO_RUN: f64 = 0.012;
/// A run stays this far from the edge of the parts that hide it (a part
/// of the capital height), or a quarter of the half width of a narrow part.
const EDGE: f64 = 0.012;
/// An end of a part joins a run that starts at most this far from it (a
/// part of the capital height).
const SNAP: f64 = 0.12;
/// The stitch length of a travel run, in mm (at each size).
pub const RUN_STITCH_MM: f64 = 1.5;
/// A run along the edge of a sewn part ([`LetterJoins::sewn_edge`]) stays
/// in this part of the half width of the part from its edge.
const SEWN_EDGE_PART: f64 = 0.35;
/// A step of a run along the edge of a sewn part costs this many times the
/// step: the route goes under the parts that are not sewn where it can.
const SEWN_COST: f64 = 10.0;
/// The value of the passable cell of [`Router::passable`] at the edge of a
/// sewn part (more than 1: not a place in a part that is not sewn).
const ON_SEWN: f64 = 2.0;

/// The settings of a travel run of a route.
pub(crate) fn run_params() -> RunningParams {
    RunningParams {
        stitch_length_mm: RUN_STITCH_MM,
        ..Default::default()
    }
}
/// Letters with more parts than this get no search of all orders, but a
/// beam search ([`BEAM`]).
const MAX_PARTS: usize = 8;
/// Letters with more parts than this keep their order. The sets of parts
/// are the bits of a `u64`.
const MOST_PARTS: usize = 64;
const _: () = assert!(MOST_PARTS <= 64);
/// The number of routes that the search for letters with more than
/// [`MAX_PARTS`] parts keeps at each step.
const BEAM: usize = 12;
/// The number of steps along the end of a column where a run can start.
const EDGE_POINTS: usize = 8;
/// For a letter with a tail: a route that ends 1 mm nearer to the end of
/// the tail is as good as a route with this much less travel, in mm.
const TAIL_END: f64 = 12.0;
/// A route that starts 1 mm more to the left, or ends 1 mm more to the
/// right, is as good as a route with this much less travel, in mm: the
/// letter before is on the left and the next letter on the right, and
/// travel in the letter is under its columns.
const FLOW: f64 = 1.5;
/// A stroke that sews 1 mm against the direction of writing is as good as
/// a route with this much more travel, in mm. A pen makes a stroke down,
/// or to the right (a stroke that is more level than upright). The trims
/// come first: this is a choice between routes with the same trims.
const PEN: f64 = 0.5;
/// What [`route`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Routed {
    /// The trims in the letter.
    pub trims: usize,
    /// The travel runs in the letter.
    pub runs: usize,
    /// The columns that were cut at a junction.
    pub splits: usize,
    /// The columns that end on top of a column sewn before them (P21
    /// Milestone 5).
    pub on_top: usize,
    /// The joins of [`LetterJoins`] that the route does not make: with the
    /// letter before (its lead) and with the next letter (its target).
    pub apart: [bool; 2],
}

impl Routed {
    /// The trims of the letter and the joins that it does not make.
    fn breaks(&self) -> usize {
        self.trims + self.apart.iter().filter(|&&a| a).count()
    }
}

/// The joins of a letter with the letters before and after it on its line,
/// in the coordinates of the route (lettering from shapes, ADR 0207). Where
/// two letters are near, the needle goes from the end of one to the start
/// of the next with no trim (the gap is at most the **Trim over** of the
/// lettering).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LetterJoins {
    /// The letter starts here (the place of it nearest the end of the
    /// letter before): a run goes from it to the first part, under the
    /// letter.
    pub lead: Option<Point>,
    /// The letter ends with the needle at most `.1` from the outline `.0`
    /// of the next letter (its rings).
    pub target: Option<(Vec<Vec<Point>>, f64)>,
    /// A column narrower than this in its middle sews as a run along its
    /// middle line (the stitch type Auto, `glyph::middle_width`): it ends
    /// at the middle of its end edge. 0: no such column.
    pub thin: f64,
    /// A run can also go along the edge of a part that is sewn, at most
    /// this far in from its edge (and [`SEWN_EDGE_PART`] of its half
    /// width), where its stitches turn: Convert to Satin, where a shape of
    /// many strokes has no way under the parts that are not sewn
    /// (ADR 0214). Such a cell costs [`SEWN_COST`] times as much. 0: no.
    pub sewn_edge: f64,
}

impl LetterJoins {
    /// `true` if the edge `e` comes within the reach of the target to its
    /// outline (`true` with no target): the stitch engine goes along the end
    /// edge of a letter to the start edge of the next one, on the end
    /// stitches, as between the parts of a letter.
    fn reaches(&self, e: Edge) -> bool {
        let Some((rings, reach)) = &self.target else {
            return true;
        };
        rings.iter().any(|r| {
            (0..r.len()).any(|k| {
                let (c, d) = (r[k], r[(k + 1) % r.len()]);
                e.0.distance_to_segment(c, d)
                    .min(e.1.distance_to_segment(c, d))
                    .min(c.distance_to_segment(e.0, e.1))
                    .min(d.distance_to_segment(e.0, e.1))
                    <= *reach
            })
        })
    }
}

/// The start or the end of a column: the ends of its two rails there. A
/// travel stitch along it lies on the end stitches of the column, so the
/// needle can leave or come to the column at each point of it.
type Edge = (Point, Point);

/// Points along an edge.
fn along(e: Edge) -> Vec<Point> {
    if e.0.distance(e.1) < 1e-9 {
        return vec![e.0];
    }
    (0..=EDGE_POINTS)
        .map(|i| e.0.lerp(e.1, i as f64 / EDGE_POINTS as f64))
        .collect()
}

/// One part of the letter on the grid.
struct Piece {
    /// The start and the end of a column or a run. `None`: a ring or a
    /// fill, which starts at the point of its outline nearest the needle.
    ends: Option<(Point, Point)>,
    /// The start edge and the end edge of a column or a run.
    edges: Option<(Edge, Edge)>,
    outline: Vec<Vec<Point>>,
    /// The cells of the part.
    mask: Vec<bool>,
    /// The distance of each cell to the edge of the part, in mm.
    dist: Vec<f64>,
    /// A run stays this far from the edge of this part, in mm.
    edge: f64,
    /// Half the width of the part, in mm.
    half: f64,
}

fn rings_of(path: &Path) -> Vec<Vec<Point>> {
    path.flatten(0.05).into_iter().map(|pl| pl.points).collect()
}

fn ends_of(path: &Path) -> Option<(Point, Point)> {
    let pts: Vec<Point> = path.points().collect();
    pts.first().copied().zip(pts.last().copied())
}

/// The start and the end of a part that has them.
fn part_ends(kind: &ObjectKind) -> Option<(Point, Point)> {
    match kind {
        ObjectKind::Satin { geometry, .. } => {
            let ((a0, a1), (b0, b1)) = (ends_of(&geometry.rail_a)?, ends_of(&geometry.rail_b)?);
            (a0.distance(a1) > 1e-6).then(|| (a0.midpoint(b0), a1.midpoint(b1)))
        }
        ObjectKind::Running { path, .. } => ends_of(path).filter(|(a, b)| a.distance(*b) > 1e-6),
        _ => None,
    }
}

/// The start edge and the end edge of a part that has them.
fn part_edges(kind: &ObjectKind) -> Option<(Edge, Edge)> {
    match kind {
        ObjectKind::Satin { geometry, .. } => {
            let ((a0, a1), (b0, b1)) = (ends_of(&geometry.rail_a)?, ends_of(&geometry.rail_b)?);
            (a0.distance(a1) > 1e-6).then_some(((a0, b0), (a1, b1)))
        }
        ObjectKind::Running { path, .. } => ends_of(path)
            .filter(|(a, b)| a.distance(*b) > 1e-6)
            .map(|(a, b)| ((a, a), (b, b))),
        _ => None,
    }
}

/// The area of a part: rings to fill with the nonzero rule, and rings to
/// take out of them (the hole of a ring column, the holes of a fill).
fn area_of(kind: &ObjectKind) -> (Vec<Vec<Point>>, Vec<Vec<Point>>) {
    match kind {
        ObjectKind::Satin { geometry, .. } => {
            let (a, b) = (geometry.rail_a.flatten(0.05), geometry.rail_b.flatten(0.05));
            match (a.first(), b.first()) {
                (Some(a), Some(b)) if a.closed && b.closed => {
                    let size =
                        |r: &[Point]| BBox::from_points(r.iter().copied()).map_or(0.0, |b| b.width() * b.height());
                    if size(&a.points) >= size(&b.points) {
                        (vec![a.points.clone()], vec![b.points.clone()])
                    } else {
                        (vec![b.points.clone()], vec![a.points.clone()])
                    }
                }
                (Some(a), Some(b)) => (
                    vec![a.points.iter().chain(b.points.iter().rev()).copied().collect()],
                    Vec::new(),
                ),
                _ => (Vec::new(), Vec::new()),
            }
        }
        ObjectKind::Fill { outer, holes, .. } => (rings_of(outer), holes.iter().flat_map(rings_of).collect()),
        _ => (Vec::new(), Vec::new()),
    }
}

/// The point of `rings` nearest `p`.
fn nearest_on(rings: &[Vec<Point>], p: Point) -> Point {
    let mut best = (f64::MAX, p);
    for ring in rings {
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let ab = b - a;
            let t = if ab.length_sq() > 0.0 {
                ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let q = a + ab * t;
            if q.distance(p) < best.0 {
                best = (q.distance(p), q);
            }
        }
    }
    best.1
}

/// The area of a part: rings to fill, and rings to take out (see
/// [`area_of`]).
type Area = (Vec<Vec<Point>>, Vec<Vec<Point>>);

/// For each part, the columns that the middle of an end of it lies in, as
/// bits; not where each of two columns ends in the other.
fn joints(parts: &[ObjectKind]) -> Vec<u64> {
    let lies_in: Vec<u64> = end_joints(parts).iter().map(|e| e[0] | e[1]).collect();
    let n = lies_in.len();
    let mutual: Vec<u64> = (0..n)
        .map(|j| {
            (0..n)
                .filter(|&i| lies_in[j] & (1 << i) != 0 && lies_in[i] & (1 << j) != 0)
                .fold(0, |m, i| m | (1 << i))
        })
        .collect();
    lies_in.iter().zip(mutual).map(|(l, m)| l & !m).collect()
}

/// For each part, the columns that the middle of its start and of its end
/// lie in, as bits.
fn end_joints(parts: &[ObjectKind]) -> Vec<[u64; 2]> {
    let n = parts.len().min(64);
    let areas: Vec<Option<Area>> = parts[..n]
        .iter()
        .map(|k| matches!(k, ObjectKind::Satin { .. }).then(|| area_of(k)))
        .collect();
    let inside = emb_geom::region::rings_contain;
    let mut out = vec![[0u64; 2]; n];
    for (j, part) in parts[..n].iter().enumerate() {
        let (ObjectKind::Satin { .. }, Some((s, e))) = (part, part_edges(part)) else {
            continue;
        };
        for (k, p) in [s.0.midpoint(s.1), e.0.midpoint(e.1)].into_iter().enumerate() {
            for (i, area) in areas.iter().enumerate() {
                if let Some((fill, holes)) = area
                    && i != j
                    && inside(fill, p)
                    && !inside(holes, p)
                {
                    out[j][k] |= 1 << i;
                }
            }
        }
    }
    out
}

/// A way to sew a part: the part, and for a column `true` if it sews from
/// its end to its start.
type Mode = (usize, bool);

/// A connection from a point to the start of a part.
#[derive(Clone)]
struct Link {
    /// The run that hides the travel (`None`: the gap is short, or there
    /// is a trim).
    run: Option<Vec<Point>>,
    trim: bool,
    /// The length of the travel, or the gap with a trim.
    length: f64,
}

/// An edge as a key: its ends in steps of 0.001 mm.
type EdgeKey = [i64; 4];

fn edge_key(e: Edge) -> EdgeKey {
    let k = |v: f64| (v * 1000.0).round() as i64;
    [k(e.0.x), k(e.0.y), k(e.1.x), k(e.1.y)]
}

/// The passable cells that an edge can join: for each cell the length of
/// the join and the point of the edge.
type Joins = HashMap<usize, (f64, Point)>;

struct Router {
    grid: Grid,
    pieces: Vec<Piece>,
    /// For each cell, the parts that cover it, as bits (the first 64
    /// parts): a check of a cell looks only at these parts, not at all the
    /// parts of the letter.
    cover: Vec<u64>,
    /// For each part, the columns that an end of it lies in: it sews
    /// before them, so they cover its end (P21 Milestone 5). Not where
    /// each of two columns ends in the other (the two legs at a cut from a
    /// notch, ADR 0152): one end is on top in each order.
    lies_in: Vec<u64>,
    /// The cells in the outline of the letter, if the route knows it: runs
    /// stay in it (P21 Milestone 5; a column that goes out of the outline,
    /// or a fan over an opening, does not hide a run there).
    letter: Option<Vec<bool>>,
    cap: f64,
    /// See [`LetterJoins::sewn_edge`]: on only for the links of the route
    /// that are trims without it (the search of the order does not take
    /// these runs: with them, the stitch step of a drawing took 1.5 times
    /// as long for two trims less).
    sewn_edge: std::cell::Cell<f64>,
    /// The parts near each edge (see [`Router::near`]).
    near: RefCell<HashMap<EdgeKey, u64>>,
    /// The joins of each edge for each set of the parts near it that are
    /// not sewn.
    joins: RefCell<HashMap<(EdgeKey, u64, bool), Rc<Joins>>>,
    links: HashMap<(usize, usize, usize, u64), Link>,
    /// The map of the passable cells (see [`Router::passage`]).
    passage: RefCell<Passage>,
    /// The buffers of the searches (see [`Search`]).
    search: RefCell<Search>,
}

/// The buffers of the searches of a router, made one time: a value of a
/// cell is for the search of now if its `stamp` is `n` (ADR 0179:
/// a search made and filled two buffers of all the cells, 100,000 times
/// for the 62 letters and digits of Georgia).
#[derive(Default)]
struct Search {
    /// The edge, the set of parts that are not sewn and the switch of
    /// [`Router::sewn_edge`] of the search of now.
    from: Option<(EdgeKey, u64, bool)>,
    n: u32,
    stamp: Vec<u32>,
    best: Vec<f64>,
    prev: Vec<usize>,
    heap: BinaryHeap<Reverse<(u64, usize)>>,
    /// The cells that the search took from the heap, in order (a cell can
    /// be two times in it, as in a search of one link).
    popped: Vec<usize>,
    /// The place in `popped` where each cell first is (for the cells with
    /// the stamp of the search).
    order: Vec<u32>,
    /// The goal cells of the link of now: a cell is a goal if its mark is
    /// `link`, with the length of its join.
    link: u32,
    goal_mark: Vec<u32>,
    goal_join: Vec<f64>,
}

/// The key of a cost in the heap of a search.
fn cost_key(c: f64) -> u64 {
    (c * 1e6) as u64
}

impl Search {
    /// Starts a search of a grid of `size` cells.
    fn start(&mut self, size: usize) {
        if self.stamp.len() != size {
            *self = Search {
                stamp: vec![0; size],
                best: vec![f64::MAX; size],
                prev: vec![usize::MAX; size],
                order: vec![u32::MAX; size],
                goal_mark: vec![0; size],
                goal_join: vec![0.0; size],
                ..Search::default()
            };
        }
        self.n = self.n.wrapping_add(1);
        if self.n == 0 {
            // After 2^32 searches: no stamp of an earlier search stays.
            self.stamp.fill(0);
            self.n = 1;
        }
        self.heap.clear();
    }

    /// The search from `starts` (the key: their edge, the parts that are
    /// not sewn and if the runs can go along the edges of the sewn parts).
    /// The search of now goes on if it has the same key.
    fn begin(&mut self, key: (EdgeKey, u64, bool), size: usize, starts: &Joins) {
        if self.from == Some(key) && self.stamp.len() == size {
            return;
        }
        self.start(size);
        self.from = Some(key);
        self.popped.clear();
        for (&idx, &(d, _)) in starts.iter() {
            if d < self.best(idx) {
                self.set(idx, d, usize::MAX);
                self.heap.push(Reverse((cost_key(d), idx)));
            }
        }
    }

    /// The cost of the best way to the cell that the search found.
    fn best(&self, i: usize) -> f64 {
        if self.stamp[i] == self.n {
            self.best[i]
        } else {
            f64::MAX
        }
    }

    /// The cell before the cell on that way.
    fn prev(&self, i: usize) -> usize {
        if self.stamp[i] == self.n {
            self.prev[i]
        } else {
            usize::MAX
        }
    }

    fn set(&mut self, i: usize, best: f64, prev: usize) {
        if self.stamp[i] != self.n {
            self.order[i] = u32::MAX;
        }
        self.stamp[i] = self.n;
        self.best[i] = best;
        self.prev[i] = prev;
    }

    /// The place in `popped` where the cell first is, if the search took it.
    fn order_of(&self, i: usize) -> Option<usize> {
        (self.stamp[i] == self.n && self.order[i] != u32::MAX).then_some(self.order[i] as usize)
    }

    /// Marks the goal cells of a new link.
    fn mark_goals(&mut self, goals: &Joins) {
        self.link = self.link.wrapping_add(1);
        if self.link == 0 {
            self.goal_mark.fill(0);
            self.link = 1;
        }
        for (&g, &(d, _)) in goals {
            self.goal_mark[g] = self.link;
            self.goal_join[g] = d;
        }
    }

    /// The length of the join of a goal cell of the link of now.
    fn goal(&self, i: usize) -> Option<f64> {
        (self.goal_mark[i] == self.link).then_some(self.goal_join[i])
    }
}

/// The cells that a run can go through while the set of parts `unsewn` is
/// not sewn (ADR 0161), each made when a search first asks for it: the
/// value of [`Router::passable`] (negative: not passable), and the group
/// of each passable cell that a flood fill reached (the passable cells
/// that a run can go along from one to the other have the same group). A
/// cell is for the set of now if its `stamp` is `set`, so another set needs
/// no new memory and no new values in all the cells (with a new map for
/// each set, the converter, which routes 16 letters at the same time, took
/// two times as long).
struct Passage {
    unsewn: u64,
    /// The map has the cells at the edges of the sewn parts
    /// ([`LetterJoins::sewn_edge`]).
    sewn_edge: bool,
    set: u32,
    stamp: Vec<u32>,
    mid: Vec<f64>,
    group: Vec<u32>,
    groups: u32,
    /// The groups that the start cells of an edge reach, for the last edge
    /// that asked (the links from one edge to each next part ask for the
    /// same).
    reached: Option<(EdgeKey, Vec<u32>)>,
}

impl Router {
    fn new(parts: &[ObjectKind], cap: f64, outline: Option<&[Vec<Point>]>) -> Option<Router> {
        let bounds = parts.iter().filter_map(|p| p.control_bbox()).reduce(BBox::union)?;
        let cell = Grid::cell_for(bounds, cap / CELLS);
        let grid = Grid::new(bounds, cell, 2);
        let pieces: Vec<Piece> = parts
            .iter()
            .map(|kind| {
                let (fill, holes) = area_of(kind);
                let mut mask = vec![false; grid.w * grid.h];
                grid::fill_into(&grid, &fill, &mut mask);
                if !holes.is_empty() {
                    let mut out = vec![false; grid.w * grid.h];
                    grid::fill_into(&grid, &holes, &mut out);
                    for (m, o) in mask.iter_mut().zip(&out) {
                        *m &= !o;
                    }
                }
                let mut g = grid.clone();
                g.inside = mask.clone();
                let dist: Vec<f64> = grid::distance(&g).into_iter().map(|d| d * cell).collect();
                let half = dist.iter().copied().fold(0.0, f64::max);
                Piece {
                    ends: part_ends(kind),
                    edges: part_edges(kind),
                    outline: fill.into_iter().chain(holes).collect(),
                    mask,
                    dist,
                    edge: (EDGE * cap).min(0.25 * half).max(0.6 * cell),
                    half,
                }
            })
            .collect();
        let mut cover = vec![0u64; grid.w * grid.h];
        for (k, piece) in pieces.iter().enumerate().take(64) {
            for (c, _) in cover.iter_mut().zip(&piece.mask).filter(|(_, m)| **m) {
                *c |= 1 << k;
            }
        }
        let lies_in = joints(parts);
        // The outline with the even-odd rule: each ring alone, as one.
        let letter = outline.map(|rings| {
            let mut mask = vec![false; grid.w * grid.h];
            for ring in rings {
                let mut one = vec![false; grid.w * grid.h];
                grid::fill_into(&grid, std::slice::from_ref(ring), &mut one);
                for (m, o) in mask.iter_mut().zip(one) {
                    *m ^= o;
                }
            }
            mask
        });
        Some(Router {
            grid,
            pieces,
            cover,
            lies_in,
            letter,
            cap,
            sewn_edge: std::cell::Cell::new(0.0),
            near: RefCell::new(HashMap::new()),
            joins: RefCell::new(HashMap::new()),
            links: HashMap::new(),
            passage: RefCell::new(Passage {
                unsewn: 0,
                sewn_edge: false,
                set: 0,
                stamp: Vec::new(),
                mid: Vec::new(),
                group: Vec::new(),
                groups: 0,
                reached: None,
            }),
            search: RefCell::new(Search::default()),
        })
    }

    /// The cell is in the outline of the letter (or the route does not know
    /// the outline).
    fn in_letter(&self, idx: usize) -> bool {
        self.letter.as_ref().is_none_or(|m| m[idx])
    }

    /// Points along an edge, only those in the outline if some are.
    fn along_in(&self, e: Edge) -> Vec<Point> {
        let all = along(e);
        let inside: Vec<Point> = all
            .iter()
            .copied()
            .filter(|&p| {
                self.grid
                    .cell_of(p)
                    .is_some_and(|(i, j)| self.in_letter(self.grid.idx(i, j)))
            })
            .collect();
        if inside.is_empty() { all } else { inside }
    }

    /// The columns sewn before `part` (in `sewn`) that it ends on.
    fn on_top(&self, part: usize, sewn: u64) -> u32 {
        (self.lies_in[part] & sewn).count_ones()
    }

    fn modes(&self) -> Vec<Mode> {
        self.pieces
            .iter()
            .enumerate()
            .flat_map(|(i, p)| {
                if p.ends.is_some() {
                    vec![(i, false), (i, true)]
                } else {
                    vec![(i, false)]
                }
            })
            .collect()
    }

    /// Where the mode starts when the needle comes from `from`.
    fn start(&self, m: Mode, from: Point) -> Point {
        match self.pieces[m.0].ends {
            Some((a, b)) => {
                if m.1 {
                    b
                } else {
                    a
                }
            }
            None => nearest_on(&self.pieces[m.0].outline, from),
        }
    }

    /// The edge where the mode starts when the needle comes from `from`.
    fn start_edge(&self, m: Mode, from: Point) -> Edge {
        match self.pieces[m.0].edges {
            Some((a, b)) => {
                if m.1 {
                    b
                } else {
                    a
                }
            }
            None => {
                let p = self.start(m, from);
                (p, p)
            }
        }
    }

    /// The edge where the needle is after the mode that started at `start`.
    fn end_edge(&self, m: Mode, start: Point) -> Edge {
        match self.pieces[m.0].edges {
            Some((a, b)) => {
                if m.1 {
                    a
                } else {
                    b
                }
            }
            None => (start, start),
        }
    }

    /// Where the needle is after the mode that started at `start`.
    fn end(&self, m: Mode, start: Point) -> Point {
        match self.pieces[m.0].ends {
            Some((a, b)) => {
                if m.1 {
                    a
                } else {
                    b
                }
            }
            None => start,
        }
    }

    /// The cost of the direction of a mode (see [`PEN`]): how far the stroke
    /// goes up (Y is down), or to the left if it is more level than
    /// upright. A part with no ends has no direction.
    fn pen(&self, m: Mode) -> f64 {
        let Some((a, b)) = self.pieces[m.0].ends else {
            return 0.0;
        };
        let v = if m.1 { a - b } else { b - a };
        let against = if v.y.abs() >= v.x.abs() { -v.y } else { -v.x };
        PEN * against.max(0.0)
    }

    /// The cell is in a part of `unsewn`.
    fn covered(&self, idx: usize, unsewn: u64) -> bool {
        self.cover[idx] & unsewn != 0
    }

    /// The parts of `unsewn` that cover the cell, as indices.
    fn covering(&self, idx: usize, unsewn: u64) -> impl Iterator<Item = &Piece> {
        let mut bits = self.cover[idx] & unsewn;
        std::iter::from_fn(move || {
            (bits != 0).then(|| {
                let k = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                &self.pieces[k]
            })
        })
    }

    /// The middle of the cell in a part of `unsewn` that is nearest `p`,
    /// within [`SNAP`].
    fn nearest_covered(&self, p: Point, unsewn: u64) -> Option<Point> {
        self.nearest_covered_if(p, unsewn, false)
    }

    /// [`Router::nearest_covered`]; with `in_letter`, only a cell in the
    /// outline of the letter (a run that starts there stays in it).
    fn nearest_covered_if(&self, p: Point, unsewn: u64, in_letter: bool) -> Option<Point> {
        let r = SNAP * self.cap;
        let n = (r / self.grid.cell).ceil() as isize;
        let (ci, cj) = self.grid.cell_of(p)?;
        let mut best: Option<(f64, Point)> = None;
        for dj in -n..=n {
            for di in -n..=n {
                let (i, j) = (ci as isize + di, cj as isize + dj);
                if i < 0 || j < 0 || i as usize >= self.grid.w || j as usize >= self.grid.h {
                    continue;
                }
                let idx = self.grid.idx(i as usize, j as usize);
                let c = self.grid.center_of(idx);
                let d = c.distance(p);
                if d <= r
                    && self.covered(idx, unsewn)
                    && (!in_letter || self.in_letter(idx))
                    && best.is_none_or(|(b, _)| d < b)
                {
                    best = Some((d, c));
                }
            }
        }
        best.map(|(_, c)| c)
    }

    /// A run can go through the cell: it is far enough from the edge of a
    /// part of `unsewn`. Returns how near the middle of that part it is
    /// (0: at the limit, 1: in the middle), or [`ON_SEWN`] for a cell at
    /// the edge of a sewn part ([`LetterJoins::sewn_edge`]).
    fn passable(&self, idx: usize, unsewn: u64) -> Option<f64> {
        if !self.in_letter(idx) {
            return None;
        }
        // A cell out of a part has a distance of 0 to its edge, so only the
        // parts that cover the cell count.
        let inside = self
            .covering(idx, unsewn)
            .filter(|p| p.dist[idx] >= p.edge)
            .map(|p| (p.dist[idx] / (0.8 * p.half).max(1e-9)).min(1.0))
            .reduce(f64::max);
        if inside.is_some() {
            return inside;
        }
        let sewn_edge = self.sewn_edge.get();
        if sewn_edge > 0.0 {
            let mut sewn = self.cover[idx] & !unsewn;
            while sewn != 0 {
                let p = &self.pieces[sewn.trailing_zeros() as usize];
                sewn &= sewn - 1;
                let d = p.dist[idx];
                if d > 0.0 && d <= sewn_edge.min(SEWN_EDGE_PART * p.half) {
                    return Some(ON_SEWN);
                }
            }
        }
        // Where two parts that are not sewn touch (the two sides of a
        // bridge of the split, ADR 0156), the cell is near the edge of
        // each, but the parts cover all round it: the run can go across.
        let edge = self.covering(idx, unsewn).map(|p| p.edge).reduce(f64::max)?;
        let n = (edge / self.grid.cell).ceil() as isize;
        let (ci, cj) = (idx % self.grid.w, idx / self.grid.w);
        for dj in -n..=n {
            for di in -n..=n {
                let (i, j) = (ci as isize + di, cj as isize + dj);
                if i < 0 || j < 0 || i as usize >= self.grid.w || j as usize >= self.grid.h {
                    return None;
                }
                let k = self.grid.idx(i as usize, j as usize);
                if self.grid.center_of(k).distance(self.grid.center_of(idx)) <= edge
                    && !(self.covered(k, unsewn) && self.in_letter(k))
                {
                    return None;
                }
            }
        }
        Some(0.0)
    }

    /// The map of the passable cells while the parts of `unsewn` are not
    /// sewn (ADR 0161), for all the links of that set: a cell is checked
    /// one time for each set, not one time for each search (Georgia "H":
    /// 183 million checks of a cell, each over all the parts, for 31,000
    /// searches). The search of all orders asks for one set at a time.
    fn passage(&self, unsewn: u64) -> std::cell::RefMut<'_, Passage> {
        let mut p = self.passage.borrow_mut();
        if p.stamp.is_empty() {
            let size = self.grid.w * self.grid.h;
            p.stamp = vec![0; size];
            p.mid = vec![0.0; size];
            p.group = vec![u32::MAX; size];
        }
        let sewn_edge = self.sewn_edge.get() > 0.0;
        if p.set == 0 || p.unsewn != unsewn || p.sewn_edge != sewn_edge {
            p.unsewn = unsewn;
            p.sewn_edge = sewn_edge;
            p.groups = 0;
            p.reached = None;
            p.set = p.set.wrapping_add(1);
            if p.set == 0 {
                // After 2^32 sets: no stamp of an earlier set stays.
                p.stamp.fill(0);
                p.set = 1;
            }
        }
        p
    }

    /// [`Router::passable`] of the cell `idx` in the map `p` (negative: not
    /// passable).
    fn mid(&self, p: &mut Passage, idx: usize) -> f64 {
        if p.stamp[idx] != p.set {
            p.stamp[idx] = p.set;
            p.mid[idx] = self.passable(idx, p.unsewn).unwrap_or(-1.0);
            p.group[idx] = u32::MAX;
        }
        p.mid[idx]
    }

    /// The group of the cell `idx` if a flood fill reached it.
    fn group_of(p: &Passage, idx: usize) -> Option<u32> {
        (p.stamp[idx] == p.set && p.group[idx] != u32::MAX).then_some(p.group[idx])
    }

    /// The group of the passable cell `idx`: a flood fill through the
    /// neighbours of the search (`Grid::neighbors`) gives it to all the
    /// passable cells that the search can reach from it.
    fn group(&self, p: &mut Passage, idx: usize) -> u32 {
        if let Some(g) = Router::group_of(p, idx) {
            return g;
        }
        let g = p.groups;
        p.groups += 1;
        p.group[idx] = g;
        let mut stack = vec![idx];
        while let Some(i) = stack.pop() {
            for n in self.grid.neighbors(i) {
                if self.mid(p, n) >= 0.0 && p.group[n] == u32::MAX {
                    p.group[n] = g;
                    stack.push(n);
                }
            }
        }
        g
    }

    /// `true` if the search from the cells `starts` can reach a cell of
    /// `goals` in the map `p`: a goal that is a start, or a passable goal
    /// in the group of a passable start or of a passable neighbour of a
    /// start (a start can be a cell that is not passable: the search goes
    /// from it to its passable neighbours). The groups of the starts are
    /// filled, so a goal with no group yet is in none of them.
    fn reaches(&self, p: &mut Passage, from: EdgeKey, starts: &Joins, goals: &Joins) -> bool {
        let groups = match p.reached.take() {
            Some((key, groups)) if key == from => groups,
            _ => {
                let mut groups: Vec<u32> = Vec::new();
                for &start in starts.keys() {
                    for idx in std::iter::once(start).chain(self.grid.neighbors(start)) {
                        if self.mid(p, idx) >= 0.0 {
                            let g = self.group(p, idx);
                            if !groups.contains(&g) {
                                groups.push(g);
                            }
                        }
                    }
                }
                groups
            }
        };
        let found = goals
            .keys()
            .any(|&g| starts.contains_key(&g) || Router::group_of(p, g).is_some_and(|group| groups.contains(&group)));
        p.reached = Some((from, groups));
        found
    }

    /// The straight line from `a` to `b` is under the parts of `unsewn`
    /// (but for its first and last bit).
    fn hidden(&self, a: Point, b: Point, unsewn: u64) -> bool {
        let free = NO_RUN * self.cap;
        let steps = (a.distance(b) / (0.5 * self.grid.cell)).ceil().max(1.0) as usize;
        (0..=steps).map(|i| a.lerp(b, i as f64 / steps as f64)).all(|p| {
            p.distance(a) <= free
                || p.distance(b) <= free
                || self.grid.cell_of(p).is_some_and(|(i, j)| {
                    let idx = self.grid.idx(i, j);
                    self.covered(idx, unsewn) && self.in_letter(idx)
                })
        })
    }

    /// The passable cells that a point of the edge `e` can join, each with
    /// the length of the join and the point of the edge: the cells within
    /// [`SNAP`] with a hidden line to the point.
    fn joins(&self, e: Edge, unsewn: u64) -> Rc<Joins> {
        // Only the parts near the edge change its joins.
        let key = (edge_key(e), unsewn & self.near(e), self.sewn_edge.get() > 0.0);
        if let Some(j) = self.joins.borrow().get(&key) {
            return j.clone();
        }
        let out = Rc::new(self.joins_along(&self.along_in(e), key.1));
        self.joins.borrow_mut().insert(key, out.clone());
        out
    }

    /// The parts with a cell within [`SNAP`] of a point of the edge `e`:
    /// only these can hide a join of the edge.
    fn near(&self, e: Edge) -> u64 {
        let key = edge_key(e);
        if let Some(n) = self.near.borrow().get(&key) {
            return *n;
        }
        let r = SNAP * self.cap;
        let n = (r / self.grid.cell).ceil() as isize + 1;
        let mut near = 0u64;
        for p in along(e) {
            let Some((ci, cj)) = self.grid.cell_of(p) else { continue };
            for dj in -n..=n {
                for di in -n..=n {
                    let (i, j) = (ci as isize + di, cj as isize + dj);
                    if i < 0 || j < 0 || i as usize >= self.grid.w || j as usize >= self.grid.h {
                        continue;
                    }
                    near |= self.cover[self.grid.idx(i as usize, j as usize)];
                }
            }
        }
        self.near.borrow_mut().insert(key, near);
        near
    }

    /// The joins of the points `pts` of an edge: each passable cell within
    /// [`SNAP`] of a point with a hidden line to it, with the nearest such
    /// point (of two as near, the first). Each cell is checked one time:
    /// the points from the nearest, to the first with a hidden line.
    fn joins_along(&self, pts: &[Point], unsewn: u64) -> Joins {
        let r = SNAP * self.cap;
        let n = (r / self.grid.cell).ceil() as isize;
        // The cell of each point that is in the grid.
        let cells: Vec<(Point, isize, isize)> = pts
            .iter()
            .filter_map(|&p| self.grid.cell_of(p).map(|(i, j)| (p, i as isize, j as isize)))
            .collect();
        let mut out: Joins = HashMap::new();
        let Some(lo_i) = cells.iter().map(|c| c.1 - n).min() else {
            return out;
        };
        let hi_i = cells.iter().map(|c| c.1 + n).max().unwrap_or(lo_i);
        let lo_j = cells.iter().map(|c| c.2 - n).min().unwrap_or(0);
        let hi_j = cells.iter().map(|c| c.2 + n).max().unwrap_or(lo_j);
        let mut near: Vec<(f64, Point)> = Vec::with_capacity(cells.len());
        for j in lo_j.max(0)..=hi_j.min(self.grid.h as isize - 1) {
            for i in lo_i.max(0)..=hi_i.min(self.grid.w as isize - 1) {
                let idx = self.grid.idx(i as usize, j as usize);
                let c = self.grid.center_of(idx);
                near.clear();
                near.extend(
                    cells
                        .iter()
                        .filter(|&&(_, ci, cj)| (i - ci).abs() <= n && (j - cj).abs() <= n)
                        .map(|&(p, _, _)| (c.distance(p), p))
                        .filter(|&(d, _)| d <= r),
                );
                if near.is_empty() || self.passable(idx, unsewn).is_none() {
                    continue;
                }
                // A stable sort: of two points as near, the first.
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                if let Some(&(d, p)) = near.iter().find(|(_, p)| self.hidden(*p, c, unsewn)) {
                    out.insert(idx, (d, p));
                }
            }
        }
        out
    }

    /// The connection from the edge `from` to the edge `to` while the
    /// parts of `unsewn` (the part that starts at `to` with them) are not
    /// sewn.
    fn link(&self, from: Edge, to: Edge, unsewn: u64) -> Link {
        self.link_with(from, to, unsewn, true)
    }

    /// [`Router::link`]; with `groups`, no search where no goal is in a
    /// group that the starts reach (ADR 0161: most searches found no way;
    /// the tests compare it with the search of each link).
    fn link_with(&self, from: Edge, to: Edge, unsewn: u64, groups: bool) -> Link {
        let (ps, qs) = (self.along_in(from), self.along_in(to));
        let pairs = || ps.iter().flat_map(|p| qs.iter().map(move |q| (*p, *q)));
        let gap = pairs().map(|(p, q)| p.distance(q)).fold(f64::MAX, f64::min);
        if gap <= NO_RUN * self.cap {
            return Link {
                run: None,
                trim: false,
                length: gap,
            };
        }
        let trim = Link {
            run: None,
            trim: true,
            length: gap,
        };
        // With no part near the first edge that sews later, nothing hides
        // the way from it (but the edge of the part sewn last).
        if unsewn & self.near(from) == 0 && self.sewn_edge.get() <= 0.0 {
            return trim;
        }
        // A short straight run is the best one.
        // The shortest pair with a hidden line (of two as short, the first):
        // the pairs from the shortest, to the first with a hidden line.
        let mut short: Vec<(f64, Point, Point)> = pairs()
            .map(|(p, q)| (p.distance(q), p, q))
            .filter(|(d, _, _)| *d <= 2.0 * SNAP * self.cap)
            .collect();
        short.sort_by(|a, b| a.0.total_cmp(&b.0));
        let straight = short
            .into_iter()
            .find(|(_, p, q)| self.hidden(*p, *q, unsewn))
            .map(|(_, p, q)| (p, q));
        if let Some((p, q)) = straight {
            return Link {
                run: Some(vec![p, q]),
                trim: false,
                length: p.distance(q),
            };
        }
        let starts = self.joins(from, unsewn);
        let goals = self.joins(to, unsewn);
        if starts.is_empty() || goals.is_empty() {
            return trim;
        }
        let mut passage = self.passage(unsewn);
        if groups && !self.reaches(&mut passage, edge_key(from), &starts, &goals) {
            return trim;
        }
        // The shortest way through the passable cells; a cell near the
        // edge of its part costs more, so the run goes down the middle. The
        // links from one edge while one set of parts is not sewn share one
        // search: each link reads the cells in the order of the search, and
        // the search goes on when a link needs more cells (see [`Search`]).
        let mut search = self.search.borrow_mut();
        search.begin(
            (edge_key(from), unsewn, self.sewn_edge.get() > 0.0),
            self.grid.w * self.grid.h,
            &starts,
        );
        search.mark_goals(&goals);
        let mut found: Option<(f64, usize)> = None;
        // Before the first goal cell that the search took, nothing changes
        // the result: the reading starts there.
        let mut at = goals
            .keys()
            .filter_map(|&g| search.order_of(g))
            .min()
            .unwrap_or(search.popped.len());
        loop {
            if at == search.popped.len() && !self.grow(&mut search, &mut passage) {
                break;
            }
            let idx = search.popped[at];
            at += 1;
            let cost = search.best(idx);
            if found.is_some_and(|(c, _)| cost >= c) {
                break;
            }
            if let Some(d) = search.goal(idx) {
                let total = cost + d;
                if found.is_none_or(|(c, _)| total < c) {
                    found = Some((total, idx));
                }
            }
        }
        let Some((_, mut idx)) = found else {
            return trim;
        };
        let mut cells = vec![goals[&idx].1, self.grid.center_of(idx)];
        while search.prev(idx) != usize::MAX {
            idx = search.prev(idx);
            cells.push(self.grid.center_of(idx));
        }
        cells.push(starts[&idx].1);
        cells.reverse();
        drop(search);
        drop(passage);
        let run = self.simplify(&cells, unsewn);
        let length = run.windows(2).map(|w| w[0].distance(w[1])).sum();
        Link {
            run: Some(run),
            trim: false,
            length,
        }
    }

    /// One more cell of the search: the next cell from the heap, with its
    /// neighbours in the heap. `false` when the heap is empty. As a search of
    /// one link (ADR 0161) took them: the cells come in the same order.
    fn grow(&self, search: &mut Search, passage: &mut Passage) -> bool {
        while let Some(Reverse((k, idx))) = search.heap.pop() {
            let cost = search.best(idx);
            if k > cost_key(cost) {
                continue;
            }
            if search.order[idx] == u32::MAX {
                search.order[idx] = search.popped.len() as u32;
            }
            search.popped.push(idx);
            let here = self.grid.center_of(idx);
            for next in self.grid.neighbors(idx) {
                let mid = self.mid(passage, next);
                if mid < 0.0 {
                    continue;
                }
                let step = here.distance(self.grid.center_of(next));
                let f = if mid > 1.0 {
                    SEWN_COST
                } else {
                    1.0 + 4.0 * (1.0 - mid) * (1.0 - mid)
                };
                let c = cost + step * f;
                if c < search.best(next) {
                    search.set(next, c, idx);
                    search.heap.push(Reverse((cost_key(c), next)));
                }
            }
            return true;
        }
        false
    }

    /// Fewer points for the run `pts`: a point goes if the line between
    /// its neighbors stays in the passable cells.
    fn simplify(&self, pts: &[Point], unsewn: u64) -> Vec<Point> {
        let mut passage = self.passage(unsewn);
        let mut clear = |a: Point, b: Point| {
            let steps = (a.distance(b) / (0.5 * self.grid.cell)).ceil().max(1.0) as usize;
            (0..=steps).map(|i| a.lerp(b, i as f64 / steps as f64)).all(|p| {
                self.grid
                    .cell_of(p)
                    .is_some_and(|(i, j)| self.mid(&mut passage, self.grid.idx(i, j)) >= 0.0)
            })
        };
        let last = pts.len() - 1;
        let mut out = vec![pts[0]];
        let mut at = 0;
        while at < last {
            // The farthest point that the line from `at` reaches. The first
            // and the last point join the run with a hidden line.
            let mut next = at + 1;
            for k in (at + 2..=last).rev() {
                let ok = if at == 0 || k == last {
                    k - at <= 3 && self.hidden(pts[at], pts[k], unsewn)
                } else {
                    clear(pts[at], pts[k])
                };
                if ok {
                    next = k;
                    break;
                }
            }
            out.push(pts[next]);
            at = next;
        }
        out
    }

    /// A route for a letter with too many parts for the search of all
    /// orders (P20 Milestone 4): a beam search that keeps the
    /// [`BEAM`] best routes of each length (fewest trims, then the
    /// shortest travel), one for each set of sewn parts and last part. Each
    /// time the nearest part with no trim sews next (the route before) used
    /// up the parts that would hide the runs later, so kanji had many
    /// trims.
    fn beam(&self, modes: &[Mode], all: u64, entry: Point) -> (Vec<usize>, usize, usize) {
        #[derive(Clone)]
        struct State {
            order: Vec<usize>,
            sewn: u64,
            trims: usize,
            on_top: u32,
            travel: f64,
            at: Option<(Point, Edge)>,
        }
        let mut beam = vec![State {
            order: Vec::new(),
            sewn: 0,
            trims: 0,
            on_top: 0,
            travel: 0.0,
            at: None,
        }];
        while beam.first().is_some_and(|s| s.sewn != all) {
            let mut next: Vec<State> = Vec::new();
            for s in &beam {
                for (j, m) in modes.iter().enumerate() {
                    if s.sewn & (1 << m.0) != 0 {
                        continue;
                    }
                    let (trim, length) = match s.at {
                        None => (false, self.start(*m, entry).distance(entry)),
                        Some((point, edge)) => {
                            let link = self.link(edge, self.start_edge(*m, point), all & !s.sewn);
                            (link.trim, link.length)
                        }
                    };
                    let start = self.start(*m, s.at.map_or(entry, |a| a.0));
                    let mut order = s.order.clone();
                    order.push(j);
                    next.push(State {
                        order,
                        sewn: s.sewn | (1 << m.0),
                        trims: s.trims + usize::from(trim),
                        on_top: s.on_top + self.on_top(m.0, s.sewn),
                        travel: s.travel + length + self.pen(*m),
                        at: Some((self.end(*m, start), self.end_edge(*m, start))),
                    });
                }
            }
            next.sort_by(|a, b| {
                a.trims
                    .cmp(&b.trims)
                    .then(a.on_top.cmp(&b.on_top))
                    .then(a.travel.total_cmp(&b.travel))
            });
            // One route for each set of sewn parts and last part: the best.
            let mut seen = std::collections::HashSet::new();
            next.retain(|s| seen.insert((s.sewn, s.order.last().map(|&j| modes[j].0))));
            next.truncate(BEAM);
            if next.is_empty() {
                break;
            }
            beam = next;
        }
        beam.into_iter()
            .next()
            .map_or((Vec::new(), 0, 0), |s| (s.order, s.trims, s.on_top as usize))
    }

    fn link_of(&mut self, from_key: usize, from: Edge, to: Mode, unsewn: u64) -> Link {
        let key = (from_key, to.0, usize::from(to.1), unsewn);
        if let Some(l) = self.links.get(&key) {
            return l.clone();
        }
        let start = self.start_edge(to, from.0.midpoint(from.1));
        let l = self.link(from, start, unsewn);
        self.links.insert(key, l.clone());
        l
    }
}

/// The letter with its parts in the order and the directions of the best
/// route, with travel runs, fixed. `cap_mm` is the capital height of the
/// letters of the font. A letter with more than [`MAX_PARTS`] parts gets the
/// route of a beam search ([`BEAM`]). A letter with a part that is not a
/// column, a fill or a run stays as it is.
pub fn route(letter: &EmbLetter, cap_mm: f64) -> (EmbLetter, Routed) {
    route_in(letter, cap_mm, None)
}

/// [`route`] with the outline of the letter (its rings, even-odd), if it
/// is known: the travel runs stay in it.
pub fn route_in(letter: &EmbLetter, cap_mm: f64, outline: Option<&[Vec<Point>]>) -> (EmbLetter, Routed) {
    route_in_joined(letter, cap_mm, outline, &LetterJoins::default())
}

/// [`route_in`] with the joins `joins` to the letters before and after
/// (ADR 0207). A join that the route does not make counts as a trim: a
/// route that makes it is better than a route with fewer columns that end
/// on top of others. A letter with joins has no tail (a script letter
/// into the next letter): the joins do what the tail does.
pub fn route_in_joined(
    letter: &EmbLetter,
    cap_mm: f64,
    outline: Option<&[Vec<Point>]>,
    joins: &LetterJoins,
) -> (EmbLetter, Routed) {
    let n = letter.parts.len();
    let keep = |trims: usize| {
        let mut l = letter.clone();
        l.fixed = true;
        (
            l,
            Routed {
                trims,
                ..Default::default()
            },
        )
    };
    let supported = letter.parts.iter().all(|p| {
        matches!(
            p,
            ObjectKind::Satin { .. } | ObjectKind::Fill { .. } | ObjectKind::Running { .. }
        )
    });
    if n == 0 || !supported {
        return (letter.clone(), Routed::default());
    }
    // Before the router: it keeps maps of the size of the grid for each
    // part (the audit of P24: a shape of many parts asked for gigabytes).
    if n > MOST_PARTS {
        return keep(n - 1);
    }
    let Some(mut r) = Router::new(&letter.parts, cap_mm, outline) else {
        return (letter.clone(), Routed::default());
    };
    let modes = r.modes();
    // The sets of parts are bits of a u64 (MOST_PARTS is 64 at most). With
    // a u32, the parts after the 32nd were the same bits as the first ones,
    // and the route of a letter of 33 to 64 parts left parts out (the audit
    // of P20).
    let all: u64 = if n >= 64 { u64::MAX } else { (1 << n) - 1 };
    // The left end of the baseline: where the first part starts if it has
    // no ends.
    let entry = Point::new(r.grid.origin.x, 0.0);
    // A letter of a script goes on into the next letter: its last stroke
    // (the tail) ends after its place in the line. The letter before it
    // does the same, so its tail ends in this letter, at about the same
    // height. The letter starts there (`lead`): a run goes from that place
    // to the first part, under the letter. And the letter ends at the end
    // of its tail, where the next letter starts.
    // A letter with joins (lettering from shapes, ADR 0207) has no tail:
    // the joins go to the next letter (block letters whose boxes touch
    // have strokes after the start of the next letter).
    let tail = r
        .pieces
        .iter()
        .filter(|_| joins.lead.is_none() && joins.target.is_none())
        .filter_map(|p| p.ends)
        .flat_map(|(a, b)| [a, b])
        .max_by(|a, b| a.x.total_cmp(&b.x))
        // A letter goes on into the next letter if a stroke of it ends at
        // the end of its place in the line, or after it (P21: not 0.03 of
        // the capital height before it: the end of a column reaches the
        // corner of its stroke now, and the feet of an "A" at the edge of
        // its place were taken as a tail).
        .filter(|p| p.x >= letter.advance_mm);
    let lead = tail.and_then(|p| r.nearest_covered(Point::new(p.x - letter.advance_mm, p.y), all));
    // The joins with the letters before and after. The lead is a place in
    // a part, so a run can start there.
    let join_lead = joins.lead.and_then(|p| r.nearest_covered_if(p, all, true));
    let target = joins.target.is_some();
    // The columns that sew as runs along their middle lines end at the
    // middles of their end edges.
    let thin_parts: u64 = if target && joins.thin > 0.0 {
        letter
            .parts
            .iter()
            .take(64)
            .enumerate()
            .fold(0, |mask, (i, p)| match p {
                ObjectKind::Satin { geometry, params }
                    if params.pattern.is_satin()
                        && crate::glyph::middle_width(geometry).is_some_and(|w| w < joins.thin) =>
                {
                    mask | 1 << i
                }
                _ => mask,
            })
    } else {
        0
    };
    let reaches = |m: Mode, e: Edge| {
        if thin_parts & (1 << m.0) != 0 {
            let c = e.0.midpoint(e.1);
            joins.reaches((c, c))
        } else {
            joins.reaches(e)
        }
    };
    let lead = lead.or(join_lead);
    // The run from the lead of the join to the start of the mode: a trim
    // if no part hides the way.
    let lead_link = |r: &Router, m: Mode| join_lead.map(|q| r.link((q, q), r.start_edge(m, q), all));
    let (order, trims, on_top): (Vec<usize>, usize, usize) = if n > MAX_PARTS {
        // Too many parts for the search of all orders.
        r.beam(&modes, all, lead.unwrap_or(entry))
    } else {
        let size = 1usize << n;
        // best[mask][mode] = (trims, columns on top, travel, the mode
        // before, the start point)
        type Step = (u32, u32, f64, usize, Point);
        let mut best: Vec<Vec<Option<Step>>> = vec![vec![None; modes.len()]; size];
        for (j, m) in modes.iter().enumerate() {
            let start = r.start(*m, lead.unwrap_or(entry));
            // With a lead, the run from it to the first part is travel.
            // The lead of a join counts a trim where no part hides the run.
            let (trim, cost) = match (lead_link(&r, *m), lead) {
                (Some(link), _) => (u32::from(link.trim), link.length),
                (None, Some(p)) => (0, p.distance(start)),
                (None, None) => (0, FLOW * (start.x - entry.x)),
            };
            best[1 << m.0][j] = Some((trim, 0, cost + r.pen(*m), usize::MAX, start));
        }
        for mask in 1..size {
            for i in 0..modes.len() {
                let Some((t0, l0, d0, _, s0)) = best[mask][i] else {
                    continue;
                };
                if mask & (1 << modes[i].0) == 0 {
                    continue;
                }
                let from = r.end(modes[i], s0);
                let from_edge = r.end_edge(modes[i], s0);
                let unsewn = all & !(mask as u64);
                for (j, m) in modes.iter().enumerate() {
                    if mask & (1 << m.0) != 0 {
                        continue;
                    }
                    // A part with no ends starts where the needle is: that
                    // place comes from the parts that are sewn (`unsewn`) and
                    // from the part (`i`), so they are the key of the link.
                    let link = r.link_of(i, from_edge, *m, unsewn);
                    let cost = (
                        t0 + u32::from(link.trim),
                        l0 + r.on_top(m.0, mask as u64),
                        d0 + link.length + r.pen(*m),
                    );
                    let next = mask | (1 << m.0);
                    let better = best[next][j].is_none_or(|b| {
                        (cost.0, cost.1) < (b.0, b.1) || ((cost.0, cost.1) == (b.0, b.1) && cost.2 < b.2 - 1e-9)
                    });
                    if better {
                        best[next][j] = Some((cost.0, cost.1, cost.2, i, r.start(*m, from)));
                    }
                }
            }
        }
        // A route that ends on the right is better (the next letter is there).
        // A letter with a tail ends at the end of its tail if it can.
        let flow = |j: usize| {
            best[size - 1][j].map_or(0.0, |(_, _, _, _, s)| {
                let end = r.end(modes[j], s);
                match tail {
                    Some(t) => TAIL_END * end.distance(t),
                    None => -FLOW * end.x,
                }
            })
        };
        // A route that does not end near the target of the join has a trim
        // there.
        let miss = |j: usize| {
            u32::from(
                target && best[size - 1][j].is_some_and(|(_, _, _, _, s)| !reaches(modes[j], r.end_edge(modes[j], s))),
            )
        };
        let Some(mut j) = (0..modes.len())
            .filter(|&j| best[size - 1][j].is_some())
            .min_by(|&a, &b| {
                let (ta, la, da, ..) = best[size - 1][a].unwrap_or((u32::MAX, u32::MAX, 0.0, 0, entry));
                let (tb, lb, db, ..) = best[size - 1][b].unwrap_or((u32::MAX, u32::MAX, 0.0, 0, entry));
                // A join is not made with a trim in the letter: as many
                // trims, and the letter keeps its own route.
                (ta.saturating_add(miss(a)))
                    .cmp(&tb.saturating_add(miss(b)))
                    .then(ta.cmp(&tb))
                    .then(la.cmp(&lb))
                    .then((da + flow(a)).total_cmp(&(db + flow(b))))
            })
        else {
            return keep(n - 1);
        };
        let trims = best[size - 1][j].map_or(0, |b| b.0 as usize);
        let on_top = best[size - 1][j].map_or(0, |b| b.1 as usize);
        let mut order: Vec<usize> = Vec::with_capacity(n);
        let mut mask = size - 1;
        loop {
            order.push(j);
            let Some((_, _, _, prev, _)) = best[mask][j] else { break };
            mask &= !(1 << modes[j].0);
            if prev == usize::MAX {
                break;
            }
            j = prev;
        }
        order.reverse();
        // The trim at the lead of the join is not a trim of the letter.
        let lead_trim = order
            .first()
            .and_then(|&k| lead_link(&r, modes[k]))
            .is_some_and(|l| l.trim);
        (order, trims.saturating_sub(usize::from(lead_trim)), on_top)
    };
    let lead_apart = order
        .first()
        .and_then(|&k| lead_link(&r, modes[k]))
        .is_some_and(|l| l.trim);
    // The parts in the order of the route, with the runs between them.
    let tuned = letter.tuning.len() == n;
    let mut parts = Vec::new();
    let mut tuning = Vec::new();
    let mut runs = 0;
    let mut sewn: u64 = 0;
    let mut needle: Option<(Point, Edge)> = lead.map(|p| (p, (p, p)));
    // A link of the route that is a trim tries a run along the edges of
    // the sewn parts too (`LetterJoins::sewn_edge`).
    let mut kept = 0;
    for &j in &order {
        let m = modes[j];
        let start = r.start(m, needle.map_or(entry, |n| n.0));
        let link = needle.map(|(from, edge)| {
            let to = r.start_edge(m, from);
            let unsewn = all & !sewn;
            let link = r.link(edge, to, unsewn);
            if !link.trim || joins.sewn_edge <= 0.0 {
                return link;
            }
            r.sewn_edge.set(joins.sewn_edge);
            let along = r.link(edge, to, unsewn);
            r.sewn_edge.set(0.0);
            if along.trim {
                link
            } else {
                kept += 1;
                along
            }
        });
        if let Some(run) = link.and_then(|l| l.run) {
            let mut path = Path::new().move_to(run[0]);
            for p in &run[1..] {
                path = path.line_to(*p);
            }
            parts.push(ObjectKind::Running {
                path,
                params: run_params(),
            });
            tuning.push(PartTuning::default());
            runs += 1;
        }
        let mut part = letter.parts[m.0].clone();
        if m.1 {
            emb_model::editing::reverse_kind(&mut part);
        }
        parts.push(part);
        tuning.push(if tuned {
            letter.tuning[m.0].clone()
        } else {
            PartTuning::default()
        });
        sewn |= 1 << m.0;
        needle = Some((r.end(m, start), r.end_edge(m, start)));
    }
    if tuning.iter().all(PartTuning::is_empty) {
        tuning.clear();
    }
    let target_apart = target
        && order
            .last()
            .zip(needle)
            .is_none_or(|(&j, (_, e))| !reaches(modes[j], e));
    (
        EmbLetter {
            advance_mm: letter.advance_mm,
            parts,
            fixed: true,
            tuning,
            fill_parts: letter.fill_parts.clone(),
        },
        Routed {
            trims: trims.saturating_sub(kept),
            runs,
            splits: 0,
            on_top,
            apart: [lead_apart, target_apart],
        },
    )
}

/// The two halves of a seam go this far past it (a part of the capital
/// height), so the seam has no gap.
const SEAM_OVERLAP: f64 = 0.01;
/// A column is cut only this far from its ends, as a factor of its width.
const SPLIT_FROM_END: f64 = 0.9;
/// At most this many cuts in one letter.
const MAX_SPLITS: usize = 2;

/// The places where a column of `letter` can be cut: (part, point). A
/// column can be cut where another part lies on it, away from its ends: a
/// junction (the bar of "H" on its stem) or a crossing ("X").
fn split_places(letter: &EmbLetter, cap: f64) -> Vec<(usize, Point)> {
    let Some(r) = Router::new(&letter.parts, cap, None) else {
        return Vec::new();
    };
    let ends = end_joints(&letter.parts);
    let mut out = Vec::new();
    for (i, x) in r.pieces.iter().enumerate() {
        let (Some((start, end)), true) = (x.ends, matches!(letter.parts[i], ObjectKind::Satin { .. })) else {
            continue;
        };
        for (j, y) in r.pieces.iter().enumerate() {
            if i == j {
                continue;
            }
            // The middle of the cells that the two parts share.
            let (mut n, mut sx, mut sy) = (0usize, 0.0, 0.0);
            for (idx, _) in x.mask.iter().zip(&y.mask).enumerate().filter(|(_, (a, b))| **a && **b) {
                let c = r.grid.center_of(idx);
                n += 1;
                sx += c.x;
                sy += c.y;
            }
            if n < 4 {
                continue;
            }
            let c = Point::new(sx / n as f64, sy / n as f64);
            let away = SPLIT_FROM_END * 2.0 * x.half;
            if c.distance(start) > away && c.distance(end) > away {
                out.push((i, c));
            }
        }
        // A column with each end in another column (a stem between two
        // serifs): cut in its middle, each half sews before the column that
        // its end lies in, with no trim (P21 Milestone 5).
        let [at_start, at_end] = ends[i];
        if at_start != 0
            && at_end != 0
            && at_start != at_end
            && start.distance(end) > 2.0 * SPLIT_FROM_END * 2.0 * x.half
        {
            out.push((i, start.midpoint(end)));
        }
    }
    out
}

/// `letter` with the column `part` cut at `at`. Not a closed column (a
/// ring): the cut lost the part where the ring closes, and the bowl of a
/// "g" had a gap (P21 Milestone 9).
fn with_split(letter: &EmbLetter, part: usize, at: Point, cap: f64) -> Option<EmbLetter> {
    let ObjectKind::Satin { geometry, params } = &letter.parts[part] else {
        return None;
    };
    if geometry.rail_a.is_closed() || geometry.rail_b.is_closed() {
        return None;
    }
    let (first, second) = crate::quality::cut_column(geometry, at, SEAM_OVERLAP * cap)?;
    let mut out = letter.clone();
    let half = |geometry: SatinGeometry| ObjectKind::Satin {
        geometry,
        params: params.clone(),
    };
    out.parts.splice(part..=part, [half(first), half(second)]);
    if out.tuning.len() == letter.parts.len() {
        let t = out.tuning[part].clone();
        out.tuning.insert(part, t);
    }
    Some(out)
}

/// The routes ([`route_in`]) of `letters`, in their order, on at most
/// `threads` threads: this thread and the threads that it can start. A
/// route that stops with a fault is `None`.
fn routes_of(
    letters: &[EmbLetter],
    cap: f64,
    outline: Option<&[Vec<Point>]>,
    threads: usize,
    joins: &LetterJoins,
) -> Vec<Option<(EmbLetter, Routed)>> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let one = |letter: &EmbLetter| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            route_in_joined(letter, cap, outline, joins)
        }))
        .ok()
    };
    let threads = threads.min(letters.len());
    if threads <= 1 {
        return letters.iter().map(one).collect();
    }
    // Each thread takes the next letter that no thread has taken.
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(letter) = letters.get(i) else { break };
            done.push((i, one(letter)));
        }
        done
    };
    let mut out: Vec<Option<(EmbLetter, Routed)>> = vec![None; letters.len()];
    std::thread::scope(|scope| {
        let others: Vec<_> = (1..threads)
            .filter_map(|_| std::thread::Builder::new().spawn_scoped(scope, work).ok())
            .collect();
        for (i, r) in work() {
            out[i] = r;
        }
        for job in others {
            for (i, r) in job.join().unwrap_or_default() {
                out[i] = r;
            }
        }
    });
    out
}

/// [`route`], and with cuts: if the letter still has trims or columns
/// that end on top of others, a column is cut at a junction or a crossing
/// (the stem of "H" at its bar: each half sews to the bar), or in its
/// middle if each end lies in another column, where that gives fewer trims,
/// or as many trims and fewer columns on top. At most [`MAX_SPLITS`] cuts.
pub fn route_with_splits(letter: &EmbLetter, cap_mm: f64) -> (EmbLetter, Routed) {
    route_with_splits_in(letter, cap_mm, None)
}

/// [`route_with_splits_in`] for a letter of a script that goes from right
/// to left (`rtl`: Arabic, Hebrew): the route of its mirror image, mirrored
/// back. So the letter starts on its right and ends on its left, where the
/// next letter is, and its tail is on its left (P21 Milestone 5: the
/// letters of Arabic text were routed as if they went from left to right,
/// and the needle went from the end of a letter back to the far side of the
/// next one with long stitches and no trim).
pub fn route_with_splits_dir(
    letter: &EmbLetter,
    cap_mm: f64,
    outline: Option<&[Vec<Point>]>,
    rtl: bool,
    threads: usize,
) -> (EmbLetter, Routed) {
    if !rtl {
        return route_with_splits_on(letter, cap_mm, outline, threads);
    }
    let mirror = Transform::scale(-1.0, 1.0).then(Transform::translate(letter.advance_mm, 0.0));
    let mut mirrored = letter.clone();
    for p in &mut mirrored.parts {
        p.transform(&mirror);
    }
    let rings: Option<Vec<Vec<Point>>> =
        outline.map(|o| o.iter().map(|r| r.iter().map(|&p| mirror.apply(p)).collect()).collect());
    let (mut routed, found) = route_with_splits_on(&mirrored, cap_mm, rings.as_deref(), threads);
    for p in &mut routed.parts {
        p.transform(&mirror);
    }
    routed.fill_parts = letter.fill_parts.clone();
    (routed, found)
}

/// `true` for a character of a script that goes from right to left.
pub fn is_rtl(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

/// [`route_with_splits`] with the outline of the letter (see [`route_in`]).
pub fn route_with_splits_in(letter: &EmbLetter, cap_mm: f64, outline: Option<&[Vec<Point>]>) -> (EmbLetter, Routed) {
    route_with_splits_on(letter, cap_mm, outline, 1)
}

/// The number of threads for the cuts of one letter ([`route_with_splits_on`])
/// where nothing else routes at the same time (the route thread of a font
/// of the computer): the processors of the computer, at most 8.
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get()).min(8)
}

/// [`route_with_splits_in`], with the cuts of the letter tried on at most
/// `threads` threads at the same time (ADR 0161). The routes and the
/// choice are the same with each number of threads. The converter routes
/// the letters of a font on threads already, so it uses 1 here.
pub fn route_with_splits_on(
    letter: &EmbLetter,
    cap_mm: f64,
    outline: Option<&[Vec<Point>]>,
    threads: usize,
) -> (EmbLetter, Routed) {
    route_with_splits_joined(letter, cap_mm, outline, threads, &LetterJoins::default())
}

/// [`route_with_splits_on`] with the joins `joins` to the letters before
/// and after ([`route_in_joined`], ADR 0207): a cut is better if it gives
/// fewer trims and joins not made, or as many and fewer columns on top.
pub fn route_with_splits_joined(
    letter: &EmbLetter,
    cap_mm: f64,
    outline: Option<&[Vec<Point>]>,
    threads: usize,
    joins: &LetterJoins,
) -> (EmbLetter, Routed) {
    let mut source = letter.clone();
    let (mut best, mut found) = route_in_joined(&source, cap_mm, outline, joins);
    for _ in 0..MAX_SPLITS {
        if (found.breaks() == 0 && found.on_top == 0) || source.parts.len() >= MAX_PARTS {
            break;
        }
        let mut better: Option<(EmbLetter, EmbLetter, Routed)> = None;
        let cuts: Vec<EmbLetter> = split_places(&source, cap_mm)
            .into_iter()
            .filter_map(|(part, at)| with_split(&source, part, at, cap_mm))
            .collect();
        let routes = routes_of(&cuts, cap_mm, outline, threads, joins);
        for (cut, route) in cuts.into_iter().zip(routes) {
            // A cut whose route stopped with a fault is not used.
            let Some((routed, f)) = route else { continue };
            let now = better
                .as_ref()
                .map_or((found.breaks(), found.trims, found.on_top), |b| {
                    (b.2.breaks(), b.2.trims, b.2.on_top)
                });
            if (f.breaks(), f.trims, f.on_top) < now {
                better = Some((cut, routed, f));
            }
        }
        let Some((cut, routed, f)) = better else { break };
        source = cut;
        best = routed;
        found = Routed {
            splits: found.splits + 1,
            ..f
        };
    }
    (best, found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(from: (f64, f64), to: (f64, f64), width: f64) -> ObjectKind {
        ObjectKind::Satin {
            geometry: SatinGeometry::from_centerline(
                &Path::new()
                    .move_to(Point::new(from.0, from.1))
                    .line_to(Point::new(to.0, to.1)),
                width,
            ),
            params: Default::default(),
        }
    }

    #[test]
    fn a_ring_is_not_cut() {
        // A closed column (the bowl of a "g"): a cut lost the part where it
        // closes.
        let ring = |r: f64| {
            let mut p = Path::new().move_to(Point::new(r, 0.0));
            for k in 1..16 {
                let t = emb_geom::math::to_radians(22.5 * f64::from(k));
                p = p.line_to(Point::new(r * emb_geom::math::cos(t), r * emb_geom::math::sin(t)));
            }
            p.close()
        };
        let bowl = ObjectKind::Satin {
            geometry: SatinGeometry {
                rail_a: ring(5.0),
                rail_b: ring(3.0),
                rungs: Vec::new(),
            },
            params: Default::default(),
        };
        let l = letter(vec![bowl, column((4.0, 0.0), (12.0, 0.0), 2.0)]);
        assert!(with_split(&l, 0, Point::new(4.0, 0.0), 25.0).is_none());
    }

    fn letter(parts: Vec<ObjectKind>) -> EmbLetter {
        EmbLetter {
            advance_mm: 20.0,
            parts,
            fixed: false,
            tuning: Vec::new(),
            fill_parts: Vec::new(),
        }
    }

    fn runs(l: &EmbLetter) -> Vec<Vec<Point>> {
        l.parts
            .iter()
            .filter_map(|p| match p {
                ObjectKind::Running { path, .. } => Some(path.points().collect()),
                _ => None,
            })
            .collect()
    }

    /// The stem and the three arms of an "E", 25 mm high, columns 4 mm
    /// wide. The arms go into the stem.
    fn e() -> EmbLetter {
        letter(vec![
            column((2.0, 0.0), (2.0, -25.0), 4.0),
            column((3.0, -23.0), (15.0, -23.0), 4.0),
            column((3.0, -12.5), (13.0, -12.5), 4.0),
            column((3.0, -2.0), (15.0, -2.0), 4.0),
        ])
    }

    #[test]
    fn a_letter_of_many_parts_keeps_all_its_parts() {
        // The audit of P20: the route of a letter of 33 to 64 parts left
        // parts out (the sets of parts were the bits of a u32). A comb of
        // 40 teeth on a bar: 41 columns.
        let mut parts: Vec<ObjectKind> = (0..40)
            .map(|i| {
                let x = 1.0 + i as f64 * 1.5;
                column((x, -1.0), (x, -20.0), 0.8)
            })
            .collect();
        parts.push(column((0.0, -20.5), (61.0, -20.5), 1.5));
        let before = letter(parts);
        let (after, _) = route(&before, 25.0);
        let columns = after
            .parts
            .iter()
            .filter(|p| matches!(p, ObjectKind::Satin { .. }))
            .count();
        assert_eq!(columns, 41);
    }

    fn middle_x(part: &ObjectKind) -> Option<(f64, f64)> {
        let ObjectKind::Satin { geometry, .. } = part else {
            return None;
        };
        let a: Vec<Point> = geometry.rail_a.points().collect();
        let b: Vec<Point> = geometry.rail_b.points().collect();
        Some((a[0].midpoint(b[0]).x, a[a.len() - 1].midpoint(b[b.len() - 1]).x))
    }

    #[test]
    fn the_arms_of_an_e_sew_before_the_stem_that_covers_their_ends() {
        // P21 Milestone 5: an arm ends in the stem, so the arm sews first,
        // with no trim (the travel goes under the stem and the next arm).
        let (after, found) = route(&e(), 25.0);
        assert_eq!((found.trims, found.on_top), (0, 0), "{found:?}");
        let columns: Vec<(f64, f64)> = after.parts.iter().filter_map(middle_x).collect();
        let last = columns[columns.len() - 1];
        assert!(
            (last.0 - 2.0).abs() < 1e-6 && (last.1 - 2.0).abs() < 1e-6,
            "{columns:?}"
        );
    }

    /// ADR 0207: with a target (the outline of the next letter, to the
    /// right of the "E"), the route ends at the right end of an arm, with
    /// one column end on top of the stem, and makes the join; with a lead
    /// (the end of the letter before, near the top arm), the letter starts
    /// there with no trim.
    #[test]
    fn a_letter_with_joins_ends_and_starts_near_its_neighbours() {
        let next = vec![vec![
            Point::new(16.0, -25.0),
            Point::new(20.0, -25.0),
            Point::new(20.0, 0.0),
            Point::new(16.0, 0.0),
        ]];
        let target = LetterJoins {
            lead: None,
            target: Some((next, 1.5)),
            ..Default::default()
        };
        let (after, found) = route_in_joined(&e(), 25.0, None, &target);
        assert_eq!(found.apart, [false, false], "{found:?}");
        assert_eq!((found.trims, found.on_top), (0, 1), "{found:?}");
        let last = after.parts.iter().filter_map(middle_x).next_back().unwrap();
        assert!(last.1 > 14.0, "{last:?}");
        // With no join, the stem sews last (the end on the left).
        let (_, alone) = route_in(&e(), 25.0, None);
        assert_eq!(alone.on_top, 0);
        let lead = LetterJoins {
            lead: Some(Point::new(14.5, -23.0)),
            ..Default::default()
        };
        let (after, found) = route_in_joined(&e(), 25.0, None, &lead);
        assert_eq!(found.apart, [false, false], "{found:?}");
        assert_eq!(found.trims, 0, "{found:?}");
        let first = match &after.parts[0] {
            ObjectKind::Running { path, .. } => path.points().next(),
            ObjectKind::Satin { geometry, .. } => geometry
                .rail_a
                .points()
                .next()
                .zip(geometry.rail_b.points().next())
                .map(|(a, b)| a.midpoint(b)),
            _ => None,
        }
        .unwrap();
        assert!(first.distance(Point::new(14.5, -23.0)) < 1.5, "{first:?}");
    }

    #[test]
    fn a_letter_from_right_to_left_ends_on_its_left() {
        let two = letter(vec![
            column((3.0, -2.0), (3.0, -20.0), 3.0),
            column((17.0, -2.0), (17.0, -20.0), 3.0),
        ]);
        let end_x = |l: &EmbLetter| l.parts.iter().filter_map(middle_x).next_back().map(|x| x.1);
        let (ltr, _) = route_with_splits_dir(&two, 25.0, None, false, 1);
        let (rtl, _) = route_with_splits_dir(&two, 25.0, None, true, 1);
        assert!(end_x(&ltr).is_some_and(|x| x > 10.0), "{:?}", end_x(&ltr));
        assert!(end_x(&rtl).is_some_and(|x| x < 10.0), "{:?}", end_x(&rtl));
    }

    #[test]
    fn a_run_stays_in_the_outline_of_the_letter() {
        // Two bars and a wide column over the opening between them (a fan
        // out of the outline): with the outline known, no run goes under it.
        let parts = vec![
            column((10.0, -2.0), (6.0, -2.0), 2.0),
            column((6.0, -12.0), (10.0, -12.0), 2.0),
            column((5.5, -1.5), (5.5, -12.5), 6.0),
        ];
        let bars: Vec<Vec<Point>> = [-2.0, -12.0]
            .iter()
            .map(|&y| {
                vec![
                    Point::new(0.0, y - 1.2),
                    Point::new(11.0, y - 1.2),
                    Point::new(11.0, y + 1.2),
                    Point::new(0.0, y + 1.2),
                ]
            })
            .collect();
        let edges = |k: usize| part_edges(&parts[k]).expect("a column");
        let (from, to) = (edges(0).1, edges(1).0);
        let unsewn = 0b110;
        let free = Router::new(&parts, 25.0, None).expect("a router");
        let kept = Router::new(&parts, 25.0, Some(&bars)).expect("a router");
        assert!(!free.link(from, to, unsewn).trim);
        assert!(kept.link(from, to, unsewn).trim);
    }

    #[test]
    fn an_e_sews_with_no_trim() {
        let before = e();
        let (after, found) = route(&before, 25.0);
        assert_eq!(found.trims, 0, "{found:?}");
        assert!(after.fixed);
        assert!(found.runs >= 1 && runs(&after).len() == found.runs);
        // All four columns are there, each one time.
        let columns: Vec<&ObjectKind> = after
            .parts
            .iter()
            .filter(|p| matches!(p, ObjectKind::Satin { .. }))
            .collect();
        assert_eq!(columns.len(), 4);
        // Each run is under columns that sew after it, away from their
        // edges: each point of it is in such a column.
        let area = |k: &ObjectKind, p: Point| {
            let (fill, _) = area_of(k);
            fill.iter().any(|r| emb_geom::region::ring_contains(r, p))
        };
        for (i, part) in after.parts.iter().enumerate() {
            let ObjectKind::Running { path, params } = part else {
                continue;
            };
            assert_eq!(params.stitch_length_mm, RUN_STITCH_MM);
            let pts: Vec<Point> = path.points().collect();
            for w in pts.windows(2) {
                for k in 1..10 {
                    let p = w[0].lerp(w[1], f64::from(k) / 10.0);
                    assert!(
                        after.parts[i + 1..].iter().any(|later| area(later, p)),
                        "the run point {p:?} is not under a later column"
                    );
                }
            }
            // The run starts on the end of the part before it, and ends on
            // the start of the next part.
            let on = |e: Edge, p: Point| {
                let ab = e.1 - e.0;
                let t = ((p - e.0).dot(ab) / ab.length_sq().max(1e-12)).clamp(0.0, 1.0);
                (e.0 + ab * t).distance(p) < 1e-6
            };
            let before_end = part_edges(&after.parts[i - 1]).unwrap().1;
            let next_start = part_edges(&after.parts[i + 1]).unwrap().0;
            assert!(on(before_end, pts[0]) && on(next_start, pts[pts.len() - 1]));
        }
        // The same letter gives the same route.
        assert_eq!(route(&before, 25.0).0, after);
    }

    #[test]
    fn a_column_is_cut_at_a_junction_if_that_saves_a_trim() {
        // An "H": with whole stems, the bar starts on a stem that is sewn.
        let h = letter(vec![
            column((2.0, 0.0), (2.0, -25.0), 4.0),
            column((3.0, -12.5), (15.0, -12.5), 4.0),
            column((16.0, 0.0), (16.0, -25.0), 4.0),
        ]);
        assert_eq!(route(&h, 25.0).1.trims, 1);
        let (after, found) = route_with_splits(&h, 25.0);
        assert_eq!((found.trims, found.splits), (0, 1), "{found:?}");
        let columns = |l: &EmbLetter| l.parts.iter().filter(|p| matches!(p, ObjectKind::Satin { .. })).count();
        assert_eq!(columns(&after), 4, "a stem is two columns");
        assert!(after.fixed);
        // The two halves of the stem cover the stem.
        let area: f64 = after
            .parts
            .iter()
            .filter_map(|p| p.control_bbox())
            .filter(|b| b.center().x < 5.0 && b.width() < 5.0)
            .map(|b| b.height())
            .sum();
        assert!(area >= 25.0, "{area}");
        // An "X": one stroke is cut where the other one crosses it.
        let x = letter(vec![
            column((0.0, 0.0), (16.0, -25.0), 4.0),
            column((16.0, 0.0), (0.0, -25.0), 4.0),
        ]);
        assert_eq!(route(&x, 25.0).1.trims, 1);
        let (after, found) = route_with_splits(&x, 25.0);
        assert_eq!((found.trims, found.splits), (0, 1), "{found:?}");
        assert_eq!(columns(&after), 3);
        // A letter with no trim has no cut.
        let (after, found) = route_with_splits(&e(), 25.0);
        assert_eq!((found.trims, found.splits), (0, 0));
        assert_eq!(columns(&after), 4);
    }

    #[test]
    fn parts_that_do_not_touch_need_a_trim() {
        // An "i": the dot is away from the stem.
        let i = letter(vec![
            column((2.0, 0.0), (2.0, -17.0), 4.0),
            column((2.0, -21.0), (2.0, -25.0), 4.0),
        ]);
        let (after, found) = route(&i, 25.0);
        assert_eq!(
            found,
            Routed {
                trims: 1,
                ..Default::default()
            }
        );
        assert_eq!(after.parts.len(), 2);
        // One part that sews down: no change but the fixed order.
        let one = letter(vec![column((2.0, -25.0), (2.0, 0.0), 4.0)]);
        let (after, found) = route(&one, 25.0);
        assert_eq!(found, Routed::default());
        assert!(after.fixed && after.parts == one.parts);
        // One part that sews up: it sews down, as a pen makes the stroke.
        let up = letter(vec![column((2.0, 0.0), (2.0, -25.0), 4.0)]);
        let (after, _) = route(&up, 25.0);
        let (start, end) = part_ends(&after.parts[0]).unwrap();
        assert!(start.y < end.y, "{start:?} {end:?}");
        // One part from the right to the left: it sews to the right, where
        // the next letter is.
        let back = letter(vec![column((18.0, -2.0), (2.0, -2.0), 4.0)]);
        let (after, _) = route(&back, 25.0);
        let (start, end) = part_ends(&after.parts[0]).unwrap();
        assert!(start.x < end.x, "{start:?} {end:?}");
        // No parts.
        assert_eq!(route(&letter(Vec::new()), 25.0).1, Routed::default());
    }

    /// Two columns that are not sewn yet and touch end to end (the two
    /// sides of a bridge of the split): a run goes from one into the other
    /// (P21 Milestone 10). Each cell near the joint is near the edge of its
    /// column, so the run had no way and the letter got a trim.
    #[test]
    fn a_run_goes_across_two_columns_that_touch() {
        // Columns 6 mm wide: a run keeps 0.3 mm from the edge of a column,
        // more than a cell of the grid.
        let parts = vec![
            column((3.0, 0.0), (3.0, -20.0), 6.0),
            column((6.0, -17.0), (16.0, -17.0), 6.0),
            column((16.0, -17.0), (26.0, -17.0), 6.0),
        ];
        let r = Router::new(&parts, 25.0, None).unwrap();
        let unsewn = 0b110;
        // From the top of the stem to the far end of the second bar.
        let from = r.end_edge((0, false), r.start((0, false), Point::ZERO));
        let to = r.start_edge((2, true), Point::ZERO);
        let link = r.link(from, to, unsewn);
        assert!(!link.trim, "a trim of {} mm", link.length);
        let run = link.run.expect("a run");
        assert!(run.iter().any(|p| p.x > 18.0), "{run:?}");
    }

    /// A "#" whose four columns go 6 mm past the crossings: the needle
    /// is at a free end after each column, with no part that is not sewn
    /// near it. Convert to Satin (ADR 0214): a run along the edge of the
    /// column sewn last goes to the next crossing.
    #[test]
    fn a_run_goes_along_the_edge_of_a_sewn_column_in_place_of_a_trim() {
        let hash = letter(vec![
            column((0.0, -8.0), (26.0, -8.0), 3.0),
            column((0.0, -18.0), (26.0, -18.0), 3.0),
            column((8.0, 0.0), (8.0, -26.0), 3.0),
            column((18.0, 0.0), (18.0, -26.0), 3.0),
        ]);
        let edges = LetterJoins {
            sewn_edge: 0.3,
            ..Default::default()
        };
        let (_, alone) = route_in(&hash, 25.0, None);
        assert_eq!(alone.trims, 3, "{alone:?}");
        let (after, along) = route_in_joined(&hash, 25.0, None, &edges);
        assert_eq!((along.trims, along.runs), (0, 4), "{along:?}");
        // Each point of a run is in a column that sews after it, or at
        // most 0.3 mm (and a cell of the grid) in from the edge of a
        // column sewn before it.
        let cell = 25.0 / CELLS;
        let mut sewn: Vec<(Point, Point)> = Vec::new();
        for part in &after.parts {
            match part {
                ObjectKind::Running { path, .. } => {
                    let pts: Vec<Point> = path.points().collect();
                    for w in pts.windows(2) {
                        for k in 0..=20 {
                            let p = w[0].lerp(w[1], f64::from(k) / 20.0);
                            let later = after
                                .parts
                                .iter()
                                .skip_while(|q| *q != part)
                                .filter_map(middle_line)
                                .any(|(a, b)| p.distance_to_segment(a, b) <= 1.5 + cell);
                            let at_edge = sewn
                                .iter()
                                .any(|&(a, b)| (p.distance_to_segment(a, b) - 1.5).abs() <= 0.3 + cell);
                            assert!(later || at_edge, "{p:?} of {pts:?}");
                        }
                    }
                }
                _ => sewn.extend(middle_line(part)),
            }
        }
        // With no edge runs, the same route as before.
        let none = route_in_joined(&hash, 25.0, None, &LetterJoins::default());
        assert_eq!(none, route_in(&hash, 25.0, None));
    }

    /// The middle line of a straight test column (not of a run).
    fn middle_line(part: &ObjectKind) -> Option<(Point, Point)> {
        matches!(part, ObjectKind::Satin { .. })
            .then(|| part_ends(part))
            .flatten()
    }

    #[test]
    fn the_settings_of_the_parts_go_with_them() {
        let mut l = e();
        l.tuning = vec![PartTuning::default(); 4];
        l.tuning[2].pull_mm = 0.1;
        let (after, _) = route(&l, 25.0);
        assert_eq!(after.tuning.len(), after.parts.len());
        let middle = after
            .parts
            .iter()
            .position(|p| {
                p.control_bbox()
                    .is_some_and(|b| (b.center().y + 12.5).abs() < 0.1 && b.height() < 5.0)
            })
            .unwrap();
        assert_eq!(after.tuning[middle].pull_mm, 0.1);
        assert!(
            after
                .tuning
                .iter()
                .enumerate()
                .all(|(i, t)| i == middle || t.is_empty())
        );
    }

    /// The groups of the passable cells (ADR 0161) give each link of the
    /// search with no groups: the trim, the run and its length, for sets
    /// of parts that are not sewn, in letters of a font with their outline
    /// (a run stays in it).
    #[test]
    fn the_groups_give_the_links_of_the_search() {
        let source = crate::bundled::font("Lato", "Bold").unwrap();
        let chars: Vec<char> = "HkWMx".chars().collect();
        let f = crate::embfont::convert(&source, "Block Sans", "", emb_model::LetterStitch::Auto, &chars);
        let s = f.cap_height_mm / source.cap_height;
        let (mut trims, mut runs) = (0, 0);
        for c in chars {
            let parts = &f.letters[&c].parts;
            let outline: Vec<Vec<Point>> = source
                .contours(source.glyph(c).unwrap())
                .into_iter()
                .map(|r| r.into_iter().map(|p| Point::new(p.x * s, p.y * s)).collect())
                .collect();
            let r = Router::new(parts, f.cap_height_mm, Some(&outline)).unwrap();
            let modes = r.modes();
            let all: u64 = (1 << parts.len()) - 1;
            for unsewn in (1..=all).step_by(3) {
                for &a in &modes {
                    let from = r.end_edge(a, r.start(a, Point::ZERO));
                    for &b in modes.iter().filter(|b| unsewn & (1 << b.0) != 0 && b.0 != a.0) {
                        let to = r.start_edge(b, from.0.midpoint(from.1));
                        let fast = r.link_with(from, to, unsewn, true);
                        let full = r.link_with(from, to, unsewn, false);
                        assert_eq!(fast.trim, full.trim, "{c} {a:?} {b:?} {unsewn:b}");
                        assert_eq!(fast.run, full.run, "{c} {a:?} {b:?} {unsewn:b}");
                        assert_eq!(fast.length.to_bits(), full.length.to_bits());
                        trims += usize::from(fast.trim);
                        runs += usize::from(fast.run.is_some());
                    }
                }
            }
        }
        // Both kinds of link are in the test.
        assert!(trims > 0 && runs > 0, "{trims} trims, {runs} runs");
    }

    /// The links from one edge share one search (ADR 0179): each link is
    /// the link of a search of its own, when the shared search is new and
    /// when it went further for other links first.
    #[test]
    fn a_shared_search_gives_the_link_of_a_search_of_its_own() {
        let source = crate::bundled::font("Lato", "Bold").unwrap();
        let chars: Vec<char> = "HkWx".chars().collect();
        let f = crate::embfont::convert(&source, "Block Sans", "", emb_model::LetterStitch::Auto, &chars);
        let s = f.cap_height_mm / source.cap_height;
        let mut runs = 0;
        for c in chars {
            let parts = &f.letters[&c].parts;
            let outline: Vec<Vec<Point>> = source
                .contours(source.glyph(c).unwrap())
                .into_iter()
                .map(|r| r.into_iter().map(|p| Point::new(p.x * s, p.y * s)).collect())
                .collect();
            let shared = Router::new(parts, f.cap_height_mm, Some(&outline)).unwrap();
            let own = Router::new(parts, f.cap_height_mm, Some(&outline)).unwrap();
            let modes = shared.modes();
            let all: u64 = (1 << parts.len()) - 1;
            for unsewn in (1..=all).step_by(5) {
                for &a in &modes {
                    let from = shared.end_edge(a, shared.start(a, Point::ZERO));
                    let next: Vec<Mode> = modes
                        .iter()
                        .copied()
                        .filter(|b| unsewn & (1 << b.0) != 0 && b.0 != a.0)
                        .collect();
                    // The links in their order, then the other way round.
                    for b in next.iter().chain(next.iter().rev()) {
                        let to = shared.start_edge(*b, from.0.midpoint(from.1));
                        let one = shared.link_with(from, to, unsewn, true);
                        own.search.borrow_mut().from = None;
                        let alone = own.link_with(from, to, unsewn, true);
                        assert_eq!(one.trim, alone.trim, "{c} {a:?} {b:?} {unsewn:b}");
                        assert_eq!(one.run, alone.run, "{c} {a:?} {b:?} {unsewn:b}");
                        assert_eq!(one.length.to_bits(), alone.length.to_bits());
                        runs += usize::from(one.run.is_some());
                    }
                }
            }
        }
        assert!(runs > 0);
    }

    /// A start of a search can be a cell that is not passable: the search
    /// goes from it to its passable neighbours (ADR 0161).
    #[test]
    fn a_start_that_is_not_passable_reaches_through_its_neighbours() {
        let r = Router::new(&e().parts, 25.0, None).unwrap();
        let w = r.grid.w;
        let size = w * r.grid.h;
        assert!(w > 21 && r.grid.h > 4);
        // Passable cells from (2, 2) to (9, 2), and (20, 2); the others
        // are not passable.
        let mut mid = vec![-1.0; size];
        for i in (2..10).chain([20]) {
            mid[2 * w + i] = 0.5;
        }
        let map = || Passage {
            unsewn: 0,
            sewn_edge: false,
            set: 1,
            stamp: vec![1; size],
            mid: mid.clone(),
            group: vec![u32::MAX; size],
            groups: 0,
            reached: None,
        };
        let cells = |cells: &[usize]| -> Joins { cells.iter().map(|&c| (c, (0.0, Point::ZERO))).collect() };
        // The keys of the start edges.
        let (a, b) = ([1, 2, 1, 2], [20, 2, 20, 2]);
        // The start (1, 2) is not passable; its neighbour (2, 2) is.
        let start = cells(&[2 * w + 1]);
        assert!(r.reaches(&mut map(), a, &start, &cells(&[2 * w + 9])));
        assert!(!r.reaches(&mut map(), a, &start, &cells(&[2 * w + 20])));
        // A goal that is a start; a goal that is not passable.
        assert!(r.reaches(&mut map(), a, &start, &cells(&[2 * w + 1])));
        assert!(!r.reaches(&mut map(), a, &start, &cells(&[3 * w + 5])));
        // A goal in a group that an earlier link filled, not reached; the
        // groups of a start edge are kept for the next link from it.
        let mut p = map();
        assert!(!r.reaches(&mut p, b, &cells(&[2 * w + 20]), &cells(&[2 * w + 3])));
        assert!(!r.reaches(&mut p, a, &start, &cells(&[2 * w + 20])));
        assert!(r.reaches(&mut p, a, &start, &cells(&[2 * w + 5])));
        assert!(
            p.reached
                .as_ref()
                .is_some_and(|(key, groups)| *key == a && groups.len() == 1)
        );
        assert!(r.reaches(&mut p, b, &cells(&[2 * w + 20]), &cells(&[2 * w + 20])));
    }

    /// The cuts of a letter tried on threads give the route of one thread
    /// (ADR 0161).
    #[test]
    fn the_cuts_on_threads_give_the_route_of_one_thread() {
        let source = crate::bundled::font("Lato", "Bold").unwrap();
        let chars: Vec<char> = "HMk".chars().collect();
        let f = crate::embfont::convert(&source, "Block Sans", "", emb_model::LetterStitch::Auto, &chars);
        let mut splits = 0;
        for c in chars {
            let one = route_with_splits_on(&f.letters[&c], f.cap_height_mm, None, 1);
            let four = route_with_splits_on(&f.letters[&c], f.cap_height_mm, None, 4);
            assert_eq!(one, four, "{c}");
            splits += one.1.splits;
        }
        assert!(splits > 0, "no letter was cut");
    }

    #[test]
    fn a_letter_of_a_font_gets_fewer_trims() {
        let source = crate::bundled::font("Lato", "Bold").unwrap();
        let chars: Vec<char> = "EFHKTMW".chars().collect();
        let f = crate::embfont::convert(&source, "Block Sans", "", emb_model::LetterStitch::Auto, &chars);
        let mut trims = 0;
        for c in "EFHKTMW".chars() {
            let (after, found) = route(&f.letters[&c], f.cap_height_mm);
            assert!(after.fixed);
            trims += found.trims;
        }
        // The stitch engine alone needs 17 trims for these letters.
        assert!(trims <= 6, "{trims} trims");
    }

    #[test]
    fn the_links_from_two_parts_with_no_ends_are_apart() {
        let fill = |x: f64, y: f64| ObjectKind::Fill {
            outer: Path::rect(BBox::new(Point::new(x, y), Point::new(x + 2.0, y + 2.0))),
            holes: vec![],
            params: Default::default(),
        };
        // A dot at the start of a bar, and a dot far above. Best: the far dot,
        // the near dot, the bar (one trim).
        let l = letter(vec![
            fill(0.0, -2.0),
            fill(4.0, -20.0),
            column((2.2, -1.0), (20.0, -1.0), 2.0),
        ]);
        let (after, found) = route(&l, 25.0);
        assert_eq!(found.trims, 1);
        let first = after.parts[0].control_bbox().unwrap();
        // Now the near dot is first: near dot, far dot, bar has two trims.
        assert!(first.max.y < -10.0, "{first:?}");
    }
}
