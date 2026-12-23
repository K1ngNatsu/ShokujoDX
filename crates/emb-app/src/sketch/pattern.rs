//! The pattern window of sketch mode (ADR 0231). Rectangular Pattern and
//! Circular Pattern open a small window: its Geometry button picks the
//! curves to copy, its Center button (or the Direction buttons) the center
//! point (or the directions) on the canvas; the count, the angle and the
//! spacing change the preview at once. OK makes the pattern in one undo
//! step. With Associative on (the default), the copies stay tied to the
//! source and the sketch keeps the pattern, so Edit Pattern (the right-click
//! menu and the Properties panel) opens the window again with its settings.

use super::*;
use emb_sketch::{PatternSpec, SketchPattern};

/// What a click on the canvas picks while the pattern window is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternPick {
    /// The curves to copy (a click adds a curve, or takes it away).
    Geometry,
    /// The center of a circular pattern.
    Center,
    /// The direction `i` of a rectangular pattern, from a line.
    Direction(usize),
}

/// The center of a circular pattern.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PatternCenter {
    /// A point of the sketch.
    Point(PointId),
    /// A place: the pattern adds a center point there.
    At(Point),
}

/// The settings of the pattern window.
#[derive(Debug, Clone, PartialEq)]
pub struct PatternUi {
    pub circular: bool,
    /// The curves to copy.
    pub geometry: Vec<CurveId>,
    pub center: Option<PatternCenter>,
    /// What the next click on the canvas picks.
    pub pick: Option<PatternPick>,
    pub count: u32,
    /// Degrees, counterclockwise on the screen (with `flip`: clockwise).
    pub angle_deg: f64,
    pub fitted: bool,
    pub flip: bool,
    pub counts: [u32; 2],
    pub spacing_mm: [f64; 2],
    /// The directions, degrees on the screen: 0 to the right, 90 up.
    pub dir_deg: [f64; 2],
    pub flips: [bool; 2],
    pub rect_fitted: bool,
    /// Associative: the copies stay tied to the source.
    pub keep: bool,
    /// The pattern of the sketch that the window changes (Edit Pattern),
    /// as it was when the window opened. It is found again by its
    /// contents, not by its place in the list: a Delete Pattern or an Undo
    /// while the window is open changes the list (the audit of
    /// 2026-12-15). If it is not there any more, the window makes a new
    /// pattern.
    pub editing: Option<SketchPattern>,
    /// Why there is no preview, or why the last OK was refused.
    pub error: Option<String>,
}

impl PatternUi {
    /// A new window for the curves `geometry`, with the last values of
    /// the edit tools.
    pub fn new(circular: bool, geometry: Vec<CurveId>, v: &EditValues) -> PatternUi {
        let pick = if geometry.is_empty() {
            Some(PatternPick::Geometry)
        } else if circular {
            Some(PatternPick::Center)
        } else {
            None
        };
        PatternUi {
            circular,
            geometry,
            center: None,
            pick,
            count: v.count.clamp(2, 400),
            angle_deg: v.angle_deg.clamp(1.0, 360.0),
            fitted: true,
            flip: false,
            counts: [v.cols.max(1), v.rows.max(1)],
            spacing_mm: [v.dx_mm.abs(), v.dy_mm.abs()],
            dir_deg: [0.0, 270.0],
            flips: [v.dx_mm < 0.0, v.dy_mm < 0.0],
            rect_fitted: false,
            keep: true,
            editing: None,
            error: None,
        }
    }

    /// The window for pattern `index` of `s`.
    pub fn of_pattern(s: &Sketch, index: usize, v: &EditValues) -> Option<PatternUi> {
        let p: &SketchPattern = s.patterns.get(index)?;
        let mut ui = PatternUi::new(matches!(p.spec, PatternSpec::Circular { .. }), p.source.clone(), v);
        ui.pick = None;
        ui.editing = Some(p.clone());
        match p.spec {
            PatternSpec::Circular {
                center,
                count,
                angle_deg,
                fitted,
            } => {
                // The sketch turns from x toward y, and its y goes down.
                ui.center = Some(PatternCenter::Point(center));
                ui.count = count;
                ui.angle_deg = angle_deg.abs();
                ui.flip = angle_deg > 0.0;
                ui.fitted = fitted;
            }
            PatternSpec::Rectangular {
                count,
                spacing_mm,
                dir_deg,
                fitted,
            } => {
                ui.counts = count;
                ui.spacing_mm = spacing_mm.map(f64::abs);
                ui.dir_deg = [0, 1].map(|i| {
                    let d = if spacing_mm[i] < 0.0 {
                        180.0 - dir_deg[i]
                    } else {
                        -dir_deg[i]
                    };
                    d.rem_euclid(360.0)
                });
                ui.flips = [false, false];
                ui.rect_fitted = fitted;
            }
        }
        Some(ui)
    }

