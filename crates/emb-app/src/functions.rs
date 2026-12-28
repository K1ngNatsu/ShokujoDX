//! Machine functions, split at needle and the stitch list (roadmap P3,
//! Milestone 2).
//!
//! - Each object has functions (`emb_model::Functions`): tie-in, tie-off,
//!   trim after (automatic, always, never) and stop after. The Object
//!   Properties panel and the Stitches tab of the ribbon change them.
//! - Split at needle cuts the object under the stitch cursor in two, where
//!   the cursor is.
//! - The Stitch list panel shows each record of the stitch plan. A click on a
//!   row moves the stitch cursor there.

use eframe::egui;
use emb_geom::{Point, math};
use emb_model::{Functions, ObjectId, ObjectKind, StitchKind, TieWhen, Ties, TrimMode};

use crate::actions::{knife_object, path_of, polylines, replace_with};
use crate::app::AppState;
use crate::i18n::tr;
use crate::stitch_control::{Fields, length_field};

/// A function that a ribbon button turns on and off for the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Func {
    Stop,
    TrimAlways,
    TrimNever,
    TieIn,
    TieOff,
}

impl Func {
    fn get(self, f: &Functions) -> bool {
        match self {
            Func::Stop => f.stop,
            Func::TrimAlways => f.trim == TrimMode::Always,
            Func::TrimNever => f.trim == TrimMode::Never,
            Func::TieIn => f.tie_in,
            Func::TieOff => f.tie_off,
        }
    }

    fn set(self, f: &mut Functions, on: bool) {
        match self {
            Func::Stop => f.stop = on,
            Func::TrimAlways => f.trim = if on { TrimMode::Always } else { TrimMode::Auto },
            Func::TrimNever => f.trim = if on { TrimMode::Never } else { TrimMode::Auto },
            Func::TieIn => f.tie_in = on,
            Func::TieOff => f.tie_off = on,
        }
    }
}

impl AppState {
    /// Changes the functions of the selected objects as one undo step.
    pub fn edit_functions(&mut self, label: &str, f: impl Fn(&mut Functions)) {
        let ids = self.selection.ids().to_vec();
        if ids.is_empty() {
            return;
        }
        self.doc.edit(label, |d| {
            for id in ids {
                if let Some(o) = d.object_mut(id) {
                    f(&mut o.functions);
                }
            }
        });
    }

    /// Puts the lock stitches `new` in all selected objects: only what is
    /// not as in `before`. One undo step until the merge ends.
    fn edit_ties(&mut self, before: &Ties, new: &Ties) {
        if new == before {
            return;
        }
        let ids = self.selection.ids().to_vec();
        let key = emb_model::MergeKey::new(format!("ties:{ids:?}"));
        self.doc.edit_merged(tr("Change lock stitches"), key, |d| {
            for id in &ids {
                if let Some(o) = d.object_mut(*id) {
                    let g = &mut o.functions.ties;
                    if new.when != before.when {
                        g.when = new.when;
                    }
                    if new.stitches != before.stitches {
                        g.stitches = new.stitches;
                    }
                    if new.length_mm != before.length_mm {
                        g.length_mm = new.length_mm;
                    }
                }
            }
        });
    }

    /// `true` if all selected objects have the function.
    pub fn func_on(&self, func: Func) -> bool {
        let d = self.doc.design();
        let mut objs = self.selection.ids().iter().filter_map(|id| d.object(*id)).peekable();
        objs.peek().is_some() && objs.all(|o| func.get(&o.functions))
    }

    /// Turns the function on for all selected objects, or off if all have it.
    pub fn toggle_func(&mut self, func: Func) {
        let on = !self.func_on(func);
        let label = match func {
            Func::Stop => tr("Stop After"),
            Func::TrimAlways => tr("Trim after"),
            Func::TrimNever => tr("No trim after"),
            Func::TieIn => tr("Tie-In"),
            Func::TieOff => tr("Tie-Off"),
        };
        self.edit_functions(label, |f| func.set(f, on));
    }

    /// The object under the stitch cursor and the needle position in design
    /// coordinates.
    fn needle_in_design(&mut self) -> Option<(ObjectId, Point)> {
        let i = self.cursor?;
        let id = self.owner_of(i)?;
        let pos = self.plan_view().plan.stitches.records.get(i)?.pos;
        let d = self.doc.design();
        Some((id, d.output_transform().inverse()?.apply(pos)))
    }

