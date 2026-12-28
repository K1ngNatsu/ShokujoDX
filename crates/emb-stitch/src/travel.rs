//! Travel inside a filled shape, and a needle path that is built from
//! stitched pieces and travel.
//!
//! Not a port. Travel is the shortest path inside the shape: a straight
//! line if the shape contains it, else a path through the corners of the
//! shape moved inward by [`TRAVEL_INSET_MM`] (a visibility graph with A*
//! search). In a fill, travel goes along the rows where it can: a step
//! across the rows costs more, and the search can follow the rows to the
//! edge (ADR 0166). Fill and satin objects sew all their parts as one needle path,
//! and use travel to go from one part to the next. If no path inside the
//! shape exists (two separate areas), the needle path ends and a new one
//! starts. The stitch plan then connects them with a travel stitch or a trim.

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use emb_geom::region::{self, Join, Region};
use emb_geom::{Point, Polyline};

use crate::object::Run;
use crate::running;

/// Travel goes this far inside the edge of the shape.
pub const TRAVEL_INSET_MM: f64 = emb_model::FillParams::TRAVEL_MARGIN_MM;
/// The largest margin of the travel, mm.
pub const MAX_MARGIN_MM: f64 = 10.0;
/// The corners of the inset shape are simplified to this tolerance.
const SIMPLIFY_MM: f64 = 0.1;
/// Points nearer than this are the same point.
const EPS: f64 = 1e-7;

/// A filled shape as normalized regions: outer rings with holes.
#[derive(Debug, Clone, Default)]
pub struct Shape {
    pub regions: Vec<Region>,
}

impl Shape {
    /// Makes a shape from outer rings and holes. Overlaps and self
    /// intersections are resolved; holes are removed from all outer rings.
    pub fn new(outers: &[Polyline], holes: &[Polyline]) -> Shape {
        let ring = |p: &Polyline| Region::new(p.points.clone(), Vec::new());
        let outer: Vec<Region> = outers.iter().filter(|p| p.points.len() >= 3).map(ring).collect();
        let holes: Vec<Region> = holes.iter().filter(|p| p.points.len() >= 3).map(ring).collect();
        // An outer ring inside a hole is an island (one fill object with
        // several shapes, as Join and the shaping commands make): it stays.
        let in_hole = |o: &Region| {
            let area = o.area();
            o.outer.first().is_some_and(|p| {
                holes
                    .iter()
                    .any(|h| h.area() > area && region::ring_contains(&h.outer, *p))
            })
        };
        let (islands, outer): (Vec<Region>, Vec<Region>) = outer.into_iter().partition(in_hole);
        // The holes inside an island are its own holes.
        let (island_holes, holes): (Vec<Region>, Vec<Region>) = holes.into_iter().partition(|h| {
            h.outer
                .first()
                .is_some_and(|p| islands.iter().any(|i| region::ring_contains(&i.outer, *p)))
        });
        let mut regions = region::union(&outer, &[]);
        if !holes.is_empty() {
            regions = region::difference(&regions, &region::union(&holes, &[]));
        }
        if !islands.is_empty() {
            // An island is in a hole of the other areas, so it does not
            // overlap them: it is added as it is (a union would lose its holes).
            let mut own = region::union(&islands, &[]);
            if !island_holes.is_empty() {
                own = region::difference(&own, &region::union(&island_holes, &[]));
            }
            regions.extend(own);
        }
        regions.retain(|r| r.area() > 1e-6);
        Shape { regions }
    }

    /// All rings: outer rings and holes.
    pub fn rings(&self) -> impl Iterator<Item = &Vec<Point>> {
        self.regions
            .iter()
            .flat_map(|r| std::iter::once(&r.outer).chain(r.holes.iter()))
    }

    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }

    /// The shape with its edge moved inward by `d` mm (outward if `d` is negative).
    pub fn inset(&self, d: f64) -> Shape {
        let mut regions = region::offset(&self.regions, -d, Join::Miter);
        regions.retain(|r| r.area() > 1e-6);
        Shape { regions }
    }
}

/// The edges of the shape in a grid of cells, so a test of a line looks
/// only at the edges near it. An edge is in each cell that its box touches.
#[derive(Debug, Clone, Default)]
struct EdgeGrid {
    min: Point,
    cell: f64,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<u32>>,
}

/// The grid has at most this many cells on a side.
const MAX_CELLS: usize = 256;

