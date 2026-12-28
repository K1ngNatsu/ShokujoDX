//! Object edits: move, rotate, scale, mirror, duplicate and copy.
//!
//! A transform changes the geometry and also every direction parameter
//! (the fill angle; the angles of underlay layers are relative to it), so the stitches turn with the shape.
//! Spacing and stitch length do not scale: they are thread properties, not
//! shape properties.

use std::collections::HashSet;
use std::sync::Arc;

use emb_geom::{BBox, Point, Transform, math};

use crate::object::fresh_revision;
use crate::{Design, DesignObject, FillParams, FillPattern, ObjectId, ObjectKind, ThreadId, Underlay, UnderlayLayer};

/// Returns the stitch angle after the transform, in degrees in [0, 180).
///
/// Stitch rows have no direction, so 30° and 210° are the same angle.
pub fn transform_angle(deg: f64, t: &Transform) -> f64 {
    let (s, c) = math::sin_cos_deg(deg);
    let v = t.apply_vector(Point::new(c, s));
    if v.length_sq() == 0.0 {
        return deg;
    }
    let a = math::to_degrees(math::atan2(v.y, v.x)).rem_euclid(180.0);
    // Remove rounding noise near whole degrees, for clean values in the UI.
    let r = a.round();
    let a = if (a - r).abs() < 1e-9 { r } else { a };
    if a >= 180.0 { a - 180.0 } else { a }
}

/// Turns the row layers of the underlay of a fill at `from` degrees, which
/// goes to `to` degrees. Their angles are relative to the rows of the fill,
/// so a turn of the fill leaves them as they are, and a mirror turns them
/// the other way.
fn transform_underlay(u: &mut Underlay, from: f64, to: f64, t: &Transform) {
    if let Underlay::Custom(layers) = u {
        for layer in layers {
            if let UnderlayLayer::Tatami { angle_deg, .. } = layer {
                let turned = (transform_angle(from + *angle_deg, t) - to).rem_euclid(180.0);
                let r = turned.round();
                let turned = if (turned - r).abs() < 1e-9 { r } else { turned };
                // The same line, near the angle of before.
                if (turned - *angle_deg)
                    .rem_euclid(180.0)
                    .min((*angle_deg - turned).rem_euclid(180.0))
                    > 1e-9
                {
                    *angle_deg = if turned > 90.0 { turned - 180.0 } else { turned };
                }
            }
        }
    }
}

/// Moves, turns, scales and mirrors carving stamps with their object.
fn transform_stamps(stamps: &mut [crate::StampPlacement], t: &Transform) {
    if stamps.is_empty() {
        return;
    }
    let (x, y) = (
        t.apply_vector(Point::new(1.0, 0.0)),
        t.apply_vector(Point::new(0.0, 1.0)),
    );
    for s in stamps {
        s.center = t.apply(s.center);
        s.size_mm *= x.length();
        let (sin, cos) = math::sin_cos_deg(s.angle_deg);
        let v = t.apply_vector(Point::new(cos, sin));
        s.angle_deg = math::to_degrees(math::atan2(v.y, v.x));
        if x.cross(y) < 0.0 {
            // The drawing is mirrored too (a stamp of the user can be a
            // letter; the review of P31).
            for p in s.stamp.lines.iter_mut().flatten() {
                p.y = -p.y;
            }
        }
    }
}

/// The two sides of a jagged edge change places.
pub(crate) fn swap_jagged(a: &mut f64, b: &mut Option<f64>) {
    if let Some(b) = b {
        std::mem::swap(a, b);
    }
}

