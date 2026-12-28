//! Sew-order operations for the Sequence panel.
//!
//! Sew order is also stacking order: an object that sews later lies on top
//! of the objects before it. "Forward" means later in the sew order (on top),
//! "backward" means earlier (below).
//!
//! All operations keep the relative order of the objects that they move.

use std::collections::BTreeSet;
use std::sync::Arc;

use emb_geom::{BBox, Point};

use crate::{Design, DesignObject, ObjectId, SewUnit, ThreadId};

/// Direction for [`Design::step_objects`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// One place earlier in the sew order.
    Backward,
    /// One place later in the sew order.
    Forward,
}

impl Design {
    fn order(&self) -> Vec<ObjectId> {
        self.objects.iter().map(|o| o.id).collect()
    }

    /// Moves the objects in `ids` so that they sew just before `before`, or at
    /// the end if `before` is `None`. The moved objects keep their current
    /// relative order. If `before` is one of the moved objects, the target is
    /// the next object after it that does not move.
    ///
    /// Returns `true` if the sew order changed.
    pub fn move_objects_before(&mut self, ids: &[ObjectId], before: Option<ObjectId>) -> bool {
        let moving: BTreeSet<ObjectId> = ids.iter().copied().collect();
        let old = self.order();
        let target = before.and_then(|b| {
            let start = self.index_of(b)?;
            self.objects[start..]
                .iter()
                .map(|o| o.id)
                .find(|id| !moving.contains(id))
        });
        let (moved, mut rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.objects)
            .into_iter()
            .partition(|o| moving.contains(&o.id));
        let at = target
            .and_then(|t| rest.iter().position(|o| o.id == t))
            .unwrap_or(rest.len());
        rest.splice(at..at, moved);
        self.objects = rest;
        self.order() != old
    }

