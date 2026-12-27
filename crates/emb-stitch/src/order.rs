//! A sew order with less travel (owner report, 2026-10-24: too many jumps,
//! in an order that goes to and fro over the design).
//!
//! Not a port. A nearest-neighbor order, which is common practice:
//!
//! - Only the objects of one color block change places, so the color
//!   changes stay the same. Objects that sew nothing (vectors, rhinestones)
//!   stay where they are and end a block.
//! - Sew order is stacking order: an object never moves before an object
//!   that it overlaps (by boxes), so
//!   what is on top stays on top.
//! - The needle starts at the start point of the design, or else at the
//!   hoop center. The next object is the one, of those that can go next,
//!   with a point (its start point if it has one, else a point of its
//!   outline) nearest to the needle. The needle then goes to where that
//!   object ends: the stitch engine sews it from there to find out.
//!
//! An object that sews inside another one (ADR 0284) goes with it: the two
//! are one object with one box here, so what lies over or under the inner one
//! stays there too.
//!
//! The stitch plan then sews short gaps with a travel stitch and trims at
//! long ones, so a shorter way between the objects also means fewer trims.

use std::collections::HashMap;

use emb_geom::{BBox, Point, Transform};
use emb_model::{Design, DesignObject, Inserted, ObjectId, RunPass};

use crate::object::{Run, StitchCache};

/// An object is tested at this many points of its outline, most.
const MAX_POINTS: usize = 200;
/// Outlines are flattened to this tolerance for the test points, in mm.
const FLAT_MM: f64 = 0.2;

/// The objects that sew inside other ones: they go where their host goes.
struct Guests<'a> {
    design: &'a Design,
    /// The outermost host of each guest.
    host: HashMap<ObjectId, ObjectId>,
    inside: HashMap<ObjectId, Inserted>,
}

impl<'a> Guests<'a> {
    fn of(design: &'a Design) -> Guests<'a> {
        let inside = design.inserted();
        let host = (inside.keys())
            .map(|&guest| {
                let mut at = guest;
                // (`inserted` has no rings; the count is only a guard.)
                for _ in 0..inside.len() {
                    match inside.get(&at) {
                        Some(i) => at = i.host,
                        None => break,
                    }
                }
                (guest, at)
            })
            .collect();
        Guests { design, host, inside }
    }

    /// The objects with a place of their own in the sew order.
    fn own(&self) -> Vec<&'a DesignObject> {
        let objects = self.design.objects().iter().map(|o| o.as_ref());
        objects.filter(|o| !self.host.contains_key(&o.id)).collect()
    }

    /// The box of an object with all that sews in it.
    fn bbox(&self, o: &DesignObject) -> Option<BBox> {
        if self.host.is_empty() {
            return o.control_bbox();
        }
        let inner = self.host.iter().filter(|(_, h)| **h == o.id);
        inner
            .filter_map(|(g, _)| self.design.object(*g)?.control_bbox())
            .chain(o.control_bbox())
            .reduce(BBox::union)
    }

    /// `order` with the guests: each next to its host, on the side of it
    /// where it is in the design now.
    fn with_guests(&self, order: Vec<ObjectId>) -> Vec<ObjectId> {
        if self.host.is_empty() {
            return order;
        }
        let mut groups: HashMap<ObjectId, Vec<ObjectId>> = HashMap::new();
        for o in self.design.objects() {
            let host = self.host.get(&o.id).copied().unwrap_or(o.id);
            groups.entry(host).or_default().push(o.id);
        }
        order
            .into_iter()
            .flat_map(|id| groups.remove(&id).unwrap_or_default())
            .collect()
    }

    /// The end of the block of objects at the start of `objects` that can sew
    /// in each order with the same color changes: each of them starts and ends
    /// with the same thread. An object that starts and ends with different
    /// threads (ADR 0280, 0297) is a block of its own.
    fn block_end(&self, objects: &[&DesignObject]) -> usize {
        let one = |o: &DesignObject| {
            let threads = self.design.sew_threads_with(o, &self.inside);
            threads.first().filter(|t| threads.last() == Some(t)).copied()
        };
        let Some(thread) = objects.first().and_then(|o| one(o)) else {
            return 1.min(objects.len());
        };
        (objects.iter())
            .position(|o| !o.kind.sews() || one(o) != Some(thread))
            .unwrap_or(objects.len())
    }
}

