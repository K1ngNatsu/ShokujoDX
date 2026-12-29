//! Branched objects (P26 Milestone 5, ADR 0285): lines, satin columns and
//! fills of one color that sew as one, with no trim between them.
//!
//! - The objects make a tree. Each object but the first one sews inside
//!   the object that it joins (ADR 0284), where the two are nearest to each
//!   other: in the underlay, so the stitches on top cover the way there. It
//!   starts and ends there.
//! - Lines that touch become one line first, sewn as a network. A line that
//!   sews inside another object goes out and comes back.
//! - A column whose middle joins another object becomes two columns that
//!   meet there: the needle walks to the end of each one and sews back. A
//!   ring starts and ends there.
//! - An object that lies under another one of the tree stays under it: it
//!   sews inside it (or inside one that does), and not the other way.
//! - Where the end of a column meets another object, the column gets longer
//!   by the overlap; else a fill gets the overlap as a strip under the other
//!   object. What overlaps already does not change.
//! - The objects stay objects, in one group: each keeps its settings.

use std::collections::HashMap;

use emb_geom::nodes::{NodeId, NodePath};
use emb_geom::path::simplify;
use emb_geom::region::{self, Join, Region};
use emb_geom::{BBox, Path, Point, Polyline};

use crate::function::StitchPlace;
use crate::shaping::area_of;
use crate::{Design, DesignObject, ObjectId, ObjectKind, RunPass, RunStyle, RunningParams, SatinGeometry, TrimMode};

/// The largest overlap, mm.
pub const MAX_OVERLAP_MM: f64 = 5.0;
/// The most objects of one branched object.
pub const MAX_OBJECTS: usize = 200;
/// Lines nearer than this touch (as in the network of the stitch engine), mm.
const TOUCH_MM: f64 = 0.5;
/// Objects that are farther apart do not join, mm. (The stitch plan makes
/// travel stitches up to 12 mm there; an object ends a little away from the
/// nearest point.)
const FAR_MM: f64 = 8.0;
/// An object with more than this part of it on another one lies on it: the
/// two must keep their order.
const ON_IT: f64 = 0.3;
/// The gap at the end of a column that the overlap closes too, mm.
const GAP_MM: f64 = 2.0;
/// A column joins with its end if the place is not farther from it, mm.
const END_MM: f64 = 3.0;
/// The tolerance of the outlines, mm.
const FLAT_MM: f64 = 0.1;

/// What [`Design::branch_objects`] made.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Branched {
    /// The objects of the branched object: the one that sews first is the
    /// first one.
    pub ids: Vec<ObjectId>,
    /// How many times the machine trims, because objects are too far for
    /// travel stitches.
    pub far: usize,
    /// Selected objects that have another thread, are locked or are not
    /// lines, columns or fills: they did not change.
    pub left: usize,
    /// Selected objects that did not change because an object that is not
    /// selected would come under them, or over them ([`Design::together`]).
    pub covered: usize,
    /// Pairs of objects that lie on each other and may sew in the other
    /// order now.
    pub reordered: usize,
    /// Color changes in lines that became one line: they went (as in the
    /// other commands that join objects).
    pub lost: usize,
}

/// Why there is no branched object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchError {
    /// Fewer than two objects can be in it.
    TooFew,
    /// The objects cannot come together: other objects lie between them.
    Covered,
}

/// `true` if the object can be a part of a branched object.
pub fn can_branch(o: &DesignObject) -> bool {
    !o.locked
        && match &o.kind {
            ObjectKind::Running { params, .. } => !params.cut && params.ripple.is_none(),
            ObjectKind::Satin { .. } | ObjectKind::Fill { .. } => true,
            _ => false,
        }
}

/// The outlines and the area of an object.
struct Shape {
    lines: Vec<Polyline>,
    area: Vec<Region>,
    /// The area with fewer points, to measure.
    rough: Vec<Region>,
    bbox: BBox,
    /// The area, or the length of a line, in mm² or mm.
    size: f64,
}

impl Shape {
    fn of(kind: &ObjectKind) -> Option<Shape> {
        let lines: Vec<Polyline> = kind
            .paths()
            .flat_map(|p| p.flatten(FLAT_MM))
            .map(|pl| Polyline {
                points: thinner(&pl.points, pl.closed),
                ..pl
            })
            .filter(|pl| pl.points.len() > 1)
            .collect();
        let bbox = kind.control_bbox()?;
        let area = area_of(kind).unwrap_or_default();
        let size = match kind {
            ObjectKind::Running { .. } => lines.iter().map(length).sum(),
            _ => area.iter().map(Region::area).sum(),
        };
        (!lines.is_empty()).then_some(Shape {
            rough: (area.iter())
                .map(|r| Region {
                    outer: thinner(&r.outer, true),
                    holes: r.holes.iter().map(|h| thinner(h, true)).collect(),
                })
                .collect(),
            lines,
            area,
            bbox,
            size,
        })
    }

    fn is_line(&self) -> bool {
        self.area.is_empty()
    }

    fn contains(&self, p: Point) -> bool {
        self.area.iter().any(|r| r.contains(p))
    }