    /// The settings of the pattern in sketch coordinates, with the center
    /// point `center`.
    pub fn spec(&self, center: Option<PointId>) -> Option<PatternSpec> {
        if self.circular {
            let a = if self.flip { -self.angle_deg } else { self.angle_deg };
            Some(PatternSpec::Circular {
                center: center?,
                count: self.count,
                angle_deg: -a,
                fitted: self.fitted,
            })
        } else {
            let dir = [0, 1].map(|i| -(self.dir_deg[i] + if self.flips[i] { 180.0 } else { 0.0 }));
            Some(PatternSpec::Rectangular {
                count: self.counts,
                spacing_mm: self.spacing_mm,
                dir_deg: dir,
                fitted: self.rect_fitted,
            })
        }
    }
}

/// The place in the list of `sk` of the pattern that window `ui` changes.
fn editing_index(sk: &Sketch, ui: &PatternUi) -> Option<usize> {
    let kept = ui.editing.as_ref()?;
    sk.patterns.iter().position(|p| p == kept)
}

/// The pattern of the window made in `sk`: the center point first (a new
/// one at a place), then the copies; with `editing`, the old copies go
/// first. Returns the new curves.
fn make_in(sk: &mut Sketch, ui: &PatternUi) -> Result<Vec<CurveId>, EditError> {
    if ui.geometry.is_empty() {
        return Err(EditError::Refused("Select the curves to copy."));
    }
    let center = match ui.center {
        Some(PatternCenter::Point(p)) => sk.point(p).map(|_| p),
        Some(PatternCenter::At(at)) => {
            let p = sk.add_point(at);
            if let Some(q) = sk.points.iter_mut().find(|q| q.id == p) {
                q.center = true;
            }
            Some(p)
        }
        None => None,
    };
    let spec = ui
        .spec(center)
        .ok_or(EditError::Refused("A circular pattern needs its center point."))?;
    match editing_index(sk, ui) {
        // The same source, still tied: the pattern changes in its place.
        Some(i) if ui.keep && sk.patterns.get(i).is_some_and(|p| p.source == ui.geometry) => sk.edit_pattern(i, spec),
        Some(i) => {
            sk.remove_pattern(i);
            sk.add_pattern(&ui.geometry, spec, ui.keep)
        }
        None => sk.add_pattern(&ui.geometry, spec, ui.keep),
    }
}

impl AppState {
    /// Opens the pattern window for the selected curves (Rectangular
    /// Pattern and Circular Pattern).
    pub(super) fn open_pattern(&mut self, circular: bool, curves: Vec<CurveId>) {
        let Some(e) = &mut self.sketch else { return };
        e.tool = if circular {
            SketchTool::CircularPattern
        } else {
            SketchTool::RectPattern
        };
        e.selection = curves.iter().map(|c| Pick::Curve(*c)).collect();
        e.pattern = Some(PatternUi::new(circular, curves, &e.values));
    }

    /// Edit Pattern: the window with the settings of pattern `index`.
    pub fn edit_sketch_pattern(&mut self, index: usize) {
        let Some(s) = self.sketch_obj().map(|o| o.sketch().clone()) else {
            return;
        };
        let Some(e) = &mut self.sketch else { return };
        let Some(ui) = PatternUi::of_pattern(&s, index, &e.values) else {
            return;
        };
        e.clicks.clear();
        e.picks.clear();
        e.tool = if ui.circular {
            SketchTool::CircularPattern
        } else {
            SketchTool::RectPattern
        };
        e.selection = ui.geometry.iter().map(|c| Pick::Curve(*c)).collect();
        e.pattern = Some(ui);
    }