/// All objects of the design in a sew order with less travel (see the
/// module comment). The result has each object one time.
pub fn optimized_order(design: &Design, cache: &mut StitchCache) -> Vec<ObjectId> {
    let to_design = design.output_transform().inverse().unwrap_or(Transform::IDENTITY);
    let mut needle = design
        .start_end
        .start
        .and_then(|a| design.anchor_point(a))
        .unwrap_or_else(|| to_design.apply(Point::ZERO));
    let guests = Guests::of(design);
    let objects = guests.own();
    let mut out = Vec::with_capacity(objects.len());
    let mut i = 0;
    while i < objects.len() {
        if !objects[i].kind.sews() {
            out.push(objects[i].id);
            i += 1;
            continue;
        }
        let end = guests.block_end(&objects[i..]) + i;
        let block = &objects[i..end];
        for id in block_order(block, &guests, &mut needle, cache) {
            out.push(id);
        }
        i = end;
    }
    guests.with_guests(out)
}

/// Does `op`, which changes the sew order to have fewer color changes
/// ([`Design::optimize_color_changes`], [`Design::group_by_color`]), and takes
/// it back if the stitch plan has more changes after it. The place of a
/// color change inside an object is known only in the plan, so a design with
/// one is counted there. `true` if the design changed.
pub fn with_fewer_changes(
    design: &mut Design,
    op: impl FnOnce(&mut Design) -> bool,
    opts: &crate::PlanOptions,
    cache: &mut StitchCache,
) -> bool {
    let before = design.clone();
    if !op(design) {
        return false;
    }
    let inside = |o: &DesignObject| {
        let mut functions = o.stitch_functions.iter();
        functions.any(|f| f.thread().is_some() || f.inserted().is_some())
    };
    if design.objects().iter().any(|o| inside(o)) {
        let mut colors = |d: &Design| crate::build_plan(d, opts, cache).stitches.threads.len();
        if colors(design) > colors(&before) {
            *design = before;
            return false;
        }
    }
    true
}

/// The width of the bands of a cap order, in mm.
pub const CAP_BAND_MM: f64 = 10.0;

/// All objects of the design in a cap order (P11 Milestone 7, ADR 0050):
/// in each color block, the objects from the center of the hoop out (in
/// bands of [`CAP_BAND_MM`] to the left and right) and, in a band, from the
/// bottom up, so the cap fabric does not move. Colors stay, and an object
/// never moves before an object that it overlaps (as in
/// [`optimized_order`]). The result has each object one time.
pub fn cap_order(design: &Design) -> Vec<ObjectId> {
    let to_out = design.output_transform();
    let guests = Guests::of(design);
    let objects = guests.own();
    let mut out = Vec::with_capacity(objects.len());
    let mut i = 0;
    while i < objects.len() {
        if !objects[i].kind.sews() {
            out.push(objects[i].id);
            i += 1;
            continue;
        }
        let end = guests.block_end(&objects[i..]) + i;
        let block = &objects[i..end];
        let boxes: Vec<Option<BBox>> = block.iter().map(|o| guests.bbox(o)).collect();
        let keys: Vec<(i64, f64)> = boxes
            .iter()
            .map(|b| {
                let c = b.map_or(Point::ZERO, |b| to_out.apply(b.center()));
                ((c.x.abs() / CAP_BAND_MM).floor() as i64, -c.y)
            })
            .collect();
        let mut done = vec![false; block.len()];
        // For each object, the later ones that overlap it, and the number
        // of open objects that must sew before it.
        let mut after: Vec<Vec<usize>> = vec![Vec::new(); block.len()];
        let mut open = vec![0usize; block.len()];
        for j in 0..block.len() {
            for k in 0..j {
                if matches!((&boxes[k], &boxes[j]), (Some(a), Some(b)) if a.intersects(b)) {
                    after[k].push(j);
                    open[j] += 1;
                }
            }
        }
        for _ in 0..block.len() {
            let free = (0..block.len()).filter(|&j| !done[j] && open[j] == 0);
            let Some(j) = free.min_by(|&a, &b| {
                keys[a]
                    .0
                    .cmp(&keys[b].0)
                    .then(keys[a].1.total_cmp(&keys[b].1))
                    .then(a.cmp(&b))
            }) else {
                break;
            };
            done[j] = true;
            for &k in &after[j] {
                open[k] -= 1;
            }
            out.push(block[j].id);
        }
        i = end;
    }
    guests.with_guests(out)
}