    /// Where this shape and `other` are nearest: the distance, the point of
    /// this one and of the other one.
    fn joint(&self, other: &Shape) -> (f64, Point, Point) {
        let apart = {
            let (a, b) = (&self.bbox, &other.bbox);
            let dx = (a.min.x - b.max.x).max(b.min.x - a.max.x).max(0.0);
            let dy = (a.min.y - b.max.y).max(b.min.y - a.max.y).max(0.0);
            Point::new(dx, dy).distance(Point::ZERO)
        };
        if apart > FAR_MM {
            return (apart, self.bbox.center(), other.bbox.center());
        }
        let mut best = (f64::INFINITY, self.bbox.center(), other.bbox.center());
        // The distance of a box and a point: most points are too far.
        let away = |b: &BBox, p: Point| {
            let dx = (b.min.x - p.x).max(p.x - b.max.x).max(0.0);
            let dy = (b.min.y - p.y).max(p.y - b.max.y).max(0.0);
            Point::new(dx, dy).length()
        };
        for (from, to, swap) in [(self, other, false), (other, self, true)] {
            for p in from.lines.iter().flat_map(|pl| &pl.points) {
                if away(&to.bbox, *p) >= best.0 {
                    continue;
                }
                for (a, b) in to.lines.iter().flat_map(Polyline::segments) {
                    let q = p.nearest_on_segment(a, b);
                    let d = p.distance(q);
                    if d < best.0 {
                        best = if swap { (d, q, *p) } else { (d, *p, q) };
                    }
                }
            }
        }
        if best.0 <= TOUCH_MM {
            return best;
        }
        // The outlines can cross with no point near the other one.
        for (a, b) in self.lines.iter().flat_map(Polyline::segments) {
            if away(&other.bbox, a) > a.distance(b) {
                continue;
            }
            for (c, d) in other.lines.iter().flat_map(Polyline::segments) {
                if let Some(x) = crossing(a, b, c, d) {
                    return (0.0, x, x);
                }
            }
        }
        // (One in the area of the other: the way is the one to its edge. A
        // fill can start and end only there.)
        best
    }

    /// `true` if one of the two lies on the other one.
    fn lies_on(&self, other: &Shape) -> bool {
        if !self.bbox.intersects(&other.bbox) {
            return false;
        }
        let part = match (self.is_line(), other.is_line()) {
            (true, true) => return false,
            (false, false) => {
                let both: f64 = region::intersection(&self.rough, &other.rough)
                    .iter()
                    .map(Region::area)
                    .sum();
                both / self.size.min(other.size).max(1e-9)
            }
            (true, false) => on_area(self, other) / self.size.max(1e-9),
            (false, true) => on_area(other, self) / other.size.max(1e-9),
        };
        part > ON_IT
    }
}

/// Where the segments `a`-`b` and `c`-`d` cross.
fn crossing(a: Point, b: Point, c: Point, d: Point) -> Option<Point> {
    let (r, s) = (b - a, d - c);
    let den = r.cross(s);
    if den.abs() < 1e-12 {
        return None;
    }
    let (t, u) = ((c - a).cross(s) / den, (c - a).cross(r) / den);
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then(|| a.lerp(b, t))
}

/// The points of a line without those that are less than [`FLAT_MM`] from
/// the line of the others: a traced outline has thousands.
fn thinner(points: &[Point], closed: bool) -> Vec<Point> {
    if points.len() < 16 {
        return points.to_vec();
    }
    // (The point farthest from the first one stays, so a ring keeps its
    // area.)
    let far = |i: &usize| points[*i].distance(points[0]);
    let k = match closed {
        true => (0..points.len()).max_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0),
        false => 0,
    };
    if k == 0 {
        return simplify(points, FLAT_MM);
    }
    let mut out = simplify(&points[..=k], FLAT_MM);
    out.pop();
    let mut rest = points[k..].to_vec();
    rest.push(points[0]);
    out.extend(simplify(&rest, FLAT_MM));
    out.pop();
    out
}

fn length(pl: &Polyline) -> f64 {
    pl.segments().map(|(a, b)| a.distance(b)).sum()
}

/// The length of the lines of `line` in the area of `on`.
fn on_area(line: &Shape, on: &Shape) -> f64 {
    region::clip_lines(&on.rough, &line.lines).iter().map(length).sum()
}

/// The trees of the objects, one after the other: objects that are too far
/// from the others for travel stitches are in their own tree.
#[derive(Default)]
struct Trees {
    /// The object that each one joins; `None`: the first one of a tree.
    host: Vec<Option<usize>>,
    /// Each object after the one that it joins.
    order: Vec<usize>,
    trees: usize,
    reordered: usize,
    /// Columns that join with their middle.
    middles: Vec<usize>,
}

/// How two objects lie to each other.
struct Pairs {
    dist: Vec<Vec<f64>>,
    /// `under[a][b]`: `a` lies under `b`.
    under: Vec<Vec<bool>>,
    /// `middle[g][h]`: the column `g` joins `h` with its middle.
    middle: Vec<Vec<bool>>,
}

/// The tree of the objects `all` with the first object `root`: always the
/// object that is nearest to one of the tree. Fills `host`, and gives the
/// order, the pairs that do not keep their order, and the columns that join
/// with their middle.
fn tree(root: usize, all: &[usize], p: &Pairs, host: &mut [Option<usize>]) -> (Vec<usize>, usize, Vec<usize>) {
    let mut depth = vec![0usize; host.len()];
    let mut order = vec![root];
    host[root] = None;
    // The cost: an object that lies on its host cannot sew in it. A lower
    // tree is better at the same distance.
    let cost = |g: usize, h: usize, depth: &[usize]| {
        let on = if p.under[h][g] { 1.0e6 } else { 0.0 };
        let half = if p.middle[g][h] { GAP_MM } else { 0.0 };
        let far = if p.dist[h][g] > FAR_MM { 1.0e9 } else { 0.0 };
        p.dist[h][g] + on + far + half + 0.01 * depth[h] as f64
    };
    // The objects to add, each with its best host of the tree.
    let mut open: Vec<(usize, usize, f64)> = (all.iter().copied())
        .filter(|&i| i != root)
        .map(|g| (g, root, cost(g, root, &depth)))
        .collect();
    while let Some(k) = (0..open.len()).min_by(|a, b| open[*a].2.total_cmp(&open[*b].2)) {
        let (g, h, _) = open.remove(k);
        host[g] = Some(h);
        depth[g] = depth[h] + 1;
        order.push(g);
        for o in &mut open {
            let c = cost(o.0, g, &depth);
            if c < o.2 {
                *o = (o.0, g, c);
            }
        }
    }
    // An object under another one must sew inside it, at any depth.
    let inside = |a: usize, b: usize| {
        let mut at = a;
        while let Some(h) = host[at] {
            if h == b {
                return true;
            }
            at = h;
        }
        false
    };
    let wrong = |a: &usize| all.iter().filter(|&&b| p.under[*a][b] && !inside(*a, b)).count();
    let reordered = all.iter().map(wrong).sum();
    let middles = (order.iter().copied())
        .filter(|&g| host[g].is_some_and(|h| p.middle[g][h]))
        .collect();
    (order, reordered, middles)
}