    /// Delete Pattern: the copies of pattern `index` go (one undo step);
    /// the source stays.
    pub fn delete_sketch_pattern(&mut self, index: usize) {
        let r = self.try_edit_sketch(tr("Delete Pattern"), |sk| {
            if sk.remove_pattern(index) {
                Ok(())
            } else {
                Err(EditError::Refused("The sketch has no such pattern."))
            }
        });
        self.edit_done(r.map(|r| r.map(|_| tr("The copies of the pattern are deleted.").to_string())));
    }

    /// Closes the pattern window (Cancel); the tool goes back to Select.
    pub(super) fn close_pattern(&mut self) {
        if let Some(e) = &mut self.sketch {
            e.pattern = None;
            e.tool = SketchTool::Select;
            e.selection.clear();
        }
    }

    /// OK or Apply of the pattern window: makes the pattern (one undo
    /// step). Returns true if it is made.
    pub(super) fn apply_pattern(&mut self) -> bool {
        let Some(ui) = self.sketch.as_ref().and_then(|e| e.pattern.clone()) else {
            return false;
        };
        let label = if ui.circular {
            tr("Circular Pattern")
        } else {
            tr("Rectangular Pattern")
        };
        let r = self.try_edit_sketch(label, |sk| make_in(sk, &ui));
        let made = matches!(r, Some(Ok(_)));
        let error = match &r {
            Some(Err(e)) => Some(edit_message(e)),
            None => Some(self.message.clone()),
            Some(Ok(_)) => None,
        };
        if let Some(Ok(curves)) = &r {
            self.message = fill("Pattern: {} new curves.", &[&curves.len()]);
        }
        if let Some(e) = &mut self.sketch {
            // The next pattern starts with these values.
            e.values.count = ui.count;
            e.values.angle_deg = ui.angle_deg;
            e.values.cols = ui.counts[0];
            e.values.rows = ui.counts[1];
            e.values.dx_mm = ui.spacing_mm[0];
            e.values.dy_mm = ui.spacing_mm[1];
            if let Some(p) = &mut e.pattern {
                p.error = error;
            }
        }
        made
    }

    /// A click on the canvas while the pattern window is open, at screen
    /// position `pos`.
    pub(super) fn pattern_click(&mut self, map: &ViewMap, pos: Pos2) {
        let Some(obj) = self.sketch_obj().cloned() else { return };
        let s = obj.sketch();
        let Some(ui) = self.sketch.as_ref().and_then(|e| e.pattern.clone()) else {
            return;
        };
        let at = obj.to_sketch(map.to_design(pos));
        let tol = pick_mm(self, map);
        let under = pick_at(self, map, pos);
        let mut ui = ui;
        match ui.pick {
            Some(PatternPick::Center) => {
                // A point that the click snaps to is the center (not a new
                // point at its place, which does not move with it).
                let snapped = || {
                    let snap = infer::snap(s, at, tol, &[]);
                    match snap.point {
                        Some(p) => PatternCenter::Point(p),
                        None => PatternCenter::At(snap.at),
                    }
                };
                let center = match under {
                    Some(Pick::Point(p)) => PatternCenter::Point(p),
                    Some(Pick::Curve(c)) => match s.curve(c).map(|c| c.geometry) {
                        Some(Geometry::Circle { center, .. } | Geometry::Arc { center, .. }) => {
                            PatternCenter::Point(center)
                        }
                        _ => snapped(),
                    },
                    _ => snapped(),
                };
                ui.center = Some(center);
                ui.pick = ui.geometry.is_empty().then_some(PatternPick::Geometry);
            }
            Some(PatternPick::Direction(i)) => {
                let Some(Pick::Curve(c)) = under else {
                    self.message = tr("Click a line for the direction.").into();
                    return;
                };
                let Some(Geometry::Line { a, b }) = s.curve(c).map(|c| c.geometry) else {
                    self.message = tr("Click a line for the direction.").into();
                    return;
                };
                let (Some(pa), Some(pb)) = (s.point(a), s.point(b)) else {
                    return;
                };
                // The sketch y goes down; the angle of the window goes up.
                let d = pb - pa;
                if d.length() < 1e-9 {
                    self.message = tr("A line has no length.").into();
                    return;
                }
                ui.dir_deg[i] = (-math::atan2(d.y, d.x).to_degrees()).rem_euclid(360.0);
                ui.flips[i] = false;
                ui.pick = None;
            }
            Some(PatternPick::Geometry) | None => {
                let Some(Pick::Curve(c)) = under else { return };
                if let Some(k) = ui.geometry.iter().position(|x| *x == c) {
                    ui.geometry.remove(k);
                } else {
                    ui.geometry.push(c);
                }
                if ui.circular && ui.center.is_none() && ui.pick.is_none() {
                    ui.pick = Some(PatternPick::Center);
                }
            }
        }
        if let Some(e) = &mut self.sketch {
            e.selection = ui.geometry.iter().map(|c| Pick::Curve(*c)).collect();
            ui.error = None;
            e.pattern = Some(ui);
        }
    }

