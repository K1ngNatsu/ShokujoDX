//! Copies with a drag, the last copy again, and the reference line with
//! typed values (P30 Milestone 3, ADR 0313).
//!
//! - A move or a turn on the canvas with Ctrl (Cmd on macOS) or Alt makes a
//!   copy and leaves the objects. Without a keyboard, the switch Copy with
//!   Drag does it (Arrange > Copies).
//! - Copy Again makes the last copy one more time from the selected objects,
//!   at the same distance and turn: a row of ten copies is one drag and nine
//!   presses of its key.
//! - Ref Line takes a line on the objects and gives it a typed length
//!   and angle: the objects turn and scale with it.

use std::sync::Arc;

use eframe::egui;
use emb_geom::{Point, Transform, math};
use emb_model::{DesignObject, MergeKey, ObjectId};

use crate::app::AppState;
use crate::i18n::{fill, tr};

/// The last copy: the way from the objects to their copy, and the copy.
#[derive(Debug, Clone)]
pub struct LastCopy {
    /// The way when the copy was made, or at the last look at it
    /// ([`AppState::copy_way`] has the way of now).
    pub t: Transform,
    /// The copy, and the object of `from` that each one is a copy of.
    pub ids: Vec<ObjectId>,
    /// The objects as they were when the copy was made.
    pub from: Vec<Arc<DesignObject>>,
    /// The design of the copy: another tab can have the same ids.
    pub doc_id: u64,
}

/// The points of an object, in the same order in each copy of it. A transform
/// of the object moves all of them.
fn points_of(o: &DesignObject) -> Vec<Point> {
    use emb_geom::PathCmd;
    let mut out = Vec::new();
    for c in o.kind.paths().flat_map(|p| &p.cmds) {
        match *c {
            PathCmd::MoveTo(p) | PathCmd::LineTo(p) => out.push(p),
            PathCmd::CubicTo(a, b, p) => out.extend([a, b, p]),
            PathCmd::Close => {}
        }
    }
    if out.is_empty() {
        out.extend(o.control_bbox().map(|b| b.center()));
    }
    out
}

/// The transform from the points `p` to the points `q`: `last` if it is still
/// right, else `last` and a move, else the scale, turn and mirror that the
/// points show. `None`: the points did not go there with a transform.
fn way_between(last: Transform, p: &[Point], q: &[Point]) -> Option<Transform> {
    /// The points can be this far off, in mm.
    const NEAR_MM: f64 = 1e-4;
    if p.len() != q.len() || p.is_empty() {
        return None;
    }
    let fits = |t: &Transform, near: f64| p.iter().zip(q).all(|(a, b)| t.apply(*a).distance(*b) <= near);
    if fits(&last, 1e-7) {
        return Some(last);
    }
    let d = q[0] - last.apply(p[0]);
    let moved = last.then(Transform::translate(d.x, d.y));
    if fits(&moved, 1e-6) {
        return Some(moved);
    }
    // Three points that are far from each other show the transform.
    let far = |f: &dyn Fn(Point) -> f64| {
        (0..p.len())
            .max_by(|a, b| f(p[*a]).total_cmp(&f(p[*b])))
            .unwrap_or_default()
    };
    let i = far(&|x| x.distance(p[0]));
    let u = p[i] - p[0];
    if u.length() < 1e-6 {
        return None;
    }
    let side = |x: Point| {
        let v = x - p[0];
        (u.x * v.y - u.y * v.x) / u.length()
    };
    let j = far(&|x| side(x).abs());
    let (v, qu, qv) = if side(p[j]).abs() > 1e-3 {
        (p[j] - p[0], q[i] - q[0], q[j] - q[0])
    } else {
        // All on one line: no other scale across it, and no new mirror.
        let qu = q[i] - q[0];
        let mirror = last.a * last.d - last.b * last.c < 0.0;
        (u.perp(), qu, if mirror { qu.perp() * -1.0 } else { qu.perp() })
    };
    let det = u.x * v.y - u.y * v.x;
    let (a, c) = ((qu.x * v.y - qv.x * u.y) / det, (qv.x * u.x - qu.x * v.x) / det);
    let (b, d) = ((qu.y * v.y - qv.y * u.y) / det, (qv.y * u.x - qu.y * v.x) / det);
    let (e, f) = (q[0].x - a * p[0].x - c * p[0].y, q[0].y - b * p[0].x - d * p[0].y);
    let t = Transform { a, b, c, d, e, f };
    (det.is_finite() && t.inverse().is_some() && fits(&t, NEAR_MM)).then_some(t)
}