impl EdgeGrid {
    fn new(edges: &[(Point, Point)]) -> EdgeGrid {
        let pts = edges.iter().flat_map(|&(a, b)| [a, b]);
        let Some(b) = emb_geom::BBox::from_points(pts) else {
            return EdgeGrid::default();
        };
        let (w, h) = (b.width().max(1e-6), b.height().max(1e-6));
        // About one cell for each edge.
        let cell = ((w * h) / edges.len().max(1) as f64)
            .sqrt()
            .max(w.max(h) / MAX_CELLS as f64)
            .max(1e-3);
        let nx = ((w / cell).ceil() as usize).clamp(1, MAX_CELLS);
        let ny = ((h / cell).ceil() as usize).clamp(1, MAX_CELLS);
        let mut g = EdgeGrid {
            min: b.min,
            cell,
            nx,
            ny,
            cells: vec![Vec::new(); nx * ny],
        };
        for (i, &(p, q)) in edges.iter().enumerate() {
            let (x0, y0) = g.at(Point::new(p.x.min(q.x) - 1e-6, p.y.min(q.y) - 1e-6));
            let (x1, y1) = g.at(Point::new(p.x.max(q.x) + 1e-6, p.y.max(q.y) + 1e-6));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    g.cells[y * nx + x].push(i as u32);
                }
            }
        }
        g
    }

    /// The cell of a point (clamped to the grid).
    fn at(&self, p: Point) -> (usize, usize) {
        let c = |v: f64, n: usize| ((v / self.cell).floor().max(0.0) as usize).min(n - 1);
        (c(p.x - self.min.x, self.nx), c(p.y - self.min.y, self.ny))
    }

    /// Calls `f` for each edge in the cells near the segment from `p` to
    /// `q` (each point of the segment is in one of these cells: samples
    /// every half cell, with the cells round each sample), each edge once,
    /// until `f` returns `true`. Returns `true` if it did.
    fn any_near(&self, p: Point, q: Point, marks: &mut Marks, mut f: impl FnMut(u32) -> bool) -> bool {
        if self.cells.is_empty() {
            return false;
        }
        marks.next(self.cells.len());
        let n = ((p.distance(q) / (self.cell * 0.5)).ceil() as usize).max(1);
        for k in 0..=n {
            let (cx, cy) = self.at(p.lerp(q, k as f64 / n as f64));
            for y in cy.saturating_sub(1)..=(cy + 1).min(self.ny - 1) {
                for x in cx.saturating_sub(1)..=(cx + 1).min(self.nx - 1) {
                    let c = y * self.nx + x;
                    if !marks.cell(c) {
                        continue;
                    }
                    for &e in &self.cells[c] {
                        if marks.edge(e as usize) && f(e) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}

/// Marks of the cells and edges that a test saw, by test number, so each
/// is looked at once.
#[derive(Debug, Clone, Default)]
struct Marks {
    test: u32,
    cells: Vec<u32>,
    edges: Vec<u32>,
}

impl Marks {
    fn next(&mut self, cells: usize) {
        self.test = self.test.wrapping_add(1);
        if self.test == 0 {
            self.cells.iter_mut().for_each(|m| *m = 0);
            self.edges.iter_mut().for_each(|m| *m = 0);
            self.test = 1;
        }
        if self.cells.len() < cells {
            self.cells.resize(cells, 0);
        }
    }

    /// Returns `true` the first time that this test sees cell `c`.
    fn cell(&mut self, c: usize) -> bool {
        let new = self.cells[c] != self.test;
        self.cells[c] = self.test;
        new
    }

    /// Returns `true` the first time that this test sees edge `e`.
    fn edge(&mut self, e: usize) -> bool {
        if self.edges.len() <= e {
            self.edges.resize(e + 1, 0);
        }
        let new = self.edges[e] != self.test;
        self.edges[e] = self.test;
        new
    }
}

/// Finds travel paths inside a shape.
#[derive(Debug, Clone)]
pub struct Travel {
    edges: Vec<(Point, Point)>,
    /// The edges in a grid, for fast tests.
    grid: EdgeGrid,
    rings: Vec<Vec<Point>>,
    /// The box of each ring: a point outside it is not inside the ring.
    ring_boxes: Vec<emb_geom::BBox>,
    /// The tests of `visible` between two nodes so far (a search tests the
    /// same pairs many times).
    seen: RefCell<HashMap<(u32, u32), bool>>,
    marks: RefCell<Marks>,
    /// Corners of the inset shape, ring by ring.
    nodes: Vec<Point>,
    /// For each node: the previous and the next node on its ring.
    ring_links: Vec<(usize, usize)>,
    /// The lanes of the last row direction (see [`Travel::lanes`]).
    lanes: RefCell<Option<(Point, Vec<Lane>)>>,
    /// Travel nearer than this to the edge lies in the turns of the rows, mm
    /// ([`EDGE_BAND_MM`]; with an own margin, only what is nearer to the edge
    /// than its travel).
    edge_band: f64,
    /// The work that the searches round sewn stitches can still do
    /// ([`Travel::limit_work`]).
    work: Cell<u64>,
    /// With a margin of its own: the travel with the standard margin.
    standard: Option<Box<Travel>>,
}

/// How much more a step across the inside of the shape costs than a step
/// along the edge, for [`Travel::edge_path`].
pub const INTERIOR_COST: f64 = 3.0;

/// In a fill, how much more a step across the inside of the shape at a
/// right angle to the rows costs than a step along the edge. A step along
/// the rows lies between two rows and costs as much as a step along the
/// edge; between the two, the cost goes with the sine of the angle to the
/// rows. Travel across the rows lies on top of rows that are sewn, or makes
/// a ridge under rows that are not.
pub const ACROSS_ROWS_COST: f64 = 6.0;

/// In a fill whose rows are curves (circular, guided, contour...), how much
/// more each mm of a step across the inside costs where it lies on rows
/// that are sewn (P22 Milestone 1): the travel goes round them, along the
/// edge or under rows that are not sewn yet. In a fill with straight rows
/// (tatami), the cost goes with the sine of the angle to the rows, from
/// [`CROSS_ROWS_DEG`]: a step nearer to the direction of the rows lies
/// between two rows (ADR 0210).
pub const OVER_SEWN_COST: f64 = 9.0;

/// In a fill with straight rows, a step at this angle to the rows or more
/// crosses them, degrees: on rows that are sewn, it shows (as
/// `shown_travel::CROSS_DEG`).
const CROSS_ROWS_DEG: f64 = 20.0;

/// Travel that would lie on rows that are sewn for more than this, away
/// from the edge, is not made: the needle path starts again at the next
/// part (the plan trims there, or makes a short travel stitch), mm.
pub const MAX_OVER_SEWN_MM: f64 = 2.0;
/// In a fill with straight rows, travel along the rows that crosses rows
/// that are sewn for at most this, away from the edge, stays as it is; a
/// way round them is looked for only where it crosses more (ADR 0210), mm.
const KEEP_OVER_SEWN_MM: f64 = 1.0;
/// Travel nearer than this to the edge lies in the turns of the rows, mm.
const EDGE_BAND_MM: f64 = 1.0;
/// Travel at an own margin is this near to the line at that margin, mm.
const ON_MARGIN_MM: f64 = 0.05;
/// Travel at an own margin that lies on sewn rows for this or more goes at
/// the standard margin, mm.
const OWN_OVER_SEWN_MM: f64 = 0.5;

/// The cells that the stitches sewn so far go through (see
/// [`Sewer::track_sewn`]).
#[derive(Debug, Clone)]
pub(crate) struct Sewn {
    origin: Point,
    nx: usize,
    ny: usize,
    cells: Vec<bool>,
}

impl Sewn {
    /// The size of a cell, mm.
    const CELL: f64 = 1.0;

    fn new(bbox: emb_geom::BBox) -> Sewn {
        let origin = bbox.min - Point::new(Sewn::CELL, Sewn::CELL);
        let nx = ((bbox.width() / Sewn::CELL).ceil() as usize + 3).min(4000);
        let ny = ((bbox.height() / Sewn::CELL).ceil() as usize + 3).min(4000);
        Sewn {
            origin,
            nx,
            ny,
            cells: vec![false; nx * ny],
        }
    }

    fn index(&self, p: Point) -> Option<usize> {
        let (x, y) = ((p.x - self.origin.x) / Sewn::CELL, (p.y - self.origin.y) / Sewn::CELL);
        (x >= 0.0 && y >= 0.0 && (x as usize) < self.nx && (y as usize) < self.ny)
            .then(|| y as usize * self.nx + x as usize)
    }

    /// The cell of `p` has sewn stitches.
    fn hit(&self, p: Point) -> bool {
        self.index(p).is_some_and(|i| self.cells[i])
    }

    /// Marks the cells of the stitch from `a` to `b`.
    fn mark(&mut self, a: Point, b: Point) {
        let n = (a.distance(b) / (Sewn::CELL / 2.0)).ceil() as usize;
        for k in 0..=n {
            if let Some(i) = self.index(a.lerp(b, k as f64 / n.max(1) as f64)) {
                self.cells[i] = true;
            }
        }
    }

    /// The length of `a`-`b` on cells with sewn stitches, mm.
    fn over(&self, a: Point, b: Point) -> f64 {
        let len = a.distance(b);
        let n = (len / (Sewn::CELL / 2.0)).ceil().max(1.0) as usize;
        let hits = (0..n)
            .filter(|&k| self.hit(a.lerp(b, (k as f64 + 0.5) / n as f64)))
            .count();
        len * hits as f64 / n as f64
    }
}

impl Travel {
    pub fn new(shape: &Shape) -> Travel {
        Travel::with_margin(shape, 0.0)
    }

    /// As [`Travel::new`], with the travel `margin` mm from the edge (0: the
    /// standard [`TRAVEL_INSET_MM`]). Where the shape is too narrow for the
    /// margin, the travel goes as with the standard one.
    pub fn with_margin(shape: &Shape, margin: f64) -> Travel {
        let own = margin > 0.0 && (margin - TRAVEL_INSET_MM).abs() > 1e-9;
        let margin = if own {
            margin.min(MAX_MARGIN_MM)
        } else {
            TRAVEL_INSET_MM
        };
        let rings: Vec<Vec<Point>> = shape.rings().cloned().collect();
        let mut edges = Vec::new();
        for r in &rings {
            for i in 0..r.len() {
                edges.push((r[i], r[(i + 1) % r.len()]));
            }
        }
        // Short mitres: at a sharp inner corner (a cusp, such as where two
        // scallops meet) a long mitre goes far into the shape, and the
        // travel went out to its point and back.
        let mut regions = region::offset(&shape.regions, -margin, Join::ShortMiter);
        regions.retain(|r| r.area() > 1e-6);
        let inset = Shape { regions };
        let source = if inset.is_empty() { shape } else { &inset };
        let mut nodes = Vec::new();
        let mut ring_links = Vec::new();
        for r in source.rings() {
            let ring = simplify_ring(r, SIMPLIFY_MM);
            let (base, n) = (nodes.len(), ring.len());
            for i in 0..n {
                ring_links.push((base + (i + n - 1) % n, base + (i + 1) % n));
            }
            nodes.extend(ring);
        }
        let ring_boxes = rings
            .iter()
            .map(|r| {
                emb_geom::BBox::from_points(r.iter().copied()).unwrap_or(emb_geom::BBox::new(Point::ZERO, Point::ZERO))
            })
            .collect();
        Travel {
            grid: EdgeGrid::new(&edges),
            edges,
            rings,
            ring_boxes,
            seen: RefCell::new(HashMap::new()),
            marks: RefCell::new(Marks::default()),
            nodes,
            ring_links,
            lanes: RefCell::new(None),
            work: Cell::new(u64::MAX),
            standard: own.then(|| Box::new(Travel::new(shape))),
            edge_band: if own {
                (margin - ON_MARGIN_MM).clamp(0.0, EDGE_BAND_MM)
            } else {
                EDGE_BAND_MM
            },
        }
    }

    /// From now on, the searches round sewn stitches do at most `work`
    /// steps (about 0.5 mm of a way that is looked at), then they find
    /// nothing ([`Travel::out_of_work`]). A count, not a time: the result is
    /// the same on each computer.
    pub(crate) fn limit_work(&self, work: u64) {
        self.work.set(work);
        if let Some(s) = &self.standard {
            s.limit_work(work);
        }
    }

    /// A search stopped at the limit of [`Travel::limit_work`].
    pub(crate) fn out_of_work(&self) -> bool {
        self.work.get() == 0 || self.standard.as_ref().is_some_and(|s| s.out_of_work())
    }

    /// Even-odd test against all rings.
    fn contains(&self, p: Point) -> bool {
        self.rings
            .iter()
            .zip(&self.ring_boxes)
            .filter(|(r, b)| {
                p.x >= b.min.x && p.x <= b.max.x && p.y >= b.min.y && p.y <= b.max.y && region::ring_contains(r, p)
            })
            .count()
            % 2
            == 1
    }

    fn on_edge(&self, p: Point) -> bool {
        self.grid.any_near(p, p, &mut self.marks.borrow_mut(), |i| {
            let (a, b) = self.edges[i as usize];
            p.distance_to_segment(a, b) < 1e-6
        })
    }

    /// The straight line from `p` to `q` stays inside the shape (it can touch the edge).
    pub fn visible(&self, p: Point, q: Point) -> bool {
        if p.distance(q) < EPS {
            return true;
        }
        let (lo, hi) = (
            Point::new(p.x.min(q.x), p.y.min(q.y)),
            Point::new(p.x.max(q.x), p.y.max(q.y)),
        );
        let apart = |a: Point, b: Point| {
            a.x.max(b.x) < lo.x || a.x.min(b.x) > hi.x || a.y.max(b.y) < lo.y || a.y.min(b.y) > hi.y
        };
        // The places where the line touches an edge (at a corner, or along
        // it): between two of them the line is inside or outside. A line
        // through a corner of the outline goes out of the shape with no
        // crossing (a fill of two rings that meet at a corner).
        let mut touches: Vec<f64> = Vec::new();
        let blocked = self.grid.any_near(p, q, &mut self.marks.borrow_mut(), |i| {
            let (a, b) = self.edges[i as usize];
            if apart(a, b) {
                return false;
            }
            if crosses(p, q, a, b) {
                return true;
            }
            touch_params(p, q, a, b, &mut touches);
            false
        });
        if blocked {
            return false;
        }
        touches.push(0.0);
        touches.push(1.0);
        touches.sort_by(f64::total_cmp);
        let len = p.distance(q);
        let inside = |m: Point| self.contains(m) || self.on_edge(m);
        let mut parts = touches.windows(2).filter(|w| (w[1] - w[0]) * len > EPS).peekable();
        if parts.peek().is_none() {
            return inside(p.midpoint(q));
        }
        parts.all(|w| inside(p.lerp(q, 0.5 * (w[0] + w[1]))))
    }

    /// The shortest path inside the shape from `a` to `b`, both included.
    /// `None` if `b` cannot be reached from `a` inside the shape.
    pub fn path(&self, a: Point, b: Point) -> Option<Vec<Point>> {
        if self.visible(a, b) {
            return Some(vec![a, b]);
        }
        self.search(a, b, 1.0, None, None)
    }

    /// A path inside the shape from `a` to `b` that goes along the edge
    /// where it can (a step across the inside costs [`INTERIOR_COST`] times
    /// its length). Travel along the edge is hidden better than travel across
    /// stitches that are already sewn.
    pub fn edge_path(&self, a: Point, b: Point) -> Option<Vec<Point>> {
        self.search(a, b, INTERIOR_COST, None, None)
    }

    /// As [`Travel::edge_path`], with a step across the inside costing
    /// more where it lies on stitches that are sewn ([`OVER_SEWN_COST`]).
    pub(crate) fn edge_path_sewn(&self, a: Point, b: Point, sewn: &Sewn) -> Option<Vec<Point>> {
        if self.visible(a, b) && sewn.over(a, b) == 0.0 {
            return Some(vec![a, b]);
        }
        self.search(a, b, INTERIOR_COST, None, Some(sewn))
    }

    /// As [`Travel::edge_path_rows`], with a step across the rows costing
    /// more where it lies on stitches that are sewn ([`OVER_SEWN_COST`],
    /// by the sine of its angle to the rows; ADR 0210).
    pub(crate) fn edge_path_rows_sewn(&self, a: Point, b: Point, rows: Point, sewn: &Sewn) -> Option<Vec<Point>> {
        self.search(a, b, INTERIOR_COST, Some(rows), Some(sewn))
    }

    /// The length of `path` that lies on the stitches of `sewn` and farther
    /// than its band (`edge_band`) from the edge, mm. With `rows` (a fill with
    /// straight rows), only the steps that cross the rows count
    /// ([`CROSS_ROWS_DEG`]): a step along them lies between two rows.
    pub(crate) fn over_sewn(&self, path: &[Point], sewn: &Sewn, rows: Option<Point>) -> f64 {
        let mut total = 0.0;
        for w in path.windows(2) {
            if rows.is_some_and(|d| crossing_sin(w[1] - w[0], d) == 0.0) {
                continue;
            }
            let n = (w[0].distance(w[1]) / (Sewn::CELL / 2.0)).ceil().max(1.0) as usize;
            let step = w[0].distance(w[1]) / n as f64;
            for k in 0..n {
                let m = w[0].lerp(w[1], (k as f64 + 0.5) / n as f64);
                if sewn.hit(m) && !self.near_edge(m, self.edge_band) {
                    total += step;
                }
            }
        }
        total
    }

    /// `p` is nearer than `d` to an edge of the shape.
    fn near_edge(&self, p: Point, d: f64) -> bool {
        let r = Point::new(d, d);
        self.grid.any_near(p - r, p + r, &mut self.marks.borrow_mut(), |i| {
            let (a, b) = self.edges[i as usize];
            p.distance_to_segment(a, b) < d
        })
    }

    /// As [`Travel::edge_path`], in a fill with rows in the direction
    /// `rows` (a unit vector): a step along the rows costs as much as a step
    /// along the edge, and the search can go from `a` and to `b` along the
    /// rows as far as the edge. Travel between the sections of a fill with a
    /// hole then goes along the line between two sections, not across the
    /// rows (on top of rows that are sewn, or as a ridge under rows that
    /// are not).
    pub fn edge_path_rows(&self, a: Point, b: Point, rows: Point) -> Option<Vec<Point>> {
        self.search(a, b, INTERIOR_COST, Some(rows), None)
    }

    /// Where the line from `p` in the direction `dir` meets the edge of the
    /// inset shape farthest from `p` while the line stays inside the shape,
    /// and the two nodes of that edge.
    fn row_end(&self, p: Point, dir: Point) -> Option<(Point, usize, usize)> {
        let far = self.grid.cell * (self.grid.nx + self.grid.ny) as f64 + 1.0;
        let q = p + dir * far;
        let mut hits: Vec<(f64, usize, usize)> = (0..self.nodes.len())
            .filter_map(|k| {
                let next = self.ring_links[k].1;
                Point::crossing(p, q, self.nodes[k], self.nodes[next]).map(|(t, _)| (t, k, next))
            })
            .filter(|(t, _, _)| *t * far > EPS)
            .collect();
        hits.sort_by(|x, y| y.0.total_cmp(&x.0));
        hits.into_iter()
            .map(|(t, k, next)| (p.lerp(q, t), k, next))
            .find(|(at, _, _)| self.visible(p, *at))
    }

    /// The lanes along the rows in the direction `dir`: from each node of
    /// the shape that is farthest across the rows on its part of the ring
    /// (the top and the bottom of a hole, where the sections of a fill
    /// split), the place where a line along the rows meets the edge, both
    /// ways, with the two nodes of that edge. Travel along a lane goes
    /// between two sections of the fill. Kept for the next searches.
    fn lanes(&self, dir: Point) -> Vec<Lane> {
        if let Some((d, l)) = &*self.lanes.borrow()
            && d.distance(dir) < EPS
        {
            return l.clone();
        }
        let across = |p: Point| dir.cross(p);
        let mut out = Vec::new();
        for (k, &(prev, next)) in self.ring_links.iter().enumerate() {
            let v = across(self.nodes[k]);
            let (a, b) = (v - across(self.nodes[prev]), v - across(self.nodes[next]));
            if !((a > EPS && b > EPS) || (a < -EPS && b < -EPS)) {
                continue;
            }
            for d in [dir, -dir] {
                if let Some((end, a, b)) = self.row_end(self.nodes[k], d) {
                    out.push(Lane {
                        start: self.nodes[k],
                        end,
                        edge: [a, b],
                    });
                }
            }
        }
        *self.lanes.borrow_mut() = Some((dir, out.clone()));
        out
    }

    /// `visible` between two points of a search; the result between two
    /// nodes of the shape is kept for the next searches (`nodes`: the
    /// number of points of the search that are nodes of the shape).
    fn visible_nodes(&self, pts: &[Point], nodes: usize, i: usize, j: usize) -> bool {
        if i < 2 || j < 2 || i >= nodes || j >= nodes {
            return self.visible(pts[i], pts[j]);
        }
        let key = (i.min(j) as u32, i.max(j) as u32);
        if let Some(v) = self.seen.borrow().get(&key) {
            return *v;
        }
        let v = self.visible(pts[i], pts[j]);
        self.seen.borrow_mut().insert(key, v);
        v
    }

    /// A* on the visibility graph of `a`, `b` and the nodes. Node 0 is `a`, node 1 is `b`.
    fn search(
        &self,
        a: Point,
        b: Point,
        interior_cost: f64,
        rows: Option<Point>,
        sewn: Option<&Sewn>,
    ) -> Option<Vec<Point>> {
        let mut pts = Vec::with_capacity(self.nodes.len() + 6);
        pts.push(a);
        pts.push(b);
        pts.extend(self.nodes.iter().copied());
        let nodes = pts.len();
        // The ways along the rows from `a` and to `b` as far as the edge, and
        // the lanes near the way from `a` to `b`: the ends are points on the
        // edge between two nodes of the shape.
        let mut on_edge: Vec<[usize; 2]> = Vec::new();
        if let Some(d) = rows {
            let ends = [a, b]
                .into_iter()
                .flat_map(|p| [d, -d].map(|dir| self.row_end(p, dir)))
                .flatten();
            let reach = LANE_REACH * a.distance(b) + LANE_MARGIN_MM;
            let near = self
                .lanes(d)
                .into_iter()
                .filter(|l| a.distance(l.start) + l.start.distance(b) <= reach)
                .map(|l| (l.end, l.edge[0], l.edge[1]));
            for (at, k, next) in ends.chain(near) {
                pts.push(at);
                on_edge.push([k + 2, next + 2]);
            }
        }
        let n = pts.len();
        let along_edge = |i: usize, j: usize| {
            let ring = i >= 2 && j >= 2 && i < nodes && j < nodes && {
                let (prev, next) = self.ring_links[i - 2];
                prev + 2 == j || next + 2 == j
            };
            let end = |e: usize, o: usize| e >= nodes && on_edge[e - nodes].contains(&o);
            ring || end(i, j) || end(j, i)
        };
        // The path is at most as long as its cost. So a path that costs
        // `reach` or less has all its points in the ellipse of `reach` round
        // `a` and `b`, and the best path of that ellipse is the best of the
        // shape. First a small ellipse: a fill with a hundred round holes
        // has thousands of nodes, and most ways are short.
        let through: Vec<f64> = pts.iter().map(|p| a.distance(*p) + p.distance(b)).collect();
        let farthest = through.iter().copied().fold(0.0, f64::max);
        let mut reach = FIRST_REACH * a.distance(b) + FIRST_REACH_MM;
        loop {
            let whole = reach.is_nan() || reach >= farthest;
            let near: Vec<usize> = (1..n).filter(|&j| j == 1 || through[j] <= reach).collect();
            let found = self.search_near(&pts, nodes, &near, &along_edge, interior_cost, rows, sewn);
            match found {
                Some((path, cost)) if whole || cost <= reach => return Some(path),
                // Still the best way can go outside: as far as this cost.
                Some((_, cost)) => reach = cost + EPS,
                None if whole || self.work.get() == 0 => return None,
                None => reach *= 3.0,
            }
        }
    }

    /// The search of [`Travel::search`] in the points `near` of `pts` (the
    /// first `nodes` are `a`, `b` and the nodes of the shape). Returns the
    /// path and its cost.
    #[allow(clippy::too_many_arguments)]
    fn search_near(
        &self,
        pts: &[Point],
        nodes: usize,
        near: &[usize],
        along_edge: &dyn Fn(usize, usize) -> bool,
        interior_cost: f64,
        rows: Option<Point>,
        sewn: Option<&Sewn>,
    ) -> Option<(Vec<Point>, f64)> {
        let (n, b) = (pts.len(), pts[1]);
        let to_b: Vec<f64> = pts.iter().map(|p| p.distance(b)).collect();
        // The cost of a step across the inside, for its length.
        let inside = |i: usize, j: usize| match rows {
            Some(d) => 1.0 + (ACROSS_ROWS_COST - 1.0) * sin_to(pts[j] - pts[i], d),
            None => interior_cost,
        };
        let mut dist = vec![f64::INFINITY; n];
        let mut from = vec![usize::MAX; n];
        let mut done = vec![false; n];
        let mut heap = BinaryHeap::new();
        dist[0] = 0.0;
        heap.push(Entry {
            cost: pts[0].distance(b),
            node: 0,
        });
        while let Some(Entry { node, .. }) = heap.pop() {
            if done[node] {
                continue;
            }
            done[node] = true;
            if node == 1 {
                break;
            }
            if sewn.is_some() {
                self.work.set(self.work.get().saturating_sub(near.len() as u64 / 8));
                if self.work.get() == 0 {
                    return None;
                }
            }
            for &j in near {
                if done[j] || j == node {
                    continue;
                }
                let step = pts[node].distance(pts[j]);
                // A path through `j` costs at least this (each step costs
                // its length or more). If that is more than the best path to
                // `b` so far, `j` cannot be on the result: no test needed.
                if dist[node] + step + to_b[j] > dist[1] + EPS {
                    continue;
                }
                let edge = along_edge(node, j);
                let factor = if edge { 1.0 } else { inside(node, j) };
                let mut d = dist[node] + step * factor;
                if d + EPS >= dist[j] {
                    continue;
                }
                if let Some(s) = sewn.filter(|_| !edge) {
                    let across = rows.map_or(1.0, |r| crossing_sin(pts[j] - pts[node], r));
                    if across > 0.0 {
                        let steps = 1 + (step / (Sewn::CELL / 2.0)) as u64;
                        self.work.set(self.work.get().saturating_sub(steps));
                        d += OVER_SEWN_COST * across * s.over(pts[node], pts[j]);
                    }
                }
                if d + EPS < dist[j] && self.visible_nodes(pts, nodes, node, j) {
                    dist[j] = d;
                    from[j] = node;
                    heap.push(Entry {
                        cost: d + to_b[j],
                        node: j,
                    });
                }
            }
        }
        if !done[1] {
            return None;
        }
        let mut path = vec![b];
        let mut k = 1;
        while k != 0 {
            k = from[k];
            path.push(pts[k]);
        }
        path.reverse();
        Some((path, dist[1]))
    }
}

/// The first ellipse of a search (see [`Travel::search`]): this many times
/// the distance, and so many mm more.
const FIRST_REACH: f64 = 1.5;
const FIRST_REACH_MM: f64 = 5.0;

/// The sine of the angle between `v` and the unit vector `d` (0 for a
/// step of no length).
fn sin_to(v: Point, d: Point) -> f64 {
    let len = v.length();
    if len > EPS { (v.cross(d) / len).abs() } else { 0.0 }
}

/// [`sin_to`] if a step `v` crosses rows in the direction `d`
/// ([`CROSS_ROWS_DEG`] or more), else 0: it lies between two rows.
fn crossing_sin(v: Point, d: Point) -> f64 {
    let sin = sin_to(v, d);
    if sin >= emb_geom::math::sin_cos_deg(CROSS_ROWS_DEG).0 {
        sin
    } else {
        0.0
    }
}

/// A lane along the rows of a fill (see [`Travel::lanes`]): from a node of
/// the shape to the place where it meets the edge, and the two nodes of
/// that edge.
#[derive(Debug, Clone, Copy)]
struct Lane {
    start: Point,
    end: Point,
    edge: [usize; 2],
}

/// A search takes the lanes that start near the way from `a` to `b`: the
/// way through the start of the lane is at most this many times the
/// distance from `a` to `b`, and [`LANE_MARGIN_MM`] more. Far lanes do not
/// make a better way, and each one makes the search slower.
const LANE_REACH: f64 = 2.0;
const LANE_MARGIN_MM: f64 = 10.0;

/// Heap entry for A*: lowest cost first, then the lowest node index, so the result is deterministic.
#[derive(Debug, PartialEq)]
struct Entry {
    cost: f64,
    node: usize,
}

impl Eq for Entry {}

impl Ord for Entry {
    fn cmp(&self, o: &Self) -> Ordering {
        o.cost.total_cmp(&self.cost).then_with(|| o.node.cmp(&self.node))
    }
}

impl PartialOrd for Entry {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// `p`-`q` crosses `a`-`b` at one point inside both segments. Touching and
/// overlapping segments do not cross.
fn crosses(p: Point, q: Point, a: Point, b: Point) -> bool {
    let tol = 1e-9 * (1.0 + p.distance(q) + a.distance(b));
    let o1 = (q - p).cross(a - p);
    let o2 = (q - p).cross(b - p);
    let o3 = (b - a).cross(p - a);
    let o4 = (b - a).cross(q - a);
    ((o1 > tol && o2 < -tol) || (o1 < -tol && o2 > tol)) && ((o3 > tol && o4 < -tol) || (o3 < -tol && o4 > tol))
}

/// The places along `p`-`q` (0 at `p`, 1 at `q`) where it touches `a`-`b`
/// with no crossing: at an end of either segment, or along it where they
/// overlap. Proper crossings are [`crosses`].
fn touch_params(p: Point, q: Point, a: Point, b: Point, out: &mut Vec<f64>) {
    let (d, e) = (q - p, b - a);
    let len2 = d.dot(d);
    if len2 <= 0.0 {
        return;
    }
    let tol = 1e-9 * (1.0 + d.length() + e.length());
    let denom = d.cross(e);
    if denom.abs() > tol * (1.0 + d.length() * e.length()) {
        let t = (a - p).cross(e) / denom;
        let u = (a - p).cross(d) / denom;
        let slack = 1e-9;
        if (-slack..=1.0 + slack).contains(&t) && (-slack..=1.0 + slack).contains(&u) {
            out.push(t.clamp(0.0, 1.0));
        }
    } else if d.cross(a - p).abs() <= tol * (1.0 + d.length()) {
        // On one line: the ends of `a`-`b` that lie on `p`-`q`.
        for c in [a, b] {
            let t = (c - p).dot(d) / len2;
            if (0.0..=1.0).contains(&t) {
                out.push(t);
            }
        }
    }
}

/// Douglas-Peucker simplification of a closed ring.
fn simplify_ring(ring: &[Point], tol: f64) -> Vec<Point> {
    if ring.len() <= 4 {
        return ring.to_vec();
    }
    let mut open = ring.to_vec();
    open.push(ring[0]);
    let mut keep = vec![false; open.len()];
    keep[0] = true;
    // Split at the point farthest from the first point, so the closed ring keeps its shape.
    let far = (1..open.len() - 1)
        .max_by(|&i, &j| open[i].distance(open[0]).total_cmp(&open[j].distance(open[0])))
        .unwrap_or(1);
    keep[far] = true;
    let mut stack = vec![(0, far), (far, open.len() - 1)];
    while let Some((s, e)) = stack.pop() {
        let mut best = (0.0, 0);
        for i in s + 1..e {
            let d = open[i].distance_to_segment(open[s], open[e]);
            if d > best.0 {
                best = (d, i);
            }
        }
        if best.0 > tol {
            keep[best.1] = true;
            stack.push((s, best.1));
            stack.push((best.1, e));
        }
    }
    open.pop();
    open.into_iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| p).collect()
}

/// A needle path made of stitched pieces, joined by travel inside a shape.
#[derive(Clone)]
pub struct Sewer<'a> {
    travel: &'a Travel,
    travel_len: f64,
    pub runs: Vec<Vec<Point>>,
    /// Trapunto: all travel goes along the edge.
    pub edge_only: bool,
    /// The direction of the rows of the fill that is sewn (a unit vector):
    /// travel between its sections goes along the rows where it can.
    pub rows: Option<Point>,
    /// The travel of [`Sewer::go_to`]: the index of a run in `runs` and
    /// the range of its segments (segment `k` from point `k` to `k + 1`).
    travel_marks: Vec<(usize, std::ops::Range<usize>)>,
    /// The needle points of the underlay, as [`Sewer::travel_marks`] (but
    /// ranges of points).
    under_marks: Vec<(usize, std::ops::Range<usize>)>,
    /// The cells of the stitches sewn since [`Sewer::track_sewn`]: travel
    /// goes round them.
    sewn: Option<Sewn>,
    /// With no way round the sewn stitches, the travel crosses them (and the
    /// needle path does not start again).
    may_cross: bool,
    /// The needle position of a row end that pull compensation puts outside
    /// the shape, and the end of the row on the outline: travel starts from
    /// there ([`Sewer::end_row`]).
    row_end: Option<(Point, Point)>,
}

/// The way `path` with its first point at `from` and its last one at `to`.
fn between(mut path: Vec<Point>, from: Point, to: Point) -> Vec<Point> {
    if path.len() < 2 {
        // The two ends of the rows are one point of the outline.
        return vec![from, to];
    }
    let last = path.len() - 1;
    path[0] = from;
    path[last] = to;
    path
}

impl<'a> Sewer<'a> {
    pub fn new(travel: &'a Travel, travel_len: f64) -> Self {
        Sewer {
            travel,
            travel_len,
            runs: Vec::new(),
            edge_only: false,
            rows: None,
            travel_marks: Vec::new(),
            under_marks: Vec::new(),
            sewn: None,
            may_cross: false,
            row_end: None,
        }
    }

    /// The needle is at the end of a row. `inside`: the end of the row on
    /// the outline, with no pull compensation. Nothing in the shape can be
    /// seen from a point outside it, so without this each row with pull
    /// compensation started a new needle path (the review of 2026-12-21).
    pub fn end_row(&mut self, inside: Point) {
        self.row_end = self.needle().map(|n| (n, inside));
    }

    /// From now on, travel goes in the area of `travel` (an underlay that
    /// goes past the edge of its fill, and back; ADR 0258). A needle outside
    /// that area goes on from the nearest point of its edge.
    pub fn enter(&mut self, travel: &'a Travel) {
        self.travel = travel;
        let Some(needle) = self.needle() else { return };
        let holds = |p: Point| travel.contains(p) || travel.on_edge(p);
        if self.row_end.is_some_and(|(at, end)| at == needle && holds(end)) || holds(needle) {
            return;
        }
        let near = travel
            .rings
            .iter()
            .flat_map(|r| (0..r.len()).map(move |i| needle.nearest_on_segment(r[i], r[(i + 1) % r.len()])))
            .min_by(|a, b| a.distance(needle).total_cmp(&b.distance(needle)));
        self.row_end = near.map(|p| (needle, p));
    }

    /// From now on, travel between the parts goes round the stitches that
    /// are sewn ([`Travel::edge_path_sewn`]; with [`Sewer::rows`], round
    /// the sewn rows that it would cross, [`Travel::edge_path_rows_sewn`]).
    /// For the top rows of a fill: its underlay is under them.
    pub fn track_sewn(&mut self) {
        let bbox = emb_geom::BBox::from_points(self.travel.rings.iter().flatten().copied());
        self.sewn = bbox.map(Sewn::new);
    }

    /// As [`Sewer::track_sewn`], but where there is no way round the sewn
    /// stitches, the travel crosses them, along the edge if it can: no new
    /// trim.
    pub fn track_sewn_joined(&mut self) {
        self.track_sewn();
        self.may_cross = true;
    }

    /// The travel of the fill ([`Travel::limit_work`]).
    pub(crate) fn travel(&self) -> &'a Travel {
        self.travel
    }

    /// The travel goes round the stitches that are sewn.
    pub(crate) fn tracks_sewn(&self) -> bool {
        self.sewn.is_some()
    }

    /// The length of the travel of [`Sewer::go_to`] that shows on top of the
    /// stitches sewn so far (as in design info: [`crate::shown_travel`]), mm.
    /// `hand`: the hand-stitch effect that the needle paths get after this.
    pub(crate) fn shown_mm(&self, hand: crate::effects::Hand) -> f64 {
        let moved: Vec<Vec<Point>>;
        let runs = if hand.moves() {
            let mut runs = self.runs.clone();
            for (i, r) in runs.iter_mut().enumerate() {
                hand.apply(r, i, false);
            }
            moved = runs;
            &moved
        } else {
            &self.runs
        };
        crate::shown_travel::shown_on_runs(runs.iter().map(Vec::as_slice), &self.travel_marks)
    }

    /// With each distance from which the plan trims, the needle paths have no
    /// more trims between them than those of `other`.
    pub(crate) fn no_more_trims(&self, other: &Sewer) -> bool {
        let gaps = |s: &Sewer| {
            let mut v: Vec<f64> = s
                .runs
                .windows(2)
                .filter_map(|w| Some(w[0].last()?.distance(*w[1].first()?)))
                .collect();
            v.sort_by(|a, b| b.total_cmp(a));
            v
        };
        let (a, b) = (gaps(self), gaps(other));
        a.len() <= b.len() && a.iter().zip(&b).all(|(x, y)| x <= y)
    }

    /// The needle position, if anything is sewn.
    pub fn needle(&self) -> Option<Point> {
        self.runs.last().and_then(|r| r.last().copied())
    }

    /// Goes to `p` with travel stitches inside the shape, along the edge
    /// where it can. If there is no path inside the shape, a new needle path starts at `p`.
    pub fn go_to(&mut self, p: Point) {
        self.travel_to(p, p, true, true);
    }

    /// As [`Sewer::go_to`], for the start `p` of a row whose end on the
    /// outline is `inside`.
    pub fn go_to_row(&mut self, p: Point, inside: Point) {
        self.travel_to(p, inside, true, true);
    }

    /// Starts a new needle path at `p` (the plan joins it with a jump or a
    /// trim), so no travel lies on top of other stitches.
    pub fn jump_to(&mut self, p: Point) {
        match self.needle() {
            Some(cur) if cur.distance(p) < EPS => {}
            _ => self.runs.push(vec![p]),
        }
    }

    /// Goes to `p` the shortest way inside the shape (a straight stitch if it can).
    pub fn step_to(&mut self, p: Point) {
        self.travel_to(p, p, self.edge_only, false);
    }

    /// As [`Sewer::step_to`], for the start `p` of a row whose end on the
    /// outline is `inside`.
    pub fn step_to_row(&mut self, p: Point, inside: Point) {
        self.travel_to(p, inside, self.edge_only, false);
    }

    /// As [`Sewer::step_to_row`], for a step that is a stitch of the rows (a
    /// slanted row end): one stitch where the way is free, also when it is
    /// longer than a travel stitch (but not than `longest_mm`).
    pub fn slant_to_row(&mut self, p: Point, inside: Point, longest_mm: f64) {
        let Some(cur) = self.needle() else {
            return self.step_to_row(p, inside);
        };
        let from = match self.row_end {
            Some((needle, end)) if needle == cur => end,
            _ => cur,
        };
        if !self.edge_only && cur.distance(p) <= longest_mm && self.travel.visible(from, inside) {
            self.stitch([p]);
        } else {
            self.step_to_row(p, inside);
        }
    }

    /// Goes to `p` inside the shape. `mark`: the stitches are travel (from
    /// one part of the fill to the next), not a step from row to row. The way
    /// is found from the end of the row before on the outline to `inside`,
    /// and the stitches go from the needle to `p`.
    fn travel_to(&mut self, p: Point, inside: Point, along_edge: bool, mark: bool) {
        let Some(cur) = self.needle() else {
            self.runs.push(vec![p]);
            return;
        };
        if cur.distance(p) < EPS {
            return;
        }
        let from = match self.row_end {
            Some((needle, end)) if needle == cur => end,
            _ => cur,
        };
        let mut path = self.find_any(from, inside, along_edge, mark);
        if path.is_none() && self.may_cross {
            let travel = self.travel.standard.as_deref().unwrap_or(self.travel);
            path = travel.edge_path(from, inside);
        }
        match path.map(|w| between(w, cur, p)) {
            Some(path) => {
                let line = Polyline {
                    points: path,
                    closed: false,
                };
                let pts = running::running_points(&line, self.travel_len);
                let k = self.runs.len() - 1;
                let run = self.runs.last_mut().expect("needle is set");
                let from = run.len() - 1;
                run.extend(pts.into_iter().skip(1));
                let to = run.len() - 1;
                if mark && to > from {
                    match self.travel_marks.last_mut() {
                        Some((j, r)) if *j == k && r.end == from => r.end = to,
                        _ => self.travel_marks.push((k, from..to)),
                    }
                }
            }
            None => self.runs.push(vec![p]),
        }
    }

    /// The way of [`Sewer::travel_to`], with the margin of the fill or, where
    /// there is none with it or it lies on sewn rows, with the standard
    /// margin.
    fn find_any(&self, from: Point, inside: Point, along_edge: bool, mark: bool) -> Option<Vec<Point>> {
        let own = self.find(self.travel, from, inside, along_edge, mark);
        let Some(standard) = self.travel.standard.as_deref() else {
            return own;
        };
        let clean = |path: &Vec<Point>| match &self.sewn {
            Some(s) if mark => self.travel.over_sewn(path, s, self.rows) < OWN_OVER_SEWN_MM,
            _ => true,
        };
        own.filter(clean)
            .or_else(|| self.find(standard, from, inside, along_edge, mark))
    }

    /// `true` if [`Sewer::go_to`] finds a way to `p` that does not cross
    /// stitches that are sewn.
    pub fn has_clean_way(&self, p: Point) -> bool {
        let Some(needle) = self.needle() else { return true };
        let from = match self.row_end {
            Some((at, end)) if at == needle => end,
            _ => needle,
        };
        needle.distance(p) < EPS || self.find_any(from, p, true, true).is_some()
    }

    /// The way of [`Sewer::travel_to`] in `travel`.
    fn find(&self, travel: &Travel, from: Point, inside: Point, along_edge: bool, mark: bool) -> Option<Vec<Point>> {
        if along_edge {
            match (self.rows, &self.sewn) {
                (Some(d), Some(s)) if mark => travel.edge_path_rows(from, inside, d).and_then(|short| {
                    // The way along the rows, else round the rows that are
                    // sewn where it would cross them (ADR 0210); with no
                    // way round them, start again at `p`.
                    let over = travel.over_sewn(&short, s, Some(d));
                    if over <= KEEP_OVER_SEWN_MM {
                        return Some(short);
                    }
                    let round = travel.edge_path_rows_sewn(from, inside, d, s);
                    let (path, over) = match round.map(|r| (travel.over_sewn(&r, s, Some(d)), r)) {
                        Some((o, r)) if o < over => (r, o),
                        _ => (short, over),
                    };
                    (over <= MAX_OVER_SEWN_MM).then_some(path)
                }),
                (Some(d), _) => travel.edge_path_rows(from, inside, d),
                (None, Some(s)) if mark => travel
                    .edge_path_sewn(from, inside, s)
                    // No way round the sewn rows: start again at `p`.
                    .filter(|path| travel.over_sewn(path, s, None) <= MAX_OVER_SEWN_MM),
                (None, _) => travel.edge_path(from, inside),
            }
        } else {
            travel.path(from, inside)
        }
    }

    /// Adds needle points directly after the needle position. The first
    /// point must be reachable with a straight stitch.
    pub fn stitch(&mut self, pts: impl IntoIterator<Item = Point>) {
        for p in pts {
            match self.runs.last_mut() {
                Some(r) if r.last() != Some(&p) => {
                    if let (Some(s), Some(&last)) = (self.sewn.as_mut(), r.last()) {
                        s.mark(last, p);
                    }
                    r.push(p);
                }
                Some(_) => {}
                None => self.runs.push(vec![p]),
            }
        }
    }

    /// The length of the needle path, mm, and how often it started again.
    pub(crate) fn path_mm(&self) -> (f64, usize) {
        let long = |r: &Vec<Point>| r.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
        (self.runs.iter().map(long).sum(), self.runs.len())
    }

    pub fn finish(self) -> Vec<Vec<Point>> {
        self.runs.into_iter().filter(|r| r.len() >= 2).collect()
    }

    /// Marks the travel of a line of `n` points that was sewn last: the
    /// ranges `marks` of its segments (ADR 0167).
    pub(crate) fn mark_travel(&mut self, n: usize, marks: &[std::ops::Range<usize>]) {
        let Some(run) = self.runs.last() else { return };
        // The line is at the end of the run; its first point can be the
        // point that was there.
        let Some(at) = run.len().checked_sub(n) else { return };
        let k = self.runs.len() - 1;
        self.travel_marks
            .extend(marks.iter().map(|r| (k, r.start + at..r.end + at)));
    }

    /// Where the needle path is now, for [`Sewer::mark_under`].
    pub(crate) fn place(&self) -> (usize, usize) {
        (self.runs.len(), self.runs.last().map_or(0, Vec::len))
    }

    /// The needle points since `from` ([`Sewer::place`]) are underlay.
    pub(crate) fn mark_under(&mut self, from: (usize, usize)) {
        for k in from.0.saturating_sub(1)..self.runs.len() {
            let first = if k + 1 == from.0 { from.1 } else { 0 };
            if first < self.runs[k].len() {
                self.under_marks.push((k, first..self.runs[k].len()));
            }
        }
    }

    /// As [`Sewer::finish_with_travel`], as runs that also know their
    /// underlay ([`Run::under`]).
    pub(crate) fn finish_runs(mut self) -> Vec<Run> {
        let mut under = vec![Vec::new(); self.runs.len()];
        for (k, r) in std::mem::take(&mut self.under_marks) {
            if let Some(u) = under.get_mut(k) {
                u.push(r);
            }
        }
        let kept: Vec<bool> = self.runs.iter().map(|r| r.len() >= 2).collect();
        let mut keep = kept.iter();
        under.retain(|_| keep.next().copied().unwrap_or(false));
        self.finish_with_travel()
            .into_iter()
            .zip(under)
            .map(|((points, travel), under)| Run {
                travel,
                under,
                ..Run::new(points)
            })
            .collect()
    }

    /// As [`Sewer::finish`], with the travel of each run: the ranges of
    /// its segments that [`Sewer::go_to`] made.
    pub fn finish_with_travel(self) -> Vec<(Vec<Point>, Vec<std::ops::Range<usize>>)> {
        let mut out: Vec<(Vec<Point>, Vec<std::ops::Range<usize>>)> =
            self.runs.into_iter().map(|r| (r, Vec::new())).collect();
        for (k, r) in self.travel_marks {
            if let Some((pts, marks)) = out.get_mut(k)
                && r.end < pts.len()
            {
                marks.push(r);
            }
        }
        out.retain(|(r, _)| r.len() >= 2);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_island_in_a_hole_stays() {
        // A 40 mm square with a 20 mm hole, and a 10 mm island in the hole
        // that has a 4 mm hole of its own.
        let outers = [rect(0.0, 0.0, 40.0, 40.0), rect(15.0, 15.0, 25.0, 25.0)];
        let holes = [rect(10.0, 10.0, 30.0, 30.0), rect(18.0, 18.0, 22.0, 22.0)];
        let s = Shape::new(&outers, &holes);
        let area: f64 = s.regions.iter().map(Region::area).sum();
        assert!((area - (1600.0 - 400.0 + 100.0 - 16.0)).abs() < 1e-6, "{area}");
        assert_eq!(s.regions.len(), 2);
        // With no island, as before.
        let s = Shape::new(&outers[..1], &holes[..1]);
        assert!((s.regions.iter().map(Region::area).sum::<f64>() - 1200.0).abs() < 1e-6);
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Polyline {
        Polyline {
            points: vec![
                Point::new(x0, y0),
                Point::new(x1, y0),
                Point::new(x1, y1),
                Point::new(x0, y1),
            ],
            closed: true,
        }
    }

    /// Two triangles that point at each other, with a gap between: a line
    /// from one to the other through both points goes over the gap, though
    /// it crosses no edge and its middle is in a triangle (a fill of
    /// `shaping`, whose travel went over its cut-out part; P22 Milestone 1).
    #[test]
    fn a_line_through_corners_of_the_outline_is_not_inside() {
        let tri = |pts: [(f64, f64); 3]| Polyline {
            points: pts.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            closed: true,
        };
        let a = tri([(0.0, 0.0), (10.0, 0.0), (5.0, 12.0)]);
        let b = tri([(5.0, 15.0), (10.0, 20.0), (0.0, 20.0)]);
        let t = Travel::new(&Shape::new(&[a, b], &[]));
        assert!(!t.visible(Point::new(5.0, 1.0), Point::new(5.0, 19.0)));
        // In one triangle, to its point: inside.
        assert!(t.visible(Point::new(5.0, 1.0), Point::new(5.0, 12.0)));
        assert!(t.visible(Point::new(2.0, 1.0), Point::new(8.0, 1.0)));
    }

    #[test]
    fn straight_line_when_visible() {
        let t = Travel::new(&Shape::new(&[rect(0.0, 0.0, 10.0, 10.0)], &[]));
        let p = t.path(Point::new(1.0, 1.0), Point::new(9.0, 9.0)).unwrap();
        assert_eq!(p.len(), 2);
        // Along the edge is inside.
        assert!(t.visible(Point::new(0.0, 0.0), Point::new(10.0, 0.0)));
    }

    #[test]
    fn goes_around_a_hole() {
        let shape = Shape::new(&[rect(0.0, 0.0, 30.0, 10.0)], &[rect(10.0, 2.0, 20.0, 10.0)]);
        // The hole touches the bottom edge, so the shape is a U. Travel from the
        // bottom of the left leg to the bottom of the right leg goes over the top.
        let t = Travel::new(&shape);
        let (a, b) = (Point::new(5.0, 9.0), Point::new(25.0, 9.0));
        assert!(!t.visible(a, b));
        let p = t.path(a, b).unwrap();
        assert!(p.len() > 2);
        for w in p.windows(2) {
            assert!(t.visible(w[0], w[1]), "{w:?}");
        }
        assert!(p.iter().all(|q| q.y < 2.0 || q.x < 10.0 || q.x > 20.0));
    }

    #[test]
    fn edge_path_follows_the_edge() {
        let t = Travel::new(&Shape::new(&[rect(0.0, 0.0, 20.0, 20.0)], &[]));
        // From near one corner to near the opposite corner: along two sides,
        // not across the middle.
        let p = t.edge_path(Point::new(1.0, 0.0), Point::new(19.0, 20.0)).unwrap();
        assert!(p.len() > 2, "{p:?}");
        let mid = p
            .iter()
            .map(|q| q.distance(Point::new(10.0, 10.0)))
            .fold(f64::INFINITY, f64::min);
        assert!(mid > 9.0, "{p:?}");
    }

    #[test]
    fn separate_areas_have_no_path() {
        let shape = Shape::new(&[rect(0.0, 0.0, 10.0, 10.0), rect(20.0, 0.0, 30.0, 10.0)], &[]);
        let t = Travel::new(&shape);
        assert_eq!(t.path(Point::new(5.0, 5.0), Point::new(25.0, 5.0)), None);
        let mut s = Sewer::new(&t, 3.0);
        s.stitch([Point::new(5.0, 5.0), Point::new(6.0, 5.0)]);
        s.go_to(Point::new(25.0, 5.0));
        s.stitch([Point::new(26.0, 5.0)]);
        assert_eq!(s.finish().len(), 2);
    }

    #[test]
    fn simplify_keeps_corners() {
        let mut ring = Vec::new();
        for i in 0..10 {
            ring.push(Point::new(f64::from(i), 0.0));
        }
        ring.push(Point::new(10.0, 10.0));
        ring.push(Point::new(0.0, 10.0));
        let s = simplify_ring(&ring, 0.1);
        assert_eq!(s.len(), 4);
    }
}