    /// The text of the message line while the pattern window is open.
    pub(super) fn pattern_prompt(&self) -> &'static str {
        match self
            .sketch
            .as_ref()
            .and_then(|e| e.pattern.as_ref())
            .and_then(|p| p.pick)
        {
            Some(PatternPick::Geometry) => tr("Click the curves to copy (a second click takes one away)."),
            Some(PatternPick::Center) => tr("Click the center point of the pattern (a point, a circle, or a place)."),
            Some(PatternPick::Direction(_)) => tr("Click a line for the direction."),
            None => tr("Set the count and the angle or spacing, then click OK."),
        }
    }
}

/// The pattern window for the pictures of the windows: the curves
/// `curves`, a circular pattern round the origin of the sketch.
#[cfg(test)]
pub fn open_pattern_for_pictures(st: &mut AppState, circular: bool, curves: Vec<CurveId>) {
    let origin = st.sketch_obj().and_then(|o| o.sketch().origin);
    st.open_pattern(circular, curves);
    if let Some(p) = st.sketch.as_mut().and_then(|e| e.pattern.as_mut()) {
        p.center = origin.map(PatternCenter::Point);
        p.pick = None;
        p.count = 6;
        p.counts = [3, 2];
        p.spacing_mm = [25.0, 20.0];
    }
}

/// The preview of a pattern: the sketch with it, the new curves and the
/// copies that go.
type Preview = (Sketch, Vec<CurveId>, Vec<CurveId>);

thread_local! {
    /// The last preview, for its sketch and window: the window and the
    /// canvas ask for it in each frame, and a large pattern takes long to
    /// make (the audit of 2026-12-15).
    static PREVIEW: std::cell::RefCell<Option<(Sketch, PatternUi, Option<Preview>)>> =
        const { std::cell::RefCell::new(None) };
}

/// The curves that the open pattern window adds, as they are in a copy of
/// the sketch, and the copies that it takes away (Edit Pattern).
pub(super) fn pattern_preview(s: &Sketch, ui: &PatternUi) -> Option<Preview> {
    PREVIEW.with_borrow_mut(|cache| {
        if let Some((cs, cu, out)) = cache.as_ref()
            && cs == s
            && cu == ui
        {
            return out.clone();
        }
        let mut g = s.clone();
        let out = make_in(&mut g, ui).ok().map(|made| {
            let gone: Vec<CurveId> = editing_index(s, ui)
                .and_then(|i| s.patterns.get(i))
                .map(|p| p.copies.iter().flatten().copied().collect())
                .unwrap_or_default();
            (g, made, gone)
        });
        *cache = Some((s.clone(), ui.clone(), out.clone()));
        out
    })
}

/// The copies that the open Edit Pattern window takes away: the canvas
/// draws them faint.
pub(super) fn pattern_going(st: &AppState, s: &Sketch) -> Vec<CurveId> {
    st.sketch
        .as_ref()
        .and_then(|e| e.pattern.as_ref())
        .filter(|p| p.editing.is_some())
        .and_then(|p| pattern_preview(s, p))
        .map(|(_, _, gone)| gone)
        .unwrap_or_default()
}

/// The color of the copies in the preview of a pattern.
pub(super) fn preview_color(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(200, 130, 255)
    } else {
        Color32::from_rgb(150, 60, 220)
    }
}