impl AppState {
    /// `true` if a drag that moves or turns the selection makes a copy now.
    pub fn drag_copies(&self, mods: egui::Modifiers) -> bool {
        self.copy_with_drag || mods.command || mods.alt
    }

    /// One frame of a drag that copies: the design is as before the drag,
    /// with a copy of the objects at `t`. One undo step for the drag.
    pub(crate) fn drag_copy(&mut self, key: &MergeKey, originals: &[DesignObject], t: &Transform) {
        // What the drag did before goes: a move, or the copy at the last place.
        if self.drag_step.take().is_some() {
            self.doc.cancel_merge(key);
        }
        self.dragged_copy = None;
        if *t == Transform::IDENTITY {
            return;
        }
        let ids: Vec<ObjectId> = originals.iter().map(|o| o.id).collect();
        let new = self.doc.edit_merged(tr("Copy with Drag"), key.clone(), |d| {
            let ids = d.with_inserted(&ids);
            d.copies_of(&ids, &[*t]).pop().unwrap_or_default()
        });
        self.drag_step = Some((key.clone(), *t));
        self.dragged_copy = Some(new);
    }

    /// A drag that copied until now moves the objects: its copy goes.
    pub(crate) fn end_drag_copy(&mut self, key: &MergeKey) {
        if self.dragged_copy.take().is_some() {
            self.doc.cancel_merge(key);
            self.drag_step = None;
        }
    }

    /// The end of a drag that moved or turned the selection: a copy is the
    /// selection now, and Copy Again knows its way.
    pub(crate) fn drag_ended(&mut self) {
        let step = self.drag_step.take();
        if let (Some(ids), Some((_, t))) = (self.dragged_copy.take(), step) {
            self.message = fill("Copied {} object(s)", &[&ids.len()]);
            let from = self.selected();
            self.keep_copy(&from, t, ids.clone());
            self.selection.set_all(ids);
        }
    }

    /// Keeps the copy `new` that `t` made of the objects `from` (and of the
    /// objects that sew inside them).
    pub(crate) fn keep_copy(&mut self, from: &[ObjectId], t: Transform, new: Vec<ObjectId>) {
        let d = self.doc.design();
        let from = d.with_inserted(from);
        let from = d.objects().iter().filter(|o| from.contains(&o.id)).cloned().collect();
        self.last_copy = Some(LastCopy {
            t,
            ids: new,
            from,
            doc_id: self.doc_id,
        });
    }

    /// The way of the last copy as the design shows it now: from the objects
    /// as they were to the place where their copy is. So each move, turn and
    /// scale of the copy counts, and an undo of it too. The way of before
    /// stays when the copy is gone or has another shape.
    pub fn copy_way(&self) -> Option<Transform> {
        let c = self.last_copy.as_ref()?;
        if c.doc_id != self.doc_id {
            return Some(c.t);
        }
        let d = self.doc.design();
        let (mut p, mut q) = (Vec::new(), Vec::new());
        for (from, id) in c.from.iter().zip(&c.ids) {
            if let Some(now) = d.object(*id) {
                p.extend(points_of(from));
                q.extend(points_of(now));
            }
        }
        Some(way_between(c.t, &p, &q).unwrap_or(c.t))
    }

    /// Keeps the way of now, before another design comes.
    pub(crate) fn keep_copy_way(&mut self) {
        let t = self.copy_way();
        if let (Some(c), Some(t)) = (&mut self.last_copy, t) {
            c.t = t;
        }
    }

    /// The objects that Copy Again copies.
    pub fn can_copy_again(&self) -> bool {
        self.last_copy.is_some() && !self.selection.is_empty()
    }