    /// Cuts the object under the stitch cursor in two where the cursor is.
    pub fn split_at_needle(&mut self) {
        let Some((id, p)) = self.needle_in_design() else {
            self.message = tr("Move the stitch cursor into an object first (View > Stitch Cursor).").into();
            return;
        };
        // The layers of a blend are cut together, at the same line.
        let Some(ids) = self.with_all_layers(vec![id]) else {
            return;
        };
        if self.refuse_linked(&ids) {
            return;
        }
        let objs: Vec<emb_model::DesignObject> = (ids.iter())
            .filter_map(|id| self.doc.design().object(*id).cloned())
            .collect();
        let cut = |obj: &emb_model::DesignObject| match &obj.kind {
            ObjectKind::Applique { .. }
            | ObjectKind::Lettering(_)
            | ObjectKind::Vector { .. }
            | ObjectKind::CrossStitch(_)
            | ObjectKind::Bling(_)
            | ObjectKind::Sketch(_) => None,
            ObjectKind::Running { params, .. } => split_line(obj, p).map(|pieces| {
                pieces
                    .iter()
                    .map(|pts| ObjectKind::Running {
                        path: path_of(pts, false),
                        params: params.clone(),
                    })
                    .collect()
            }),
            // Along the rows of the fill, through the needle.
            ObjectKind::Fill { params, .. } => {
                let (s, c) = math::sin_cos_deg(params.angle_deg);
                knife_object(obj, p, Point::new(c, s), 0.0)
            }
            // Along the stitch direction there: from the nearest point of one
            // side to the nearest point of the other.
            ObjectKind::Satin { geometry, .. } => {
                let near = |path: &emb_geom::Path| nearest_on(&path.flatten(0.05), p);
                match (near(&geometry.rail_a), near(&geometry.rail_b)) {
                    (Some(a), Some(b)) => (b - a).normalized().and_then(|d| knife_object(obj, a, d, 0.0)),
                    _ => None,
                }
            }
            ObjectKind::Stitches { path, trims } => split_stitches(path, trims, p),
        };
        let parts: Option<Vec<Vec<ObjectKind>>> = (objs.iter().map(cut))
            .map(|p| p.filter(|p: &Vec<ObjectKind>| p.len() > 1))
            .collect();
        let Some(parts) = parts else {
            self.message = tr("Cannot split the object here. Move the stitch cursor into the object.").into();
            return;
        };
        let new = self.doc.edit(tr("Split at Needle"), |d| {
            let new: Vec<ObjectId> = (ids.iter().zip(parts))
                .flat_map(|(id, parts)| replace_with(d, *id, parts))
                .collect();
            d.group_blends(&new);
            new
        });
        self.message = crate::i18n::fill("Split into {} objects.", &[&(new.len())]);
        self.selection.set_all(new);
    }
}

/// Cuts a stitch object at the needle point nearest to `p`: the first part
/// ends there, the second part starts there.
fn split_stitches(path: &emb_geom::Path, trims: &[usize], p: Point) -> Option<Vec<ObjectKind>> {
    let subs = emb_stitch::stitch_subpaths(path);
    let (si, pi) = subs
        .iter()
        .enumerate()
        .flat_map(|(si, s)| (0..s.len()).map(move |pi| (si, pi)))
        .min_by(|a, b| subs[a.0][a.1].distance(p).total_cmp(&subs[b.0][b.1].distance(p)))?;
    let mut first: Vec<Vec<Point>> = subs[..si].to_vec();
    first.push(subs[si][..=pi].to_vec());
    let mut second = vec![subs[si][pi..].to_vec()];
    second.extend_from_slice(&subs[si + 1..]);
    let count = |v: &Vec<Vec<Point>>| v.iter().map(Vec::len).sum::<usize>();
    if count(&first) < 2 || count(&second) < 2 {
        return None;
    }
    let first_trims: Vec<usize> = trims.iter().copied().filter(|&t| t <= si).collect();
    let second_trims: Vec<usize> = trims.iter().filter(|&&t| t > si).map(|t| t - si).collect();
    Some(vec![
        ObjectKind::Stitches {
            path: crate::actions::stitches_path(&first),
            trims: first_trims,
        },
        ObjectKind::Stitches {
            path: crate::actions::stitches_path(&second),
            trims: second_trims,
        },
    ])
}