/// The pattern window (ADR 0231).
pub(super) fn pattern_window(ctx: &egui::Context, st: &mut AppState) {
    let Some(mut ui_state) = st.sketch.as_ref().and_then(|e| e.pattern.clone()) else {
        return;
    };
    let Some(s) = st.sketch_obj().map(|o| o.sketch().clone()) else {
        return;
    };
    let units = st.settings.units;
    let max = emb_sketch::MAX_MM;
    let title = if ui_state.circular {
        tr("Circular Pattern")
    } else {
        tr("Rectangular Pattern")
    };
    let id = egui::Id::new("Sketch Pattern");
    let mut open = true;
    let mut action: Option<bool> = None;
    let mut cancel = false;
    let preview = pattern_preview(&s, &ui_state);
    crate::dock::docked(crate::kit::Window::new(title).id(id), ctx, id, st.canvas_rect)
        .open(&mut open)
        .resizable(false)
        .show(ctx, |ui| {
            let u = &mut ui_state;
            // A button that picks on the canvas: framed also when it is off.
            let pick_button = |ui: &mut egui::Ui, on: bool, text: &str, tip: &str| {
                let text = format!("{} {text}", egui_phosphor::regular::CURSOR_CLICK);
                ui.add(egui::Button::new(text).selected(on)).on_hover_text(tip).clicked()
            };
            ui.horizontal(|ui| {
                if pick_button(
                    ui,
                    u.pick == Some(PatternPick::Geometry),
                    tr("Geometry"),
                    tr("Click the curves to copy on the canvas."),
                ) {
                    u.pick = Some(PatternPick::Geometry);
                }
                ui.label(fill("{} curves", &[&u.geometry.len()]));
            });
            if u.circular {
                ui.horizontal(|ui| {
                    if pick_button(
                        ui,
                        u.pick == Some(PatternPick::Center),
                        tr("Center"),
                        tr("Click the center point of the pattern: a point, a circle or an arc, or a place."),
                    ) {
                        u.pick = Some(PatternPick::Center);
                    }
                    ui.label(match u.center {
                        Some(PatternCenter::Point(p)) if s.is_origin(p) => tr("The origin").to_string(),
                        Some(_) => tr("Set").to_string(),
                        None => tr("Not set").to_string(),
                    });
                });
                ui.separator();
                egui::Grid::new("sketch_pattern_circular").num_columns(2).show(ui, |ui| {
                    ui.label(tr("Count"));
                    ui.add(crate::workspace::drag(&mut u.count).range(2..=400))
                        .on_hover_text(tr("The number of places, the source too."));
                    ui.end_row();
                    ui.label(tr("Angle"));
                    ui.add(crate::workspace::drag(&mut u.angle_deg).range(1.0..=360.0).suffix("°"))
                        .on_hover_text(tr(
                            "Fitted: from the first place to the last (360°: all round). Else: between two places next to each other.",
                        ));
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut u.fitted, tr("Fitted"));
                    ui.checkbox(&mut u.flip, tr("Flip"))
                        .on_hover_text(tr("Clockwise, not counterclockwise."));
                });
            } else {
                ui.separator();
                egui::Grid::new("sketch_pattern_rect").num_columns(3).show(ui, |ui| {
                    ui.label("");
                    ui.strong(tr("Direction 1"));
                    ui.strong(tr("Direction 2"));
                    ui.end_row();
                    ui.label(tr("Count"));
                    for count in &mut u.counts {
                        ui.add(crate::workspace::drag(count).range(1..=400));
                    }
                    ui.end_row();
                    ui.label(tr("Spacing"));
                    for spacing in &mut u.spacing_mm {
                        crate::workspace::length_value(ui, spacing, units, 0.0, max);
                    }
                    ui.end_row();
                    ui.label(tr("Angle"));
                    for dir in &mut u.dir_deg {
                        ui.add(crate::workspace::drag(dir).range(0.0..=360.0).suffix("°"))
                            .on_hover_text(tr("0°: to the right, 90°: up."));
                    }
                    ui.end_row();
                    ui.label("");
                    for i in 0..2 {
                        ui.horizontal(|ui| {
                            if pick_button(
                                ui,
                                u.pick == Some(PatternPick::Direction(i)),
                                tr("Line"),
                                tr("Click a line: the direction goes along it."),
                            ) {
                                u.pick = Some(PatternPick::Direction(i));
                            }
                            ui.checkbox(&mut u.flips[i], tr("Flip"));
                        });
                    }
                    ui.end_row();
                });
                ui.checkbox(&mut u.rect_fitted, tr("Fitted"))
                    .on_hover_text(tr("The spacing is from the first place to the last."));
            }
            ui.separator();
            ui.checkbox(&mut u.keep, tr("Associative")).on_hover_text(tr(
                "The copies follow the source and keep their place; Edit Pattern changes the count and the angle later. Off: free copies.",
            ));
            if preview.is_none() && !u.geometry.is_empty() && (!u.circular || u.center.is_some()) {
                ui.colored_label(ui.visuals().warn_fg_color, tr("These values make no pattern."));
            }
            if let Some(err) = &u.error {
                ui.colored_label(ui.visuals().warn_fg_color, err);
            }
            ui.horizontal(|ui| {
                if crate::kit::main_button(ui, true, tr("Make Pattern")).clicked() {
                    action = Some(true);
                }
                if ui
                    .button(tr("Apply"))
                    .on_hover_text(tr("Make the pattern and keep the window open for the next one."))
                    .clicked()
                {
                    action = Some(false);
                }
                if crate::kit::button(ui, tr("Cancel")).clicked() {
                    cancel = true;
                }
            });
        });
    // The changes of the window (not the clicks on the canvas, which
    // `pattern_click` takes).
    if let Some(e) = &mut st.sketch
        && let Some(p) = &mut e.pattern
    {
        if ui_state != *p {
            ui_state.error = None;
        }
        let geometry = std::mem::take(&mut p.geometry);
        *p = PatternUi { geometry, ..ui_state };
    }
    if !open || cancel {
        st.close_pattern();
        return;
    }
    match action {
        Some(true) => {
            if st.apply_pattern() {
                st.close_pattern();
            }
        }
        Some(false) => {
            if st.apply_pattern()
                && let Some(e) = &mut st.sketch
                && let Some(p) = &mut e.pattern
            {
                // A new pattern: new curves, the same settings.
                p.geometry.clear();
                p.editing = None;
                p.pick = Some(PatternPick::Geometry);
                e.selection.clear();
            }
        }
        None => {}
    }
}

