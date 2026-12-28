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
use crate::i18n::{fill, tr};
use crate::workspace::Defaults;

/// How far the middle line of a column to one side can be from its curve.
const FIT_MM: f64 = 0.02;
/// Ends of two parts of a middle line nearer than this are one point.
const MEET_MM: f64 = 1e-3;

fn length(l: &[Point]) -> f64 {
    l.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// A line that gets a line beside it in parts that follow each other: each
/// part looks only at the line near it, so the line can cross itself or come
/// back near itself (a signature).
struct InParts<'a> {
    pts: &'a [Point],
    /// To the right, in mm.
    d: f64,
    /// The length of the line up to each point.
    along: Vec<f64>,
    /// The sides where a cut leaves room: the line near them is not too near
    /// the line beside.
    free: Vec<bool>,
}

impl<'a> InParts<'a> {
    fn new(pts: &'a [Point], d: f64) -> Self {
        let along: Vec<f64> = std::iter::once(0.0)
            .chain(pts.windows(2).scan(0.0, |sum, w| {
                *sum += w[0].distance(w[1]);
                Some(*sum)
            }))
            .collect();
        let near = 4.0 * d.abs();
        let free = pts
            .windows(2)
            .enumerate()
            .map(|(i, w)| {
                let Some(q) = beside_point(w[0], w[1], w[0].midpoint(w[1]), d) else {
                    return false;
                };
                let from = along.partition_point(|a| *a < along[i] - near).saturating_sub(1);
                pts[from..]
                    .windows(2)
                    .zip(&along[from..])
                    .take_while(|(_, a)| **a < along[i + 1] + near)
                    .all(|(s, _)| q.distance_to_segment(s[0], s[1]) > d.abs() - 5e-5)
            })
            .collect();
        InParts { pts, d, along, free }
    }

    /// The line beside the part from the middle of side `from` to the middle
    /// of side `to` (`None`: from the start, to the end). `None`: the line
    /// turns too tight there.
    fn part(&self, from: Option<usize>, to: Option<usize>) -> Option<Vec<Point>> {
        let middle = |i: usize| self.pts[i].midpoint(self.pts[i + 1]);
        let last = self.pts.len() - 1;
        let (first, end) = (from.map_or(0, |i| i + 1), to.unwrap_or(last));
        let mut pts: Vec<Point> = from.map(middle).into_iter().collect();
        pts.extend_from_slice(&self.pts[first..=end]);
        pts.extend(to.map(middle));
        let n = pts.len();
        if n < 2 {
            return None;
        }
        let ends = (
            beside_point(pts[0], pts[1], pts[0], self.d)?,
            beside_point(pts[n - 2], pts[n - 1], pts[n - 1], self.d)?,
        );
        let mut parts = parallel::beside(&pts, false, self.d, Join::Miter);
        // The part that goes from end to end (others are crumbs in corners).
        let whole = parts
            .iter()
            .position(|l| l[0].distance(ends.0) < MEET_MM && l[l.len() - 1].distance(ends.1) < MEET_MM);
        if let Some(i) = whole {
            return Some(parts.swap_remove(i));
        }
        // Else two halves.
        let at = |i: usize| (self.along[i] + self.along[i + 1]) / 2.0;
        let (a, b) = (from.map_or(0.0, at), to.map_or(self.along[last], at));
        let off = |i: usize| (at(i) - (a + b) / 2.0).abs();
        let cut = (from.map_or(0, |i| i + 1)..to.unwrap_or(last))
            .filter(|i| self.free[*i])
            .min_by(|i, j| off(*i).total_cmp(&off(*j)))?;
        let mut out = self.part(from, Some(cut))?;
        out.extend(self.part(Some(cut), to)?.into_iter().skip(1));
        Some(out)
    }
}

