//! The options of the canvas of P30 Milestone 2 (ADR 0311, ADR 0312): the
//! snap in one direction, the grid with other distances in Y, the crosshair
//! cursor, the scroll at the edge while drawing, the mouse wheel, the zero
//! of the rulers, and the switches of the warnings.

use std::collections::BTreeSet;

use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use emb_geom::Point;
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::draw::Tool;
use crate::i18n::tr;
use crate::manipulate::{DragOp, ViewMap};
use crate::workspace::RULER;

/// The directions in which points snap (on the screen).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapAxes {
    #[default]
    Both,
    /// Only across: the Y of the pointer stays.
    X,
    /// Only up and down: the X of the pointer stays.
    Y,
}

/// What the mouse wheel does on the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wheel {
    #[default]
    Zoom,
    /// Up and down, with Shift to the sides; Ctrl zooms.
    Scroll,
}

/// The options of the canvas, in the settings file only when one of them is
/// not the standard.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CanvasOptions {
    pub snap_axes: SnapAxes,
    /// The distance of the grid lines up and down, in mm. `None`: as across
    /// (`Settings::grid_mm`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid_y_mm: Option<f64>,
    /// Lines through the pointer across the canvas.
    pub crosshair: bool,
    /// The canvas scrolls when the pointer is at its edge while the user
    /// draws or drags.
    pub edge_scroll: bool,
    pub wheel: Wheel,
}

impl CanvasOptions {
    pub fn is_standard(&self) -> bool {
        *self == CanvasOptions::default()
    }
}

/// The part of the canvas at its edges that scrolls, in screen points.
const EDGE: f32 = 28.0;
/// The time that the pointer stays at the edge before the canvas scrolls
/// while no button is down, in seconds: a move to the ribbon does not scroll.
const EDGE_WAIT: f64 = 0.35;
/// The highest speed of the scroll at the edge, in screen points per second.
const EDGE_SPEED: f32 = 700.0;

/// The speed of the scroll for the pointer at `p`: more at the edge (and
/// outside), zero in the middle. `rect` is the canvas without its rulers.
fn edge_speed(rect: Rect, p: Pos2) -> Vec2 {
    let axis = |v: f32, lo: f32, hi: f32| {
        if hi - lo < EDGE * 3.0 {
            return 0.0;
        }
        let low = ((lo + EDGE - v) / EDGE).clamp(0.0, 1.0);
        let high = ((v - (hi - EDGE)) / EDGE).clamp(0.0, 1.0);
        (low - high) * EDGE_SPEED
    };
    egui::vec2(axis(p.x, rect.min.x, rect.max.x), axis(p.y, rect.min.y, rect.max.y))
}

impl AppState {
    /// The zero of the rulers in view coordinates: the hoop center, or the
    /// place that the user set (ADR 0311).
    pub fn ruler_origin(&self) -> Point {
        self.doc.design().ruler_origin()
    }

    /// The distances of the grid lines across and up and down, in mm.
    pub fn grid_step(&self) -> (f64, f64) {
        let x = self.settings.grid_mm;
        (x, self.settings.canvas.grid_y_mm.unwrap_or(x))
    }

    /// The nearest place of the grid to the view point `v`.
    pub fn on_grid(&self, v: Point) -> Point {
        let o = self.ruler_origin();
        let (gx, gy) = self.grid_step();
        let near = |v: f64, o: f64, g: f64| {
            if g > 0.0 && g.is_finite() {
                o + ((v - o) / g).round() * g
            } else {
                v
            }
        };
        Point::new(near(v.x, o.x, gx), near(v.y, o.y, gy))
    }

    /// Sets the zero of the rulers (view coordinates), or puts it back to
    /// the hoop center. No undo step if nothing changes.
    pub fn set_ruler_zero(&mut self, at: Option<Point>) {
        if self.doc.design().ruler_zero != at {
            self.doc.edit(tr("Ruler Zero"), |d| d.ruler_zero = at);
        }
    }