    /// Makes the last copy again from the selection. One undo step.
    pub fn copy_again(&mut self) {
        let ids = self.selected();
        let Some(t) = self.copy_way().filter(|_| !ids.is_empty()) else {
            return;
        };
        let new = self.doc.edit(tr("Copy Again"), |d| {
            let ids = d.with_inserted(&ids);
            d.copies_of(&ids, &[t]).pop().unwrap_or_default()
        });
        self.message = fill("Copied {} object(s)", &[&new.len()]);
        self.keep_copy(&ids, t, new.clone());
        self.selection.set_all(new);
    }
}

// ---- The reference line ----

/// The Ref Line window: the line from `a` to `b` (design
/// coordinates) gets a length and an angle, and `a` stays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RefLine {
    pub a: Point,
    pub b: Point,
    pub length_mm: f64,
    /// Counterclockwise from the right on the screen, as while drawing.
    pub angle_deg: f64,
    /// The objects scale so that the line gets the length.
    pub scale: bool,
}

/// The factor of a scale stays in this range.
const FACTOR: std::ops::RangeInclusive<f64> = 0.001..=1000.0;

impl RefLine {
    /// The transform of the objects.
    pub fn transform(&self, angle_now: f64) -> Transform {
        let turn = -(self.angle_deg - angle_now);
        let s = if self.scale {
            (self.length_mm / self.a.distance(self.b)).clamp(*FACTOR.start(), *FACTOR.end())
        } else {
            1.0
        };
        if !(turn.is_finite() && s.is_finite()) {
            return Transform::IDENTITY;
        }
        Transform::translate(-self.a.x, -self.a.y)
            .then(Transform::rotate_deg(turn))
            .then(Transform::scale(s, s))
            .then(Transform::translate(self.a.x, self.a.y))
    }
}

impl AppState {
    /// The angle of the line from `a` to `b` on the screen.
    fn angle_on_screen(&self, a: Point, b: Point) -> f64 {
        let v = self.doc.design().rotation_transform().apply_vector(b - a);
        math::to_degrees(math::atan2(-v.y, v.x))
    }

    /// Opens the window for the line from `a` to `b`.
    pub fn open_ref_line(&mut self, a: Point, b: Point) {
        if a.distance(b) < 0.01 {
            self.message = tr("Click two different points.").into();
            return;
        }
        if self.selection.is_empty() {
            self.message = tr("Select objects first.").into();
            return;
        }
        let angle_deg = self.angle_on_screen(a, b);
        self.ref_line = Some(RefLine {
            a,
            b,
            length_mm: a.distance(b),
            angle_deg,
            scale: true,
        });
    }

    /// Turns and scales the selection as the window says. One undo step.
    pub fn apply_ref_line(&mut self) {
        let Some(r) = self.ref_line else { return };
        let t = r.transform(self.angle_on_screen(r.a, r.b));
        if r.scale && (r.length_mm / r.a.distance(r.b) - 1.0).abs() > 1e-9 && self.refuse_sketch_scale() {
            return;
        }
        self.ref_line = None;
        let still = [Point::ZERO, Point::new(100.0, 0.0), Point::new(0.0, 100.0)]
            .iter()
            .all(|p| t.apply(*p).distance(*p) < 1e-9);
        if !still {
            let ids = self.selected();
            self.doc.edit(tr("Ref Line"), |d| d.transform_objects(&ids, &t));
        }
    }
}