/// The point `d` mm to the right of `m` on the line from `a` to `b`.
fn beside_point(a: Point, b: Point, m: Point, d: f64) -> Option<Point> {
    (b - a).normalized().map(|u| m + u.perp() * d)
}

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
    /// never turns inside out. A line that crosses itself has its column on
    /// one side all along. `None`: nothing is left, or the column would fall
    /// into parts.
    pub fn middle_line(self, path: &Path, width_mm: f64) -> Option<Path> {
        if self.is_center() {
            return Some(path.clone());
        }
        let line = path.flatten(FIT_MM / 2.0).into_iter().next()?;
        let mut parts = parallel::beside(&line.points, line.closed, self.shift_mm(width_mm), Join::Miter);
        // A crumb at a tight corner is no part of the column.
        parts.retain(|l| length(l) > width_mm.abs().min(1.0));
        if let [part] = parts.as_slice()
            && !(line.closed && length(part) < length(&line.points) * 0.5)
        {
            return Some(parallel::fitted(part, FIT_MM));
        }
        let mut pts = line.points.clone();
        if line.closed {
            // From the middle of the longest side, so the ends meet.
            let n = pts.len();
            let side = |i: usize| pts[i].distance(pts[(i + 1) % n]);
            let i = (0..n).max_by(|a, b| side(*a).total_cmp(&side(*b)))?;
            let m = pts[i].midpoint(pts[(i + 1) % n]);
            pts.rotate_left((i + 1) % n);
            pts.insert(0, m);
            pts.push(m);
        }
        // Sides that are not too long, so there is a place for each cut.
        let step = (self.shift_mm(width_mm).abs()).max(0.2);
        let mut fine: Vec<Point> = vec![pts[0]];
        for w in pts.windows(2) {
            let k = (w[0].distance(w[1]) / step).ceil().clamp(1.0, 500.0) as usize;
            fine.extend((1..=k).map(|i| w[0].lerp(w[1], i as f64 / k as f64)));
        }
        fine.dedup_by(|a, b| a.distance(*b) < 1e-7);
        let part = InParts::new(&fine, self.shift_mm(width_mm)).part(None, None)?;
        Some(parallel::fitted(&emb_geom::path::simplify(&part, 1e-6), FIT_MM))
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
/// column with no room on its side; the number says how many of these there
/// are.
pub fn build(
    whole: &Path,
    sections: &[Section],
    d: &Defaults,
    p: &CurrentProperties,
) -> (Vec<Option<ObjectKind>>, usize) {
    let last = Section {
        end: whole.cmds.len().saturating_sub(1),
        kind: d.section,
        width_mm: d.safe_width_mm(),
        side: d.column_side,
    };
    let mut from = 0;
    let mut out = Vec::new();
    let mut lost = 0;
    for s in sections.iter().filter(|s| s.end < last.end).chain([&last]) {
        if s.end <= from {
            continue;
        }
        if let Some(start) = end_of(whole.cmds[from]) {
            let mut path = Path::new().move_to(start);
            path.cmds.extend_from_slice(&whole.cmds[from + 1..=s.end]);
            let kind = s.kind.object(&path, s.width_mm, s.side, p);
            lost += usize::from(kind.is_none() && s.kind != SectionType::Gap);
            out.push(kind);
        }
        from = s.end;
    }
    (out, lost)
}

fn end_of(cmd: emb_geom::PathCmd) -> Option<Point> {
    match cmd {
        emb_geom::PathCmd::MoveTo(p) | emb_geom::PathCmd::LineTo(p) | emb_geom::PathCmd::CubicTo(_, _, p) => Some(p),
        emb_geom::PathCmd::Close => None,
    }
}

impl AppState {
    /// Adds the drawn sections as one undo step, joined and as one group.
    /// `lost`: the sections with no room (see [`build`]).
    pub(crate) fn add_sections(&mut self, kinds: Vec<Option<ObjectKind>>, lost: usize) -> bool {
        if kinds.iter().all(Option::is_none) {
            self.message = match lost {
                0 => tr("Not enough points for this object"),
                _ => tr("The column has no room on this side of the line: make it narrower, or use the other side."),
            }
            .into();
            return false;
        }
        let current = self.current_thread;
        let as_vector = self.draw_vectors;
        let join_first = self.settings.editing.join_drawn && !as_vector;
        let ids = self.doc.edit(tr("Draw Section Line"), |d| {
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
        if lost > 0 {
            self.message = fill(
                "Sections that are missing: {}. Their columns have no room on this side of the line: undo, then make them narrower or use the other side.",
                &[&lost],
            );
        }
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

    /// A line that crosses itself has a column on each side, with the edge on
    /// the line all along.
    #[test]
    fn a_curl_has_a_column_to_one_side() {
        let c = |x, y| (p(x, y), true);
        let curl = vec![
            (p(0.0, 0.0), false),
            c(40.0, 0.0),
            c(50.0, -20.0),
            c(30.0, -20.0),
            c(40.0, 5.0),
            (p(80.0, 0.0), false),
        ];
        // Letters of a hand: three loops that come back near each other.
        let signature: Vec<(Point, bool)> = (0..60)
            .map(|k| {
                let a = f64::from(k) * 0.35;
                (p(a * 2.2 + 9.0 * a.sin(), 12.0 * a.cos()), true)
            })
            .collect();
        let eight = vec![c(0.0, 0.0), c(20.0, -12.0), c(40.0, 0.0), c(20.0, 12.0)];
        let closed = Path::through_points(&eight, true);
        let crossed = Path::polygon(&[p(0.0, 0.0), p(40.0, 20.0), p(40.0, 0.0), p(0.0, 20.0)]);
        let lines = [
            Path::through_points(&curl, false),
            Path::through_points(&signature, false),
            closed,
            crossed,
        ];
        for (n, path) in lines.iter().enumerate() {
            let line = path.flatten(0.005).remove(0);
            let mut pts = line.points.clone();
            if line.closed {
                pts.push(pts[0]);
            }
            for side in [ColumnSide::Left, ColumnSide::Right] {
                for w in [0.5, 1.0, 3.0] {
                    let mid = side.middle_line(path, w).unwrap_or_else(|| panic!("{n} {side:?} {w}"));
                    let mid = mid.flatten(0.005);
                    assert_eq!(mid.len(), 1, "one column");
                    assert_eq!(mid[0].closed, line.closed, "{n} {side:?} {w}");
                    // It goes all along the line, beside it.
                    let (a, b) = (length(&pts), mid[0].length());
                    assert!((a - b).abs() < a * 0.35, "{n} {side:?} {w}: {a} {b}");
                    for q in &mid[0].points {
                        let near = |s: &[Point]| q.distance_to_segment(s[0], s[1]);
                        let far = pts.windows(2).map(near).fold(f64::INFINITY, f64::min);
                        // (A mitre corner goes out more.)
                        assert!(far < w / 2.0 * 4.1, "{n} {side:?} {w}: {far}");
                    }
                }
            }
        }
    }

    /// A section whose column has no room goes, and the program says so.
    #[test]
    fn a_section_with_no_room_is_told() {
        let mut h = Harness::empty();
        h.st.set_tool(Tool::Sections);
        let q = |x, y| (p(x, y), false);
        h.st.settings.defaults.column_side = ColumnSide::Right;
        h.st.settings.defaults.column_width_mm = 12.0;
        h.st.settings.defaults.section = SectionType::Run;
        h.st.draw.points = vec![q(0.0, 0.0), q(20.0, 0.0)];
        let d = h.st.settings.defaults.clone();
        h.st.draw.end_section(&d);
        h.st.settings.defaults.section = SectionType::Satin;
        h.st.draw.points.extend([q(20.0, 4.0), q(16.0, 4.0), q(16.0, 1.0)]);
        let d = h.st.settings.defaults.clone();
        h.st.draw.end_section(&d);
        h.st.settings.defaults.section = SectionType::Run;
        h.st.draw.points.push(q(-20.0, 1.0));
        h.st.finish_drawing();
        assert_eq!(h.st.doc.design().objects().len(), 2);
        assert!(
            h.st.message.starts_with("Sections that are missing: 1."),
            "{}",
            h.st.message
        );
        // A gap is no fault.
        h.st.settings.defaults.section = SectionType::Run;
        h.st.draw.points = vec![q(0.0, 0.0), q(20.0, 0.0)];
        let d = h.st.settings.defaults.clone();
        h.st.draw.end_section(&d);
        h.st.settings.defaults.section = SectionType::Gap;
        h.st.draw.points.push(q(40.0, 0.0));
        h.st.finish_drawing();
        assert!(!h.st.message.contains("missing"), "{}", h.st.message);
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

    /// The preview goes along the curve of the clicked points and not from
    /// point to point, and a satin section shows its two edges.
    #[test]
    fn the_preview_is_the_curve_with_the_edges_of_the_sections() {
        use eframe::egui::{Pos2, Shape};
        let mut h = Harness::empty();
        h.st.set_tool(Tool::Sections);
        h.st.settings.defaults.section = SectionType::Run;
        let points = [
            (p(-30.0, 0.0), false),
            (p(-10.0, 15.0), true),
            (p(10.0, 15.0), true),
            (p(30.0, 0.0), false),
        ];
        h.st.draw.points = points[..2].to_vec();
        let d = h.st.settings.defaults.clone();
        h.st.draw.end_section(&d);
        h.st.settings.defaults.section = SectionType::Satin;
        h.st.settings.defaults.column_width_mm = 4.0;
        h.st.draw.points = points.to_vec();
        let map = h.map();
        let mut lines: Vec<Vec<Pos2>> = Vec::new();
        let mut out = h.ctx.clone().run_ui(Default::default(), |ui| {
            crate::draw::draw_preview(ui.painter(), ui, &h.st, &map, eframe::egui::Color32::RED);
            ui.ctx().graphics(|g| {
                for s in g.get(ui.layer_id()).into_iter().flat_map(|l| l.all_entries()) {
                    if let Shape::Path(path) = &s.shape {
                        lines.push(path.points.clone());
                    }
                }
            });
        });
        out.textures_delta.clear();
        let curve = Path::through_points(&points, false).flatten(0.01).remove(0).points;
        let to_curve = |q: Point| {
            let parts = curve.windows(2).map(|w| q.distance_to_segment(w[0], w[1]));
            parts.fold(f64::MAX, f64::min)
        };
        // The curve goes past the straight line between its two points.
        let top = curve.iter().map(|q| q.y).fold(f64::MIN, f64::max);
        assert!(top > 16.0, "{top}");
        let whole: Vec<Point> = lines[0].iter().map(|q| map.to_design(*q)).collect();
        assert!(whole.iter().all(|q| to_curve(*q) < 0.1));
        let shown = whole.iter().map(|q| q.y).fold(f64::MIN, f64::max);
        assert!((shown - top).abs() < 0.2, "{shown} {top}");
        // The two edges of the satin section only, each 2 mm from the curve.
        assert_eq!(lines.len(), 3);
        for q in lines[1..].iter().flatten() {
            let q = map.to_design(*q);
            assert!((to_curve(q) - 2.0).abs() < 0.15 && q.x > -13.0, "{q:?}");
        }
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
        let (kinds, lost) = build(
            &path,
            &[s(1, SectionType::Run), s(2, SectionType::Gap)],
            &Defaults::default(),
            &CurrentProperties::default(),
        );
        assert_eq!(
            kinds.iter().map(Option::is_some).collect::<Vec<_>>(),
            [true, false, true]
        );
        assert_eq!(lost, 0);
    }
}