/// The point of the polylines nearest to `p`.
fn nearest_on(lines: &[emb_geom::Polyline], p: Point) -> Option<Point> {
    lines
        .iter()
        .flat_map(|l| {
            let mut pts = l.points.clone();
            if l.closed && !pts.is_empty() {
                pts.push(pts[0]);
            }
            pts.windows(2)
                .map(|w| closest_on_segment(w[0], w[1], p))
                .collect::<Vec<_>>()
        })
        .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
}

fn closest_on_segment(a: Point, b: Point, p: Point) -> Point {
    let ab = b - a;
    let len2 = ab.dot(ab);
    if len2 <= 0.0 {
        return a;
    }
    a + ab * ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
}

/// Cuts an open line at the point nearest to `p`. A closed line cannot be
/// split at one point.
fn split_line(o: &emb_model::DesignObject, p: Point) -> Option<Vec<Vec<Point>>> {
    let lines = polylines(o);
    let [line] = lines.as_slice() else { return None };
    if line.closed || line.points.len() < 2 {
        return None;
    }
    let pts = &line.points;
    let (k, q) = (0..pts.len() - 1)
        .map(|k| (k, closest_on_segment(pts[k], pts[k + 1], p)))
        .min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p)))?;
    let mut first: Vec<Point> = pts[..=k].to_vec();
    first.push(q);
    let mut second = vec![q];
    second.extend_from_slice(&pts[k + 1..]);
    let long = |v: &Vec<Point>| v.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>() > 0.1;
    (long(&first) && long(&second)).then(|| vec![first, second])
}

/// The machine functions of the selection, in the Object Properties panel.
pub fn section(ui: &mut egui::Ui, st: &mut AppState) {
    let mut f = {
        let d = st.doc.design();
        let first = st.selection.ids().first().and_then(|id| d.object(*id));
        first.map(|o| o.functions).unwrap_or_default()
    };
    let before = f;
    ui.horizontal(|ui| {
        ui.checkbox(&mut f.tie_in, tr("Tie-In"))
            .on_hover_text(tr("Lock stitches where the object starts after a trim"));
        ui.checkbox(&mut f.tie_off, tr("Tie-Off"))
            .on_hover_text(tr("Lock stitches where the object ends before a trim"));
    });
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Trim after"));
        egui::ComboBox::from_id_salt("trim_mode")
            .selected_text(match f.trim {
                TrimMode::Auto => tr("Automatic"),
                TrimMode::Always => tr("Always"),
                TrimMode::Never => tr("Never"),
                TrimMode::Hidden => tr("Hidden travel"),
                TrimMode::Run => tr("Travel stitches"),
                TrimMode::Jump => tr("Jump"),
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut f.trim, TrimMode::Auto, tr("Automatic"))
                    .on_hover_text(tr("Trim when the next object is far; else a travel stitch"));
                ui.selectable_value(&mut f.trim, TrimMode::Always, tr("Always"));
                ui.selectable_value(&mut f.trim, TrimMode::Never, tr("Never"))
                    .on_hover_text(tr("A long gap becomes a jump; the thread is not cut"));
                ui.selectable_value(&mut f.trim, TrimMode::Hidden, tr("Hidden travel"))
                    .on_hover_text(tr(
                        "Travel stitches to the next object of the same color where objects that sew later cover them; else a trim",
                    ));
                ui.selectable_value(&mut f.trim, TrimMode::Run, tr("Travel stitches"))
                    .on_hover_text(tr(
                        "Travel stitches straight to the next object of the same color, at any distance; no trim",
                    ));
                ui.selectable_value(&mut f.trim, TrimMode::Jump, tr("Jump"))
                    .on_hover_text(tr(
                        "No trim: the frame moves to the next object of the same color, at any distance, and the thread lies loose. Many machines trim a long jump of a DST file, and a VP3 file has no jumps: there it is one long move.",
                    ));
            });
    });
    ui.checkbox(&mut f.stop, tr("Stop after")).on_hover_text(tr(
        "The machine stops after this object, for example to put on appliqué fabric",
    ));
    ui.checkbox(&mut f.slow, tr("Sew slowly")).on_hover_text(tr(
        "The machine sews this object at its slow speed (small lettering, metallic thread). Only U01 files keep it.",
    ));
    let fields = crate::stitch_control::folded(ui, tr("Connectors"), "sc_connectors")
        .show(ui, |ui| connectors(ui, st, &mut f))
        .body_returned
        .unwrap_or_default();
    st.edit_ties(&before.ties, &f.ties);
    if fields.done {
        st.doc.end_merge();
    }
    f.ties = before.ties;
    if f != before {
        // Only the field that changed goes to all selected objects.
        st.edit_functions("Machine Functions", |g| {
            if f.tie_in != before.tie_in {
                g.tie_in = f.tie_in;
            }
            if f.tie_off != before.tie_off {
                g.tie_off = f.tie_off;
            }
            if f.trim != before.trim {
                g.trim = f.trim;
            }
            if f.stop != before.stop {
                g.stop = f.stop;
            }
            if f.slow != before.slow {
                g.slow = f.slow;
            }
        });
    }
}

