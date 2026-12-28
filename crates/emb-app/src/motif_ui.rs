//! More settings of motif fills and motif runs, and the tool that places one
//! motif (P31 Milestone 4, ADR 0323).

use eframe::egui::{self, Color32, CursorIcon, Stroke};
use emb_geom::{Path, Point, math};
use emb_model::{FillPattern, Motif, MotifRun, ObjectId, ObjectKind, RunningParams, Warp, WarpKind};

use crate::app::AppState;
use crate::i18n::tr;
use crate::item_pictures;
use crate::manipulate::ViewMap;
use crate::stitch_control::{Fields, folded, keep, length_field};

/// The motif that the tool places, and its size.
#[derive(Debug, Clone)]
pub struct PlaceMotif {
    motif: Motif,
    length_mm: f64,
    turn_deg: f64,
}

impl Default for PlaceMotif {
    fn default() -> Self {
        PlaceMotif {
            motif: Motif::default(),
            length_mm: 10.0,
            turn_deg: 0.0,
        }
    }
}

/// The lengths of one motif, mm.
const LENGTHS: std::ops::RangeInclusive<f64> = 1.0..=200.0;

impl PlaceMotif {
    /// The needle points of the motif from `a` to `b`, at its own form.
    fn points(&self, a: Point, b: Point) -> Vec<Point> {
        let high = self.motif.height() * a.distance(b);
        emb_stitch::motifs::place(&self.motif, a, b, high, f64::MAX)
    }

    /// The ends of a motif with its middle at `p`.
    fn ends_at(&self, p: Point) -> (Point, Point) {
        let (s, c) = math::sin_cos_deg(self.turn_deg);
        let half = Point::new(c, s) * (self.length_mm / 2.0);
        (p - half, p + half)
    }

    /// The ends for a pointer at `p`: a drag goes from the start `from` of the
    /// motif to its end.
    fn ends(&self, from: Option<Point>, p: Point) -> (Point, Point) {
        match from {
            Some(a) if a.distance(p) >= *LENGTHS.start() => (a, p),
            _ => self.ends_at(p),
        }
    }
}

impl AppState {
    /// Starts the tool with the motif `m`.
    pub fn place_motif(&mut self, m: &Motif) {
        self.motifs_window.place.motif = m.clone();
        self.set_tool(crate::draw::Tool::PlaceMotif);
    }

    /// Adds one motif from `a` to `b`: a line with the stitches of the motif.
    fn add_motif(&mut self, a: Point, b: Point) {
        let pts = self.motifs_window.place.points(a, b);
        let Some((first, rest)) = pts.split_first() else { return };
        if rest.is_empty() {
            return;
        }
        let path = rest.iter().fold(Path::new().move_to(*first), |p, q| p.line_to(*q));
        // The motif sews one time as it is drawn: from the settings of the
        // lines it has only the stitches.
        let now = self.doc.design().current.running.clone();
        let params = RunningParams {
            stitch_length_mm: now.stitch_length_mm,
            curve_gap_mm: now.curve_gap_mm,
            hand_mm: now.hand_mm,
            hand_look: now.hand_look,
            ..Default::default()
        };
        self.add_drawn(ObjectKind::Running { path, params });
    }
}

/// The input of the tool: a click places the motif with its middle there, a
/// drag from its start to its end.
pub fn tool_input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState, map: &ViewMap) {
    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        st.draw.motif_from = Some(st.snap(map, map.to_design(origin)));
    }
    let stopped = response.drag_stopped_by(egui::PointerButton::Primary);
    let pos = if stopped {
        ui.input(|i| i.pointer.latest_pos())
    } else {
        response.interact_pointer_pos()
    };
    // A drag that Escape or a second finger ended places nothing.
    let dragged = stopped && st.draw.motif_from.is_some();
    if (dragged || response.clicked())
        && let Some(pos) = pos
    {
        let from = st.draw.motif_from.take();
        let (a, b) = (st.motifs_window.place).ends(from, st.snap(map, map.to_design(pos)));
        st.add_motif(a, b);
    }
}