    /// The zero of the rulers at the center of the selection.
    pub fn ruler_zero_at_selection(&mut self) {
        let d = self.doc.design();
        if let Some(b) = d.bbox_of(self.selection.ids()) {
            let at = d.rotation_transform().apply(b.center());
            self.set_ruler_zero(Some(at));
        }
    }

    /// `true` while the user draws or drags something that the scroll at
    /// the edge helps: with `down`, the button is down.
    fn scrolls_at_edge(&self, down: bool) -> bool {
        if self.sketch.is_some() || self.tool == Tool::Zoom {
            return false;
        }
        if self.drag.is_some() {
            return down && !matches!(self.drag, Some(DragOp::RulerZero { .. }));
        }
        !self.draw.points.is_empty() || (down && (self.draw.box_start.is_some() || !self.draw.freehand.is_empty()))
    }

    /// Scrolls the canvas when the pointer is at its edge while the user
    /// draws (P30 Milestone 2). Before the tools take the input.
    pub fn scroll_at_edge(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let (down, dt, now) = ui.input(|i| (i.pointer.primary_down(), i.stable_dt.min(0.05), i.time));
        let pos = if down {
            response.interact_pointer_pos()
        } else {
            response.hover_pos()
        };
        if self.drag.is_none() {
            self.beside.carrying.view = None;
        }
        // Over the other view, a drag is on its way to the other design.
        let pos = pos.filter(|p| self.beside.pair.is_none() || response.rect.contains(*p));
        let mut rect = response.rect;
        if self.settings.show_rulers {
            rect.min += Vec2::splat(RULER);
        }
        let speed = match pos {
            Some(p) if self.settings.canvas.edge_scroll && !self.touch_gesture && self.scrolls_at_edge(down) => {
                edge_speed(rect, p)
            }
            _ => Vec2::ZERO,
        };
        if speed == Vec2::ZERO {
            self.edge_since = None;
            return;
        }
        ui.ctx().request_repaint();
        let since = *self.edge_since.get_or_insert(now);
        if !down && now - since < EDGE_WAIT {
            return;
        }
        let by = speed * dt;
        // A drop in another design leaves this view as it was.
        if matches!(self.drag, Some(DragOp::Move { .. })) {
            self.beside.carrying.view.get_or_insert(self.view);
        }
        self.view.pan_by(by);
        // The boxes that select are in screen coordinates: their start
        // stays on the design.
        if let Some(DragOp::Marquee { start, .. } | DragOp::ReshapeBox { start, .. }) = &mut self.drag {
            *start += by;
        }
    }

    /// The input of the mouse wheel on a canvas: the factor of the zoom, and
    /// the scroll in screen points.
    pub fn wheel_input(&self, ui: &egui::Ui) -> (f64, Vec2) {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
        match self.settings.canvas.wheel {
            Wheel::Zoom if scroll.y != 0.0 => (f64::from(pinch) * (f64::from(scroll.y) * 0.0015).exp(), Vec2::ZERO),
            Wheel::Zoom => (f64::from(pinch), Vec2::ZERO),
            Wheel::Scroll => (f64::from(pinch), scroll),
        }
    }
}

/// The lines of the crosshair through the pointer, or through the point that
/// a click places now.
pub fn draw_crosshair(painter: &egui::Painter, rect: Rect, map: &ViewMap, st: &AppState, hover: Option<Pos2>) {
    let Some(hover) = hover.filter(|_| st.settings.canvas.crosshair) else {
        return;
    };
    let p = match st.draw.target {
        Some(t) if st.sketch.is_none() && st.tool.uses_points() => map.to_screen(t),
        _ => hover,
    };
    // A light line on a dark one shows on each background.
    for (width, color) in [
        (3.0, egui::Color32::from_black_alpha(70)),
        (1.0, egui::Color32::from_white_alpha(210)),
    ] {
        let s = Stroke::new(width, color);
        painter.line_segment([Pos2::new(rect.min.x, p.y), Pos2::new(rect.max.x, p.y)], s);
        painter.line_segment([Pos2::new(p.x, rect.min.y), Pos2::new(p.x, rect.max.y)], s);
    }
}