/// The part **Connectors**: when and how the lock stitches sew, and the
/// length of the travel stitches of the design.
fn connectors(ui: &mut egui::Ui, st: &mut AppState, f: &mut Functions) -> Fields {
    let mut fields = Fields::default();
    let t = &mut f.ties;
    ui.horizontal_wrapped(|ui| {
        crate::kit::field(ui, tr("Lock stitches at"));
        let far = match t.when {
            TieWhen::Far { over_mm } => over_mm,
            _ => 5.0,
        };
        let name = |w: TieWhen| match w {
            TieWhen::Trim => tr("Trims"),
            TieWhen::Far { .. } => tr("Trims and long ways"),
            TieWhen::Always => tr("Each object"),
        };
        let mut when = t.when;
        egui::ComboBox::from_id_salt("tie_when")
            .selected_text(name(when))
            .show_ui(ui, |ui| {
                for w in [TieWhen::Trim, TieWhen::Far { over_mm: far }, TieWhen::Always] {
                    ui.selectable_value(&mut when, w, name(w));
                }
            })
            .response
            .on_hover_text(tr(
                "Where the object has its lock stitches: only at a trim, also where the way to the next object is long, or at each start and end of the object.",
            ));
        fields.click(when != t.when);
        t.when = when;
        if let TieWhen::Far { over_mm } = &mut t.when {
            length_field(
                ui,
                &mut fields,
                over_mm,
                0.0..=50.0,
                tr("A way to the next object longer than this gets lock stitches, with no trim too."),
            );
        }
    });
    ui.horizontal_wrapped(|ui| {
        crate::kit::field(ui, tr("Number and length"));
        let mut n = if t.stitches == 0 {
            Ties::STANDARD_STITCHES
        } else {
            t.stitches
        };
        let before = n;
        egui::ComboBox::from_id_salt("tie_stitches")
            .selected_text(n.to_string())
            .width(44.0)
            .show_ui(ui, |ui| {
                for k in [2, 4, 6, 8] {
                    ui.selectable_value(&mut n, k, k.to_string());
                }
            })
            .response
            .on_hover_text(tr("How many lock stitches: half of them go forward, half back."));
        if n != before {
            t.stitches = if n == Ties::STANDARD_STITCHES { 0 } else { n };
            fields.click(true);
        }
        // 0 is the standard: the field shows its length.
        let standard = emb_stitch::PlanOptions::default().lock_mm;
        let mut len = if t.length_mm > 0.0 { t.length_mm } else { standard };
        let before = len;
        length_field(
            ui,
            &mut fields,
            &mut len,
            0.3..=Ties::MAX_LENGTH_MM,
            tr("The length of the lock stitches. Longer ones hold better in loose fabric; short ones show less."),
        );
        if len != before {
            t.length_mm = if len == standard { 0.0 } else { len };
        }
    });
    let own = st.doc.design().travel_stitch_mm;
    let mut on = own.is_some();
    let mut len = own.unwrap_or(emb_stitch::hidden::TRAVEL_STITCH_MM);
    let mut travel = Fields::default();
    ui.horizontal_wrapped(|ui| {
        let tip = tr(
            "The length of the travel stitches between objects, for the full design. Off: one stitch over a short gap, 2.5 mm on longer ways.",
        );
        let r = ui.checkbox(&mut on, tr("Travel stitches of the design")).on_hover_text(tip);
        travel.click(r.changed());
        if on {
            length_field(ui, &mut travel, &mut len, 0.5..=12.0, tip);
        }
    });
    if travel.changed {
        let key = emb_model::MergeKey::new("travel_stitch".to_string());
        st.doc.edit_merged(tr("Change travel stitches"), key, |d| {
            d.travel_stitch_mm = on.then_some(len);
        });
    }
    if travel.done {
        st.doc.end_merge();
    }
    fields
}