/// Turns and mirrors the settings of the rows of a fill that have a
/// direction: the angle, the row layers of the underlay, the pull of each
/// end and the offsets of the rows.
fn transform_rows(p: &mut FillParams, t: &Transform) {
    let from = p.angle_deg;
    p.angle_deg = transform_angle(from, t);
    transform_underlay(&mut p.underlay, from, p.angle_deg, t);
    let dir = |deg: f64| {
        let (s, c) = math::sin_cos_deg(deg);
        Point::new(c, s)
    };
    // The angle now points the other way along the rows.
    let along = t.apply_vector(dir(from)).dot(dir(p.angle_deg)) < 0.0;
    if along && let Some(b) = p.pull_b_mm {
        // The ends of the rows change places.
        p.pull_b_mm = Some(p.pull_compensation_mm);
        p.pull_compensation_mm = b;
    }
    if along {
        swap_jagged(&mut p.jagged_mm, &mut p.jagged_b_mm);
    }
    // The rows are counted at a right angle to the angle.
    let (x, y) = (
        t.apply_vector(Point::new(1.0, 0.0)),
        t.apply_vector(Point::new(0.0, 1.0)),
    );
    let mirrored = x.cross(y) < 0.0;
    let across = along != mirrored;
    // Rings go from the edge to the middle, or back: no side is the first.
    let rings = matches!(
        p.pattern,
        FillPattern::Offset | FillPattern::Spiral | FillPattern::Circular { .. }
    );
    // Rows that follow a line of the user turn with that line, so only a
    // mirror changes their order. The parts of a fill of columns go along
    // its direction line, which has a start of its own.
    let is_line = |g: &[Point]| g.len() >= 2 && g[0].distance(g[g.len() - 1]) > 1e-6;
    let reversed = match &p.pattern {
        FillPattern::Guided { guides } if guides.iter().any(|g| is_line(g)) => mirrored,
        FillPattern::Florentine { guide } if is_line(guide) => mirrored,
        _ if p.direction.as_ref().is_some_and(|d| d.points.len() >= 2) => false,
        _ => across,
    };
    if reversed && !rings {
        if let Some(s) = &mut p.share {
            **s = s.from_the_end();
        }
        if let Some(a) = &mut p.accordion {
            // The shading goes with the shape.
            a.points.iter_mut().for_each(|q| q.0 = 1.0 - q.0);
            a.points.reverse();
        }
    }
    if let Some(o) = &mut p.row_offsets {
        o.mirror(across, along);
    }
    if across
        && let FillPattern::Motif { more, .. } = &mut p.pattern
        && let Some(w) = &mut more.warp
        && w.kind == crate::WarpKind::Perspective
    {
        // The far side goes with the shape.
        w.flip = !w.flip;
    }
}

impl ObjectKind {
    /// Applies the transform to the geometry and to the direction parameters.
    pub fn transform(&mut self, t: &Transform) {
        match self {
            ObjectKind::Running { path, params } => {
                *path = path.transformed(t);
                if let Some(b) = &mut params.border {
                    transform_stamps(&mut b.column.stamps, t);
                }
                if let Some(r) = &mut params.ripple {
                    r.target = r.target.map(|p| t.apply(p));
                    for p in r.guide.iter_mut() {
                        *p = t.apply(*p);
                    }
                }
            }
            ObjectKind::Satin { geometry, params } => {
                transform_stamps(&mut params.stamps, t);
                geometry.rail_a = geometry.rail_a.transformed(t);
                geometry.rail_b = geometry.rail_b.transformed(t);
                for (a, b) in &mut geometry.rungs {
                    *a = t.apply(*a);
                    *b = t.apply(*b);
                }
            }
            ObjectKind::Fill { outer, holes, params } => {
                *outer = outer.transformed(t);
                for h in holes.iter_mut() {
                    *h = h.transformed(t);
                }
                transform_rows(params, t);
                crate::layout::transform(&mut params.layout, t);
                match &mut params.pattern {
                    FillPattern::Radial { center: Some(c) } | FillPattern::Circular { center: Some(c) } => {
                        *c = t.apply(*c)
                    }
                    FillPattern::Gradient { line: Some((a, b)), .. } => {
                        *a = t.apply(*a);
                        *b = t.apply(*b);
                    }
                    FillPattern::Guided { guides } => {
                        for p in guides.iter_mut().flatten() {
                            *p = t.apply(*p);
                        }
                    }
                    FillPattern::Florentine { guide } => {
                        for p in guide.iter_mut() {
                            *p = t.apply(*p);
                        }
                    }
                    FillPattern::UserSplit { lines } => {
                        for p in lines.iter_mut().flatten() {
                            *p = t.apply(*p);
                        }
                    }
                    _ => {}
                }
                if let Some(whole) = &mut params.whole {
                    let (outer, holes) = std::sync::Arc::make_mut(whole);
                    *outer = outer.transformed(t);
                    for h in holes {
                        *h = h.transformed(t);
                    }
                }
                if let Some(dir) = &mut params.direction {
                    for p in dir.points.iter_mut() {
                        *p = t.apply(*p);
                    }
                    // A mirror turns the angle to the line the other way.
                    let (x, y) = (
                        t.apply_vector(Point::new(1.0, 0.0)),
                        t.apply_vector(Point::new(0.0, 1.0)),
                    );
                    if x.cross(y) < 0.0 {
                        dir.angle_deg = 180.0 - dir.angle_deg;
                    }
                    dir.rest_angle_deg = dir.rest_angle_deg.map(|a| transform_angle(a, t));
                }
                // Stamps move, turn and scale with the fill.
                transform_stamps(&mut params.stamps, t);
            }
            ObjectKind::Stitches { path, .. } => *path = path.transformed(t),
            ObjectKind::Vector { path, style } => {
                *path = path.transformed(t);
                style.stroke_mm *= t.apply_vector(Point::new(1.0, 0.0)).length();
                if let Some(g) = &mut style.gradient {
                    g.transform(t);
                }
            }
            ObjectKind::Applique { pieces, .. } => {
                for p in pieces {
                    p.outer = p.outer.transformed(t);
                    for h in p.holes.iter_mut() {
                        *h = h.transformed(t);
                    }
                    if let Some(f) = &mut p.picture {
                        f.transform(t);
                    }
                }
            }
            ObjectKind::Lettering(l) => {
                l.placement = l.placement.then(*t);
                transform_rows(&mut l.fill, t);
                for part in l.parts_mut() {
                    part.transform(t);
                }
                // A scale changes the height (and the size warning), not
                // only the placement.
                l.scale_into_height();
            }
            ObjectKind::CrossStitch(x) => x.transform(t),
            ObjectKind::Bling(b) => b.transform(t),
            ObjectKind::Sketch(s) => s.transform(t),
        }
    }
}