/// The square where the two rulers meet: a drag from it moves the zero.
pub fn ruler_corner(rect: Rect) -> Rect {
    Rect::from_min_size(rect.min, Vec2::splat(RULER))
}

/// The input of the corner of the rulers: a drag sets the zero, a double
/// click puts it back to the hoop center. `true` while the input is in use.
pub fn corner_input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState) -> bool {
    let rect = response.rect;
    let on_corner = |p: Pos2| st.settings.show_rulers && ruler_corner(rect).contains(p);
    if response.double_clicked() && response.interact_pointer_pos().is_some_and(on_corner) {
        st.set_ruler_zero(None);
        return true;
    }
    if response.clicked() && response.interact_pointer_pos().is_some_and(on_corner) {
        return true;
    }
    if response.drag_started_by(egui::PointerButton::Primary)
        && ui.input(|i| i.pointer.press_origin()).is_some_and(on_corner)
    {
        st.drag = Some(DragOp::RulerZero { at: None });
    }
    if !matches!(st.drag, Some(DragOp::RulerZero { .. })) {
        if response.hover_pos().is_some_and(on_corner) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        return false;
    }
    let map = ViewMap::new(rect, st.view, st.doc.design());
    // The place, with the snap to objects and guides (the grid itself goes
    // with the zero, so it does not hold it).
    let at = response
        .interact_pointer_pos()
        .filter(|p| rect.contains(*p) && !ruler_corner(rect).contains(*p))
        .map(|p| {
            let grid = std::mem::take(&mut st.settings.snap_grid);
            let q = st.snap(&map, map.to_design(p));
            st.settings.snap_grid = grid;
            st.doc.design().rotation_transform().apply(q)
        });
    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    if response.drag_stopped() {
        st.drag = None;
        if at.is_some() {
            st.set_ruler_zero(at);
        }
    } else {
        st.drag = Some(DragOp::RulerZero { at });
    }
    true
}

/// The lines through the place of the zero while a drag moves it.
pub fn draw_zero_drag(painter: &egui::Painter, rect: Rect, st: &AppState) {
    let Some(DragOp::RulerZero { at: Some(at) }) = &st.drag else {
        return;
    };
    let p = st.view.to_screen(rect, *at);
    let s = Stroke::new(1.0, st.settings.display.guides());
    painter.extend(egui::Shape::dashed_line(
        &[Pos2::new(rect.min.x, p.y), Pos2::new(rect.max.x, p.y)],
        s,
        5.0,
        3.0,
    ));
    painter.extend(egui::Shape::dashed_line(
        &[Pos2::new(p.x, rect.min.y), Pos2::new(p.x, rect.max.y)],
        s,
        5.0,
        3.0,
    ));
}

/// The checks of Design info whose warnings the user can switch off
/// (ADR 0312). An error (stitches outside the hoop field) has no switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    HoopMargin,
    Needles,
    ShortStitches,
    LongStitches,
    Density,
    BuildUp,
    NoStitches,
    LetterSize,
    MissingLetters,
    LooseLace,
    ManyTrims,
    Travel,
    LongJumps,
    ShortPieces,
    Locks,
    SameThread,
    CapOrder,
    /// A cut of the borer that leaves the hoop field (ADR 0334).
    BorerOut,
    /// Cut lines of the borer that are not in the file, and other objects
    /// that have the borer (ADR 0334).
    Borer,
    /// The frame stays at a stop: the file cannot move it out (ADR 0304).
    FrameStays,
    /// Functions at stitches and file settings that the file does not have
    /// (ADR 0282, 0333).
    FileLimits,
}