/// The order of one color block, from `needle`; `needle` becomes the end
/// of the last object.
fn block_order(block: &[&DesignObject], guests: &Guests, needle: &mut Point, cache: &mut StitchCache) -> Vec<ObjectId> {
    let boxes: Vec<Option<BBox>> = block.iter().map(|o| guests.bbox(o)).collect();
    // The objects before `j` in the block that `j` overlaps: they sew first.
    let before: Vec<Vec<usize>> = (0..block.len())
        .map(|j| {
            (0..j)
                .filter(|&i| matches!((&boxes[i], &boxes[j]), (Some(a), Some(b)) if a.intersects(b)))
                .collect()
        })
        .collect();
    let points: Vec<Vec<Point>> = block.iter().map(|o| test_points(o)).collect();
    let mut done = vec![false; block.len()];
    let mut out = Vec::with_capacity(block.len());
    for _ in 0..block.len() {
        // Ties go to the earlier object, so the result is deterministic.
        let mut best: Option<(f64, usize)> = None;
        for j in 0..block.len() {
            if done[j] || before[j].iter().any(|&i| !done[i]) {
                continue;
            }
            let d = points[j]
                .iter()
                .map(|p| p.distance(*needle))
                .fold(f64::INFINITY, f64::min);
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, j));
            }
        }
        let Some((_, j)) = best else { break };
        done[j] = true;
        out.push(block[j].id);
        if let Ok(s) = cache.get(block[j], *needle).as_ref() {
            for run in &s.runs {
                *needle = run_end(run, *needle);
            }
        }
    }
    out
}

/// The points where an object can start: its start point, or points of its
/// outline (at most [`MAX_POINTS`]).
fn test_points(o: &DesignObject) -> Vec<Point> {
    if let Some(s) = o.start {
        return vec![s];
    }
    let pts: Vec<Point> = o
        .kind
        .paths()
        .flat_map(|p| p.flatten(FLAT_MM))
        .flat_map(|l| l.points)
        .collect();
    if pts.is_empty() {
        return o.control_bbox().map(|b| vec![b.center()]).unwrap_or_default();
    }
    let step = pts.len().div_ceil(MAX_POINTS).max(1);
    pts.into_iter().step_by(step).collect()
}