impl DesignObject {
    /// Applies the transform to the geometry, the direction parameters, the
    /// start and end points and the places of the functions.
    pub fn transform(&mut self, t: &Transform) {
        self.kind.transform(t);
        self.start = self.start.map(|p| t.apply(p));
        self.end = self.end.map(|p| t.apply(p));
        for f in &mut self.stitch_functions {
            f.place.at = t.apply(f.place.at);
        }
    }

    pub fn transformed(&self, t: &Transform) -> DesignObject {
        let mut o = self.clone();
        o.transform(t);
        o
    }

    /// Returns `true` if `p` is on the object: inside a fill or a satin
    /// column, or within `tol` mm of a line.
    pub fn hit_test(&self, p: Point, tol: f64) -> bool {
        self.control_bbox().is_some_and(|b| b.expand(tol).contains(p)) && self.kind.hit_test(p, tol)
    }
}

impl ObjectKind {
    /// As [`DesignObject::hit_test`], with no bounding-box check first.
    pub fn hit_test(&self, p: Point, tol: f64) -> bool {
        let flat_tol = (tol / 4.0).clamp(0.01, 0.5);
        let near = |path: &emb_geom::Path| {
            path.flatten(flat_tol)
                .iter()
                .any(|pl| pl.segments().any(|(a, b)| p.distance_to_segment(a, b) <= tol))
        };
        let ring = |path: &emb_geom::Path| -> Vec<Point> {
            path.flatten(flat_tol).into_iter().flat_map(|pl| pl.points).collect()
        };
        match self {
            ObjectKind::Lettering(l) => l.parts().any(|part| part.hit_test(p, tol)),
            ObjectKind::CrossStitch(x) => x.hit_test(p, tol),
            ObjectKind::Bling(b) => b.hit_test(p, tol),
            ObjectKind::Sketch(s) => s.paths().any(near),
            ObjectKind::Running { path, .. } | ObjectKind::Stitches { path, .. } => near(path),
            ObjectKind::Vector { path, style } => {
                // Inside the fill (even-odd), or on a subpath.
                let inside = style.fill.is_some()
                    && path
                        .flatten(flat_tol)
                        .iter()
                        .filter(|pl| pl.closed && emb_geom::region::ring_contains(&pl.points, p))
                        .count()
                        % 2
                        == 1;
                inside || near(path)
            }
            ObjectKind::Fill { outer, holes, .. } => {
                let inside = emb_geom::region::ring_contains(&ring(outer), p)
                    && !holes.iter().any(|h| emb_geom::region::ring_contains(&ring(h), p));
                inside || near(outer) || holes.iter().any(near)
            }
            ObjectKind::Applique { pieces, .. } => pieces.iter().any(|pc| {
                let inside = emb_geom::region::ring_contains(&ring(&pc.outer), p)
                    && !pc.holes.iter().any(|h| emb_geom::region::ring_contains(&ring(h), p));
                inside || near(&pc.outer) || pc.holes.iter().any(near)
            }),
            ObjectKind::Satin { geometry, .. } => {
                let (a, b) = (&geometry.rail_a, &geometry.rail_b);
                if near(a) || near(b) {
                    return true;
                }
                let closed = |path: &emb_geom::Path| path.flatten(flat_tol).first().is_some_and(|pl| pl.closed);
                if closed(a) && closed(b) {
                    // A ring: between the two closed rails.
                    emb_geom::region::ring_contains(&ring(a), p) != emb_geom::region::ring_contains(&ring(b), p)
                } else {
                    // A column: inside the outline made of rail A and rail B reversed.
                    let mut outline = ring(a);
                    outline.extend(ring(b).into_iter().rev());
                    emb_geom::region::ring_contains(&outline, p)
                }
            }
        }
    }
}

/// Transform that rotates by `deg` about `center`. Positive turns clockwise on screen.
pub fn rotate_about(center: Point, deg: f64) -> Transform {
    Transform::translate(-center.x, -center.y)
        .then(Transform::rotate_deg(deg))
        .then(Transform::translate(center.x, center.y))
}

/// Transform that scales by `sx`, `sy` with `anchor` fixed.
pub fn scale_about(anchor: Point, sx: f64, sy: f64) -> Transform {
    Transform::translate(-anchor.x, -anchor.y)
        .then(Transform::scale(sx, sy))
        .then(Transform::translate(anchor.x, anchor.y))
}

