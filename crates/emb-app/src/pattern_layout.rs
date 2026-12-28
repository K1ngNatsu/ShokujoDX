//! The Pattern Layout tool and its fields (P31 Milestone 1, ADR 0320): one
//! set of handles for the center, the size and the angle of each pattern
//! that has them. What a pattern has, and what a handle changes, is in
//! `emb_model::layout`; this file only draws and drags.

use eframe::egui::{self, Color32, CursorIcon, Pos2, Stroke, Vec2};
use emb_geom::{Point, math};
use emb_model::layout::LayoutKind;
use emb_model::{FillParams, Handles, LayoutPart, MergeKey, ObjectId, ObjectKind, PatternLayout, SetHandle};

use crate::app::AppState;
use crate::i18n::tr;
use crate::manipulate::{DragOp, ViewMap};
use crate::stitch_control::{Fields, keep, length_field};
use crate::words;

/// The size of a handle, screen points.
const HANDLE: f32 = 5.0;
/// The size handle is never nearer to the center than this (a hole of 0 mm
/// must have a handle to drag), and the turn handle is this far from it.
const APART: f32 = 30.0;
/// With Shift, the angle goes in these steps.
const STEP_DEG: f64 = 15.0;

/// A handle on the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    Center,
    Size,
    Turn,
}

/// A drag of a handle.
#[derive(Debug, Clone)]
pub struct LayoutDrag {
    pub id: ObjectId,
    pub part: LayoutPart,
    pub grip: Grip,
    /// The handles at the start of the drag.
    from: Handles,
    press: Point,
    pub key: MergeKey,
}

impl AppState {
    /// The selected object, if it has a pattern with handles. A selected
    /// blend: its first layer.
    pub fn layout_object(&self) -> Option<(ObjectId, &ObjectKind)> {
        let id = self.selection.single().or_else(|| {
            let layers = self.selected_blend()?.1;
            let all = self.selection.len() == layers.len() && layers.iter().all(|l| self.selection.contains(*l));
            (all && !self.locked_blend(&layers)).then_some(layers[0])
        })?;
        let o = self.doc.design().object(id)?;
        (!o.locked && !o.kind.layout_parts().is_empty()).then_some((o.id, &o.kind))
    }

    /// The part whose size and angle handles show: the one that the user
    /// took last, or the first.
    fn layout_part(&self) -> Option<LayoutPart> {
        let parts = self.layout_object()?.1.layout_parts();
        self.draw
            .layout
            .filter(|p| parts.contains(p))
            .or_else(|| parts.first().copied())
    }
}

/// The places of the handles on the screen; the active part first.
fn grips(st: &AppState, map: &ViewMap) -> Vec<((LayoutPart, Grip), Pos2)> {
    let (Some((_, kind)), Some(active)) = (st.layout_object(), st.layout_part()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(h) = kind.handles(active) {
        let c = map.to_screen(h.center);
        let to = map.to_screen(h.at(1.0)) - c;
        let to = if to.length() > 1e-6 { to.normalized() } else { Vec2::X };
        let r = h.size_mm.map(|r| map.to_screen(h.at(r)).distance(c).max(APART));
        if h.angle_deg.is_some() {
            out.push(((active, Grip::Turn), c + to * (r.unwrap_or(0.0) + APART)));
        }
        if let Some(r) = r {
            out.push(((active, Grip::Size), c + to * r));
        }
        out.push(((active, Grip::Center), c));
    }
    for p in kind.layout_parts() {
        if p != active
            && let Some(h) = kind.handles(p)
        {
            out.push(((p, Grip::Center), map.to_screen(h.center)));
        }
    }
    out
}

/// The angle from `c` to `p`, degrees.
fn angle(c: Point, p: Point) -> f64 {
    math::to_degrees(math::atan2(p.y - c.y, p.x - c.x))
}

/// The input of the tool.
pub fn tool_input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState, map: &ViewMap) {
    let reach = st.reach(HANDLE + 4.0);
    let hit = |st: &AppState, p: Pos2| crate::canvas::nearest(p, reach, grips(st, map));
    if st.drag.is_none() {
        let over = response.hover_pos().and_then(|p| hit(st, p));
        ui.ctx().set_cursor_icon(match over {
            Some((_, Grip::Center)) => CursorIcon::Move,
            Some(_) => CursorIcon::Grab,
            None => CursorIcon::Default,
        });
    }
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        && let Some((part, grip)) = hit(st, origin)
        && let Some((id, from)) = st.layout_object().and_then(|(id, k)| Some((id, k.handles(part)?)))
    {
        st.draw.layout = Some(part);
        st.drag_counter += 1;
        st.drag = Some(DragOp::Layout(LayoutDrag {
            id,
            part,
            grip,
            from,
            press: map.to_design(origin),
            key: MergeKey::new(format!("layout-{}", st.drag_counter)),
        }));
    }
    if response.dragged_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
        && let Some(DragOp::Layout(d)) = st.drag.clone()
    {
        drag_to(st, map, &d, map.to_design(pos), ui.input(|i| i.modifiers.shift));
    }
    if response.drag_stopped_by(egui::PointerButton::Primary) {
        crate::manipulate::end_drag(st, map);
    }
    if response.clicked()
        && let Some(p) = response.interact_pointer_pos()
        && let Some((part, _)) = hit(st, p)
    {
        st.draw.layout = Some(part);
    }
}