/// Draws the motif at the pointer.
pub fn draw_overlay(painter: &egui::Painter, ui: &egui::Ui, st: &AppState, map: &ViewMap, color: Color32) {
    let Some(p) = ui.input(|i| i.pointer.hover_pos()).filter(|p| map.rect.contains(*p)) else {
        return;
    };
    let place = &st.motifs_window.place;
    let (a, b) = place.ends(st.draw.motif_from, st.snap(map, map.to_design(p)));
    let line = place.points(a, b).into_iter().map(|q| map.to_screen(q)).collect();
    painter.add(egui::Shape::line(line, Stroke::new(1.5, color)));
}

/// The fields of the tool in the property bar.
pub fn bar(ui: &mut egui::Ui, place: &mut PlaceMotif) {
    ui.label(tr("Motif"));
    if let Some(m) = combo(ui, "place_motif", tr(&place.motif.name), None) {
        place.motif = m;
    }
    ui.label(tr("Length"));
    let mut f = Fields::default();
    length_field(ui, &mut f, &mut place.length_mm, LENGTHS, "");
    ui.label(tr("Turn"));
    ui.add(
        crate::workspace::drag(&mut place.turn_deg)
            .range(-180.0..=180.0)
            .suffix("°"),
    );
}

/// A list of all motifs with pictures. `none`: the text of a first line that
/// chooses no motif, and what that click does.
fn combo(ui: &mut egui::Ui, salt: &str, shown: &str, none: Option<(&str, &mut bool)>) -> Option<Motif> {
    let mut pick = None;
    egui::ComboBox::from_id_salt(salt)
        .selected_text(shown)
        .height(360.0)
        .show_ui(ui, |ui| {
            if let Some((text, clicked)) = none {
                *clicked = ui.selectable_label(false, text).clicked();
            }
            let all = crate::motifs::cached(ui.ctx());
            egui::Grid::new((salt, "grid")).spacing([6.0, 6.0]).show(ui, |ui| {
                for (i, (m, _)) in all.iter().enumerate() {
                    let r = item_pictures::cell(ui, false, &m.name, |painter, rect, ink| {
                        item_pictures::motif(painter, rect, m, ink)
                    });
                    if r.clicked() {
                        pick = Some(m.clone());
                    }
                    if (i + 1) % item_pictures::columns(ui) == 0 {
                        ui.end_row();
                    }
                }
            });
        });
    pick
}

/// Changes the `more` settings of a motif fill.
fn change(st: &mut AppState, id: ObjectId, label: &str, f: impl FnOnce(&mut FillPattern)) {
    st.doc.edit(label.to_string(), |d| {
        if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
            f(&mut params.pattern);
        }
    });
}