/// The best trees of the objects of `p`.
fn trees(p: &Pairs) -> Trees {
    let n = p.dist.len();
    // The parts that touch, or are near enough.
    let mut parts: Vec<Vec<usize>> = Vec::new();
    let mut seen = vec![false; n];
    for i in 0..n {
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let mut part = vec![i];
        let mut k = 0;
        while k < part.len() {
            for (j, seen) in seen.iter_mut().enumerate() {
                if !*seen && p.dist[part[k]][j] <= FAR_MM {
                    *seen = true;
                    part.push(j);
                }
            }
            k += 1;
        }
        part.sort_unstable();
        parts.push(part);
    }
    let mut out = Trees {
        host: vec![None; n],
        trees: parts.len(),
        ..Trees::default()
    };
    while !parts.is_empty() {
        // First a part that lies on no other one that is still to sew.
        let on = |a: &[usize], b: &[usize]| b.iter().any(|&u| a.iter().any(|&o| p.under[u][o]));
        let free = |k: &usize| !(0..parts.len()).any(|j| j != *k && on(&parts[*k], &parts[j]));
        let k = (0..parts.len()).find(free).unwrap_or(0);
        let part = parts.remove(k);
        // The best first object: the order stays, then the fewest columns
        // to cut.
        let top = |a: &&usize| part.len() <= 60 || !p.under[**a].iter().any(|u| *u);
        let best = (part.iter().rev().filter(top).take(60))
            .map(|&r| {
                let mut host = out.host.clone();
                let t = tree(r, &part, p, &mut host);
                (t, host)
            })
            .min_by_key(|((_, reordered, middles), _)| (*reordered, middles.len()));
        let ((order, reordered, middles), host) = match best {
            Some(b) => b,
            None => {
                let mut host = out.host.clone();
                (tree(part[0], &part, p, &mut host), host)
            }
        };
        out.host = host;
        out.order.extend(order);
        out.reordered += reordered;
        out.middles.extend(middles);
    }
    out
}

/// Lines with these settings can sew as one network.
fn plain(p: &RunningParams) -> bool {
    p.border.is_none()
        && p.motif.is_none()
        && p.ripple.is_none()
        && p.sculpt.is_none()
        && !p.cut
        && !p.cording
        && p.style == RunStyle::Run
}

impl Design {
    /// Makes the objects `ids` one branched object (see the module text)
    /// with the overlap `overlap_mm`. The thread is the one of the first
    /// object. The other objects keep their place over and under these: a
    /// selected object that cannot come to the others stays as it is.
    pub fn branch_objects(&mut self, ids: &[ObjectId], overlap_mm: f64) -> Result<Branched, BranchError> {
        self.branch(ids, overlap_mm).unwrap_or(Err(BranchError::TooFew))
    }

    fn branch(&mut self, ids: &[ObjectId], overlap_mm: f64) -> Option<Result<Branched, BranchError>> {
        let selected: Vec<&DesignObject> = (self.objects().iter())
            .filter(|o| ids.contains(&o.id))
            .map(|o| o.as_ref())
            .collect();
        let thread = selected.iter().find(|o| can_branch(o))?.thread;
        let mut parts: Vec<ObjectId> = selected
            .iter()
            .filter(|o| can_branch(o) && o.thread == thread)
            .map(|o| o.id)
            .take(MAX_OBJECTS)
            .collect();
        let left = selected.len() - parts.len();
        if parts.len() < 2 {
            return None;
        }
        let place = self.together(&parts);
        let (at, covered) = (place.at, place.left.len());
        parts = place.ids;
        if parts.len() < 2 {
            return Some(Err(BranchError::Covered));
        }
        // The parts of a branched object from before are free first.
        for id in &parts {
            self.free_inserted(*id);
        }
        let lost = self.join_lines(&mut parts);
        // (Each round cuts at least one column at a place where it stays cut,
        // so the rounds end; the number is only for damaged shapes.)
        for round in 0.. {
            let (shapes, t, joint) = self.branch_tree(&parts)?;
            let mut cut = false;
            if round < 20 {
                for &g in &t.middles {
                    let (id, Some(h)) = (shapes[g].0, t.host[g]) else {
                        continue;
                    };
                    let Some(&at) = joint.get(&(g, h)).filter(|_| !self.is_linked(id)) else {
                        continue;
                    };
                    let Some(kinds) = self.object(id).and_then(|o| cut_column(&o.kind, at)) else {
                        continue;
                    };
                    if let [one] = &kinds[..] {
                        if let Some(o) = self.object_mut(id) {
                            o.kind = one.clone();
                        }
                        cut = true;
                        continue;
                    }
                    let new = self.replace_with(id, kinds);
                    let k = parts.iter().position(|p| *p == id)?;
                    parts.splice(k..=k, new);
                    cut = true;
                }
            }
            if !cut {
                self.apply_branches(&shapes, &t, &joint, overlap_mm, at);
                return Some(Ok(Branched {
                    ids: t.order.iter().map(|&k| shapes[k].0).collect(),
                    far: t.trees - 1,
                    left,
                    covered,
                    reordered: t.reordered,
                    lost,
                }));
            }
        }
        None
    }