fn drag_to(st: &mut AppState, map: &ViewMap, d: &LayoutDrag, p: Point, shift: bool) {
    let c = d.from.center;
    let (to, label) = match d.grip {
        Grip::Center => (
            SetHandle::Center(st.snap(map, c + (p - d.press))),
            tr("Move Pattern Center"),
        ),
        Grip::Size => {
            let r = d.from.size_mm.unwrap_or(0.0) + p.distance(c) - d.press.distance(c);
            (SetHandle::Size(r.max(0.0)), tr("Change Pattern Size"))
        }
        Grip::Turn => {
            let a = d.from.angle_deg.unwrap_or(0.0) + angle(c, p) - angle(c, d.press);
            let a = if shift { (a / STEP_DEG).round() * STEP_DEG } else { a };
            (SetHandle::Angle(a), tr("Turn Pattern"))
        }
    };
    let id = d.id;
    // No step for a drag that changes nothing.
    let mut new = match st.doc.design().object(id) {
        Some(o) => o.kind.clone(),
        None => return,
    };
    if new.set_handle(d.part, to) && st.doc.design().object(id).is_some_and(|o| o.kind != new) {
        // The layers of a selected blend have one pattern.
        let layers: Vec<ObjectId> = st.selection.ids().iter().copied().filter(|l| *l != id).collect();
        st.doc.edit_merged(label, d.key.clone(), |design| {
            if let Some(o) = design.object_mut(id) {
                o.kind = new;
            }
            for l in layers {
                if let Some(o) = design.object_mut(l) {
                    o.kind.set_handle(d.part, to);
                }
            }
        });
    }
}

/// Draws the handles, and the value of a drag.
pub fn draw_overlay(painter: &egui::Painter, map: &ViewMap, st: &AppState, accent: Color32, text_bg: Color32) {
    let size = if st.touch_seen { HANDLE * 1.6 } else { HANDLE };
    let stroke = Stroke::new(1.5, accent);
    let all = grips(st, map);
    let Some(active) = st.layout_part() else { return };
    let center = all
        .iter()
        .find(|(g, _)| *g == (active, Grip::Center))
        .map(|(_, p)| *p)
        .unwrap_or_default();
    // The hole at its real size.
    if let Some(h) = st.layout_object().and_then(|(_, k)| k.handles(active))
        && let Some(r) = h.size_mm.filter(|r| h.hole && *r > 0.0)
    {
        painter.circle_stroke(
            center,
            map.to_screen(h.at(r)).distance(center),
            Stroke::new(1.0, accent),
        );
    }
    for ((part, grip), p) in &all {
        match grip {
            Grip::Center => {
                painter.circle_filled(*p, size + 1.0, Color32::WHITE);
                painter.circle_stroke(*p, size + 1.0, stroke);
                if *part == active {
                    let arm = size + 6.0;
                    painter.line_segment([*p - Vec2::X * arm, *p + Vec2::X * arm], stroke);
                    painter.line_segment([*p - Vec2::Y * arm, *p + Vec2::Y * arm], stroke);
                }
            }
            Grip::Size => {
                let r = egui::Rect::from_center_size(*p, Vec2::splat(size * 2.0));
                painter.extend(egui::Shape::dashed_line(
                    &[center, *p],
                    Stroke::new(1.0, accent),
                    5.0,
                    3.0,
                ));
                painter.rect_filled(r, 1.0, Color32::WHITE);
                painter.rect_stroke(r, 1.0, stroke, egui::StrokeKind::Inside);
            }
            Grip::Turn => {
                painter.extend(egui::Shape::dashed_line(
                    &[center, *p],
                    Stroke::new(1.0, accent),
                    5.0,
                    3.0,
                ));
                painter.circle_filled(*p, size + 1.0, accent);
                painter.circle_stroke(*p, size + 1.0, Stroke::new(1.5, Color32::WHITE));
            }
        }
    }
    let Some(DragOp::Layout(d)) = &st.drag else { return };
    let Some(h) = st.doc.design().object(d.id).and_then(|o| o.kind.handles(d.part)) else {
        return;
    };
    let u = crate::workspace::units();
    let text = match d.grip {
        Grip::Center => {
            let by = h.center - d.from.center;
            u.fmt_size(by.x, by.y, 1)
        }
        // The hole and a stamp tell their width.
        Grip::Size => u.fmt(2.0 * h.size_mm.unwrap_or(0.0)),
        Grip::Turn => format!("{:.1}°", h.angle_deg.unwrap_or(0.0)),
    };
    let galley = painter.layout_no_wrap(text, egui::FontId::proportional(12.0), accent);
    let r = egui::Align2::CENTER_TOP.anchor_size(center + Vec2::new(0.0, size + 12.0), galley.size());
    painter.rect_filled(r.expand(3.0), 3.0, text_bg);
    painter.galley(r.min, galley, accent);
}