impl Design {
    /// Bounding box of the objects (control points included).
    pub fn bbox_of(&self, ids: &[ObjectId]) -> Option<BBox> {
        self.objects_of(ids)
            .into_iter()
            .filter_map(DesignObject::control_bbox)
            .reduce(BBox::union)
    }

    /// Applies the transform to each object. Returns `true` if one or more objects changed.
    pub fn transform_objects(&mut self, ids: &[ObjectId], t: &Transform) -> bool {
        if *t == Transform::IDENTITY {
            return false;
        }
        // A sketch and its objects do not scale outside sketch mode (v0.3
        // plan, Stage 4); the app says so before it asks.
        let kept: Vec<ObjectId>;
        let ids = if self.scales_sketch(ids, t) {
            let family = self.sketch_family(ids);
            kept = ids.iter().copied().filter(|id| !family.contains(id)).collect();
            &kept[..]
        } else {
            ids
        };
        let mut changed = false;
        let set: HashSet<ObjectId> = ids.iter().copied().collect();
        for arc in self.objects.iter_mut().filter(|o| set.contains(&o.id)) {
            let o = Arc::make_mut(arc);
            o.revision = fresh_revision();
            o.transform(t);
            changed = true;
        }
        // Linked cuts follow (see `link`).
        self.linked_objects_moved(ids, t);
        changed
    }

    /// Sets the hoop angle to `angle_deg`. With `with_design`, the objects
    /// and the start and end points in design coordinates turn with the
    /// hoop about its center, so the design keeps its place in the hoop and
    /// the machine file does not change (ADR 0243; the owner's request of
    /// 2026-12-17). Without it, only the hoop turns: the machine file turns
    /// the stitches back, to sew a design on a slant (ADR 0032).
    pub fn turn_hoop(&mut self, angle_deg: f64, with_design: bool) {
        let delta = angle_deg - self.hoop.angle_deg;
        self.hoop.angle_deg = angle_deg;
        if !with_design || delta == 0.0 {
            return;
        }
        let t = rotate_about(self.hoop.center, delta);
        let ids: Vec<ObjectId> = self.objects.iter().map(|o| o.id).collect();
        self.transform_objects(&ids, &t);
        for anchor in [&mut self.start_end.start, &mut self.start_end.end]
            .into_iter()
            .flatten()
        {
            if let crate::Anchor::Point { point } = anchor {
                *point = t.apply(*point);
            }
        }
    }

    /// Adds a copy of `obj` at the end of the sew order with a new id. The
    /// thread must be in the palette; see [`Design::paste_objects`] for objects
    /// from another design.
    pub fn add_object_copy(&mut self, obj: &DesignObject) -> ObjectId {
        let id = self.next_object_id();
        self.push_copies(id, [obj.clone()]);
        id
    }

    /// Puts `copies` at the end of the sew order with the ids from `first`
    /// (`next_object_id`, which reads all objects: one time for all).
    pub(crate) fn push_copies(
        &mut self,
        first: ObjectId,
        copies: impl IntoIterator<Item = DesignObject>,
    ) -> Vec<ObjectId> {
        let mut ids = Vec::new();
        let copies: Vec<DesignObject> = copies.into_iter().collect();
        // The copy of an object with an object in it has the copy of that
        // one; an object sews one time, so with no copy it has none.
        let new: std::collections::HashMap<ObjectId, ObjectId> = copies
            .iter()
            .enumerate()
            .map(|(k, o)| (o.id, ObjectId(first.0 + k as u64)))
            .collect();
        for (k, mut copy) in copies.into_iter().enumerate() {
            copy.id = ObjectId(first.0 + k as u64);
            crate::function::functions_of_copy(&mut copy.stitch_functions, &new);
            copy.revision = fresh_revision();
            ids.push(copy.id);
            self.objects.push(Arc::new(copy));
        }
        ids
    }

    /// Copies the objects (in sew order) to the end of the sew order, moved
    /// by `offset`. Returns the new ids. See [`Design::copies_of`].
    pub fn duplicate_objects(&mut self, ids: &[ObjectId], offset: Point) -> Vec<ObjectId> {
        let t = Transform::translate(offset.x, offset.y);
        self.copies_of(ids, &[t]).pop().unwrap_or_default()
    }

    /// A group number that no object has, and no record of a group (a
    /// monogram, a blend, a buttonhole): the record stays when its group
    /// ends, and its command took the new group for its own.
    pub fn new_group_id(&self) -> u32 {
        let objects = self.objects.iter().filter_map(|o| o.group);
        let records = (self.monograms.iter().map(|r| r.group))
            .chain(self.blends.iter().map(|r| r.group))
            .chain(self.buttonholes.iter().map(|r| r.group));
        objects.chain(records).max().map_or(1, |g| g + 1)
    }