/// The kinds of the warnings that the user switched off.
pub type Quiet = BTreeSet<Check>;

impl Check {
    pub const ALL: [Check; 21] = [
        Check::HoopMargin,
        Check::Needles,
        Check::ShortStitches,
        Check::LongStitches,
        Check::Density,
        Check::BuildUp,
        Check::NoStitches,
        Check::LetterSize,
        Check::MissingLetters,
        Check::LooseLace,
        Check::ManyTrims,
        Check::Travel,
        Check::LongJumps,
        Check::ShortPieces,
        Check::Locks,
        Check::SameThread,
        Check::CapOrder,
        Check::BorerOut,
        Check::Borer,
        Check::FrameStays,
        Check::FileLimits,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Check::HoopMargin => tr("Stitches in the safety margin of the hoop"),
            Check::Needles => tr("More threads than needles"),
            Check::ShortStitches => tr("Stitches that are too short"),
            Check::LongStitches => tr("Stitches that are too long"),
            Check::Density => tr("Density that is too high"),
            Check::BuildUp => tr("Thread that builds up"),
            Check::NoStitches => tr("Objects with no stitches"),
            Check::LetterSize => tr("Letters that are too small or too large"),
            Check::MissingLetters => tr("Letters that the font does not have"),
            Check::LooseLace => tr("Loose parts of lace"),
            Check::ManyTrims => tr("Many trims in one object"),
            Check::Travel => tr("Travel that shows"),
            Check::LongJumps => tr("Long jumps with no trim"),
            Check::ShortPieces => tr("Pieces too short for the trimmer"),
            Check::Locks => tr("Starts and ends with no lock stitches"),
            Check::SameThread => tr("A color change to the same thread"),
            Check::CapOrder => tr("The sew order on a cap frame"),
            Check::BorerOut => tr("Cuts of the borer outside the hoop field"),
            Check::Borer => tr("Cut lines of a borer that are not right for the machine or the file"),
            Check::FrameStays => tr("A file that cannot move the frame out at a stop"),
            Check::FileLimits => tr("Functions, machine settings and rhinestones that a file does not have"),
        }
    }

    /// A fault that can break a needle or a thread, hit the hoop, or lose a
    /// part of the design. Its warning, when it is off, goes to the folded
    /// list "Switched off" of Design info and does not disappear.
    pub fn danger(self) -> bool {
        matches!(
            self,
            Check::HoopMargin
                | Check::Needles
                | Check::ShortStitches
                | Check::LongStitches
                | Check::Density
                | Check::BuildUp
                | Check::NoStitches
                | Check::MissingLetters
                | Check::LooseLace
                | Check::BorerOut
                | Check::Borer
        )
    }

    /// The kind of a note of a machine file.
    pub fn of_note(kind: emb_formats::NoteKind) -> Check {
        use emb_formats::NoteKind;
        match kind {
            NoteKind::Borer => Check::Borer,
            NoteKind::FrameOut => Check::FrameStays,
            NoteKind::Function | NoteKind::Setting | NoteKind::Stones => Check::FileLimits,
        }
    }

    /// `true`: the windows and the jobs that write files tell it. A danger is
    /// never silent there: they have no folded list (ADR 0312).
    pub fn told_with_files(self, off: &Quiet) -> bool {
        self.danger() || !off.contains(&self)
    }
}