/// The fields of the layout in Object Properties: the center (from the
/// middle of the shape), the size and the turn of the rings, the hole, and
/// the button of the tool.
pub fn fields(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, params: &FillParams) {
    let kind = params.pattern.layout_kind();
    if kind == LayoutKind::default() {
        return;
    }
    let Some(o) = st.doc.design().object(id) else { return };
    let mut middle = o.kind.clone();
    middle.reset_layout();
    let can_reset = middle != o.kind;
    let Some(middle) = middle.handles(LayoutPart::Pattern).map(|h| h.center) else {
        return;
    };
    let mut p = params.clone();
    if kind.center {
        let off = params.center().map_or(Point::ZERO, |c| c - middle);
        let (mut x, mut y) = (off.x, off.y);
        let mut f = Fields::default();
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Center")).on_hover_text(tr(words::CENTER_HELP));
            for v in [&mut x, &mut y] {
                length_field(ui, &mut f, v, -500.0..=500.0, "");
            }
        });
        p.set_center(Some(middle + Point::new(x, y)));
        put(st, id, "center", f, p.clone());
    }
    if kind.rings {
        let mut p = params.clone();
        let mut f = Fields::default();
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Ring size")).on_hover_text(tr(words::RING_SIZE_HELP));
            f.number(
                &ui.add(
                    crate::workspace::drag(&mut p.layout.size_percent)
                        .range(PatternLayout::SIZES)
                        .clamp_existing_to_range(false)
                        .max_decimals(0)
                        .suffix(" %"),
                ),
            );
            ui.label(tr("Turn"));
            f.number(
                &ui.add(
                    crate::workspace::drag(&mut p.layout.turn_deg)
                        .range(-180.0..=180.0)
                        .clamp_existing_to_range(false)
                        .max_decimals(1)
                        .suffix("°"),
                ),
            );
        });
        put(st, id, "rings", f, p);
    }
    if kind.hole {
        let mut p = params.clone();
        let mut f = Fields::default();
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Center hole")).on_hover_text(tr(words::HOLE_HELP));
            length_field(ui, &mut f, &mut p.layout.hole_mm, 0.0..=PatternLayout::MAX_HOLE_MM, "");
        });
        put(st, id, "hole", f, p);
    }
    buttons(ui, st, id, can_reset);
}

fn put(st: &mut AppState, id: ObjectId, key: &str, f: Fields, new: FillParams) {
    keep(st, id, tr("Change Pattern Layout"), &format!("layout-{key}"), f, |k| {
        if let ObjectKind::Fill { params, .. } = k {
            *params = new;
        }
    });
}