    /// Gives the copies `ids` new group numbers, so they do not join the
    /// groups of the originals, and new numbers of their blends.
    fn regroup(&mut self, ids: &[ObjectId]) {
        let mut map = std::collections::BTreeMap::new();
        let mut next = self.new_group_id();
        let ids: HashSet<ObjectId> = ids.iter().copied().collect();
        self.renumber_blends(&ids);
        for arc in self.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
            if let Some(g) = arc.group {
                let new = *map.entry(g).or_insert_with(|| {
                    next += 1;
                    next - 1
                });
                let o = Arc::make_mut(arc);
                o.group = Some(new);
                o.revision = fresh_revision();
            }
        }
    }

    /// Adds copies of objects from a clipboard. Threads that are not in this
    /// palette (by id and color) are added. Returns the new ids.
    pub fn paste_objects(&mut self, objects: &[DesignObject], threads: &[crate::Thread]) -> Vec<ObjectId> {
        self.paste_objects_with(objects, threads, &[])
    }

    /// As [`Design::paste_objects`], with the pictures of the fabrics of the
    /// objects (`Design::fabric_pictures_of`).
    pub fn paste_objects_with(
        &mut self,
        objects: &[DesignObject],
        threads: &[crate::Thread],
        fabrics: &[crate::FabricPicture],
    ) -> Vec<ObjectId> {
        let mut copies = Vec::with_capacity(objects.len());
        for obj in objects {
            let mut o = obj.clone();
            for t in o.threads_mut() {
                *t = self.thread_like(*t, threads);
            }
            copies.push(o);
        }
        self.take_fabrics(&mut copies, fabrics);
        let ids = self.push_copies(self.next_object_id(), copies);
        self.regroup(&ids);
        ids
    }

    /// The thread of this design with the color and the name of `s`.
    fn same_thread(&self, s: &crate::Thread) -> Option<&crate::Thread> {
        self.threads
            .iter()
            .find(|t| s.color == t.color && s.name == t.name && s.borer == t.borer)
    }

    /// The number of the threads of `objects` (their numbers are of
    /// `palette`) that have another brand or another code in this design,
    /// when the objects come here ([`Design::paste_objects_with`]).
    pub fn threads_of_other_brand(&self, objects: &[DesignObject], palette: &[crate::Thread]) -> usize {
        let mut used = std::collections::BTreeSet::new();
        for o in objects {
            used.extend(o.threads());
        }
        (palette.iter())
            .filter(|s| used.contains(&s.id))
            .filter(|s| {
                self.same_thread(s)
                    .is_some_and(|t| (&t.brand, &t.code) != (&s.brand, &s.code))
            })
            .count()
    }

    /// The thread of this design for thread `id` of another palette: the one
    /// with its color and its name, else a copy of it.
    pub(crate) fn thread_like(&mut self, id: ThreadId, palette: &[crate::Thread]) -> ThreadId {
        let src = palette.iter().find(|t| t.id == id);
        match src.and_then(|s| self.same_thread(s)) {
            Some(t) => t.id,
            None => match src {
                Some(s) => {
                    let id = self.add_thread(s.name.clone(), s.color);
                    if let Some(t) = self.threads.iter_mut().find(|t| t.id == id) {
                        t.brand = s.brand.clone();
                        t.code = s.code.clone();
                        t.borer = s.borer;
                    }
                    id
                }
                // Unknown source thread: keep the id if it exists here, else use the first thread.
                None if self.thread(id).is_some() => id,
                None => match self.threads.first() {
                    Some(t) => t.id,
                    None => self.add_thread("Thread 1", crate::Rgb(0, 0, 0)),
                },
            },
        }
    }

    /// Moves the objects so that the center of their bounding box is at `target`.
    pub fn center_objects_at(&mut self, ids: &[ObjectId], target: Point) -> bool {
        let Some(b) = self.bbox_of(ids) else { return false };
        let d = target - b.center();
        self.transform_objects(ids, &Transform::translate(d.x, d.y))
    }
}

#[cfg(test)]
mod tests {
    /// The topmost object (last in sew order) at `p`, as the canvas picks.
    fn object_at(d: &Design, p: Point, tol: f64) -> Option<ObjectId> {
        d.objects().iter().rev().find(|o| o.hit_test(p, tol)).map(|o| o.id)
    }
    use emb_geom::Path;

    use super::*;
    use crate::{FillParams, Rgb, ThreadId};