    /// The shapes of `parts`, the best tree of them, and the points where
    /// two of them are nearest to each other.
    #[allow(clippy::type_complexity)]
    fn branch_tree(
        &self,
        parts: &[ObjectId],
    ) -> Option<(Vec<(ObjectId, Shape)>, Trees, HashMap<(usize, usize), Point>)> {
        let shapes: Vec<(ObjectId, Shape)> = parts
            .iter()
            .filter_map(|id| Some((*id, Shape::of(&self.object(*id)?.kind)?)))
            .collect();
        if shapes.is_empty() {
            return None;
        }
        let n = shapes.len();
        let mut dist = vec![vec![0.0; n]; n];
        let mut joint = HashMap::new();
        let mut under = vec![vec![false; n]; n];
        for a in 0..n {
            for b in a + 1..n {
                let (d, p, q) = shapes[a].1.joint(&shapes[b].1);
                dist[a][b] = d;
                dist[b][a] = d;
                joint.insert((a, b), p);
                joint.insert((b, a), q);
                under[a][b] = shapes[a].1.lies_on(&shapes[b].1);
            }
        }
        let middle: Vec<Vec<bool>> = (0..n)
            .map(|g| {
                let middle = self.object(shapes[g].0).and_then(|o| column_middle(&o.kind));
                let long: f64 = (middle.iter().flat_map(|m| m.windows(2)))
                    .map(|w| w[0].distance(w[1]))
                    .sum();
                let of = |h: usize| {
                    let (Some(at), Some(middle)) = (joint.get(&(g, h)), &middle) else {
                        return false;
                    };
                    let d = |i: &usize| middle[*i].distance(*at);
                    let i = (0..middle.len()).min_by(|a, b| d(a).total_cmp(&d(b)));
                    let f = i.unwrap_or(0) as f64 / (middle.len() - 1).max(1) as f64;
                    f.min(1.0 - f) * long > END_MM
                };
                (0..n).map(of).collect()
            })
            .collect();
        let t = trees(&Pairs { dist, under, middle });
        Some((shapes, t, joint))
    }

    /// Lines of `parts` that touch and have the same settings become one
    /// line. The others go from `parts`. Returns the color changes that went.
    fn join_lines(&mut self, parts: &mut Vec<ObjectId>) -> usize {
        let mut lost = 0;
        let line = |d: &Design, id: ObjectId| match d.object(id).map(|o| &o.kind) {
            // (A linked object follows its shape: it changes no geometry.)
            Some(ObjectKind::Running { path, params }) if plain(params) && !d.is_linked(id) => {
                Some((path.clone(), params.clone()))
            }
            _ => None,
        };
        let mut k = 0;
        while k < parts.len() {
            let Some((mut path, params)) = line(self, parts[k]) else {
                k += 1;
                continue;
            };
            let same = |p: &RunningParams| {
                let of = |p: &RunningParams| RunningParams {
                    pass: RunPass::Once,
                    ..p.clone()
                };
                of(p) == of(&params)
            };
            let mut gone = Vec::new();
            let kind = |path: &Path| ObjectKind::Running {
                path: path.clone(),
                params: params.clone(),
            };
            while let Some(own) = Shape::of(&kind(&path)) {
                let next = parts[k + 1..].iter().copied().find(|id| {
                    !gone.contains(id)
                        && line(self, *id).is_some_and(|(p, q)| {
                            same(&q) && Shape::of(&kind(&p)).is_some_and(|s| own.joint(&s).0 <= TOUCH_MM)
                        })
                });
                let Some(id) = next else { break };
                if let Some((p, _)) = line(self, id) {
                    path.cmds.extend(p.cmds);
                }
                gone.push(id);
            }
            if !gone.is_empty() {
                lost += self.join_functions(parts[k], &gone);
                if let Some(o) = self.object_mut(parts[k]) {
                    o.kind = ObjectKind::Running {
                        path,
                        params: RunningParams {
                            pass: RunPass::Branch,
                            ..params
                        },
                    };
                    (o.start, o.end) = (None, None);
                }
                for id in &gone {
                    self.remove_object(*id);
                }
                parts.retain(|id| !gone.contains(id));
            }
            k += 1;
        }
        lost
    }