/// A short text for the functions that are not the defaults, for the
/// Sequence panel.
pub fn summary(f: &Functions) -> String {
    let mut parts = Vec::new();
    match f.trim {
        TrimMode::Always => parts.push(tr("trim")),
        TrimMode::Never => parts.push(tr("no trim")),
        TrimMode::Hidden => parts.push(tr("hidden travel")),
        TrimMode::Run => parts.push(tr("travel stitches")),
        TrimMode::Jump => parts.push(tr("jump")),
        TrimMode::Auto => {}
    }
    if f.stop {
        parts.push(tr("stop"));
    }
    if f.slow {
        parts.push(tr("slow"));
    }
    if !f.tie_in || !f.tie_off {
        parts.push(tr("no tie"));
    }
    if !f.ties.is_standard() {
        parts.push(tr("own lock stitches"));
    }
    parts.join(", ")
}

pub fn kind_name(k: StitchKind) -> &'static str {
    match k {
        StitchKind::Stitch => tr("Stitch"),
        StitchKind::Jump => tr("Jump"),
        StitchKind::Trim => tr("Trim"),
        StitchKind::ColorChange => tr("Color change"),
        StitchKind::Stop => tr("Stop"),
        StitchKind::End => tr("End"),
        StitchKind::Slow => tr("Slow"),
        StitchKind::Fast => tr("Normal speed"),
        StitchKind::FrameOut => tr("Frame out"),
    }
}

/// The least width of the Stitch list: a narrower panel scrolls sideways.
const LIST_LEAST_W: f32 = 268.0;

/// The columns of the Stitch list: where each ends, as a part of the width,
/// and if its text is at the right (numbers).
const LIST_COLUMNS: [(f32, bool); 6] = [
    (0.15, true),
    (0.40, false),
    (0.57, true),
    (0.74, true),
    (0.89, true),
    (1.0, true),
];

/// Draws the cells of one row of the Stitch list in `rect`.
fn list_row(ui: &egui::Ui, rect: egui::Rect, cells: &[String; 6], color: egui::Color32) {
    let mut from = rect.left();
    for (text, (end, right)) in cells.iter().zip(LIST_COLUMNS) {
        let to = rect.left() + end * rect.width();
        let cell = egui::Rect::from_x_y_ranges(from..=to, rect.y_range()).shrink2(egui::vec2(4.0, 0.0));
        let (at, align) = if right {
            (cell.right_center(), egui::Align2::RIGHT_CENTER)
        } else {
            (cell.left_center(), egui::Align2::LEFT_CENTER)
        };
        ui.painter().with_clip_rect(cell.intersect(ui.clip_rect())).text(
            at,
            align,
            text,
            egui::FontId::proportional(12.0),
            color,
        );
        from = to;
    }
}