    /// Moves the objects so that the first of them sews at `place` (from 0)
    /// in the sew order, and the others just after it in their order. A
    /// place past the end puts them at the end (the number of a row of the
    /// Sequence panel that the user types; the testers of 2026-12-17).
    ///
    /// Returns `true` if the sew order changed.
    pub fn move_objects_to_place(&mut self, ids: &[ObjectId], place: usize) -> bool {
        let before = self
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|id| !ids.contains(id))
            .nth(place);
        self.move_objects_before(ids, before)
    }

    /// Moves the objects to the start of the sew order (bottom of the stack).
    pub fn move_objects_to_start(&mut self, ids: &[ObjectId]) -> bool {
        let first = self.objects.first().map(|o| o.id);
        self.move_objects_before(ids, first)
    }

    /// Moves the objects to the end of the sew order (top of the stack).
    pub fn move_objects_to_end(&mut self, ids: &[ObjectId]) -> bool {
        self.move_objects_before(ids, None)
    }

    /// Moves each object one place past its neighbor that is not in `ids`.
    /// Returns `true` if the sew order changed.
    pub fn step_objects(&mut self, ids: &[ObjectId], step: Step) -> bool {
        let sel: BTreeSet<ObjectId> = ids.iter().copied().collect();
        let n = self.objects.len();
        let mut changed = false;
        match step {
            Step::Backward => {
                for i in 1..n {
                    if sel.contains(&self.objects[i].id) && !sel.contains(&self.objects[i - 1].id) {
                        self.objects.swap(i, i - 1);
                        changed = true;
                    }
                }
            }
            Step::Forward => {
                for i in (0..n.saturating_sub(1)).rev() {
                    if sel.contains(&self.objects[i].id) && !sel.contains(&self.objects[i + 1].id) {
                        self.objects.swap(i, i + 1);
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    /// Puts the objects in exactly the given order, at the position of the
    /// earliest of them. Use this for "sequence by click order".
    pub fn sequence_in_order(&mut self, ids: &[ObjectId]) -> bool {
        let wanted: Vec<ObjectId> = {
            let mut seen = BTreeSet::new();
            ids.iter()
                .copied()
                .filter(|id| self.index_of(*id).is_some() && seen.insert(*id))
                .collect()
        };
        if wanted.len() < 2 {
            return false;
        }
        let old = self.order();
        let set: BTreeSet<ObjectId> = wanted.iter().copied().collect();
        let first_pos = self.objects.iter().position(|o| set.contains(&o.id)).unwrap_or(0);
        let (mut moved, mut rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.objects)
            .into_iter()
            .partition(|o| set.contains(&o.id));
        moved.sort_by_key(|o| wanted.iter().position(|w| *w == o.id));
        // Objects before `first_pos` are all in `rest`, so the index is the same.
        rest.splice(first_pos..first_pos, moved);
        self.objects = rest;
        self.order() != old
    }

    /// Number of color changes that a perfect grouping by color could remove:
    /// the threads that sew one after the other minus distinct threads. Some of
    /// them can be in the way of what is on top:
    /// [`Design::mergeable_color_changes`] is the number that
    /// [`Design::optimize_color_changes`] removes.
    pub fn avoidable_color_changes(&self) -> usize {
        let blocks = self.threads_in_a_row();
        let distinct: BTreeSet<ThreadId> = blocks.iter().copied().collect();
        blocks.len() - distinct.len()
    }

    /// The threads that sew one after the other, those of the objects that
    /// sew inside another one at their places (ADR 0284).
    pub fn threads_in_a_row(&self) -> Vec<ThreadId> {
        in_a_row(&self.sew_units())
    }

    /// The number of color changes that [`Design::optimize_color_changes`]
    /// removes (it works on a copy).
    pub fn mergeable_color_changes(&self) -> usize {
        if self.avoidable_color_changes() == 0 {
            return 0;
        }
        let count = |d: &Design| d.threads_in_a_row().len();
        let mut copy = self.clone();
        copy.optimize_color_changes();
        count(self).saturating_sub(count(&copy))
    }

    /// Reduces color changes without changing what is on top of what.
    ///
    /// Each object moves back to join the last earlier block of the same
    /// thread (an object with more threads: to the place where the first and
    /// the last of them save the most changes), but only if it does not
    /// overlap any object that it would move under. Overlapping objects keep their layer order. Two objects
    /// overlap if the boxes of their stitches meet ([`sew_box`]) and their
    /// covers ([`Cover`]) are nearer than [`NEAR_MM`]; an object with no
    /// known cover (a sketch, a cross-stitch object, a ripple, a cut line)
    /// overlaps all that its box meets. It never puts an object
    /// below one that it overlaps. (Boxes only kept almost all the color
    /// changes of a design of many shapes: the testers of P24.) An object
    /// goes with those that sew inside it, as one.
    pub fn optimize_color_changes(&mut self) -> bool {
        if self.avoidable_color_changes() == 0 {
            return false;
        }
        let old = self.order();
        let units = self.sew_units();
        let items: Vec<SewUnit> = units.iter().filter(|u| u.sews()).cloned().collect();
        // The first and the last thread of each unit of `out`: the threads
        // between them change in each order.
        let mut ends: Vec<(ThreadId, ThreadId)> = Vec::with_capacity(items.len());
        let mut out: Vec<SewUnit> = Vec::with_capacity(items.len());
        let mut boxes: Vec<Option<BBox>> = Vec::with_capacity(items.len());
        // The covers, made when two boxes meet.
        let mut covers: Vec<Option<Option<Vec<Cover>>>> = Vec::with_capacity(items.len());
        let mut seen: BTreeSet<ThreadId> = BTreeSet::new();

        for obj in items {
            let bb = (obj.objects.iter())
                .filter_map(|o| sew_box(&o.kind))
                .reduce(BBox::union);
            let mut cover: Option<Option<Vec<Cover>>> = None;
            let (head, tail) = obj.ends();
            // The changes that the object makes at place `i`.
            let cost = |ends: &[(ThreadId, ThreadId)], i: usize| -> i32 {
                let (a, b) = (i.checked_sub(1).map(|k| ends[k].1), ends.get(i).map(|e| e.0));
                let change = |x: Option<ThreadId>, y: Option<ThreadId>| {
                    i32::from(matches!((x, y), (Some(x), Some(y)) if x != y))
                };
                change(a, Some(head)) + change(Some(tail), b) - change(a, b)
            };
            // Walk back from the end. Stop at the first overlap; take the
            // place with the fewest changes, the nearest to the end of them.
            // A thread that sews for the first time has nothing to join.
            let mut insert_at = None;
            let first = !seen.contains(&head) && !seen.contains(&tail);
            seen.extend([head, tail]);
            let mut best = cost(&ends, out.len());
            // One thread joins or not. More can also come between two blocks.
            let least = if head == tail { 0 } else { -1 };
            for j in (0..out.len()).rev() {
                if first || best <= least {
                    break;
                }
                let boxes_meet = match (&bb, &boxes[j]) {
                    (Some(a), Some(b)) => a.intersects(b),
                    _ => false,
                };
                if boxes_meet {
                    let a = cover.get_or_insert_with(|| covers_of(&obj));
                    let b = covers[j].get_or_insert_with(|| covers_of(&out[j]));
                    let overlaps = match (a, b) {
                        (Some(a), Some(b)) => a.iter().any(|a| b.iter().any(|b| a.near(b))),
                        _ => true,
                    };
                    if overlaps {
                        break;
                    }
                }
                // Free to sew before object `j`.
                let c = cost(&ends, j);
                if c < best {
                    best = c;
                    insert_at = Some(j);
                }
            }
            match insert_at {
                Some(i) if i < out.len() => {
                    out.insert(i, obj);
                    ends.insert(i, (head, tail));
                    boxes.insert(i, bb);
                    covers.insert(i, cover);
                }
                _ => {
                    out.push(obj);
                    ends.push((head, tail));
                    boxes.push(bb);
                    covers.push(cover);
                }
            }
        }
        // Objects with more threads, or inside another one: never more changes
        // than before, and no new order for nothing.
        let many = |u: &SewUnit| u.threads.len() > 1 || u.objects.len() > 1;
        let more = out.iter().any(many) && in_a_row(&out).len() >= in_a_row(&units).len();
        if !more {
            self.objects = in_places(units, out);
        }
        self.order() != old
    }

    /// Groups all objects by thread, in order of first use. This gives the
    /// fewest color changes, but it can put an object below an object that
    /// it overlapped before. Prefer [`Design::optimize_color_changes`].
    /// With objects of more threads, it changes nothing if the order of now has
    /// as few color changes. The cut lines of a borer keep their place: what
    /// sews before a cut stays before it, and what sews after it stays after it
    /// (a border must not get the knife, ADR 0334).
    pub fn group_by_color(&mut self) -> bool {
        let old = self.order();
        let all = self.sew_units();
        let units: Vec<SewUnit> = all.iter().filter(|u| u.sews()).cloned().collect();
        let cuts = |u: &SewUnit| u.threads.iter().any(|t| self.is_borer(*t));
        let mut out: Vec<SewUnit> = Vec::with_capacity(units.len());
        for part in units.chunk_by(|a, b| cuts(a) == cuts(b)) {
            let order = if cuts(&part[0]) {
                (0..part.len()).collect()
            } else {
                by_color(part)
            };
            out.extend(order.into_iter().map(|i| part[i].clone()));
        }
        self.objects = in_places(all, out);
        self.order() != old
    }

    /// The thread is the borer of the machine (ADR 0334).
    pub fn is_borer(&self, t: ThreadId) -> bool {
        self.thread(t).is_some_and(|t| t.borer)
    }
}

/// The objects of `all` with its units that sew in the order `sewn`. What does
/// not sew (rhinestones, artwork, a sketch) stays at its place: it has no
/// color change.
fn in_places(all: Vec<SewUnit>, sewn: Vec<SewUnit>) -> Vec<Arc<DesignObject>> {
    let mut sewn = sewn.into_iter();
    all.into_iter()
        .filter_map(|u| if u.sews() { sewn.next() } else { Some(u) })
        .flat_map(|u| u.objects)
        .collect()
}

/// The places of `units` in an order by thread ([`Design::group_by_color`]).
fn by_color(units: &[SewUnit]) -> Vec<usize> {
    let mut thread_order: Vec<ThreadId> = Vec::new();
    for t in units.iter().flat_map(|u| <[ThreadId; 2]>::from(u.ends())) {
        if !thread_order.contains(&t) {
            thread_order.push(t);
        }
    }
    let ends: Vec<(ThreadId, ThreadId)> = units.iter().map(SewUnit::ends).collect();
    let same: Vec<usize> = (0..ends.len()).collect();
    if units.iter().all(|u| u.objects.len() == 1) && ends.iter().all(|e| e.0 == e.1) {
        // A stable sort keeps the order inside each color.
        let mut out = same;
        out.sort_by_key(|&i| thread_order.iter().position(|t| *t == ends[i].0));
        return out;
    }
    // From color to color: all objects of one color, then an object that
    // starts with it and ends with another one. With no such object, a
    // color that no object leads to, else the first one that is left.
    let mut left: Vec<usize> = (0..ends.len()).collect();
    let mut out: Vec<usize> = Vec::with_capacity(ends.len());
    let mut now: Option<ThreadId> = None;
    while !left.is_empty() {
        let of = |t: ThreadId, one: bool| left.iter().position(|&i| ends[i].0 == t && (ends[i].1 == t) == one);
        let next = now.and_then(|t| of(t, true).or_else(|| of(t, false)));
        let next = next.unwrap_or_else(|| {
            let led_to = |t: ThreadId| left.iter().any(|&i| ends[i].1 == t && ends[i].0 != t);
            let mut starts = thread_order.iter().filter(|t| left.iter().any(|&i| ends[i].0 == **t));
            let first = starts.clone().next().copied();
            let t = starts.find(|t| !led_to(**t)).copied().or(first);
            t.and_then(|t| of(t, true).or_else(|| of(t, false))).unwrap_or(0)
        });
        let i = left.remove(next);
        now = Some(ends[i].1);
        out.push(i);
    }
    let changes = |order: &[usize]| {
        let mut v: Vec<ThreadId> = (order.iter().flat_map(|&i| <[ThreadId; 2]>::from(ends[i]))).collect();
        v.dedup();
        v.len()
    };
    if changes(&out) >= changes(&same) { same } else { out }
}

/// The threads of the units one after the other, with no thread two times in
/// a row.
fn in_a_row(units: &[SewUnit]) -> Vec<ThreadId> {
    let mut v: Vec<ThreadId> = (units.iter().filter(|u| u.sews()))
        .flat_map(|u| u.threads.iter().copied())
        .collect();
    v.dedup();
    v
}

/// The covers of the objects of `u`; `None` if one of them is not known.
fn covers_of(u: &SewUnit) -> Option<Vec<Cover>> {
    u.objects.iter().map(|o| Cover::of(o)).collect()
}

/// What an object covers, for the order of colors: the rings of its area
/// (or of each part of its letters), or the lines of the stitches of a run
/// or a stitch object, each with the reach of its stitches out of it
/// ([`out_of_shape`] and half of [`NEAR_MM`]). Two covers overlap when
/// their edges and lines are nearer than their reaches together, or when
/// one is inside the other ([`Cover::near`]).
/// No polygon operation: a design of 2,000 shapes is counted in a fraction
/// of a second (the audit of P24).
struct Cover {
    /// The box of the cover, with the reach of its segments.
    bbox: BBox,
    /// The areas, each a set of rings by the even-odd rule (the parts of
    /// lettering can overlap, so each part is an area of its own).
    areas: Vec<Vec<Vec<Point>>>,
    /// The segments of the rings and the lines, by their least x.
    segs: Vec<Seg>,
    /// The longest extent of a segment along x.
    longest: f64,
    /// The largest reach of a segment.
    reach: f64,
    /// One point of each ring and line.
    probes: Vec<Point>,
}

/// A segment of a cover and the distance that it reaches, mm.
struct Seg {
    a: Point,
    b: Point,
    reach: f64,
    lo: f64,
    hi: f64,
}

impl Cover {
    /// The cover of `o`; `None` if it is not known (a kind with no area and
    /// no stitch lines, a ripple, a cut line: the box counts).
    fn of(o: &crate::DesignObject) -> Option<Cover> {
        let mut pieces = Vec::new();
        cover_pieces(&o.kind, &mut pieces)?;
        let mut bbox: Option<BBox> = None;
        let (mut segs, mut areas, mut probes) = (Vec::new(), Vec::new(), Vec::new());
        for Piece { area, rings, reach } in pieces {
            let rings: Vec<Vec<Point>> = rings.into_iter().filter(|r| !r.is_empty()).collect();
            for r in &rings {
                probes.push(r[0]);
                let n = r.len();
                let pairs = if area { n } else { n.saturating_sub(1) };
                for k in 0..pairs.max(1) {
                    let (a, b) = (r[k], r[(k + 1) % n]);
                    segs.push(Seg {
                        a,
                        b,
                        reach,
                        lo: a.x.min(b.x),
                        hi: a.x.max(b.x),
                    });
                }
                if let Some(b) = BBox::from_points(r.iter().copied()) {
                    let b = b.expand(reach);
                    bbox = Some(bbox.map_or(b, |x| x.union(b)));
                }
            }
            if area && !rings.is_empty() {
                areas.push(rings);
            }
        }
        segs.sort_by(|p, q| p.lo.total_cmp(&q.lo));
        let longest = segs.iter().map(|g| g.hi - g.lo).fold(0.0, f64::max);
        let reach = segs.iter().map(|g| g.reach).fold(0.0, f64::max);
        Some(Cover {
            bbox: bbox?,
            areas,
            segs,
            longest,
            reach,
            probes,
        })
    }

    /// `true` if the covers overlap: two segments are nearer than their
    /// reaches, or a ring or line of one is in the area of the other. (If
    /// no edges are near, each ring and line of one is all inside or all
    /// outside the other, so one point of each tells.)
    fn near(&self, other: &Cover) -> bool {
        if !self.bbox.intersects(&other.bbox) {
            return false;
        }
        let (small, large) = if self.segs.len() <= other.segs.len() {
            (self, other)
        } else {
            (other, self)
        };
        for g in &small.segs {
            if g.hi + g.reach < large.bbox.min.x || g.lo - g.reach > large.bbox.max.x {
                continue;
            }
            // The segments of `large` whose least x can be near `g`.
            let reach = g.reach + large.reach;
            let from = large.segs.partition_point(|h| h.lo < g.lo - large.longest - reach);
            for h in &large.segs[from..] {
                if h.lo > g.hi + reach {
                    break;
                }
                let r = g.reach + h.reach;
                if h.hi < g.lo - r || h.lo > g.hi + r {
                    continue;
                }
                if g.a.y.min(g.b.y) > h.a.y.max(h.b.y) + r || h.a.y.min(h.b.y) > g.a.y.max(g.b.y) + r {
                    continue;
                }
                if segment_distance(g.a, g.b, h.a, h.b) < r {
                    return true;
                }
            }
        }
        let inside = |p: &[Point], areas: &[Vec<Vec<Point>>]| {
            p.iter()
                .any(|&q| areas.iter().any(|rings| emb_geom::region::rings_contain(rings, q)))
        };
        inside(&self.probes, &other.areas) || inside(&other.probes, &self.areas)
    }
}

/// A part of a [`Cover`]: the rings of an area or the lines of a run, and
/// the distance that its segments reach, mm.
struct Piece {
    area: bool,
    rings: Vec<Vec<Point>>,
    reach: f64,
}

/// Adds the pieces of the cover of `kind` to `out`; `None` if the cover is
/// not known.
fn cover_pieces(kind: &crate::ObjectKind, out: &mut Vec<Piece>) -> Option<()> {
    use crate::ObjectKind;
    let lines = |path: &emb_geom::Path| path.flatten(0.05).into_iter().map(|l| l.points).collect();
    let reach = out_of_shape(kind) + NEAR_MM / 2.0;
    match kind {
        ObjectKind::Running { path, params } => {
            if params.cut || params.ripple.is_some() {
                return None;
            }
            out.push(Piece {
                area: false,
                rings: lines(path),
                reach,
            });
        }
        ObjectKind::Stitches { path, .. } => out.push(Piece {
            area: false,
            rings: lines(path),
            reach,
        }),
        ObjectKind::Lettering(l) => {
            for part in l.parts() {
                cover_pieces(part, out)?;
            }
        }
        kind => out.push(Piece {
            area: true,
            rings: area_rings(kind)?,
            reach,
        }),
    }
    Some(())
}

/// The largest distance from a point of a rail of `g` to the other rail, mm.
fn widest(g: &crate::SatinGeometry) -> f64 {
    let flat = |p: &emb_geom::Path| p.flatten(0.1);
    let (a, b) = (flat(&g.rail_a), flat(&g.rail_b));
    let far = |from: &[emb_geom::Polyline], to: &[emb_geom::Polyline]| {
        from.iter()
            .flat_map(|l| &l.points)
            .map(|p| {
                to.iter()
                    .flat_map(|l| l.segments())
                    .map(|(x, y)| p.distance_to_segment(x, y))
                    .fold(f64::INFINITY, f64::min)
            })
            .filter(|d| d.is_finite())
            .fold(0.0, f64::max)
    };
    far(&a, &b).max(far(&b, &a))
}

/// How far the stitches of `kind` go out of its paths, mm: half the line of
/// a run, the width of a border or a motif along it, the pull compensation
/// of an area, the cover of appliqué out of its outline (the audit of
/// P24: a border along a line and the cover of appliqué were not in the
/// cover, so a merge could put an object under them).
fn out_of_shape(kind: &crate::ObjectKind) -> f64 {
    use crate::ObjectKind;
    match kind {
        ObjectKind::Running { params, .. } => {
            let mut r = LINE_MM / 2.0;
            if let Some(c) = params.sewn_cord() {
                r = r.max(CORD_MM).max(c.hold_width_mm() / 2.0);
            }
            if let Some(b) = &params.border {
                // The full width: the outer point of a mitre corner.
                r = r.max(b.width_mm.max(0.0) + b.column.pull_compensation_mm.max(0.0));
            }
            if let Some(m) = &params.motif {
                r = r.max(m.height_mm.max(0.0));
            }
            r + params.hand_mm.max(0.0) + params.hand_look.sound().across_mm
        }
        ObjectKind::Stitches { .. } => LINE_MM / 2.0,
        ObjectKind::Fill { params, .. } => params.pull_compensation_mm.max(0.0),
        ObjectKind::Satin { geometry, params } => {
            let mm = params
                .pull_compensation_mm
                .max(params.pull_b_mm.unwrap_or(0.0))
                .max(0.0);
            // The part of the width: from the widest place of the rails, if
            // the setting is used.
            let part = params.pull_percent.max(0.0);
            let width = if part > 0.0 { widest(geometry) } else { 0.0 };
            mm + width * part / 100.0
        }
        ObjectKind::Applique { params, .. } => {
            let cover = if params.cover {
                params.cover_outside_mm.max(0.0) + params.cover_satin.pull_compensation_mm.max(0.0)
            } else {
                0.0
            };
            cover.max(LINE_MM / 2.0)
        }
        ObjectKind::Lettering(l) => l.parts().map(out_of_shape).fold(0.0, f64::max),
        _ => 0.0,
    }
}

/// The box of the stitches of `kind` with half of [`NEAR_MM`] round it: two
/// objects whose boxes do not meet do not overlap.
fn sew_box(kind: &crate::ObjectKind) -> Option<BBox> {
    let bb = kind.control_bbox()?;
    let out = out_of_shape(kind) + NEAR_MM / 2.0;
    if let crate::ObjectKind::Running { params, .. } = kind
        && let Some(r) = &params.ripple
    {
        // The copies of a ripple move along its guide or round its target.
        let size = bb.width().max(bb.height());
        let far = BBox::from_points(r.guide.iter().chain(&r.target).copied()).map_or(bb, |g| bb.union(g.expand(size)));
        return Some(far.expand(out));
    }
    Some(bb.expand(out))
}

/// The rings of the area of `kind` by the even-odd rule: the flattened
/// paths of a fill, a satin or a vector (no polygon operation), and the
/// area of the other kinds (appliqué: the union of its pieces).
fn area_rings(kind: &crate::ObjectKind) -> Option<Vec<Vec<Point>>> {
    use crate::ObjectKind;
    let rings = |paths: &mut dyn Iterator<Item = &emb_geom::Path>| -> Vec<Vec<Point>> {
        paths
            .flat_map(|p| p.flatten(0.05))
            .map(|l| l.points)
            .filter(|r| r.len() >= 3)
            .collect()
    };
    let out = match kind {
        ObjectKind::Fill { outer, holes, .. } => rings(&mut std::iter::once(outer).chain(holes)),
        ObjectKind::Satin { .. } => rings(&mut std::iter::once(&crate::vector::area_outline(kind))),
        ObjectKind::Vector { path, style } => {
            if style.fill.is_none() && !path.subpaths().iter().any(emb_geom::Path::is_closed) {
                return None;
            }
            rings(&mut std::iter::once(path))
        }
        kind => crate::shaping::area_of(kind)?
            .into_iter()
            .flat_map(|r| std::iter::once(r.outer).chain(r.holes))
            .collect(),
    };
    (!out.is_empty()).then_some(out)
}

/// The distance between the segments `a`-`b` and `c`-`d`, mm.
fn segment_distance(a: Point, b: Point, c: Point, d: Point) -> f64 {
    let side = |p: Point, q: Point, r: Point| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    let (d1, d2) = (side(a, b, c), side(a, b, d));
    let (d3, d4) = (side(c, d, a), side(c, d, b));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
        return 0.0;
    }
    c.distance_to_segment(a, b)
        .min(d.distance_to_segment(a, b))
        .min(a.distance_to_segment(c, d))
        .min(b.distance_to_segment(c, d))
}

/// The width of the line of a run or of a stitch object in a [`Cover`] (a
/// thread and a little more), mm.
const LINE_MM: f64 = 0.6;
/// How far the zigzag over a cord goes from its line, mm (the width of the
/// zigzag, `emb_stitch::effects::CORD_ZIGZAG_MM`, as its side is not known).
const CORD_MM: f64 = 2.0;
/// Two objects nearer than this overlap for the order of colors, mm: the
/// pull compensation of an object sews out of its shape, and an object
/// that touches an area sews over its edge.
const NEAR_MM: f64 = 0.5;

#[cfg(test)]
mod tests {
    use emb_geom::{Path, Point};

    use super::*;
    use crate::{ObjectKind, RunningParams};

    /// A short line at `x`, so objects at different `x` do not overlap.
    fn line_at(x: f64) -> ObjectKind {
        ObjectKind::Running {
            path: Path::new()
                .move_to(Point::new(x, 0.0))
                .line_to(Point::new(x + 1.0, 0.0)),
            params: RunningParams::default(),
        }
    }

    /// Makes a design with one object per entry: (thread, x position).
    fn design(spec: &[(u32, f64)]) -> (Design, Vec<ObjectId>) {
        let mut d = Design::new("t");
        let ids = spec
            .iter()
            .map(|&(t, x)| d.add_object(ThreadId(t), line_at(x)))
            .collect();
        (d, ids)
    }

    fn order(d: &Design) -> Vec<u64> {
        d.objects().iter().map(|o| o.id.0).collect()
    }

    fn threads(d: &Design) -> Vec<u32> {
        d.objects().iter().map(|o| o.thread.0).collect()
    }

    #[test]
    fn move_before_keeps_relative_order() {
        let (mut d, id) = design(&[(0, 0.0), (0, 2.0), (0, 4.0), (0, 6.0), (0, 8.0)]);
        // Move 4 and 2 (given out of order) before 1.
        assert!(d.move_objects_before(&[id[3], id[1]], Some(id[0])));
        assert_eq!(order(&d), vec![2, 4, 1, 3, 5]);
        // To the end.
        assert!(d.move_objects_before(&[id[0]], None));
        assert_eq!(order(&d), vec![2, 4, 3, 5, 1]);
        // No change gives false.
        assert!(!d.move_objects_before(&[id[0]], None));
    }

    #[test]
    fn move_before_a_moved_object_uses_next_unmoved() {
        let (mut d, id) = design(&[(0, 0.0), (0, 2.0), (0, 4.0), (0, 6.0)]);
        // Drop objects 1 and 2 "before 2": target is 3, so the order does not change.
        assert!(!d.move_objects_before(&[id[0], id[1]], Some(id[1])));
        assert_eq!(order(&d), vec![1, 2, 3, 4]);
        // Drop 1 and 3 before 3: target is 4.
        assert!(d.move_objects_before(&[id[0], id[2]], Some(id[2])));
        assert_eq!(order(&d), vec![2, 1, 3, 4]);
    }

    #[test]
    fn move_to_a_typed_place() {
        let (mut d, id) = design(&[(0, 0.0), (0, 2.0), (0, 4.0), (0, 6.0), (0, 8.0)]);
        // 4 to the second place.
        assert!(d.move_objects_to_place(&[id[3]], 1));
        assert_eq!(order(&d), vec![1, 4, 2, 3, 5]);
        // 1 to the fourth place: later in the order.
        assert!(d.move_objects_to_place(&[id[0]], 3));
        assert_eq!(order(&d), vec![4, 2, 3, 1, 5]);
        // Two objects: the first at the first place, the other after it.
        assert!(d.move_objects_to_place(&[id[4], id[2]], 0));
        assert_eq!(order(&d), vec![3, 5, 4, 2, 1]);
        // Past the end: at the end. The same place: no change.
        assert!(d.move_objects_to_place(&[id[2]], 99));
        assert_eq!(order(&d), vec![5, 4, 2, 1, 3]);
        assert!(!d.move_objects_to_place(&[id[3]], 1));
    }

    #[test]
    fn start_end_and_step() {
        let (mut d, id) = design(&[(0, 0.0), (0, 2.0), (0, 4.0), (0, 6.0)]);
        d.move_objects_to_start(&[id[2]]);
        assert_eq!(order(&d), vec![3, 1, 2, 4]);
        d.move_objects_to_end(&[id[2], id[0]]);
        assert_eq!(order(&d), vec![2, 4, 3, 1]);

        // Step two adjacent objects back together.
        assert!(d.step_objects(&[id[2], id[0]], Step::Backward));
        assert_eq!(order(&d), vec![2, 3, 1, 4]);
        assert!(d.step_objects(&[id[1]], Step::Forward));
        assert_eq!(order(&d), vec![3, 2, 1, 4]);
        // Already at the end.
        assert!(!d.step_objects(&[id[3]], Step::Forward));
    }

    #[test]
    fn sequence_in_click_order() {
        let (mut d, id) = design(&[(0, 0.0), (0, 2.0), (0, 4.0), (0, 6.0), (0, 8.0)]);
        // Click order 5, 2, 4: they go to the position of 2 (the earliest).
        assert!(d.sequence_in_order(&[id[4], id[1], id[3]]));
        assert_eq!(order(&d), vec![1, 5, 2, 4, 3]);
        assert!(!d.sequence_in_order(&[id[0]]));
    }

    #[test]
    fn optimize_merges_blocks_when_nothing_overlaps() {
        // Red, blue, red, blue, all apart.
        let (mut d, _) = design(&[(0, 0.0), (1, 10.0), (0, 20.0), (1, 30.0)]);
        assert_eq!(d.color_blocks().len(), 4);
        assert_eq!(d.avoidable_color_changes(), 2);
        assert!(d.optimize_color_changes());
        assert_eq!(threads(&d), vec![0, 0, 1, 1]);
        assert_eq!(d.avoidable_color_changes(), 0);
    }

    #[test]
    fn optimize_merges_blocks_whose_boxes_meet_but_not_their_areas() {
        // The testers of P24: Merge Colors counted color changes and did
        // nothing, as the boxes of the shapes of a logo all meet. A red
        // ring, a blue dot in its hole, a red ring round the first.
        let ring = |r: f64| {
            let c = BBox::new(Point::new(-r, -r), Point::new(r, r));
            let h = BBox::new(Point::new(2.0 - r, 2.0 - r), Point::new(r - 2.0, r - 2.0));
            ObjectKind::Fill {
                outer: Path::rect(c),
                holes: vec![Path::rect(h)],
                params: Default::default(),
            }
        };
        let dot = ObjectKind::Fill {
            outer: Path::rect(BBox::new(Point::new(-1.0, -1.0), Point::new(1.0, 1.0))),
            holes: Vec::new(),
            params: Default::default(),
        };
        let mut d = Design::new("t");
        d.add_object(ThreadId(0), ring(5.0));
        d.add_object(ThreadId(1), dot.clone());
        d.add_object(ThreadId(0), ring(10.0));
        assert_eq!(d.mergeable_color_changes(), 1);
        assert!(d.optimize_color_changes());
        assert_eq!(threads(&d), vec![0, 0, 1]);
        // A red patch on top of the dot stays on top.
        let patch = ObjectKind::Fill {
            outer: Path::rect(BBox::new(Point::new(-2.0, -2.0), Point::new(2.0, 2.0))),
            holes: Vec::new(),
            params: Default::default(),
        };
        let mut d = Design::new("t");
        d.add_object(ThreadId(0), ring(5.0));
        d.add_object(ThreadId(1), dot);
        d.add_object(ThreadId(0), patch);
        assert_eq!(d.avoidable_color_changes(), 1);
        assert_eq!(d.mergeable_color_changes(), 0);
        assert!(!d.optimize_color_changes());
    }

    /// The covers of runs and areas: a run in the hole of a ring does not
    /// overlap it, a run across its edge and a run inside it do; two runs
    /// overlap where they cross or come near.
    #[test]
    fn covers_of_runs_and_areas() {
        let mut d = Design::new("t");
        let ring = ObjectKind::Fill {
            outer: Path::rect(BBox::new(Point::new(-5.0, -5.0), Point::new(5.0, 5.0))),
            holes: vec![Path::rect(BBox::new(Point::new(-3.0, -3.0), Point::new(3.0, 3.0)))],
            params: Default::default(),
        };
        let run = |a: (f64, f64), b: (f64, f64)| ObjectKind::Running {
            path: Path::new().move_to(Point::new(a.0, a.1)).line_to(Point::new(b.0, b.1)),
            params: RunningParams::default(),
        };
        let ids = [
            d.add_object(ThreadId(0), ring),
            d.add_object(ThreadId(1), run((-2.0, 0.0), (2.0, 0.0))),
            d.add_object(ThreadId(1), run((-2.0, 0.0), (8.0, 0.0))),
            d.add_object(ThreadId(1), run((-4.0, -4.5), (4.0, -4.5))),
            d.add_object(ThreadId(1), run((0.0, -2.0), (0.0, 2.0))),
            d.add_object(ThreadId(1), run((1.5, -2.0), (1.5, 2.0))),
        ];
        let cover = |i: usize| Cover::of(d.object(ids[i]).unwrap()).unwrap();
        assert!(!cover(0).near(&cover(1)), "a run in the hole");
        assert!(cover(0).near(&cover(2)), "a run across the edge");
        assert!(cover(0).near(&cover(3)), "a run inside the ring");
        assert!(cover(1).near(&cover(4)), "runs that cross");
        assert!(cover(1).near(&cover(5)), "runs that cross");
        assert!(!cover(4).near(&cover(5)), "runs 1.5 mm apart");
    }

    /// The audit of P24: the stitches of a border, of the cover of appliqué
    /// and of a cut line go out of their paths, so a merge must not put an
    /// object under them.
    #[test]
    fn covers_have_the_stitches_out_of_the_paths() {
        let square = |x: f64, y: f64, s: f64| Path::rect(BBox::new(Point::new(x, y), Point::new(x + s, y + s)));
        let dot = |x: f64, y: f64| ObjectKind::Fill {
            outer: square(x - 0.5, y - 0.5, 1.0),
            holes: Vec::new(),
            params: Default::default(),
        };
        let line = || Path::new().move_to(Point::new(0.0, 0.0)).line_to(Point::new(20.0, 0.0));
        // A blue dot far away, a red line with a border 4 mm wide, then a
        // blue dot 2 mm from the line: it must not move back under the
        // border.
        let border = ObjectKind::Running {
            path: line(),
            params: RunningParams {
                border: Some(crate::LineBorder::new(4.0, crate::ColumnPattern::Satin)),
                ..Default::default()
            },
        };
        let plain = ObjectKind::Running {
            path: line(),
            params: RunningParams::default(),
        };
        // A cut line keeps its place among all that its box meets.
        let slant = || {
            Path::new()
                .move_to(Point::new(0.0, 0.0))
                .line_to(Point::new(20.0, 20.0))
        };
        let cut = ObjectKind::Running {
            path: slant(),
            params: RunningParams {
                cut: true,
                ..Default::default()
            },
        };
        let applique = ObjectKind::Applique {
            pieces: vec![crate::AppliquePiece::new(square(-5.0, -5.0, 10.0), Vec::new())],
            params: Default::default(),
        };
        let merges = |between: ObjectKind, x: f64, y: f64| {
            let mut d = Design::new("t");
            d.add_object(ThreadId(1), dot(60.0, 60.0));
            d.add_object(ThreadId(0), between);
            d.add_object(ThreadId(1), dot(x, y));
            d.optimize_color_changes()
        };
        assert!(merges(plain.clone(), 10.0, 2.0), "a plain run does not cover 2 mm out");
        assert!(!merges(border, 10.0, 2.0), "the border covers the dot");
        let slanted = ObjectKind::Running {
            path: slant(),
            params: RunningParams::default(),
        };
        assert!(merges(slanted, 15.0, 5.0), "far from a slanted run");
        assert!(!merges(cut, 15.0, 5.0), "a cut line keeps its place");
        assert!(
            !merges(applique.clone(), 6.6, 0.0),
            "the cover of appliqué goes out of its piece"
        );
        assert!(merges(applique, 8.0, 0.0), "far from the cover");
        // Two parts of a letter that cross: a dot where they cross is in the
        // letter (by the even-odd rule over both, it was out of it).
        let column = |a: (f64, f64), b: (f64, f64)| ObjectKind::Satin {
            geometry: crate::SatinGeometry::from_centerline(
                &Path::new().move_to(Point::new(a.0, a.1)).line_to(Point::new(b.0, b.1)),
                4.0,
            ),
            params: Default::default(),
        };
        let mut l = crate::Lettering::new("X", crate::FontRef::default(), 20.0, Point::ZERO);
        l.letters = vec![crate::Letter {
            text: "X".into(),
            parts: vec![
                column((-10.0, -10.0), (10.0, 10.0)),
                column((-10.0, 10.0), (10.0, -10.0)),
            ],
            ..Default::default()
        }];
        assert!(
            !merges(ObjectKind::Lettering(Box::new(l)), 0.0, 0.0),
            "the dot is under the letter"
        );
    }

    #[test]
    fn optimize_keeps_overlapping_layers() {
        // Red at 0, blue at 10, red at 10 (on top of the blue one).
        let (mut d, _) = design(&[(0, 0.0), (1, 10.0), (0, 10.5)]);
        assert!(!d.optimize_color_changes());
        assert_eq!(threads(&d), vec![0, 1, 0]);
        // group_by_color ignores layers.
        assert!(d.group_by_color());
        assert_eq!(threads(&d), vec![0, 0, 1]);
    }

    #[test]
    fn optimize_stops_at_first_overlap() {
        // Red A at 0; blue at 20; green at 40; red B at 40.5 overlaps green only.
        // Red B can not pass green, so it stays on top of green.
        let (mut d, _) = design(&[(0, 0.0), (1, 20.0), (2, 40.0), (0, 40.5)]);
        assert!(!d.optimize_color_changes());
        // Red B at 20.5 overlaps blue but not green: it passes green, stops at blue.
        let (mut d, _) = design(&[(0, 0.0), (1, 20.0), (2, 40.0), (0, 20.5)]);
        assert!(!d.optimize_color_changes());
        assert_eq!(threads(&d), vec![0, 1, 2, 0]);
        // Nothing overlaps: all three blue objects join the first blue block.
        let (mut d, _) = design(&[(1, 0.0), (0, 20.0), (1, 40.0), (2, 60.0), (1, 80.0)]);
        assert!(d.optimize_color_changes());
        assert_eq!(threads(&d), vec![1, 1, 1, 0, 2]);
        // Blue B overlaps green, so it can not reach blue A below green. It stays on top.
        let (mut d, _) = design(&[(1, 0.0), (2, 60.0), (0, 20.0), (1, 60.5)]);
        assert!(!d.optimize_color_changes());
        assert_eq!(threads(&d), vec![1, 2, 0, 1]);
    }

    #[test]
    fn operations_work_through_document_undo() {
        let (d, id) = design(&[(0, 0.0), (1, 2.0), (0, 4.0)]);
        let mut doc = crate::Document::new(d);
        doc.edit("Move", |d| d.move_objects_to_start(&[id[2]]));
        assert_eq!(order(doc.design()), vec![3, 1, 2]);
        doc.undo();
        assert_eq!(order(doc.design()), vec![1, 2, 3]);
    }

    /// The reviews of P26 and P27: an object that changes its thread inside
    /// counts with the thread of its start and of its end.
    #[test]
    fn an_object_with_two_threads_never_makes_more_changes() {
        // Red with a change to blue, blue, red: all apart.
        let (mut d, ids) = design(&[(0, 0.0), (1, 10.0), (0, 20.0)]);
        let place = crate::StitchPlace {
            at: Point::new(0.5, 0.0),
            along: 0.5,
            under: false,
        };
        let change = crate::StitchFunction::new(place, crate::FunctionKind::Color { thread: ThreadId(1) });
        d.object_mut(ids[0]).unwrap().stitch_functions.push(change);
        let o = d.object(ids[0]).unwrap();
        assert_eq!((o.first_thread(), o.last_thread()), (ThreadId(0), ThreadId(1)));
        // The red line can only sew before it.
        for op in [Design::optimize_color_changes, Design::group_by_color] {
            let mut d = d.clone();
            assert_eq!(d.mergeable_color_changes(), 1);
            assert!(op(&mut d));
            assert_eq!(order(&d), vec![3, 1, 2]);
            assert!(!op(&mut d));
            assert_eq!(d.mergeable_color_changes(), 0);
        }
    }

    /// The cut lines of a borer (ADR 0334) keep their place, also inside
    /// another object: a border that covers a hole sews after the cut.
    #[test]
    fn what_sews_around_a_borer_stays_there() {
        // Red, blue, red, a cut, blue, red, blue.
        let spec = [(0, 0.0), (1, 10.0), (0, 20.0), (2, 0.0), (1, 40.0), (0, 0.5), (1, 60.0)];
        let (mut d, ids) = design(&spec);
        for k in 0..3 {
            d.add_thread("t", crate::Rgb(0, 0, 0));
            d.threads[k as usize].id = ThreadId(k);
        }
        d.threads[2].borer = true;
        let mut own = d.clone();
        assert!(own.group_by_color());
        assert_eq!(order(&own), vec![1, 3, 2, 4, 5, 7, 6]);
        assert!(!own.group_by_color(), "a second time changes nothing");
        // The cut inside the first red line: that line keeps its place.
        let place = crate::StitchPlace {
            at: Point::new(0.5, 0.0),
            along: 0.5,
            under: false,
        };
        d.insert_into(ids[2], place, &[ids[3]]);
        assert_eq!(d.threads_in_a_row(), [0, 1, 0, 2, 0, 1, 0, 1].map(ThreadId));
        assert!(d.group_by_color());
        assert_eq!(order(&d), vec![1, 2, 3, 4, 5, 7, 6]);
        // The other command moves only what does not lie over the cut.
        let (mut d, _) = design(&[(0, 0.0), (2, 30.0), (0, 30.5), (0, 60.0)]);
        d.threads = own.threads.clone();
        d.optimize_color_changes();
        assert_eq!(order(&d), vec![1, 2, 3, 4]);
    }

    /// The review of P26: an object with another color inside it starts and
    /// ends with its own color, so nothing can go; and it goes through the
    /// commands with the object in it.
    #[test]
    fn objects_inside_others_keep_their_colors_there() {
        let place = |x: f64| crate::StitchPlace {
            at: Point::new(x, 0.0),
            along: 0.5,
            under: false,
        };
        // A red host with a blue line in it, then a red line.
        let (mut d, ids) = design(&[(0, 0.0), (1, 10.0), (0, 20.0)]);
        d.insert_into(ids[0], place(0.5), &[ids[1]]);
        assert_eq!(d.threads_in_a_row(), [0, 1, 0].map(ThreadId));
        assert_eq!(d.mergeable_color_changes(), 0);
        assert!(!d.clone().optimize_color_changes());
        assert!(!d.clone().group_by_color());
        // A blue line before the red one: the red one can go to the host,
        // which keeps its blue line.
        let (mut d, ids) = design(&[(0, 0.0), (1, 10.0), (1, 20.0), (0, 30.0)]);
        d.insert_into(ids[0], place(0.5), &[ids[1]]);
        assert_eq!(d.threads_in_a_row(), [0, 1, 0, 1, 0].map(ThreadId));
        for op in [Design::optimize_color_changes, Design::group_by_color] {
            let mut d = d.clone();
            assert_eq!(d.mergeable_color_changes(), 1);
            assert!(op(&mut d));
            assert_eq!(order(&d), vec![1, 2, 4, 3]);
            assert_eq!(d.inserted().len(), 1);
            assert_eq!(d.mergeable_color_changes(), 0);
        }
        // The inner line lies under a line of another color: that one does
        // not go under it.
        let (mut d, ids) = design(&[(1, 50.0), (0, 0.0), (0, 20.0), (1, 20.0)]);
        d.insert_into(ids[1], place(0.5), &[ids[2]]);
        assert_eq!(d.mergeable_color_changes(), 0);
    }
}