    fn apply_branches(
        &mut self,
        shapes: &[(ObjectId, Shape)],
        t: &Trees,
        joint: &HashMap<(usize, usize), Point>,
        overlap_mm: f64,
        at: usize,
    ) {
        let overlap = overlap_mm.clamp(0.0, MAX_OVERLAP_MM);
        let group = self.new_group_id();
        for (id, _) in shapes {
            if let Some(o) = self.object_mut(*id) {
                o.group = Some(group);
                if o.functions.trim == TrimMode::Always {
                    o.functions.trim = TrimMode::Auto;
                }
            }
        }
        for &g in &t.order {
            let Some(h) = t.host[g] else { continue };
            let (Some(&own), Some(&on)) = (joint.get(&(g, h)), joint.get(&(h, g))) else {
                continue;
            };
            if own.distance(on) <= GAP_MM && overlap > 0.0 {
                self.overlap(&shapes[g], &shapes[h], own, on, overlap);
            }
            let linked = self.is_linked(shapes[g].0);
            let Some(o) = self.object_mut(shapes[g].0) else {
                continue;
            };
            // A line goes out and back. (A line with a width sews as a
            // column, and a line of motifs has no way back.)
            if let ObjectKind::Running { path, params } = &mut o.kind
                && params.border.is_none()
                && params.motif.is_none()
                && !params.cording
            {
                let subs = path.subpaths();
                let ring = subs.len() == 1 && subs[0].is_closed();
                if plain(params) && !ring && !linked {
                    break_line(path, own);
                }
                let network = plain(params) && path.subpaths().len() > 1;
                params.pass = match params.pass {
                    RunPass::Branch if plain(params) => RunPass::Redwork,
                    RunPass::Once if !ring && network => RunPass::Redwork,
                    RunPass::Once if !ring => RunPass::Backtrack,
                    pass => pass,
                };
            }
            (o.start, o.end) = (Some(own), Some(own));
            let place = StitchPlace {
                under: !shapes[h].1.is_line(),
                ..StitchPlace::at(on)
            };
            self.insert_into(shapes[h].0, place, &[shapes[g].0]);
        }
        // In the list, each object comes right before the one that it sews
        // in: what lies under another object stays before it, for the
        // commands that go by the list and for a program that does not know
        // objects in objects.
        let mut list = Vec::with_capacity(shapes.len());
        let mut stack: Vec<usize> = (t.order.iter().copied()).filter(|&k| t.host[k].is_none()).collect();
        while let Some(k) = stack.pop() {
            list.push(k);
            stack.extend(t.order.iter().copied().filter(|&g| t.host[g] == Some(k)));
        }
        let list: Vec<ObjectId> = list.into_iter().rev().map(|k| shapes[k].0).collect();
        self.put_together(&list, at);
    }

    /// The overlap where the objects `a` and `b` meet, at the point `pa` of
    /// `a` and `pb` of `b`: at the end of a column, else on a fill.
    fn overlap(&mut self, a: &(ObjectId, Shape), b: &(ObjectId, Shape), pa: Point, pb: Point, mm: f64) {
        if a.1.is_line() || b.1.is_line() {
            return;
        }
        for ((id, _), (_, on), at) in [(a, b, pa), (b, a, pb)] {
            if self.is_linked(*id) {
                continue;
            }
            if let Some(ObjectKind::Satin { geometry, .. }) = self.object_mut(*id).map(|o| &mut o.kind)
                && longer(geometry, at, on, mm)
            {
                return;
            }
        }
        for ((id, own), (_, on)) in [(a, b), (b, a)] {
            if self.is_linked(*id) {
                continue;
            }
            let Some(ObjectKind::Fill { outer, holes, .. }) = self.object_mut(*id).map(|o| &mut o.kind) else {
                continue;
            };
            let gap = pa.distance(pb);
            // Only the parts near both objects count: the work does not
            // grow with the rest of a large outline.
            let reach = 2.0 * mm + gap + 5.0;
            let (a, b) = (own.bbox.expand(reach), on.bbox.expand(reach));
            let window = BBox::new(
                Point::new(a.min.x.max(b.min.x), a.min.y.max(b.min.y)),
                Point::new(a.max.x.min(b.max.x), a.max.y.min(b.max.y)),
            );
            let corners = [
                window.min,
                Point::new(window.max.x, window.min.y),
                window.max,
                Point::new(window.min.x, window.max.y),
            ];
            let window = [Region::new(corners.to_vec(), Vec::new())];
            let on_here = region::intersection(&on.area, &window);
            let own_here = region::intersection(&own.area, &window);
            // The part of the other object next to this one.
            let deep = region::offset(&on_here, -mm, Join::Round);
            // Enough overlap already: this one goes that deep into it (or
            // across it, if it is too narrow for that).
            let size = |a: &[Region]| a.iter().map(Region::area).sum::<f64>();
            let enough = match deep.is_empty() {
                false => size(&region::intersection(&own_here, &deep)) > 0.01,
                true => size(&region::intersection(&own_here, &on_here)) > 0.3 * size(&on_here).min(mm * mm),
            };
            if enough {
                return;
            }
            let near = region::offset(&own_here, mm + gap, Join::Round);
            let mut new = region::intersection(&region::difference(&on_here, &deep), &near);
            if gap > 0.05 {
                // The gap: what is closed when both grow and shrink again.
                let both = region::union(&own_here, &on_here);
                let grown = region::offset(&both, gap / 2.0 + 0.1, Join::Round);
                let closed = region::offset(&grown, -(gap / 2.0 + 0.1), Join::Round);
                new = region::union(&new, &region::difference(&closed, &on_here));
            }
            // (A little wider, so no hairline stays between the parts.)
            let new = region::union(&own.area, &region::offset(&new, 0.05, Join::Round));
            if let [one] = &new[..]
                && one.area() > own.area.iter().map(Region::area).sum::<f64>() + 0.1
            {
                *outer = Path::polygon(&one.outer);
                *holes = one.holes.iter().map(|h| Path::polygon(h)).collect();
            }
            return;
        }
    }
}

/// The middle line of a column, or of a line that sews as one, in even
/// steps. `None` for other objects (a column has at least two points).
fn column_middle(kind: &ObjectKind) -> Option<Vec<Point>> {
    let middle = match kind {
        ObjectKind::Satin { geometry, .. } => geometry.middle(),
        ObjectKind::Running { path, params } if params.border.is_some() => match &path.flatten(FLAT_MM)[..] {
            [line] if !line.closed => even_steps(line),
            _ => return None,
        },
        _ => return None,
    };
    (middle.len() > 1).then_some(middle)
}

