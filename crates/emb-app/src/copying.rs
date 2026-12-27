//! Copies with a drag, the last copy again, and the reference line with
//! typed values (P30 Milestone 3, ADR 0313).
//!
//! - A move or a turn on the canvas with Ctrl (Cmd on macOS) or Alt makes a
//!   copy and leaves the objects. Without a keyboard, the switch Copy with
//!   Drag does it (Arrange > Copies).
//! - Copy Again makes the last copy one more time from the selected objects,
//!   at the same distance and turn: a row of ten copies is one drag and nine
//!   presses of its key.
//! - Reference Line takes a line on the objects and gives it a typed length
//!   and angle: the objects turn and scale with it.

use eframe::egui;
use emb_geom::{Point, Transform, math};
use emb_model::{DesignObject, MergeKey, ObjectId};

use crate::app::AppState;
use crate::i18n::{fill, tr};

/// The last copy: the way from the objects to their copy, and the copy.
#[derive(Debug, Clone, PartialEq)]
pub struct LastCopy {
    pub t: Transform,
    pub ids: Vec<ObjectId>,
    /// The design of the copy: another tab can have the same ids.
    pub doc_id: u64,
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
    /// selection now, and Copy Again knows its way. A move of the last copy
    /// is a part of its way.
    pub(crate) fn drag_ended(&mut self) {
        let step = self.drag_step.take();
        match (self.dragged_copy.take(), step) {
            (Some(ids), Some((_, t))) => {
                self.message = fill("Copied {} object(s)", &[&ids.len()]);
                self.selection.set_all(ids.clone());
                self.last_copy = Some(LastCopy {
                    t,
                    ids,
                    doc_id: self.doc_id,
                });
            }
            (None, Some((_, t))) => {
                if let Some(c) = &mut self.last_copy
                    && c.doc_id == self.doc_id
                    && same_objects(&c.ids, self.selection.ids())
                {
                    c.t = c.t.then(t);
                }
            }
            _ => {}
        }
    }

    /// The objects that Copy Again copies.
    pub fn can_copy_again(&self) -> bool {
        self.last_copy.is_some() && !self.selection.is_empty()
    }

    /// Makes the last copy again from the selection. One undo step.
    pub fn copy_again(&mut self) {
        let ids = self.selected();
        let Some(t) = self.last_copy.as_ref().map(|c| c.t).filter(|_| !ids.is_empty()) else {
            return;
        };
        let new = self.doc.edit(tr("Copy Again"), |d| {
            let ids = d.with_inserted(&ids);
            d.copies_of(&ids, &[t]).pop().unwrap_or_default()
        });
        self.message = fill("Copied {} object(s)", &[&new.len()]);
        self.selection.set_all(new.clone());
        self.last_copy = Some(LastCopy {
            t,
            ids: new,
            doc_id: self.doc_id,
        });
    }
}

fn same_objects(a: &[ObjectId], b: &[ObjectId]) -> bool {
    a.len() == b.len() && a.iter().all(|id| b.contains(id))
}

// ---- The reference line ----

/// The Reference Line window: the line from `a` to `b` (design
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
            self.doc.edit(tr("Reference Line"), |d| d.transform_objects(&ids, &t));
        }
    }
}

/// The Reference Line window.
pub fn ref_line_window(ctx: &egui::Context, st: &mut AppState) {
    use crate::workspace::Length;
    let Some(mut r) = st.ref_line else { return };
    if st.selection.is_empty() || st.sketch.is_some() {
        st.ref_line = None;
        return;
    }
    let angle_now = st.angle_on_screen(r.a, r.b);
    let id = egui::Id::new("Reference Line");
    let (mut open, mut apply, mut cancel) = (true, false, false);
    crate::dock::docked(
        crate::kit::Window::new(tr("Reference Line")).id(id),
        ctx,
        id,
        st.canvas_rect,
    )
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