/// The motif of the return rows, the fit to the shape and the warp of a
/// motif fill.
pub fn fill_section(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, pattern: &FillPattern) {
    let FillPattern::Motif { globe, more, .. } = pattern else {
        return;
    };
    let mut same = false;
    let mut second = None;
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Return rows"))
            .on_hover_text(tr("The motif of each second row. The rows go forward and back."));
        let shown = more.second.as_ref().map_or(tr("The same motif"), |m| tr(&m.name));
        second = combo(ui, "second_motif", shown, Some((tr("The same motif"), &mut same)));
    });
    if same || second.is_some() {
        change(st, id, tr("Change Return Rows"), |p| {
            if let FillPattern::Motif { more, .. } = p {
                more.second = second;
            }
        });
    }
    let (mut fit, mut whole) = (more.fit, more.whole);
    crate::kit::row(ui, |ui| {
        let f = ui.checkbox(&mut fit, tr("Fit the shape")).on_hover_text(tr(
            "The motifs and the rows get a little larger or smaller, so that whole ones go from side to side.",
        ));
        let w = ui
            .checkbox(&mut whole, tr("Whole motifs only"))
            .on_hover_text(tr("A motif that the edge of the shape would cut does not sew."));
        if f.changed() || w.changed() {
            change(st, id, tr("Change Motif Fit"), |p| {
                if let FillPattern::Motif { more, .. } = p {
                    more.fit = fit;
                    more.whole = whole;
                }
            });
        }
    });
    let warp = more.warp.or(globe.then(|| Warp::new(WarpKind::Globe)));
    let mut new = warp;
    let mut f = Fields::default();
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("3D warp"))
            .on_hover_text(tr("Bends the rows. Pattern Layout moves the middle of the warp."));
        let name = |w: Option<WarpKind>| match w {
            None => tr("Flat"),
            Some(WarpKind::Globe) => tr("Globe"),
            Some(WarpKind::Perspective) => tr("Perspective"),
        };
        egui::ComboBox::from_id_salt("motif_warp")
            .selected_text(name(warp.map(|w| w.kind)))
            .show_ui(ui, |ui| {
                for kind in [None, Some(WarpKind::Globe), Some(WarpKind::Perspective)] {
                    let on = warp.map(|w| w.kind) == kind;
                    if ui.selectable_label(on, name(kind)).clicked() && !on {
                        new = kind.map(Warp::new);
                        f.changed = true;
                        f.done = true;
                    }
                }
            });
        if let Some(w) = &mut new {
            f.number(
                &ui.add(
                    crate::workspace::drag(&mut w.percent)
                        .range(Warp::range(w.kind))
                        .clamp_existing_to_range(false)
                        .max_decimals(0)
                        .suffix(" %"),
                ),
            );
        }
    });
    if let Some(w) = &mut new
        && w.kind == WarpKind::Perspective
        && ui
            .checkbox(&mut w.flip, tr("Other side"))
            .on_hover_text(tr("The small motifs are at the last row, not at the first."))
            .changed()
    {
        f.changed = true;
        f.done = true;
    }
    keep(st, id, tr("Change 3D warp"), "motif-warp", f, |k| {
        if let ObjectKind::Fill { params, .. } = k
            && let FillPattern::Motif { globe, more, .. } = &mut params.pattern
        {
            // The full ball is the setting of before: older versions of the
            // program know it.
            *globe = new == Some(Warp::new(WarpKind::Globe));
            more.warp = new.filter(|_| !*globe);
        }
    });
}

/// The size of the last motif and the fit to the curves of a motif run.
pub fn run_section(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, r: &MotifRun) {
    let mut new = r.clone();
    let mut f = Fields::default();
    folded(ui, tr("Size and Curves"), "motif_run_more").show(ui, |ui| {
        crate::kit::row(ui, |ui| {
            crate::kit::field(ui, tr("Size at the end")).on_hover_text(tr(
                "100 %: all motifs have one size. Else they grow or shrink along the line.",
            ));
            f.number(
                &ui.add(
                    crate::workspace::drag(&mut new.end_percent)
                        .range(MotifRun::END_SIZES)
                        .clamp_existing_to_range(false)
                        .max_decimals(0)
                        .suffix(" %"),
                ),
            );
        });
        if ui
            .checkbox(&mut new.fit_curves, tr("Fit corners and curves"))
            .on_hover_text(tr(
                "The motifs start at the corners, lean with the curve and get smaller where it is tight, so no motif \
                 goes over the next one.",
            ))
            .changed()
        {
            f.changed = true;
            f.done = true;
        }
    });
    keep(st, id, tr("Change Motif Run"), "motif-run", f, |k| {
        if let ObjectKind::Running { params, .. } = k
            && let Some(r) = &mut params.motif
        {
            *r = new;
        }
    });
}

#[cfg(test)]
mod tests {
    use eframe::egui::{PointerButton, Vec2};

    use super::*;
    use crate::draw::Tool;
    use crate::test_util::Harness;