/// The Ref Line window.
pub fn ref_line_window(ctx: &egui::Context, st: &mut AppState) {
    use crate::workspace::Length;
    let Some(mut r) = st.ref_line else { return };
    if st.selection.is_empty() || st.sketch.is_some() {
        st.ref_line = None;
        return;
    }
    let angle_now = st.angle_on_screen(r.a, r.b);
    let id = egui::Id::new("Ref Line");
    let (mut open, mut apply, mut cancel) = (true, false, false);
    crate::dock::docked(crate::kit::Window::new(tr("Ref Line")).id(id), ctx, id, st.canvas_rect)
        .open(&mut open)
        .resizable(false)
        .show(ctx, |ui| {
            ui.weak(fill(
                "The line now: {} at {}",
                &[
                    &st.settings.units.fmt_dec(r.a.distance(r.b), 1),
                    &format!("{angle_now:.1}°"),
                ],
            ));
            egui::Grid::new("ref_line").num_columns(2).show(ui, |ui| {
                ui.label(tr("Length"));
                ui.add_enabled(
                    r.scale,
                    crate::workspace::drag(&mut r.length_mm)
                        .range(0.1..=2000.0)
                        .clamp_existing_to_range(false)
                        .speed(0.1)
                        .length(),
                );
                ui.end_row();
                ui.label(tr("Angle")).on_hover_text(tr(
                    "The angle of the line, counterclockwise from the right. 0: across, 90: up.",
                ));
                ui.add(
                    crate::workspace::drag(&mut r.angle_deg)
                        .range(-360.0..=360.0)
                        .clamp_existing_to_range(false)
                        .speed(0.5)
                        .max_decimals(2)
                        .suffix("°"),
                );
                ui.end_row();
            });
            ui.checkbox(&mut r.scale, tr("Scale the objects to the length"))
                .on_hover_text(tr("Off: the objects only turn, and keep their size."));
            ui.horizontal(|ui| {
                if crate::kit::main_button(ui, true, tr("Apply")).clicked() {
                    apply = true;
                }
                if crate::kit::button(ui, tr("Cancel")).clicked() {
                    cancel = true;
                }
            });
        });
    if !open || cancel {
        st.ref_line = None;
        return;
    }
    st.ref_line = Some(r);
    if apply {
        st.apply_ref_line();
        return;
    }
    let ids = st.selected();
    let t = r.transform(angle_now);
    st.show_preview(format!("{r:?}"), |d| {
        d.transform_objects(&ids, &t);
        ids
    });
}