/// The switches of the warnings, in the Options.
pub fn warnings_ui(ui: &mut egui::Ui, off: &mut Quiet) {
    let title = if off.is_empty() {
        tr("Warnings").to_string()
    } else {
        crate::i18n::fill("Warnings ({} switched off)", &[&off.len()])
    };
    egui::CollapsingHeader::new(title)
        .id_salt("warning_switches")
        .default_open(!off.is_empty())
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(tr(
                    "The warnings of Design Info, and the notes on the machine files. A warning with ⚠ is a danger for the machine or the design: when it is off, it goes to the folded list at the end of the warnings of Design Info. The windows and the jobs that write files always tell a danger.",
                )).weak())
                .wrap(),
            );
            for c in Check::ALL {
                let mut on = !off.contains(&c);
                let text = if c.danger() {
                    format!("{}  ⚠", c.label())
                } else {
                    c.label().to_string()
                };
                if ui.checkbox(&mut on, text).changed() {
                    if on {
                        off.remove(&c);
                    } else {
                        off.insert(c);
                    }
                }
            }
            if ui
                .add_enabled(!off.is_empty(), egui::Button::new(tr("Switch All On")))
                .clicked()
            {
                off.clear();
            }
        });
}

/// The snap directions with their names, for the Options and the menus.
pub fn snap_axes() -> [(SnapAxes, &'static str, &'static str); 3] {
    [
        (SnapAxes::Both, tr("X and Y"), tr("Points snap in both directions.")),
        (
            SnapAxes::X,
            tr("X only"),
            tr("Points snap across only: their height stays where the pointer is."),
        ),
        (
            SnapAxes::Y,
            tr("Y only"),
            tr("Points snap up and down only: their place across stays where the pointer is."),
        ),
    ]
}

/// The rows of the grid distances in the Options.
pub fn grid_rows(ui: &mut egui::Ui, s: &mut crate::workspace::Settings) {
    use crate::workspace::length_value;
    ui.label(tr("Grid spacing"));
    ui.horizontal(|ui| {
        length_value(ui, &mut s.grid_mm, s.units, 0.5, 100.0);
        let mut same = s.canvas.grid_y_mm.is_none();
        if ui
            .checkbox(&mut same, tr("Same in X and Y"))
            .on_hover_text(tr("Off: the grid lines have another distance up and down than across."))
            .changed()
        {
            s.canvas.grid_y_mm = (!same).then_some(s.grid_mm);
        }
    });
    ui.end_row();
    if let Some(mut y) = s.canvas.grid_y_mm {
        ui.label(tr("Grid spacing up and down"));
        length_value(ui, &mut y, s.units, 0.5, 100.0);
        s.canvas.grid_y_mm = Some(y);
        ui.end_row();
    }
    ui.label(tr("Snap in"));
    crate::kit::choice(ui, &mut s.canvas.snap_axes, &snap_axes());
    ui.end_row();
}