    /// The design turns with the hoop: the machine coordinates do not
    /// change. Without it, only the hoop turns (ADR 0243).
    #[test]
    fn the_design_turns_with_the_hoop() {
        let mut d = Design::new("t");
        d.hoop.center = Point::new(5.0, -3.0);
        let id = d.add_object(
            ThreadId(0),
            ObjectKind::Fill {
                outer: Path::rect(BBox::new(Point::new(0.0, 0.0), Point::new(30.0, 10.0))),
                holes: Vec::new(),
                params: FillParams::default(),
            },
        );
        d.start_end.start = Some(crate::Anchor::Point {
            point: Point::new(1.0, 1.0),
        });
        let machine = |d: &Design| -> Vec<Point> {
            let t = d.output_transform();
            let mut v: Vec<Point> = d
                .object(id)
                .unwrap()
                .kind
                .paths()
                .flat_map(|p| p.points())
                .map(|p| t.apply(p))
                .collect();
            if let Some(crate::Anchor::Point { point }) = d.start_end.start {
                v.push(t.apply(point));
            }
            v
        };
        let fill_angle = |d: &Design| match &d.object(id).unwrap().kind {
            ObjectKind::Fill { params, .. } => params.angle_deg,
            _ => panic!(),
        };
        let before = machine(&d);
        let angle = fill_angle(&d);
        d.turn_hoop(30.0, true);
        assert_eq!(d.hoop.angle_deg, 30.0);
        for (a, b) in before.iter().zip(machine(&d)) {
            assert!(a.distance(b) < 1e-9, "{a:?} {b:?}");
        }
        let turned = (fill_angle(&d) - angle - 30.0).rem_euclid(180.0);
        assert!(turned.min(180.0 - turned) < 1e-9, "the stitches turn too: {turned}");
        d.turn_hoop(-45.0, true);
        for (a, b) in before.iter().zip(machine(&d)) {
            assert!(a.distance(b) < 1e-9, "{a:?} {b:?}");
        }
        // Only the hoop: the design turns in the machine file.
        let in_view = d.object(id).unwrap().control_bbox();
        d.turn_hoop(0.0, false);
        assert_eq!(d.object(id).unwrap().control_bbox(), in_view, "the objects stay");
        assert!(before.iter().zip(machine(&d)).any(|(a, b)| a.distance(b) > 1.0));
    }

    #[test]
    fn a_direction_line_moves_and_mirrors_with_its_fill() {
        let mut k = ObjectKind::Fill {
            outer: emb_geom::Path::rect(BBox::new(Point::new(0.0, 0.0), Point::new(10.0, 10.0))),
            holes: Vec::new(),
            params: FillParams {
                direction: Some(crate::DirectionLine {
                    points: vec![Point::new(0.0, 5.0), Point::new(10.0, 5.0)],
                    angle_deg: 60.0,
                    rest_angle_deg: None,
                }),
                ..Default::default()
            },
        };
        k.transform(&Transform::translate(5.0, 0.0));
        let dir = |k: &ObjectKind| match k {
            ObjectKind::Fill { params, .. } => params.direction.clone().unwrap(),
            _ => panic!(),
        };
        assert_eq!(dir(&k).points[0], Point::new(5.0, 5.0));
        assert_eq!(dir(&k).angle_deg, 60.0);
        // A mirror turns the stitches the other way to the line.
        k.transform(&Transform::scale(-1.0, 1.0));
        assert_eq!(dir(&k).points[1], Point::new(-15.0, 5.0));
        assert_eq!(dir(&k).angle_deg, 120.0);
    }