    fn line(h: &Harness) -> (Point, Point) {
        let o = h.st.doc.design().objects().last().unwrap();
        let ObjectKind::Running { path, params } = &o.kind else {
            panic!("a line")
        };
        assert!(params.motif.is_none());
        let pts = path.flatten(0.01).remove(0).points;
        (pts[0], pts[pts.len() - 1])
    }

    /// A pinch, Escape or another design ends the drag: the next click places
    /// a motif of the size of the field. (Before, it went from the start of
    /// the old drag to the click.)
    #[test]
    fn a_drag_that_ends_leaves_no_start() {
        use egui::{Event, Pos2, TouchPhase};
        let (a, b) = (Pos2::new(200.0, 200.0), Pos2::new(600.0, 500.0));
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        for way in ["pinch", "escape", "tab"] {
            let mut h = Harness::empty();
            h.st.settings.snap_grid = false;
            h.st.doc.edit("cord", |d| {
                d.current.running.cording = true;
                d.current.running.repeats = 5;
            });
            h.st.place_motif(&Motif::builtin("Wave").unwrap());
            h.frame(vec![]);
            let touch = crate::test_util::touch;
            h.frame(vec![
                Event::PointerMoved(a),
                button(a, true),
                touch(0, TouchPhase::Start, a),
            ]);
            for i in 1..6 {
                let p = a + Vec2::new(8.0 * i as f32, 0.0);
                h.frame(vec![Event::PointerMoved(p), touch(0, TouchPhase::Move, p)]);
            }
            assert!(h.st.draw.motif_from.is_some(), "{way}");
            match way {
                "pinch" => {
                    h.frame(vec![touch(1, TouchPhase::Start, b)]);
                    h.frame(vec![touch(1, TouchPhase::Move, b + Vec2::new(9.0, 0.0))]);
                    h.frame(vec![touch(1, TouchPhase::End, b)]);
                }
                "escape" => h.key(egui::Key::Escape),
                _ => {
                    h.st.open_tab();
                    h.st.place_motif(&Motif::builtin("Wave").unwrap());
                }
            }
            h.frame(vec![button(a, false), touch(0, TouchPhase::End, a), Event::PointerGone]);
            h.frame(vec![]);
            assert_eq!(h.st.doc.design().objects().len(), 0, "{way}");
            assert_eq!(h.st.tool, Tool::PlaceMotif, "{way}");
            h.click(PointerButton::Primary, Pos2::new(700.0, 300.0));
            let (p, q) = line(&h);
            assert!((p.distance(q) - 10.0).abs() < 1e-6, "{way}: {p:?} {q:?}");
            let Some(ObjectKind::Running { params, .. }) = h.st.doc.design().objects().last().map(|o| &o.kind) else {
                panic!()
            };
            assert!(!params.cording && params.repeats == 1 && !params.cut, "{way}");
        }
    }

    /// A click places a motif round it, a drag from end to end; each is one
    /// undo step.
    #[test]
    fn a_click_and_a_drag_place_one_motif() {
        let mut h = Harness::empty();
        h.st.settings.snap_grid = false;
        h.st.place_motif(&Motif::builtin("Wave").unwrap());
        assert_eq!(h.st.tool, Tool::PlaceMotif);
        h.frame(vec![]);
        let at = h.map().to_screen(Point::new(5.0, 3.0));
        h.click(PointerButton::Primary, at);
        let (a, b) = line(&h);
        assert!(a.midpoint(b).distance(Point::new(5.0, 3.0)) < 0.2, "{a:?} {b:?}");
        assert!((a.distance(b) - 10.0).abs() < 1e-6);
        h.drag(
            PointerButton::Primary,
            at,
            at + Vec2::new(0.0, 90.0),
            Default::default(),
        );
        let (a, b) = line(&h);
        assert!(a.distance(Point::new(5.0, 3.0)) < 0.2 && (b.x - a.x).abs() < 0.2 && b.y > a.y + 5.0);
        assert_eq!(h.st.doc.design().objects().len(), 2);
        h.st.undo();
        h.st.undo();
        assert_eq!(h.st.doc.design().objects().len(), 0);
    }
}