/// The rows of the pointer and the wheel in the Options.
pub fn mouse_rows(ui: &mut egui::Ui, s: &mut crate::workspace::Settings) {
    ui.label(tr("Mouse wheel"));
    crate::kit::choice(
        ui,
        &mut s.canvas.wheel,
        &[
            (
                Wheel::Zoom,
                tr("Zooms"),
                tr("The wheel zooms the canvas at the pointer."),
            ),
            (
                Wheel::Scroll,
                tr("Scrolls"),
                tr("The wheel moves the canvas up and down, with Shift to the sides. Ctrl and the wheel zoom."),
            ),
        ],
    );
    ui.end_row();
    ui.label(tr("Pointer"));
    ui.vertical(|ui| {
        ui.checkbox(&mut s.canvas.crosshair, tr("Crosshair over the canvas"))
            .on_hover_text(tr(
                "Two lines through the pointer, to line up a point with the rulers and with other objects.",
            ));
        ui.checkbox(&mut s.canvas.edge_scroll, tr("Scroll at the edge while drawing"))
            .on_hover_text(tr(
                "While you draw or drag, the canvas moves when the pointer is at its edge.",
            ));
    });
    ui.end_row();
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton};
    use emb_geom::Path;
    use emb_model::{Guide, ObjectKind, project};

    use super::*;
    use crate::test_util::{Harness, screen_rect};
    use crate::workspace::Settings;

    #[test]
    fn the_snap_in_one_direction_leaves_the_other() {
        let mut h = Harness::empty();
        let map = h.map();
        let c = h.st.doc.design().hoop.center;
        h.st.settings.snap_grid = true;
        h.st.settings.canvas.grid_y_mm = Some(4.0);
        let p = c + Point::new(12.0, 5.1);
        assert!(h.st.snap(&map, p).distance(c + Point::new(10.0, 4.0)) < 1e-9);
        h.st.settings.canvas.snap_axes = SnapAxes::X;
        assert!(h.st.snap(&map, p).distance(c + Point::new(10.0, 5.1)) < 1e-9);
        h.st.settings.canvas.snap_axes = SnapAxes::Y;
        assert!(h.st.snap(&map, p).distance(c + Point::new(12.0, 4.0)) < 1e-9);
        // The directions are the ones of the screen, also in a turned design.
        h.st.doc.edit("t", |d| d.rotation = d.rotation.turned_cw());
        let map = h.map();
        let rot = h.st.doc.design().rotation_transform();
        let back = rot.inverse().unwrap();
        let q = rot.apply(h.st.snap(&map, back.apply(p)));
        assert!(q.distance(c + Point::new(12.0, 4.0)) < 1e-9, "{q:?}");
        // A guide in the other direction does not hold the point.
        h.st.settings.snap_grid = false;
        h.st.doc.edit("t", |d| d.guides.push(Guide::new(true, c.x + 12.1)));
        let q = rot.apply(h.st.snap(&map, back.apply(p)));
        assert!(q.distance(p) < 1e-9);
    }

    #[test]
    fn a_line_on_a_slant_holds_the_point_in_one_direction() {
        let d = {
            let mut d = emb_model::Design::new("t");
            d.marks
                .push(emb_model::ConstructionMark::new(emb_model::MarkShape::Line {
                    through: Point::ZERO,
                    angle_deg: -45.0,
                }));
            d
        };
        let raw = Point::new(10.0, 10.5);
        let x = crate::guides::snap_line(&d, raw, 1.0, SnapAxes::X).unwrap();
        assert!(x.distance(Point::new(10.5, 10.5)) < 1e-9, "{x:?}");
        let y = crate::guides::snap_line(&d, raw, 1.0, SnapAxes::Y).unwrap();
        assert!(y.distance(Point::new(10.0, 10.0)) < 1e-9, "{y:?}");
    }

    /// The zero is only for the numbers on the screen: the stitches, the
    /// files, the sheet and a script (also of an agent) do not change with it.
    #[test]
    fn the_zero_changes_no_output() {
        let h = Harness::new();
        let plain = h.st.doc.design().clone();
        let mut moved = plain.clone();
        moved.ruler_zero = Some(Point::new(37.0, -21.0));
        let id = plain.objects()[0].id;
        let script = "let ids = selection(); move_objects(ids, 3.0, 4.0); print(ids.len());";
        let of = |d: &emb_model::Design| {
            let plan = emb_stitch::build_plan(d, &emb_stitch::PlanOptions::default(), &mut Default::default());
            let files: Vec<_> = ["dst", "pes", "vp3", "json"]
                .iter()
                .map(|e| emb_formats::write_machine(e, &plan.stitches, "a", "2026-12-27"))
                .collect();
            let sheet = crate::output::sheet_data(d, &plan.stitches, h.st.catalogs(), Vec::new());
            let out = emb_script::run(
                script,
                d,
                &[id],
                &Default::default(),
                None,
                &emb_script::Limits::default(),
            );
            let done = out.map(|o| (o.messages, o.design.object(id).and_then(|o| o.control_bbox())));
            (files, sheet, format!("{done:?}"))
        };
        let (a, b) = (of(&plain), of(&moved));
        assert!(a.0 == b.0 && a.1 == b.1 && a.2 == b.2, "{} {}", a.2, b.2);
        assert!(a.2.starts_with("Ok"), "{}", a.2);
    }

    /// The status bar tells the dangers that are off, also when it has other
    /// warnings.
    #[test]
    fn the_status_bar_tells_the_dangers_that_are_off() {
        let mut h = crate::test_util::Harness::empty();
        // Far out of the hoop, and too dense.
        h.st.doc.edit("t", |d| {
            let t = d.add_thread("a", emb_model::Rgb(1, 2, 3));
            for _ in 0..12 {
                d.add_object(
                    t,
                    emb_model::ObjectKind::Fill {
                        outer: emb_geom::Path::rect(emb_geom::BBox::new(
                            Point::new(200.0, 0.0),
                            Point::new(230.0, 30.0),
                        )),
                        holes: Vec::new(),
                        params: Default::default(),
                    },
                );
            }
        });
        h.frame(vec![]);
        let all = h.st.design_info().issues.clone();
        let off = all.iter().filter_map(|i| i.check).find(|c| {
            let mut quiet = Quiet::new();
            quiet.insert(*c);
            h.st.settings.quiet_checks = quiet;
            h.st.info_cache = None;
            let info = h.st.design_info();
            !info.quiet.is_empty() && !info.issues.is_empty()
        });
        assert!(off.is_some(), "{:?}", all.iter().map(|i| &i.text).collect::<Vec<_>>());
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut names = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(3000.0, 200.0))),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| h.st.status_bar(ui));
            out.textures_delta.clear();
            names = crate::test_util::reader_nodes(&out);
        }
        assert!(names.iter().any(|n| n.0.contains("switched off")), "{names:?}");
    }

    /// A drag from the corner of the rulers moves the zero: one undo step,
    /// the grid and the numbers follow, and the file keeps it.
    #[test]
    fn the_zero_of_the_rulers_moves() {
        let mut h = Harness::empty();
        let c = h.st.doc.design().hoop.center;
        let corner = screen_rect().min + Vec2::splat(RULER / 2.0);
        let to = h.screen(c + Point::new(20.0, 15.0));
        h.drag(PointerButton::Primary, corner, to, Modifiers::NONE);
        let zero = h.st.doc.design().ruler_zero.expect("the zero moved");
        assert!(zero.distance(c + Point::new(20.0, 15.0)) < 0.5, "{zero:?}");
        assert!(h.st.drag.is_none() && h.st.doc.design().guides.is_empty());
        h.st.settings.snap_grid = true;
        let q = h.st.snap(&h.map(), zero + Point::new(9.0, -11.0));
        assert!(q.distance(zero + Point::new(10.0, -10.0)) < 1e-9);
        let text = project::to_string(h.st.doc.design());
        assert_eq!(project::from_str(&text).unwrap().ruler_zero, Some(zero));
        // One undo step; a double click on the corner is the way back.
        h.st.doc.undo();
        assert_eq!(h.st.doc.design().ruler_zero, None);
        assert!(!project::to_string(h.st.doc.design()).contains("ruler_zero"));
        h.st.doc.redo();
        h.click(PointerButton::Primary, corner);
        h.click(PointerButton::Primary, corner);
        assert_eq!(h.st.doc.design().ruler_zero, None);
        // A wrong place in a file is refused.
        let mut d = h.st.doc.design().clone();
        d.ruler_zero = Some(Point::new(1e300, 0.0));
        assert!(project::out_of_range(&d, None).is_some());
    }

    #[test]
    fn the_canvas_scrolls_at_its_edge_while_drawing() {
        let mut h = Harness::empty();
        let edge = Pos2::new(screen_rect().max.x - 3.0, screen_rect().center().y);
        let wait = |h: &mut Harness| {
            for _ in 0..60 {
                h.frame(vec![Event::PointerMoved(edge)]);
            }
        };
        h.st.set_tool(Tool::Line);
        let c = h.screen(h.st.doc.design().hoop.center);
        h.click(PointerButton::Primary, c);
        let before = h.st.view.center;
        wait(&mut h);
        assert_eq!(h.st.view.center, before, "off is the standard");
        h.st.settings.canvas.edge_scroll = true;
        wait(&mut h);
        let after = h.st.view.center;
        assert!(
            after.x > before.x + 1.0 && (after.y - before.y).abs() < 1e-9,
            "{after:?}"
        );
        // With nothing in work, the canvas stays.
        h.st.set_tool(Tool::Select);
        wait(&mut h);
        assert_eq!(h.st.view.center, after);
    }

    #[test]
    fn the_wheel_zooms_or_scrolls() {
        let mut h = Harness::empty();
        let at = screen_rect().center();
        let wheel = |h: &mut Harness| {
            h.frame(vec![
                Event::PointerMoved(at),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, 60.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: Modifiers::NONE,
                },
            ]);
            for _ in 0..30 {
                h.frame(vec![]);
            }
        };
        let (zoom, center) = (h.st.view.zoom, h.st.view.center);
        wheel(&mut h);
        assert!(h.st.view.zoom > zoom * 1.01);
        h.st.settings.canvas.wheel = Wheel::Scroll;
        let (zoom, center2) = (h.st.view.zoom, h.st.view.center);
        assert!(center2.distance(center) < 1.0);
        wheel(&mut h);
        assert_eq!(h.st.view.zoom, zoom);
        assert!(h.st.view.center.y < center2.y - 1.0);
    }

    /// Settings with no new option write the file of before, and each option
    /// comes back.
    #[test]
    fn the_settings_file_has_only_changed_options() {
        let s = Settings::default();
        let text = serde_json::to_string(&s).unwrap();
        assert!(!text.contains("\"canvas\"") && !text.contains("quiet_checks"));
        let s = Settings {
            canvas: CanvasOptions {
                snap_axes: SnapAxes::Y,
                grid_y_mm: Some(2.5),
                crosshair: true,
                edge_scroll: true,
                wheel: Wheel::Scroll,
            },
            quiet_checks: Check::ALL.into(),
            ..Settings::default()
        };
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&text).unwrap(), s);
    }

    /// A warning that is off goes; a danger stays in the folded list, and an
    /// error has no switch.
    #[test]
    fn a_danger_that_is_off_stays_in_the_list() {
        let mut h = Harness::empty();
        h.st.doc.edit("t", |d| {
            let t = d.add_thread("Red", emb_model::Rgb(200, 20, 20));
            let c = d.hoop.center;
            let params = emb_model::FillParams {
                spacing_mm: 0.1,
                ..Default::default()
            };
            let outer = Path::rect(emb_geom::BBox::from_center_size(c, 10.0, 10.0));
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer,
                    holes: Vec::new(),
                    params,
                },
            );
        });
        let has = |v: &[crate::info::Issue], c: Check| v.iter().any(|i| i.check == Some(c));
        let info = h.st.design_info();
        assert!(has(&info.issues, Check::Density), "{:?}", info.issues);
        assert!(info.quiet.is_empty());
        let mut s = h.st.settings.clone();
        s.quiet_checks = Check::ALL.into();
        h.st.set_settings(s);
        let info = h.st.design_info();
        assert!(info.issues.is_empty(), "{:?}", info.issues);
        assert!(has(&info.quiet, Check::Density));
        assert!(info.quiet.iter().all(|i| i.check.is_some_and(Check::danger)));
        // Outside of the hoop: an error, always.
        h.st.doc.edit("t", |d| {
            let ids: Vec<_> = d.objects().iter().map(|o| o.id).collect();
            for id in ids {
                let t = emb_geom::Transform::translate(500.0, 0.0);
                let o = d.object_mut(id).unwrap();
                *o = o.transformed(&t);
            }
        });
        assert_eq!(h.st.design_info().errors(), 1);
    }
}