/// Where the needle is after `run`, when it is at `needle` before it (as
/// the stitch plan routes it: fills and satins as they are, a loop back to
/// its start, a line from its nearer end).
fn run_end(run: &Run, needle: Point) -> Point {
    let (Some(&first), Some(&last)) = (run.points.first(), run.points.last()) else {
        return needle;
    };
    if run.fixed {
        return last;
    }
    if run.closed {
        return run
            .points
            .iter()
            .copied()
            .min_by(|a, b| a.distance(needle).total_cmp(&b.distance(needle)))
            .unwrap_or(first);
    }
    let start_at_first = needle.distance(first) <= needle.distance(last);
    let back = matches!(run.pass, RunPass::Backtrack | RunPass::Repeat);
    match (start_at_first, back) {
        (true, false) | (false, true) => last,
        (true, true) | (false, false) => first,
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;
    use emb_model::{ObjectKind, Rgb, RunningParams};

    use super::*;
    use crate::{PlanOptions, build_plan};

    fn dot(d: &mut Design, t: emb_model::ThreadId, x: f64, y: f64) -> ObjectId {
        let ring: Vec<Point> = (0..24)
            .map(|i| {
                let a = std::f64::consts::TAU * f64::from(i) / 24.0;
                Point::new(x + 3.0 * a.cos(), y + 3.0 * a.sin())
            })
            .collect();
        d.add_object(
            t,
            ObjectKind::Fill {
                outer: Path::polygon(&ring),
                holes: Vec::new(),
                params: Default::default(),
            },
        )
    }

    fn trims(d: &Design) -> usize {
        build_plan(d, &PlanOptions::default(), &mut StitchCache::default())
            .stitches
            .trim_count()
    }

    #[test]
    fn a_cap_order_goes_from_the_center_out_and_from_the_bottom_up() {
        let mut d = Design::new("");
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        // Dots in a row and one above the middle, in a mixed order.
        let left = dot(&mut d, red, -40.0, 0.0);
        let top = dot(&mut d, red, 0.0, -20.0);
        let right = dot(&mut d, red, 40.0, 0.0);
        let middle = dot(&mut d, red, 0.0, 0.0);
        let near = dot(&mut d, red, 15.0, 0.0);
        let order = cap_order(&d);
        assert_eq!(order, vec![middle, top, near, left, right]);
        // An object on top stays on top.
        let mut d2 = Design::new("");
        let t = d2.add_thread("Red", Rgb(200, 0, 0));
        let under = dot(&mut d2, t, 30.0, 0.0);
        let over = dot(&mut d2, t, 31.0, 0.0);
        let mid = dot(&mut d2, t, 0.0, 0.0);
        assert_eq!(cap_order(&d2), vec![mid, under, over]);
    }

    #[test]
    fn dots_sew_nearest_first_and_colors_stay() {
        let mut d = Design::new("");
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        let blue = d.add_thread("Blue", Rgb(0, 0, 200));
        // A row of dots in a mixed order, then a blue line.
        let xs = [0.0, 40.0, 10.0, 30.0, 20.0];
        let ids: Vec<ObjectId> = xs.iter().map(|&x| dot(&mut d, red, x - 20.0, 0.0)).collect();
        let line = d.add_object(
            blue,
            ObjectKind::Running {
                path: Path::new()
                    .move_to(Point::new(-20.0, 20.0))
                    .line_to(Point::new(20.0, 20.0)),
                params: RunningParams::default(),
            },
        );
        let order = optimized_order(&d, &mut StitchCache::default());
        assert_eq!(order.len(), 6);
        assert_eq!(order[5], line, "the color blocks stay");
        // From the hoop center (0, 0): the middle dot, then along the row,
        // which is less travel than the order as drawn.
        let x_of = |id: ObjectId| xs[ids.iter().position(|i| *i == id).unwrap()] - 20.0;
        let travel = |row: &[ObjectId]| {
            let mut at = 0.0;
            let mut sum = 0.0;
            for id in row {
                sum += (x_of(*id) - at).abs();
                at = x_of(*id);
            }
            sum
        };
        assert_eq!(x_of(order[0]), 0.0);
        assert!(travel(&order[..5]) <= 60.0 + 1e-9, "{}", travel(&order[..5]));
        assert!(travel(&ids) > 100.0);
        let mut opt = d.clone();
        assert!(opt.sequence_in_order(&order));
        assert_eq!(trims(&opt), trims(&d), "dots apart: a trim between each");
    }

    #[test]
    fn overlapping_objects_keep_their_order() {
        let mut d = Design::new("");
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        // A far dot, then a big dot over the middle, then a dot under the
        // big one: the last one must stay after the big one.
        let far = dot(&mut d, red, 60.0, 0.0);
        let big = dot(&mut d, red, 0.0, 0.0);
        let small = dot(&mut d, red, 1.0, 0.0);
        let order = optimized_order(&d, &mut StitchCache::default());
        let at = |id| order.iter().position(|x| *x == id).unwrap();
        assert!(at(big) < at(small));
        assert_eq!(at(far), 2, "the far dot goes last");
    }

    /// An object that sews inside another one goes with it, and what is over
    /// it stays over it. Before the audit it ended the color block, and an
    /// object on top of the inner one could sew before it.
    #[test]
    fn objects_in_objects_go_with_their_host() {
        let mut d = Design::new("");
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        let blue = d.add_thread("Blue", Rgb(0, 0, 200));
        let far = dot(&mut d, red, 60.0, 0.0);
        let host = dot(&mut d, red, 30.0, 0.0);
        let guest = dot(&mut d, blue, 5.0, 0.0);
        // Over the guest, away from the host, and next to the needle.
        let over = dot(&mut d, red, 4.0, 0.0);
        assert_eq!(
            d.insert_into(host, emb_model::StitchPlace::at(Point::new(30.0, 0.0)), &[guest]),
            1
        );
        for order in [optimized_order(&d, &mut StitchCache::default()), cap_order(&d)] {
            assert_eq!(order, [host, guest, over, far]);
            // In that order there is nothing to do.
            let mut now = d.clone();
            now.sequence_in_order(&order);
            assert_eq!(cap_order(&now), order);
        }
    }
}