/// Points at even steps of about 0.5 mm along an open line.
fn even_steps(line: &Polyline) -> Vec<Point> {
    let total = length(line);
    let n = (total / 0.5).ceil().clamp(1.0, 1.0e4) as usize;
    let mut out = Vec::with_capacity(n + 1);
    let mut before = 0.0;
    for (a, b) in line.segments() {
        let len = a.distance(b);
        while out.len() < n && out.len() as f64 * total / n as f64 <= before + len {
            let at = out.len() as f64 * total / n as f64 - before;
            out.push(a.lerp(b, if len > 0.0 { at / len } else { 0.0 }));
        }
        before += len;
    }
    out.extend(line.points.last());
    out
}

/// The column cut in two where its middle is nearest to `at`; a ring starts
/// and ends there. `None` if it does so already.
fn cut_column(kind: &ObjectKind, at: Point) -> Option<Vec<ObjectKind>> {
    match kind {
        ObjectKind::Satin { geometry, params } => {
            let new = match geometry.seam_at(at) {
                Some(g) => vec![g],
                None => geometry.split_at(at)?.to_vec(),
            };
            let of = |geometry| ObjectKind::Satin {
                geometry,
                params: params.clone(),
            };
            Some(new.into_iter().map(of).collect())
        }
        ObjectKind::Running { path, params } => {
            let mut path = path.clone();
            break_line(&mut path, at);
            let subs = path.subpaths();
            let of = |path| ObjectKind::Running {
                path,
                params: params.clone(),
            };
            (subs.len() == 2).then(|| subs.into_iter().map(of).collect())
        }
        _ => None,
    }
}

/// Breaks the line `path` at the point nearest to `at`, if it is not an end:
/// the walk along the lines can start and end there.
fn break_line(path: &mut Path, at: Point) {
    let mut nodes = NodePath::from_path(path);
    let Some((seg, t, _)) = nodes.nearest(at) else { return };
    let Some(sub) = nodes.subs.get(seg.sub) else { return };
    let end = |idx: usize| !sub.closed && (idx == 0 || idx + 1 == sub.nodes.len());
    let near = |idx: usize| sub.nodes.get(idx).is_some_and(|p| p.distance(at) < 0.1);
    let last = seg.idx + 1;
    if (near(seg.idx) && end(seg.idx)) || (near(last) && end(last)) {
        return;
    }
    let node = |idx: usize| Some(NodeId { sub: seg.sub, idx });
    let id = if near(seg.idx) {
        node(seg.idx)
    } else if last < sub.nodes.len() && near(last) {
        node(last)
    } else {
        nodes.insert_node(seg, t)
    };
    if id.is_some_and(|id| nodes.break_at(id)) {
        *path = nodes.to_path();
    }
}