/// Draws the preview of the pattern window: the copies in their own color.
pub(super) fn draw_pattern_preview(
    painter: &egui::Painter,
    map: &ViewMap,
    ui: &egui::Ui,
    st: &AppState,
    obj: &SketchObject,
) {
    let Some(p) = st.sketch.as_ref().and_then(|e| e.pattern.as_ref()) else {
        return;
    };
    let color = preview_color(ui.visuals().dark_mode);
    let t = obj.placement();
    if let Some(PatternCenter::At(at)) = p.center {
        painter.circle_stroke(map.to_screen(obj.to_design(at)), 5.0, Stroke::new(1.6, color));
    }
    let Some((g, made, _)) = pattern_preview(obj.sketch(), p) else {
        return;
    };
    for c in &made {
        if let Some(path) = g.curve_path(*c) {
            let construction = g.curve(*c).is_some_and(|c| c.construction);
            draw_path(
                painter,
                map,
                &path.transformed(&t),
                Stroke::new(2.0, color),
                construction,
            );
        }
    }
    // The center of a circular pattern: the point of the window (not the
    // last pattern of the list, which is another pattern for Edit
    // Pattern).
    let center = match p.center {
        Some(PatternCenter::Point(id)) if p.circular => g.point(id),
        Some(PatternCenter::At(at)) if p.circular => Some(at),
        _ => None,
    };
    if let Some(at) = center {
        let pos = map.to_screen(obj.to_design(at));
        let k = 6.0;
        let s = Stroke::new(1.4, color);
        painter.line_segment([pos + Vec2::new(-k, -k), pos + Vec2::new(k, k)], s);
        painter.line_segment([pos + Vec2::new(-k, k), pos + Vec2::new(k, -k)], s);
    }
}
