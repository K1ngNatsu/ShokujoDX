//! A line with sections of different stitch types, drawn in one go (P30
//! Milestone 5, ADR 0315), and columns to one side of the drawn line.
//!
//! The user picks the type of the next section in the property bar while the
//! line goes on. Each section becomes its own line object; they join at
//! their ends and are one group.

use eframe::egui;
use emb_geom::{Path, Point, parallel, region::Join};
use emb_model::{ColumnPattern, CurrentProperties, LineBorder, ObjectKind, RunStyle, RunningParams};
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::draw::DrawState;
use crate::i18n::tr;
use crate::workspace::Defaults;

/// How far the middle line of a column to one side can be from its curve.
const FIT_MM: f64 = 0.02;

/// The side of the drawn line that a column of fixed width is on, in the
/// direction of the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ColumnSide {
    Left,
    #[default]
    Center,
    Right,
}

impl ColumnSide {
    pub fn is_center(&self) -> bool {
        *self == ColumnSide::Center
    }

    /// The distance of the middle of the column from the drawn line, to the
    /// right.
    pub fn shift_mm(self, width_mm: f64) -> f64 {
        match self {
            ColumnSide::Left => -width_mm / 2.0,
            ColumnSide::Center => 0.0,
            ColumnSide::Right => width_mm / 2.0,
        }
    }

    /// The middle line of the column for the drawn line. Where the line
    /// turns tighter than the column is wide, the column cuts the corner; it
    /// never turns inside out. `None`: nothing is left, or the column would
    /// fall into parts.
    pub fn middle_line(self, path: &Path, width_mm: f64) -> Option<Path> {
        if self.is_center() {
            return Some(path.clone());
        }
        let line = path.flatten(FIT_MM / 2.0).into_iter().next()?;
        let mut parts = parallel::beside(&line.points, line.closed, self.shift_mm(width_mm), Join::Miter);
        let length = |l: &[Point]| l.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
        // A crumb at a tight corner is no part of the column.
        parts.retain(|l| length(l) > width_mm.abs().min(1.0));
        let [part] = parts.as_slice() else { return None };
        Some(parallel::fitted(part, FIT_MM))
    }
}

/// The stitch type of a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SectionType {
    #[default]
    Run,
    Triple,
    Satin,
    Zigzag,
    EStitch,
    /// No stitches: the thread is cut or travels.
    Gap,
}

impl SectionType {
    pub const ALL: [SectionType; 6] = [
        SectionType::Run,
        SectionType::Triple,
        SectionType::Satin,
        SectionType::Zigzag,
        SectionType::EStitch,
        SectionType::Gap,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SectionType::Run => tr("Run"),
            SectionType::Triple => tr("Triple run"),
            SectionType::Satin => tr("Satin"),
            SectionType::Zigzag => tr("Zigzag"),
            SectionType::EStitch => tr("E stitch"),
            SectionType::Gap => tr("No stitches"),
        }
    }

    pub fn is_run(&self) -> bool {
        *self == SectionType::Run
    }

    /// The types that have a width.
    pub fn is_column(self) -> bool {
        matches!(self, SectionType::Satin | SectionType::Zigzag | SectionType::EStitch)
    }

    fn object(self, path: &Path, width_mm: f64, side: ColumnSide, p: &CurrentProperties) -> Option<ObjectKind> {
        let line = |repeats| RunningParams {
            repeats,
            style: RunStyle::Run,
            pass: Default::default(),
            stitch_length_mm: p.running.stitch_length_mm,
            ..RunningParams::default()
        };
        let border = match self {
            SectionType::Gap => return None,
            SectionType::Run | SectionType::Triple => {
                let repeats = if self == SectionType::Run { 1 } else { 3 };
                return Some(ObjectKind::Running {
                    path: path.clone(),
                    params: line(repeats),
                });
            }
            SectionType::Satin => LineBorder {
                column: emb_model::SatinParams {
                    pattern: ColumnPattern::Satin,
                    ..p.satin.clone()
                },
                ..LineBorder::new(width_mm, ColumnPattern::Satin)
            },
            SectionType::Zigzag => LineBorder::new(width_mm, ColumnPattern::Zigzag),
            SectionType::EStitch => LineBorder::new(width_mm, ColumnPattern::EStitch),
        };
        Some(ObjectKind::Running {
            path: side.middle_line(path, width_mm)?,
            params: RunningParams {
                border: Some(border),
                ..RunningParams::default()
            },
        })
    }
}