/// The button that starts the tool, and the one that puts the pattern back.
fn buttons(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, can_reset: bool) {
    ui.horizontal_wrapped(|ui| {
        let on = st.tool == crate::draw::Tool::PatternLayout;
        if ui
            .selectable_label(on, tr("Drag on Canvas"))
            .on_hover_text(crate::draw::Tool::PatternLayout.tooltip())
            .clicked()
        {
            st.set_tool(if on {
                crate::draw::Tool::Select
            } else {
                crate::draw::Tool::PatternLayout
            });
        }
        if ui
            .add_enabled(can_reset, egui::Button::new(tr("Reset Layout")))
            .on_hover_text(tr(
                "Puts the pattern back in the middle of the shape, at its own size, with no turn and no hole.",
            ))
            .clicked()
        {
            reset(st, id);
        }
    });
}

fn reset(st: &mut AppState, id: ObjectId) {
    st.doc.edit(tr("Reset Layout"), |d| {
        if let Some(o) = d.object_mut(id) {
            o.kind.reset_layout();
        }
    });
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path};
    use emb_model::FillPattern;

    use super::*;
    use crate::draw::Tool;
    use crate::test_util::Harness;

    fn harness(pattern: FillPattern) -> (Harness, ObjectId) {
        let mut h = Harness::empty();
        let id = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: Path::rect(BBox::new(Point::new(-20.0, -15.0), Point::new(20.0, 15.0))),
                    holes: Vec::new(),
                    params: FillParams::default().with_pattern(pattern),
                },
            )
        });
        h.st.selection.set(id);
        h.st.set_tool(Tool::PatternLayout);
        h.frame(vec![]);
        (h, id)
    }

    fn at(h: &Harness, grip: Grip) -> Pos2 {
        grips(&h.st, &h.map())
            .into_iter()
            .find(|((_, g), _)| *g == grip)
            .expect("the handle")
            .1
    }

    fn handles(h: &Harness, id: ObjectId) -> Handles {
        let k = &h.st.doc.design().object(id).unwrap().kind;
        k.handles(k.layout_parts()[0]).unwrap()
    }

    /// Each fill type with a layout: each handle that it shows moves its
    /// value, a drag is one undo step, and undo puts all back.
    #[test]
    fn a_drag_of_each_handle_is_one_step() {
        for pattern in FillPattern::all() {
            if pattern.layout_kind() == LayoutKind::default() {
                continue;
            }
            for turn in [emb_model::Rotation::Deg0, emb_model::Rotation::Deg90] {
                let (mut h, id) = harness(pattern.clone());
                h.st.settings.snap_grid = false;
                h.st.doc.edit("Turn the view", |d| {
                    d.rotation = turn;
                });
                h.frame(vec![]);
                for (grip, _) in grips(&h.st, &h.map()).into_iter().map(|(g, p)| (g.1, p)) {
                    let (before, was) = (h.st.doc.design().object(id).unwrap().kind.clone(), handles(&h, id));
                    let from = at(&h, grip);
                    h.drag(
                        egui::PointerButton::Primary,
                        from,
                        from + Vec2::new(12.0, 25.0),
                        Default::default(),
                    );
                    let now = handles(&h, id);
                    match grip {
                        Grip::Center => assert!(now.center.distance(was.center) > 0.5, "{pattern:?}"),
                        Grip::Size => assert_ne!(now.size_mm, was.size_mm, "{pattern:?}"),
                        Grip::Turn => assert_ne!(now.angle_deg, was.angle_deg, "{pattern:?}"),
                    }
                    // The handle is where the pointer let it go.
                    if grip == Grip::Center {
                        assert!(at(&h, grip).distance(from + Vec2::new(12.0, 25.0)) < 1.0);
                    }
                    h.st.undo();
                    assert_eq!(
                        h.st.doc.design().object(id).unwrap().kind,
                        before,
                        "{pattern:?} {grip:?}"
                    );
                }
            }
        }
    }

    /// The tool needs one object with a pattern, and a locked one stays.
    #[test]
    fn a_locked_object_has_no_handles() {
        let (mut h, id) = harness(FillPattern::Spiral);
        assert!(!grips(&h.st, &h.map()).is_empty());
        h.st.doc.edit("Lock", |d| d.object_mut(id).unwrap().locked = true);
        assert!(grips(&h.st, &h.map()).is_empty());
        let (h, _) = harness(FillPattern::Tatami);
        assert!(grips(&h.st, &h.map()).is_empty());
    }
}