    fn square_fill(d: &mut Design, x: f64, angle: f64) -> ObjectId {
        let t = d
            .threads
            .first()
            .map(|t| t.id)
            .unwrap_or_else(|| d.add_thread("Red", Rgb(255, 0, 0)));
        d.add_object(
            t,
            ObjectKind::Fill {
                outer: Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 10.0, 10.0))),
                holes: vec![],
                params: FillParams {
                    angle_deg: angle,
                    ..FillParams::default()
                },
            },
        )
    }

    fn angle(d: &Design, id: ObjectId) -> f64 {
        match &d.object(id).unwrap().kind {
            ObjectKind::Fill { params, .. } => params.angle_deg,
            _ => unreachable!(),
        }
    }

    /// The angle of a layer is relative to the rows of its fill: it turned
    /// two times with the fill before P25 (ADR 0258).
    #[test]
    fn underlay_layers_turn_with_their_fill() {
        let turned = |layer: f64, t: Transform| {
            let mut k = ObjectKind::Fill {
                outer: emb_geom::Path::ellipse(Point::ZERO, 10.0, 10.0),
                holes: Vec::new(),
                params: crate::FillParams {
                    angle_deg: 30.0,
                    underlay: Underlay::Custom(vec![UnderlayLayer::tatami(0.5, 2.0, layer)]),
                    ..Default::default()
                },
            };
            k.transform(&t);
            let ObjectKind::Fill { params, .. } = k else {
                unreachable!()
            };
            let Underlay::Custom(l) = params.underlay else {
                unreachable!()
            };
            let UnderlayLayer::Tatami { angle_deg, .. } = l[0] else {
                unreachable!()
            };
            (params.angle_deg, angle_deg)
        };
        assert_eq!(turned(90.0, Transform::rotate_deg(45.0)), (75.0, 90.0));
        assert_eq!(turned(-45.0, Transform::rotate_deg(170.0)), (20.0, -45.0));
        assert_eq!(turned(90.0, Transform::scale(-1.0, 1.0)), (150.0, 90.0));
        assert_eq!(turned(20.0, Transform::scale(-1.0, 1.0)), (150.0, -20.0));
    }

    /// The audit of P25: two mirrors give the offsets of before, and a
    /// mirror turns the steps of the rows the other way.
    #[test]
    fn row_offsets_mirror() {
        use crate::RowOffsets;
        let step = |f, b| RowOffsets::Step {
            forward_percent: f,
            back_percent: b,
        };
        let list = |v: &[f64]| RowOffsets::List {
            offsets_percent: v.to_vec(),
        };
        let mirrored = |o: &RowOffsets, t: Transform| {
            let mut p = FillParams {
                angle_deg: 0.0,
                row_offsets: Some(o.clone()),
                ..FillParams::default()
            };
            transform_rows(&mut p, &t);
            p.row_offsets.unwrap()
        };
        let (left, down) = (Transform::scale(-1.0, 1.0), Transform::scale(1.0, -1.0));
        assert_eq!(mirrored(&step(30.0, 10.0), down), step(70.0, 90.0));
        assert_eq!(
            mirrored(&step(30.0, 10.0), Transform::rotate_deg(180.0)),
            step(30.0, 10.0)
        );
        assert_eq!(mirrored(&list(&[0.0, 20.0, 50.0]), down), list(&[50.0, 20.0, 0.0]));
        for o in [step(30.0, 10.0), list(&[0.0, 20.0, 50.0, 33.3])] {
            for t in [left, down] {
                assert_eq!(mirrored(&mirrored(&o, t), t), o);
            }
            assert_eq!(mirrored(&o, Transform::translate(5.0, 5.0)), o);
        }
        // The standard offsets are no setting, and stay none.
        let mut p = FillParams::default();
        transform_rows(&mut p, &left);
        assert_eq!(p.row_offsets, None);
    }

    /// The audit of P25: the layers of the underlay of lettering mirror with
    /// it, so new letters have the layers of the mirrored ones.
    #[test]
    fn the_underlay_of_lettering_mirrors() {
        let layers = |angle| Underlay::Custom(vec![UnderlayLayer::tatami(0.5, 2.0, angle)]);
        let mut l = crate::Lettering::new("A", Default::default(), 10.0, Point::ZERO);
        l.fill.underlay = layers(30.0);
        let mut k = ObjectKind::Lettering(Box::new(l));
        k.transform(&Transform::rotate_deg(40.0));
        let underlay = |k: &ObjectKind| match k {
            ObjectKind::Lettering(l) => l.fill.underlay.clone(),
            _ => unreachable!(),
        };
        assert_eq!(underlay(&k), layers(30.0));
        k.transform(&Transform::scale(-1.0, 1.0));
        assert_eq!(underlay(&k), layers(-30.0));
    }

    #[test]
    fn angle_follows_rotation_and_mirror() {
        assert_eq!(transform_angle(45.0, &Transform::rotate_deg(90.0)), 135.0);
        assert_eq!(transform_angle(170.0, &Transform::rotate_deg(30.0)), 20.0);
        // Mirror left-right: 30° becomes 150°.
        assert_eq!(transform_angle(30.0, &Transform::scale(-1.0, 1.0)), 150.0);
        // Stretching in X makes a 45° angle flatter.
        assert!(transform_angle(45.0, &Transform::scale(2.0, 1.0)) < 45.0);
        // Pure move does not change the angle.
        assert_eq!(transform_angle(45.0, &Transform::translate(5.0, 5.0)), 45.0);
    }

    #[test]
    fn rotate_about_center_keeps_bbox_center() {
        let mut d = Design::new("t");
        let id = square_fill(&mut d, 0.0, 45.0);
        let c = d.bbox_of(&[id]).unwrap().center();
        assert!(d.transform_objects(&[id], &rotate_about(c, 90.0)));
        let b = d.bbox_of(&[id]).unwrap();
        assert!(b.center().distance(c) < 1e-9);
        assert_eq!(angle(&d, id), 135.0);
    }

    #[test]
    fn scale_keeps_anchor_and_start_point_follows() {
        let mut d = Design::new("t");
        let id = square_fill(&mut d, 0.0, 0.0);
        d.object_mut(id).unwrap().start = Some(Point::new(10.0, 10.0));
        d.transform_objects(&[id], &scale_about(Point::ZERO, 2.0, 3.0));
        let b = d.bbox_of(&[id]).unwrap();
        assert_eq!((b.min, b.max), (Point::ZERO, Point::new(20.0, 30.0)));
        assert_eq!(d.object(id).unwrap().start, Some(Point::new(20.0, 30.0)));
        assert!(!d.transform_objects(&[id], &Transform::IDENTITY));
    }

    #[test]
    fn duplicate_goes_to_end_with_offset() {
        let mut d = Design::new("t");
        let a = square_fill(&mut d, 0.0, 10.0);
        let b = square_fill(&mut d, 20.0, 20.0);
        let new = d.duplicate_objects(&[b, a], Point::new(5.0, 5.0));
        assert_eq!(new.len(), 2);
        let order: Vec<ObjectId> = d.objects().iter().map(|o| o.id).collect();
        assert_eq!(order, vec![a, b, new[0], new[1]]);
        // Copies keep sew order of the originals (a before b) and their settings.
        assert_eq!(angle(&d, new[0]), 10.0);
        assert_eq!(d.bbox_of(&[new[0]]).unwrap().min, Point::new(5.0, 5.0));
    }

    #[test]
    fn paste_maps_threads_by_color_and_name() {
        let mut src = Design::new("src");
        let id = square_fill(&mut src, 0.0, 0.0);
        let gold = src.add_thread("Gold", Rgb(230, 170, 30));
        src.object_mut(id).unwrap().thread = gold;
        let clip = vec![src.object(id).unwrap().clone()];

        let mut dst = Design::new("dst");
        dst.add_thread("Black", Rgb(0, 0, 0));
        let new = dst.paste_objects(&clip, &src.threads);
        let t = dst.object(new[0]).unwrap().thread;
        assert_eq!(dst.thread(t).unwrap().name, "Gold");
        // A second paste reuses the thread.
        dst.paste_objects(&clip, &src.threads);
        assert_eq!(dst.threads.len(), 2);
        assert_ne!(t, ThreadId(0));
    }

    #[test]
    fn hit_test_by_shape() {
        use crate::{RunningParams, SatinGeometry, SatinParams};
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        // A satin ring between radius 29 and 33, and a short line inside it, on top.
        let ring = d.add_object(
            t,
            ObjectKind::Satin {
                geometry: SatinGeometry {
                    rail_a: Path::ellipse(Point::ZERO, 33.0, 33.0),
                    rail_b: Path::ellipse(Point::ZERO, 29.0, 29.0),
                    rungs: vec![],
                },
                params: SatinParams::default(),
            },
        );
        let line = d.add_object(
            t,
            ObjectKind::Running {
                path: Path::new()
                    .move_to(Point::new(-10.0, 0.0))
                    .line_to(Point::new(10.0, 0.0)),
                params: RunningParams::default(),
            },
        );
        assert_eq!(object_at(&d, Point::new(31.0, 0.0), 0.2), Some(ring));
        assert_eq!(object_at(&d, Point::new(0.0, 0.1), 0.2), Some(line));
        // Inside the ring hole, away from the line: nothing (a box test would give the ring).
        assert_eq!(object_at(&d, Point::new(0.0, 15.0), 0.2), None);

        // Fill with a hole, and an open satin column.
        let fill = square_fill(&mut d, 100.0, 0.0);
        if let Some(ObjectKind::Fill { holes, .. }) = d.object_mut(fill).map(|o| &mut o.kind) {
            holes.push(Path::rect(BBox::new(Point::new(103.0, 3.0), Point::new(107.0, 7.0))));
        }
        assert_eq!(object_at(&d, Point::new(101.0, 1.0), 0.1), Some(fill));
        assert_eq!(object_at(&d, Point::new(105.0, 5.0), 0.1), None);
        let col = d.add_object(
            t,
            ObjectKind::Satin {
                geometry: SatinGeometry {
                    rail_a: Path::new()
                        .move_to(Point::new(200.0, 0.0))
                        .line_to(Point::new(200.0, 50.0)),
                    rail_b: Path::new()
                        .move_to(Point::new(203.0, 0.0))
                        .line_to(Point::new(203.0, 50.0)),
                    rungs: vec![],
                },
                params: SatinParams::default(),
            },
        );
        assert_eq!(object_at(&d, Point::new(201.5, 25.0), 0.1), Some(col));
        assert_eq!(object_at(&d, Point::new(210.0, 25.0), 0.1), None);
    }

    #[test]
    fn center_objects() {
        let mut d = Design::new("t");
        let a = square_fill(&mut d, 30.0, 0.0);
        assert!(d.center_objects_at(&[a], Point::ZERO));
        assert!(d.bbox_of(&[a]).unwrap().center().distance(Point::ZERO) < 1e-9);
        assert!(!d.center_objects_at(&[a], Point::ZERO));
    }

    #[test]
    fn a_new_group_does_not_take_the_number_of_a_record() {
        let mut d = crate::Design::new("t");
        d.blends.push(crate::BlendRecord { group: 1 });
        assert_ne!(d.new_group_id(), 1);
    }
}