/// A section that ended: the line goes on with another type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    /// The index of its last point.
    pub end: usize,
    pub kind: SectionType,
    pub width_mm: f64,
    pub side: ColumnSide,
}

impl DrawState {
    /// Ends the section with the settings of now at the last placed point.
    pub fn end_section(&mut self, d: &Defaults) {
        let from = self.sections.last().map_or(0, |s| s.end);
        let Some(end) = self.points.len().checked_sub(1).filter(|e| *e > from) else {
            return;
        };
        self.sections.push(Section {
            end,
            kind: d.section,
            width_mm: d.safe_width_mm(),
            side: d.column_side,
        });
    }

    /// After a point went (Backspace): a section whose end went is the open
    /// one again, with its settings.
    pub fn section_after_undo(&mut self, d: &mut Defaults) {
        let last = self.points.len().saturating_sub(1);
        while let Some(s) = self.sections.last().copied().filter(|s| s.end > last) {
            self.sections.pop();
            d.section = s.kind;
            d.column_width_mm = s.width_mm;
            d.column_side = s.side;
        }
    }
}

/// The objects of the sections of the line through `points` (`whole` is its
/// path, with one command for each point). `None` for a gap and for a
/// column with no room on its side.
pub fn build(whole: &Path, sections: &[Section], d: &Defaults, p: &CurrentProperties) -> Vec<Option<ObjectKind>> {
    let last = Section {
        end: whole.cmds.len().saturating_sub(1),
        kind: d.section,
        width_mm: d.safe_width_mm(),
        side: d.column_side,
    };
    let mut from = 0;
    let mut out = Vec::new();
    for s in sections.iter().filter(|s| s.end < last.end).chain([&last]) {
        if s.end <= from {
            continue;
        }
        if let Some(start) = end_of(whole.cmds[from]) {
            let mut path = Path::new().move_to(start);
            path.cmds.extend_from_slice(&whole.cmds[from + 1..=s.end]);
            out.push(s.kind.object(&path, s.width_mm, s.side, p));
        }
        from = s.end;
    }
    out
}

fn end_of(cmd: emb_geom::PathCmd) -> Option<Point> {
    match cmd {
        emb_geom::PathCmd::MoveTo(p) | emb_geom::PathCmd::LineTo(p) | emb_geom::PathCmd::CubicTo(_, _, p) => Some(p),
        emb_geom::PathCmd::Close => None,
    }
}

impl AppState {
    /// Adds the drawn sections as one undo step, joined and as one group.
    pub(crate) fn add_sections(&mut self, kinds: Vec<Option<ObjectKind>>) -> bool {
        if kinds.iter().all(Option::is_none) {
            self.message = tr("Not enough points for this object").into();
            return false;
        }
        let current = self.current_thread;
        let as_vector = self.draw_vectors;
        let join_first = self.settings.editing.join_drawn && !as_vector;
        let ids = self.doc.edit(tr("Draw Line with Sections"), |d| {
            let t = crate::draw::thread_for_new(d, current);
            let color = d.thread(t).map_or(emb_model::Rgb(0, 0, 0), |th| th.color);
            let mut ids = Vec::new();
            // The section before has stitches.
            let mut goes_on = join_first;
            for kind in kinds {
                let Some(kind) = kind else {
                    goes_on = false;
                    continue;
                };
                let kind = match as_vector {
                    true => emb_model::vector::to_vector(&kind, color).unwrap_or(kind),
                    false => kind,
                };
                let id = d.add_object(t, kind);
                if goes_on {
                    crate::actions::join_to_last(d, id);
                }
                goes_on = !as_vector;
                ids.push(id);
            }
            if ids.len() > 1 {
                let g = d.new_group_id();
                for id in &ids {
                    if let Some(o) = d.object_mut(*id) {
                        o.group = Some(g);
                    }
                }
            }
            ids
        });
        self.current_thread = ids
            .first()
            .and_then(|id| self.doc.design().object(*id))
            .map(|o| o.thread);
        self.selection.set_all(ids);
        self.draw = DrawState::default();
        self.drawn_message();
        true
    }
}