/// The Stitch list panel.
pub fn stitch_list(ui: &mut egui::Ui, st: &mut AppState) {
    let plan = st.shown_plan().plan.clone();
    let recs = &plan.stitches.records;
    ui.horizontal(|ui| {
        ui.checkbox(&mut st.stitch_list_functions, tr("Functions only"))
            .on_hover_text(tr("Show only jumps, trims, color changes and stops"));
        ui.weak(crate::i18n::fill("{} records", &[&(recs.len())]));
    });
    crate::stitch_edit::filter_row(ui, st);
    let places = st.stitch_places();
    // The color number of each record.
    let mut color = 1;
    let mut rows: Vec<(usize, usize)> = Vec::new();
    for (i, r) in recs.iter().enumerate() {
        if r.kind == StitchKind::ColorChange {
            color += 1;
        }
        let stitch = r.kind == StitchKind::Stitch;
        // (With the length filter: the stitches of the range only.)
        let shows = match i.checked_sub(1).map(|j| recs[j].pos) {
            _ if !st.stitch_edit.filter => true,
            Some(p) => stitch && st.stitch_edit.shows(p.distance(r.pos)),
            None => false,
        };
        if shows && (!st.stitch_list_functions || !stitch) {
            rows.push((i, color));
        }
    }
    let shown: Vec<usize> = rows.iter().map(|r| r.0).collect();
    crate::stitch_edit::edit_row(ui, st, &shown, &places);
    let picked = st.picked_stitches().clone();
    let texts = crate::stitch_functions::record_texts(&plan, st.doc.design());
    let u = st.settings.units;
    let row_h = 18.0;
    // The columns: their names, the space of each and the side of its text.
    let full = ui.available_width().max(LIST_LEAST_W) - ui.spacing().scroll.bar_width - 6.0;
    let mut clicked = None;
    egui::ScrollArea::horizontal()
        .id_salt("stitch_list_wide")
        .show(ui, |ui| {
            ui.set_min_width(full);
            let head = [
                tr("No.").to_string(),
                tr("Kind").to_string(),
                format!("X ({})", u.suffix()),
                format!("Y ({})", u.suffix()),
                tr("Length").to_string(),
                tr("Color").to_string(),
            ];
            let (rect, _) = ui.allocate_exact_size(egui::vec2(full, row_h), egui::Sense::hover());
            list_row(ui, rect, &head, ui.visuals().strong_text_color());
            ui.separator();
            let mut area = egui::ScrollArea::vertical().id_salt("stitch_list").auto_shrink(false);
            // Follow the stitch cursor when it moves.
            if st.cursor != st.stitch_list_shown
                && let Some(c) = st.cursor
                && let Some(row) = rows.iter().position(|&(i, _)| i >= c)
            {
                area = area.vertical_scroll_offset((row as f32 * row_h - 3.0 * row_h).max(0.0));
            }
            st.stitch_list_shown = st.cursor;
            ui.spacing_mut().item_spacing.y = 0.0;
            area.show_rows(ui, row_h, rows.len(), |ui, range| {
                for &(i, c) in &rows[range] {
                    let r = &recs[i];
                    let stitch = r.kind == StitchKind::Stitch;
                    let len = if i > 0 { r.pos.distance(recs[i - 1].pos) } else { 0.0 };
                    let number = |mm: f64| format!("{:.*}", u.decimals(), u.of_mm(mm));
                    let cells = [
                        i.to_string(),
                        texts.get(&i).cloned().unwrap_or_else(|| kind_name(r.kind).to_string()),
                        number(r.pos.x),
                        number(r.pos.y),
                        if stitch { number(len) } else { String::new() },
                        c.to_string(),
                    ];
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(full, row_h), egui::Sense::click());
                    let picked = places.get(&i).is_some_and(|p| picked.contains(p));
                    let on = st.cursor == Some(i) || picked;
                    let resp = crate::a11y::named_toggle(resp, &cells.join(" "), on);
                    let v = ui.visuals();
                    if on {
                        ui.painter().rect_filled(rect, 2.0, v.selection.bg_fill);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, 2.0, v.widgets.hovered.weak_bg_fill);
                    }
                    let color = if on {
                        crate::kit::text_on(v.selection.bg_fill)
                    } else if stitch {
                        v.text_color()
                    } else {
                        v.strong_text_color()
                    };
                    list_row(ui, rect, &cells, color);
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                }
            });
        });
    if let Some(i) = clicked {
        let mods = ui.input(|i| i.modifiers);
        st.pick_stitch(i, &shown, &places, mods);
        st.cursor = Some(i);
        st.stitch_list_shown = Some(i);
        st.show_plan = true;
        if !mods.shift && !mods.command {
            st.select_at_needle();
        }
    }
}

#[cfg(test)]
mod tests {
    use emb_model::{HoopCatalog, MachineCatalog};

    use super::*;

    fn state() -> AppState {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.add_sample_objects();
        st
    }

    #[test]
    fn toggle_functions_on_the_selection() {
        let mut st = state();
        st.select_all();
        assert!(!st.func_on(Func::Stop));
        st.toggle_func(Func::Stop);
        assert!(st.func_on(Func::Stop));
        st.toggle_func(Func::TrimNever);
        assert!(st.func_on(Func::TrimNever) && !st.func_on(Func::TrimAlways));
        st.toggle_func(Func::TrimAlways);
        assert!(st.func_on(Func::TrimAlways));
        st.toggle_func(Func::Stop);
        assert!(!st.func_on(Func::Stop));
        // Each toggle is one undo step.
        for _ in 0..4 {
            st.undo();
        }
        assert!(st.doc.design().objects().iter().all(|o| o.functions.is_default()));
    }