/// Makes the end of the column near `at` longer, so it goes `mm` into the
/// object `on`. Returns `false` if the column has no end there. An end that
/// is far enough in it does not change.
fn longer(g: &mut SatinGeometry, at: Point, on: &Shape, mm: f64) -> bool {
    let rail = |p: &Path| {
        let mut all = p.flatten(0.05);
        (all.len() == 1 && !all[0].closed && all[0].points.len() > 1).then(|| all.remove(0).points)
    };
    let (Some(mut a), Some(mut b)) = (rail(&g.rail_a), rail(&g.rail_b)) else {
        return false;
    };
    // The nearer end.
    let mid = |k: fn(&Vec<Point>) -> Point| k(&a).midpoint(k(&b));
    let first = |v: &Vec<Point>| v[0];
    let last = |v: &Vec<Point>| v[v.len() - 1];
    let start = mid(first).distance(at) < mid(last).distance(at);
    if !start {
        a.reverse();
        b.reverse();
    }
    let (pa, pb) = (a[0], b[0]);
    let end = pa.midpoint(pb);
    if end.distance(at) > pa.distance(pb) / 2.0 + GAP_MM {
        return false;
    }
    // The direction out of the end: of both rails, over the overlap.
    let back = |r: &[Point]| {
        let mut left = mm.max(1.0);
        for w in r.windows(2) {
            let d = w[0].distance(w[1]);
            if left <= d {
                return w[0].lerp(w[1], left / d.max(1e-9));
            }
            left -= d;
        }
        r[r.len() - 1]
    };
    let Some(dir) = (end - back(&a).midpoint(back(&b))).normalized() else {
        return false;
    };
    // How far the end is in the other object now: from -GAP_MM (a gap).
    let step = 0.1;
    let n = (mm / step).ceil() as i64;
    let gap = (GAP_MM / step).ceil() as i64;
    let depth = (-n..=gap).find(|k| on.contains(end + dir * (*k as f64 * step)));
    let Some(k) = depth else {
        // The end goes past the other object, or next to it.
        return true;
    };
    let more = mm + k as f64 * step;
    if more > step / 2.0 {
        let longer = |path: &mut Path, p: Point| {
            let to = p + dir * more;
            if start {
                let mut new = Path::new().move_to(to).line_to(p);
                new.cmds.extend(path.cmds.iter().skip(1).copied());
                *path = new;
            } else {
                *path = std::mem::take(path).line_to(to);
            }
        };
        // The stitches at the old end keep their direction.
        g.rungs.push((pa, pb));
        longer(&mut g.rail_a, pa);
        longer(&mut g.rail_b, pb);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FillParams, Rgb, SatinParams, ThreadId};

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn column(a: Point, b: Point) -> ObjectKind {
        ObjectKind::Satin {
            geometry: SatinGeometry::from_centerline(&Path::new().move_to(a).line_to(b), 4.0),
            params: SatinParams::default(),
        }
    }

    fn square(c: Point, r: f64) -> ObjectKind {
        ObjectKind::Fill {
            outer: Path::rect(BBox::new(c - p(r, r), c + p(r, r))),
            holes: Vec::new(),
            params: FillParams::default(),
        }
    }

    fn line(a: Point, b: Point) -> ObjectKind {
        ObjectKind::Running {
            path: Path::new().move_to(a).line_to(b),
            params: RunningParams::default(),
        }
    }

    /// A line breaks at a node or between two nodes, but not at its ends. A
    /// ring breaks at each of its nodes.
    #[test]
    fn a_line_breaks_where_the_walk_starts() {
        let open = Path::new()
            .move_to(p(0.0, 0.0))
            .line_to(p(10.0, 0.0))
            .line_to(p(20.0, 0.0));
        let ends = |at: Point| -> Vec<(Point, Point)> {
            let mut path = open.clone();
            break_line(&mut path, at);
            let subs = path.subpaths().into_iter();
            subs.map(|s| {
                let q: Vec<Point> = s.points().collect();
                (q[0], q[q.len() - 1])
            })
            .collect()
        };
        let (a, b) = (p(0.0, 0.0), p(20.0, 0.0));
        assert_eq!(ends(a), [(a, b)]);
        assert_eq!(ends(b), [(a, b)]);
        for x in [10.0, 5.0, 15.0] {
            let parts = ends(p(x, 0.0));
            assert_eq!(parts.len(), 2, "{x}");
            assert!(parts[0].1.distance(p(x, 0.0)) < 1e-6 && parts[1].0.distance(p(x, 0.0)) < 1e-6);
        }
        let ring = Path::rect(BBox::new(p(0.0, 0.0), p(10.0, 10.0)));
        for at in [p(0.0, 0.0), p(10.0, 10.0), p(5.0, 0.0)] {
            let mut path = ring.clone();
            break_line(&mut path, at);
            let q: Vec<Point> = path.points().collect();
            assert!(!path.is_closed(), "{at:?}");
            assert!(
                q[0].distance(at) < 1e-6 && q[q.len() - 1].distance(at) < 1e-6,
                "{at:?}: {q:?}"
            );
        }
    }

    fn design(kinds: Vec<ObjectKind>) -> (Design, ThreadId, Vec<ObjectId>) {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let ids = kinds.into_iter().map(|k| d.add_object(t, k)).collect();
        (d, t, ids)
    }

    fn area(d: &Design, id: ObjectId) -> f64 {
        area_of(&d.object(id).unwrap().kind)
            .unwrap()
            .iter()
            .map(Region::area)
            .sum()
    }

    #[test]
    fn the_overlap_goes_under_the_other_object() {
        // A column that ends at the edge of a fill, one that ends 1 mm
        // before it, and one that is in it already.
        for (end, more) in [(0.0, 1.0), (-1.0, 2.0), (2.0, 0.0)] {
            let (mut d, _, ids) = design(vec![square(p(10.0, 0.0), 10.0), column(p(-20.0, 0.0), p(end, 0.0))]);
            let before = area(&d, ids[1]);
            let made = d.branch_objects(&ids, 1.0).unwrap();
            assert_eq!((made.ids.len(), made.far, made.left, made.reordered), (2, 0, 0, 0));
            let longer = (area(&d, ids[1]) - before) / 4.0;
            assert!((longer - more).abs() < 0.11, "{end}: {longer}");
            assert!((area(&d, ids[0]) - 400.0).abs() < 1e-6, "the fill stays");
            // No overlap: the shapes stay.
            let (mut d, _, ids) = design(vec![square(p(10.0, 0.0), 10.0), column(p(-20.0, 0.0), p(end, 0.0))]);
            d.branch_objects(&ids, 0.0).unwrap();
            assert_eq!(area(&d, ids[1]), before);
        }
        // Two fills side by side: one goes under the other one.
        let (mut d, _, ids) = design(vec![square(p(0.0, 0.0), 10.0), square(p(20.0, 0.0), 10.0)]);
        d.branch_objects(&ids, 1.0).unwrap();
        let all = area(&d, ids[0]) + area(&d, ids[1]);
        assert!((all - 820.0).abs() < 2.0, "{all}");
        // With a gap of 1 mm.
        let (mut d, _, ids) = design(vec![square(p(0.0, 0.0), 10.0), square(p(21.0, 0.0), 10.0)]);
        d.branch_objects(&ids, 1.0).unwrap();
        let all = area(&d, ids[0]) + area(&d, ids[1]);
        assert!((all - 840.0).abs() < 3.0, "{all}");
    }

    #[test]
    fn objects_that_lie_on_each_other_keep_their_order() {
        // A small fill on a large one: the large one must sew first.
        let (mut d, _, ids) = design(vec![square(p(0.0, 0.0), 20.0), square(p(17.0, 0.0), 6.0)]);
        let made = d.branch_objects(&ids, 1.0).unwrap();
        assert_eq!(made.reordered, 0);
        assert_eq!(made.ids, [ids[1], ids[0]]);
        assert_eq!(d.objects()[0].id, ids[0], "also in the list");
        assert_eq!(d.inserted()[&ids[0]].host, ids[1]);
    }

    #[test]
    fn lines_join_and_far_or_other_objects_stay_alone() {
        let (mut d, _, mut ids) = design(vec![
            line(p(0.0, 0.0), p(10.0, 0.0)),
            line(p(10.0, 0.0), p(10.0, 10.0)),
            column(p(0.0, 0.0), p(-20.0, 0.0)),
            column(p(100.0, 0.0), p(120.0, 0.0)),
            column(p(0.0, 5.0), p(0.0, 25.0)),
            column(p(0.0, -5.0), p(0.0, -25.0)),
        ]);
        let blue = d.add_thread("Blue", Rgb(0, 0, 200));
        d.object_mut(ids[4]).unwrap().thread = blue;
        d.object_mut(ids[5]).unwrap().locked = true;
        let made = d.branch_objects(&ids, 1.0).unwrap();
        assert_eq!((made.ids.len(), made.far, made.left), (3, 1, 2));
        assert!(d.object(ids[1]).is_none(), "the two lines are one now");
        assert!(d.object(ids[4]).unwrap().group.is_none());
        let group = d.object(ids[0]).unwrap().group;
        assert!(group.is_some() && made.ids.iter().all(|id| d.object(*id).unwrap().group == group));
        // Wrong or too few objects.
        ids.truncate(1);
        assert_eq!(d.branch_objects(&ids, 1.0), Err(BranchError::TooFew));
        assert_eq!(d.branch_objects(&[], 1.0), Err(BranchError::TooFew));
        // Wrong overlaps.
        for mm in [f64::NAN, -5.0, 1e9] {
            let (mut d, _, ids) = design(vec![square(p(10.0, 0.0), 10.0), column(p(-20.0, 0.0), p(0.0, 0.0))]);
            d.branch_objects(&ids, mm).unwrap();
            assert!(d.objects().iter().all(|o| area(&d, o.id).is_finite()));
            assert!(area(&d, ids[1]) < 105.0);
        }
    }

    /// The branch does not change what lies on top (the independent review):
    /// red A, blue B on it, red C on B.
    #[test]
    fn objects_of_other_colors_stay_over_and_under() {
        let stack = |c: Point| {
            let (mut d, _, ids) = design(vec![
                square(p(0.0, 0.0), 10.0),
                square(p(12.0, 0.0), 6.0),
                square(c, 3.0),
            ]);
            let blue = d.add_thread("Blue", Rgb(0, 0, 200));
            d.object_mut(ids[1]).unwrap().thread = blue;
            (d, ids)
        };
        let (mut d, ids) = stack(p(12.0, 0.0));
        let before = d.clone();
        assert_eq!(d.branch_objects(&[ids[0], ids[2]], 1.0), Err(BranchError::Covered));
        let order = |d: &Design| d.objects().iter().map(|o| o.id).collect::<Vec<_>>();
        assert_eq!(order(&d), order(&before));
        // One more red object on the other side: A and it join, C stays.
        let mut d = before;
        let more = d.add_object(d.object(ids[0]).unwrap().thread, square(p(-13.0, 0.0), 3.0));
        let made = d.branch_objects(&[ids[0], ids[2], more], 1.0).unwrap();
        assert_eq!((made.ids.len(), made.covered), (2, 1));
        let at = |id| d.index_of(id).unwrap();
        assert!(at(ids[0]) < at(ids[1]) && at(ids[1]) < at(ids[2]));
        assert!(d.object(ids[2]).unwrap().group.is_none());
    }

    #[test]
    fn a_ring_starts_where_it_joins() {
        let ring = SatinGeometry::from_closed_centerline(&Path::ellipse(p(0.0, 0.0), 15.0, 15.0), 3.0, 1.5).unwrap();
        assert!(ring.is_ring());
        let ring = ObjectKind::Satin {
            geometry: ring,
            params: SatinParams::default(),
        };
        // A small column on each of four sides: one is the first object, or
        // the ring is.
        for (a, b) in [
            (p(0.0, 16.5), p(0.0, 30.0)),
            (p(0.0, -16.5), p(0.0, -30.0)),
            (p(-16.5, 0.0), p(-30.0, 0.0)),
        ] {
            let (mut d, _, ids) = design(vec![ring.clone(), column(a, b), square(p(40.0, 0.0), 1.0)]);
            let before = area(&d, ids[0]);
            // The ring sews inside the column when it must keep under it.
            d.branch_objects(&ids[..2], 1.0).unwrap();
            assert!((area(&d, ids[0]) - before).abs() < 0.5);
            if d.inserted().contains_key(&ids[0]) {
                let Some(ObjectKind::Satin { geometry, .. }) = d.object(ids[0]).map(|o| &o.kind) else {
                    panic!()
                };
                assert!(geometry.middle()[0].distance(a) < 4.0);
            }
        }
        let geometry =
            SatinGeometry::from_closed_centerline(&Path::ellipse(p(0.0, 0.0), 15.0, 15.0), 3.0, 1.5).unwrap();
        for at in [p(0.0, 15.0), p(0.0, -15.0), p(-15.0, 0.0)] {
            let g = geometry.seam_at(at).unwrap_or_else(|| geometry.clone());
            assert!(g.is_ring() && g.middle()[0].distance(at) < 0.6, "{at:?}");
        }
        assert!(geometry.split_at(p(0.0, 15.0)).is_none());
    }

    #[test]
    fn a_column_that_joins_with_its_middle_becomes_two() {
        // The letter H.
        let (mut d, _, ids) = design(vec![
            column(p(0.0, 0.0), p(0.0, 40.0)),
            column(p(25.0, 0.0), p(25.0, 40.0)),
            column(p(2.0, 20.0), p(23.0, 20.0)),
        ]);
        let made = d.branch_objects(&ids, 0.0).unwrap();
        assert_eq!(made.ids.len(), 4);
        let all: f64 = made.ids.iter().map(|id| area(&d, *id)).sum();
        assert!((all - 404.0).abs() < 0.5, "{all}");
        assert_eq!(d.inserted().len(), 3);
        // The start and the end of each one but the first are where it
        // joins.
        for id in &made.ids[1..] {
            let o = d.object(*id).unwrap();
            assert!(o.start.is_some() && o.start == o.end);
        }
    }
}