/// Draws the line that gets the values, at its new place.
pub fn draw_ref_line(painter: &egui::Painter, map: &crate::manipulate::ViewMap, st: &AppState, color: egui::Color32) {
    let Some(r) = st.ref_line else { return };
    let t = r.transform(st.angle_on_screen(r.a, r.b));
    let (a, b) = (map.to_screen(r.a), map.to_screen(t.apply(r.b)));
    let stroke = egui::Stroke::new(2.0, color);
    painter.line_segment([a, b], stroke);
    painter.circle_filled(a, 4.0, color);
    painter.circle_stroke(b, 4.0, stroke);
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Key, Modifiers, PointerButton};
    use emb_model::{FunctionKind, StitchPlace};

    use super::*;
    use crate::test_util::{Harness, rect_at};

    /// The "Done when" of the milestone: a row of ten copies is one drag
    /// and nine presses of the key.
    #[test]
    fn a_row_of_ten_copies() {
        let mut h = Harness::empty();
        let a = rect_at(&mut h, 0.0);
        h.st.selection.set(a);
        let c = h.center_of(a);
        let steps = h.st.doc.undo_label().map(str::to_string);
        let (from, to) = (h.screen(c), h.screen(c + Point::new(25.0, 0.0)));
        h.drag(PointerButton::Primary, from, to, Modifiers::COMMAND);
        assert_eq!(h.st.doc.design().objects().len(), 2);
        assert!(h.center_of(a).distance(c) < 1e-9, "the object stays");
        for _ in 0..9 {
            h.press(Modifiers::COMMAND | Modifiers::SHIFT, Key::D);
        }
        let d = h.st.doc.design();
        assert_eq!(d.objects().len(), 11);
        let x = |i: usize| d.objects()[i].control_bbox().unwrap().center();
        let step = x(1) - x(0);
        assert!((step.x - 25.0).abs() < 0.5, "{step:?}");
        for i in 1..11 {
            assert!((x(i) - x(i - 1)).distance(step) < 1e-6, "{i}");
        }
        // Each copy is one undo step.
        for _ in 0..10 {
            h.st.doc.undo();
        }
        assert_eq!(h.st.doc.design().objects().len(), 1);
        assert_eq!(h.st.doc.undo_label().map(str::to_string), steps);
    }

    /// The key can go up and down in a drag: at the end the design has what
    /// the last frame shows, and one undo step.
    #[test]
    fn a_drag_changes_between_move_and_copy() {
        use crate::manipulate::{begin_drag, end_drag, update_drag};
        let mut h = Harness::empty();
        let a = rect_at(&mut h, 0.0);
        h.st.selection.set(a);
        let c = h.center_of(a);
        let map = h.map();
        let at = |x: f64| map.to_screen(c + Point::new(x, 0.0));
        let n = |h: &Harness| h.st.doc.design().objects().len();
        begin_drag(&mut h.st, &map, at(0.0), Modifiers::NONE);
        update_drag(&mut h.st, &map, at(10.0), Modifiers::NONE);
        assert_eq!(n(&h), 1);
        update_drag(&mut h.st, &map, at(20.0), Modifiers::ALT);
        assert_eq!(n(&h), 2);
        assert!(h.center_of(a).distance(c) < 1e-9);
        update_drag(&mut h.st, &map, at(30.0), Modifiers::ALT);
        assert_eq!(n(&h), 2);
        update_drag(&mut h.st, &map, at(40.0), Modifiers::NONE);
        assert_eq!(n(&h), 1);
        end_drag(&mut h.st, &map);
        let moved = h.center_of(a).x - c.x;
        assert!((moved - 40.0).abs() < 0.5, "{moved}");
        h.st.doc.undo();
        assert!(h.center_of(a).distance(c) < 1e-9);
        // A copy that comes back to its place is no copy and no step.
        let label = h.st.doc.undo_label().map(str::to_string);
        begin_drag(&mut h.st, &map, at(0.0), Modifiers::ALT);
        update_drag(&mut h.st, &map, at(10.0), Modifiers::ALT);
        update_drag(&mut h.st, &map, at(0.0), Modifiers::ALT);
        end_drag(&mut h.st, &map);
        assert_eq!(n(&h), 1);
        assert_eq!(h.st.doc.undo_label().map(str::to_string), label);
        assert!(h.st.doc.can_redo(), "the redo steps stay");
    }

    /// A copy has the object that sews inside; Duplicate and a move after it
    /// are the way of Copy Again.
    #[test]
    fn copies_have_the_objects_inside() {
        let mut h = Harness::empty();
        let host = rect_at(&mut h, 0.0);
        let guest = rect_at(&mut h, 30.0);
        h.st.doc.edit("t", |d| {
            let at = d.object(host).unwrap().control_bbox().unwrap().center();
            d.insert_into(host, StitchPlace::at(at), &[guest]);
        });
        h.st.selection.set(host);
        h.st.duplicate_selection();
        assert_eq!(h.st.doc.design().objects().len(), 4);
        h.st.copy_again();
        let d = h.st.doc.design();
        assert_eq!(d.objects().len(), 6);
        let inside = d
            .objects()
            .iter()
            .flat_map(|o| &o.stitch_functions)
            .filter(|f| matches!(f.kind, FunctionKind::Object { .. }))
            .count();
        assert_eq!(inside, 3);
    }

    #[test]
    fn a_reference_line_gets_a_length_and_an_angle() {
        let mut h = Harness::empty();
        let a = rect_at(&mut h, 0.0);
        h.st.selection.set(a);
        let b = h.st.doc.design().object(a).unwrap().control_bbox().unwrap();
        let (p, q) = (b.min, Point::new(b.max.x, b.min.y));
        h.st.open_ref_line(p, q);
        let r = h.st.ref_line.as_mut().unwrap();
        assert!((r.length_mm - 20.0).abs() < 1e-9 && r.angle_deg.abs() < 1e-9);
        r.length_mm = 30.0;
        r.angle_deg = 90.0;
        h.st.apply_ref_line();
        assert!(h.st.ref_line.is_none());
        let now = h.st.doc.design().object(a).unwrap().control_bbox().unwrap();
        // The bottom side of the line goes up from its first point.
        assert!(
            (now.height() - 30.0).abs() < 1e-6 && (now.max.y - p.y).abs() < 1e-6,
            "{now:?}"
        );
        h.st.doc.undo();
        assert_eq!(h.st.doc.design().object(a).unwrap().control_bbox(), Some(b));
        // Only a turn, and values that change nothing make no step.
        h.st.open_ref_line(p, q);
        let r = h.st.ref_line.as_mut().unwrap();
        (r.scale, r.length_mm) = (false, 99.0);
        h.st.apply_ref_line();
        assert!(h.st.doc.can_redo());
        // Values from nowhere do not break the design.
        for (l, w) in [(f64::NAN, 0.0), (1e300, 1e300), (0.0, f64::INFINITY)] {
            let r = RefLine {
                a: p,
                b: q,
                length_mm: l,
                angle_deg: w,
                scale: true,
            };
            assert!(r.transform(0.0).apply(q).x.is_finite());
        }
    }

    /// The way is where the copy is now, and not the sum of the drags.
    #[test]
    fn copy_again_knows_where_the_copy_is() {
        type Change = fn(&mut AppState);
        let undo: Change = |st| {
            st.nudge_selection(33.0, 4.0);
            st.doc.undo();
        };
        let changes: [(&str, Change); 6] = [
            ("undo", undo),
            ("keys", |st| st.nudge_selection(20.0, -3.0)),
            ("turn", |st| {
                let ids = st.selected();
                st.doc
                    .edit("t", |d| d.transform_objects(&ids, &Transform::rotate_deg(30.0)));
            }),
            ("scale", |st| {
                let ids = st.selected();
                st.doc
                    .edit("t", |d| d.transform_objects(&ids, &Transform::scale(1.2, 0.9)));
            }),
            ("mirror", |st| {
                let ids = st.selected();
                st.doc
                    .edit("t", |d| d.transform_objects(&ids, &Transform::scale(-1.0, 1.0)));
            }),
            ("other tab", |st| {
                st.nudge_selection(20.0, -3.0);
                let here = st.active_tab;
                st.open_tab();
                st.switch_tab(here);
            }),
        ];
        for (name, change) in changes {
            let mut h = Harness::empty();
            let a = rect_at(&mut h, 0.0);
            h.st.selection.set(a);
            h.st.duplicate_selection();
            let b = h.st.selection.ids()[0];
            change(&mut h.st);
            h.st.selection.set(b);
            h.st.copy_again();
            let c = h.st.selection.ids()[0];
            let pts = |id| points_of(h.st.doc.design().object(id).unwrap());
            let (a, b, c) = (pts(a), pts(b), pts(c));
            // The way from the first to the second is the way to the third.
            let t = way_between(Transform::IDENTITY, &a, &b).unwrap();
            for (x, y) in b.iter().zip(&c) {
                assert!(t.apply(*x).distance(*y) < 1e-6, "{name}: {x:?} {y:?}");
            }
        }
    }

    /// A line of one direction has a turn and a scale, and points that went
    /// their own ways have none.
    #[test]
    fn the_way_between_points() {
        let p = [Point::ZERO, Point::new(10.0, 0.0), Point::new(20.0, 0.0)];
        let t = Transform::rotate_deg(90.0).then(Transform::translate(3.0, 4.0));
        let q = p.map(|x| t.apply(x));
        let got = way_between(Transform::IDENTITY, &p, &q).unwrap();
        assert!(got.apply(Point::new(0.0, 5.0)).distance(t.apply(Point::new(0.0, 5.0))) < 1e-9);
        let mut bent = q;
        bent[1].x += 1.0;
        assert_eq!(way_between(Transform::IDENTITY, &p, &bent), None);
        assert_eq!(way_between(Transform::IDENTITY, &p[..1], &q), None);
    }

    /// With Snap to Objects, the copy does not hold on to its own place of
    /// the frame before.
    #[test]
    fn a_dragged_copy_does_not_snap_to_itself() {
        use crate::manipulate::{begin_drag, end_drag, update_drag};
        let mut h = Harness::empty();
        let a = rect_at(&mut h, 0.0);
        h.st.settings.snap_objects = true;
        h.st.settings.snap_grid = false;
        h.st.selection.set(a);
        let map = h.map();
        let from = map.to_screen(h.center_of(a));
        // A drag of the object does the same steps as a drag of the copy.
        let mut steps = Vec::new();
        for mods in [Modifiers::NONE, Modifiers::ALT] {
            begin_drag(&mut h.st, &map, from, mods);
            let mut row = Vec::new();
            for i in 1..30 {
                let to = from + egui::Vec2::new(i as f32 * 2.0, 0.0);
                update_drag(&mut h.st, &map, to, mods);
                let id = h.st.dragged_copy.as_ref().map_or(a, |v| v[0]);
                row.push((h.center_of(id).x * 1e4).round());
            }
            end_drag(&mut h.st, &map);
            h.st.doc.undo();
            h.st.selection.set(a);
            steps.push(row);
        }
        // The object that stays is a place to snap to for the copy only near
        // the start; after that the steps are the same.
        assert_eq!(steps[0][20..], steps[1][20..]);
        let grows = steps[1][20..].windows(2).all(|w| w[1] > w[0]);
        assert!(grows, "{:?}", steps[1]);
    }

    /// Ctrl and a drag of an object that is not selected copies this object
    /// only.
    #[test]
    fn a_copy_drag_of_another_object() {
        for mods in [Modifiers::COMMAND, Modifiers::ALT] {
            let mut h = Harness::empty();
            let a = rect_at(&mut h, -40.0);
            let b = rect_at(&mut h, 20.0);
            h.st.selection.set(a);
            let c = h.center_of(b);
            let (from, to) = (h.screen(c), h.screen(c + Point::new(0.0, 30.0)));
            h.drag(PointerButton::Primary, from, to, mods);
            assert_eq!(h.st.doc.design().objects().len(), 3, "{mods:?}");
        }
    }

    /// The window and the preview of one design go when another one comes,
    /// and a drag ends in its own design.
    #[test]
    fn a_tab_change_ends_the_reference_line_and_the_drag() {
        use crate::manipulate::{begin_drag, end_drag, update_drag};
        let mut h = Harness::empty();
        let a = rect_at(&mut h, 0.0);
        h.st.selection.set(a);
        let first = h.st.active_tab;
        h.st.open_tab();
        let second = h.st.active_tab;
        let b = rect_at(&mut h, 0.0);
        assert_eq!(a, b, "the same id");
        h.st.selection.set(b);
        h.st.open_ref_line(Point::ZERO, Point::new(10.0, 0.0));
        h.st.show_preview("x".into(), |_| vec![a]);
        let map = h.map();
        let c = map.to_screen(h.center_of(b));
        begin_drag(&mut h.st, &map, c, Modifiers::ALT);
        update_drag(&mut h.st, &map, c + egui::Vec2::new(60.0, 0.0), Modifiers::ALT);
        h.st.switch_tab(first);
        assert!(h.st.ref_line.is_none() && h.st.ghost.is_none());
        assert!(h.st.drag.is_none() && h.st.dragged_copy.is_none() && h.st.drag_step.is_none());
        end_drag(&mut h.st, &map);
        assert_eq!(h.st.doc.design().objects().len(), 1);
        assert_eq!(h.st.selection.ids(), [a]);
        h.st.switch_tab(second);
        assert_eq!(h.st.doc.design().objects().len(), 2, "the copy stays there");
    }

    /// Another design has objects with the same ids: a move there does not
    /// change the way of the copy.
    #[test]
    fn a_move_in_another_tab_is_not_a_part_of_the_way() {
        use crate::manipulate::{begin_drag, end_drag, update_drag};
        let mut h = Harness::empty();
        let a = rect_at(&mut h, 0.0);
        h.st.selection.set(a);
        h.st.duplicate_selection();
        let way = h.st.last_copy.as_ref().unwrap().t;
        h.st.open_tab();
        rect_at(&mut h, 0.0);
        let b = rect_at(&mut h, 0.0);
        assert_eq!(h.st.last_copy.as_ref().unwrap().ids, [b], "the same id");
        h.st.selection.set(b);
        let map = h.map();
        let c = map.to_screen(h.center_of(b));
        let to = c + eframe::egui::Vec2::new(60.0, 0.0);
        begin_drag(&mut h.st, &map, c, Modifiers::NONE);
        update_drag(&mut h.st, &map, to, Modifiers::NONE);
        end_drag(&mut h.st, &map);
        assert_eq!(h.st.last_copy.as_ref().unwrap().t, way);
    }
}