    /// P25 Milestone 6: a change of the lock stitches goes to all selected
    /// objects and keeps their other values; a drag is one undo step.
    #[test]
    fn lock_stitches_of_several_objects() {
        let mut st = state();
        let first = st.doc.design().objects()[0].id;
        let own = Ties {
            stitches: 8,
            ..Ties::default()
        };
        st.selection.set(first);
        st.edit_ties(&Ties::default(), &own);
        st.doc.end_merge();
        st.select_all();
        for length_mm in [0.8, 1.0, 1.2] {
            st.edit_ties(&own, &Ties { length_mm, ..own });
        }
        st.doc.end_merge();
        let ties =
            |st: &AppState| -> Vec<Ties> { st.doc.design().objects().iter().map(|o| o.functions.ties).collect() };
        assert!(ties(&st).iter().all(|t| t.length_mm == 1.2));
        assert_eq!(ties(&st).iter().filter(|t| t.stitches == 8).count(), 1);
        assert!(summary(&st.doc.design().objects()[1].functions).contains("lock"));
        st.undo();
        assert_eq!(ties(&st)[0], own);
        assert!(ties(&st)[1].is_standard());
    }

    #[test]
    fn stop_shows_in_the_plan() {
        // Sample color blocks: red fill | white satin, white line | gold star | red ring.
        let mut st = state();
        let objs: Vec<ObjectId> = st.doc.design().objects().iter().map(|o| o.id).collect();
        // The fill is the last object of its block: a color change follows, so no stop.
        st.selection.set(objs[0]);
        st.toggle_func(Func::Stop);
        // The satin has the white line after it: one stop.
        st.selection.set(objs[1]);
        st.toggle_func(Func::Stop);
        let plan = st.plan_view().plan.clone();
        let stops = plan
            .stitches
            .records
            .iter()
            .filter(|r| r.kind == StitchKind::Stop)
            .count();
        assert_eq!(stops, 1);
    }

    /// Puts the stitch cursor in the middle of the records of object `id`.
    fn cursor_into(st: &mut AppState, id: ObjectId) {
        let span = st
            .plan_view()
            .plan
            .spans
            .iter()
            .find(|s| s.object == id)
            .unwrap()
            .clone();
        st.cursor = Some((span.records.start + span.records.end) / 2);
    }

    #[test]
    fn split_each_kind_at_the_needle() {
        let mut st = state();
        // An open satin column (the satin of the sample is a ring).
        st.doc.edit("Add", |d| {
            let t = d.threads[0].id;
            let rail = |y: f64| {
                emb_geom::Path::new()
                    .move_to(Point::new(-40.0, y))
                    .line_to(Point::new(40.0, y))
            };
            d.add_object(
                t,
                ObjectKind::Satin {
                    geometry: emb_model::SatinGeometry {
                        rail_a: rail(60.0),
                        rail_b: rail(64.0),
                        rungs: vec![],
                    },
                    params: Default::default(),
                },
            )
        });
        // The fill, the running line and the satin column.
        for k in [0, 2, 5] {
            let n = st.doc.design().objects().len();
            let id = st.doc.design().objects()[k].id;
            cursor_into(&mut st, id);
            st.split_at_needle();
            assert_eq!(st.doc.design().objects().len(), n + 1, "object {k}: {}", st.message);
            st.undo();
        }
        // No cursor: nothing happens.
        st.cursor = None;
        let n = st.doc.design().objects().len();
        st.split_at_needle();
        assert_eq!(st.doc.design().objects().len(), n);
    }

    #[test]
    fn split_line_keeps_the_ends() {
        let st = state();
        let line = st.doc.design().objects()[2].clone();
        let pieces = split_line(&line, Point::new(0.0, 0.0)).unwrap();
        let pl = &polylines(&line)[0].points;
        assert_eq!(pieces[0][0], pl[0]);
        assert_eq!(*pieces[1].last().unwrap(), *pl.last().unwrap());
        assert_eq!(pieces[0].last(), pieces[1].first());
    }

    #[test]
    fn panels_draw() {
        let mut st = state();
        st.select_all();
        st.stitch_list_functions = true;
        st.cursor = Some(10);
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    section(ui, &mut st);
                    stitch_list(ui, &mut st);
                });
            });
            out.textures_delta.clear();
        }
    }
}