/// The list of the types in the property bar. Returns the type that the
/// user picks.
pub fn combo(ui: &mut egui::Ui, now: SectionType) -> Option<SectionType> {
    let mut pick = None;
    ui.label(tr("Next section"));
    egui::ComboBox::from_id_salt("bar_section")
        .selected_text(now.label())
        .show_ui(ui, |ui| {
            for t in SectionType::ALL {
                if ui.selectable_label(t == now, t.label()).clicked() && t != now {
                    pick = Some(t);
                }
            }
        })
        .response
        .on_hover_text(tr(
            "The stitches from the last point on. Change the type while you draw: the line goes on with it.",
        ));
    pick
}

/// The list of the sides in the property bar.
pub fn side_combo(ui: &mut egui::Ui, side: &mut ColumnSide) {
    let name = |s: ColumnSide| match s {
        ColumnSide::Left => tr("Left"),
        ColumnSide::Center => tr("Center"),
        ColumnSide::Right => tr("Right"),
    };
    let tip = |s: ColumnSide| match s {
        ColumnSide::Left => {
            tr("The column is on the left of the line, in the direction that you draw. The line is its edge.")
        }
        ColumnSide::Center => tr("The line is the middle of the column."),
        ColumnSide::Right => {
            tr("The column is on the right of the line, in the direction that you draw. The line is its edge.")
        }
    };
    ui.label(tr("Side of the line"));
    egui::ComboBox::from_id_salt("bar_side")
        .selected_text(name(*side))
        .width(80.0)
        .show_ui(ui, |ui| {
            for s in [ColumnSide::Left, ColumnSide::Center, ColumnSide::Right] {
                ui.selectable_value(side, s, name(s)).on_hover_text(tip(s));
            }
        })
        .response
        .on_hover_text(tip(*side));
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Key, Modifiers, PointerButton};
    use emb_model::StitchKind;

    use super::*;
    use crate::draw::Tool;
    use crate::test_util::Harness;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// The edge of a column to the right is on the drawn line.
    #[test]
    fn the_line_is_the_edge_of_the_column() {
        let line = Path::new()
            .move_to(p(0.0, 0.0))
            .line_to(p(30.0, 0.0))
            .line_to(p(30.0, 30.0));
        for (side, inside) in [(ColumnSide::Right, true), (ColumnSide::Left, false)] {
            let mid = side.middle_line(&line, 4.0).unwrap();
            let g = emb_model::SatinGeometry::from_centerline(&mid, 4.0);
            let on_line = if inside { &g.rail_a } else { &g.rail_b };
            for q in on_line.flatten(0.01).iter().flat_map(|l| &l.points) {
                let far = q.distance_to_segment(p(0.0, 0.0), p(30.0, 0.0));
                let far = far.min(q.distance_to_segment(p(30.0, 0.0), p(30.0, 30.0)));
                assert!(far < 0.01, "{side:?} {q:?}");
            }
        }
        assert_eq!(ColumnSide::Center.middle_line(&line, 4.0), Some(line.clone()));
    }

    /// A column that is too wide for the inside of a curve does not turn
    /// inside out.
    #[test]
    fn a_tight_curve_with_a_wide_column() {
        let pts: Vec<Point> = (0..=36)
            .map(|k| {
                let a = f64::from(k) * std::f64::consts::PI / 36.0;
                p(5.0 * a.cos(), 5.0 * a.sin())
            })
            .collect();
        let arc = pts[1..]
            .iter()
            .fold(Path::new().move_to(pts[0]), |path, q| path.line_to(*q));
        assert!(ColumnSide::Right.middle_line(&arc, 12.0).is_none());
        assert!(ColumnSide::Left.middle_line(&arc, 12.0).is_some());
        let some = ColumnSide::Right.middle_line(&arc, 6.0).unwrap();
        assert!(some.cmds.len() < 12, "{}", some.cmds.len());
    }

    /// Three types in one drawing: one undo step, one group, no trim and no
    /// jump between the sections.
    #[test]
    fn sections_in_one_drawing() {
        let mut h = Harness::empty();
        h.st.set_tool(Tool::Sections);
        h.st.settings.defaults.section = SectionType::Run;
        let steps = h.st.doc.undo_label().map(str::to_string);
        let click = |h: &mut Harness, x: f64, y: f64| {
            let at = h.screen(p(x, y));
            h.click(PointerButton::Primary, at);
        };
        let next = |h: &mut Harness, t| {
            let d = h.st.settings.defaults.clone();
            h.st.draw.end_section(&d);
            h.st.settings.defaults.section = t;
        };
        click(&mut h, -30.0, 0.0);
        click(&mut h, -10.0, 0.0);
        next(&mut h, SectionType::Satin);
        click(&mut h, 10.0, 0.0);
        // A type that is changed two times at one point leaves no section.
        next(&mut h, SectionType::EStitch);
        next(&mut h, SectionType::Triple);
        click(&mut h, 30.0, 10.0);
        h.press(Modifiers::NONE, Key::Enter);
        let d = h.st.doc.design();
        assert_eq!(d.objects().len(), 3);
        let g = d.objects()[0].group;
        assert!(g.is_some() && d.objects().iter().all(|o| o.group == g));
        let plan = emb_stitch::build_plan(d, &emb_stitch::PlanOptions::default(), &mut Default::default());
        let records = &plan.stitches.records;
        let first = records.iter().position(|r| r.kind == StitchKind::Stitch).unwrap();
        let last = records.iter().rposition(|r| r.kind == StitchKind::Stitch).unwrap();
        assert!(records[first..=last].iter().all(|r| r.kind == StitchKind::Stitch));
        h.st.doc.undo();
        assert_eq!(h.st.doc.design().objects().len(), 0);
        assert_eq!(h.st.doc.undo_label().map(str::to_string), steps);
    }

    #[test]
    fn backspace_goes_back_into_the_section_before() {
        let mut d = Defaults {
            section: SectionType::Run,
            ..Defaults::default()
        };
        let mut s = DrawState {
            points: vec![(p(0.0, 0.0), false), (p(10.0, 0.0), false)],
            ..Default::default()
        };
        s.end_section(&d);
        d.section = SectionType::Satin;
        s.points.push((p(20.0, 0.0), false));
        s.points.pop();
        s.section_after_undo(&mut d);
        assert_eq!((s.sections.len(), d.section), (1, SectionType::Satin));
        s.points.pop();
        s.section_after_undo(&mut d);
        assert_eq!((s.sections.len(), d.section), (0, SectionType::Run));
    }

    #[test]
    fn a_gap_has_no_object() {
        let path = Path::through_points(
            &[
                (p(0.0, 0.0), false),
                (p(9.0, 5.0), true),
                (p(20.0, 0.0), true),
                (p(30.0, 0.0), false),
            ],
            false,
        );
        let s = |end, kind| Section {
            end,
            kind,
            width_mm: 3.0,
            side: ColumnSide::Center,
        };
        let kinds = build(
            &path,
            &[s(1, SectionType::Run), s(2, SectionType::Gap)],
            &Defaults::default(),
            &CurrentProperties::default(),
        );
        assert_eq!(
            kinds.iter().map(Option::is_some).collect::<Vec<_>>(),
            [true, false, true]
        );
    }
}
