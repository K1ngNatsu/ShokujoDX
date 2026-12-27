//! The settings of P25 (stitch control) in Object Properties: curves and
//! the pattern of a run.
//!
//! Each part is a function that draws fields for a value and tells what
//! happened to them ([`Fields`]), so a window with no design (the Lettering
//! window, the property bar) can use it too. [`keep`] puts the value in the
//! object: a drag of a field is one undo step.

use std::ops::RangeInclusive;

use eframe::egui;
use emb_model::{MergeKey, ObjectId, ObjectKind, RunStyle, RunningParams, Sculpt, SculptPart};

use crate::app::AppState;
use crate::i18n::tr;
use crate::workspace::{Length, drag};

/// A part of the panel that is closed at the start.
pub fn folded(ui: &egui::Ui, title: &str, salt: &str) -> egui::CollapsingHeader {
    let open = ui.ctx().data(|d| d.get_temp(egui::Id::new(OPEN)).unwrap_or(false));
    egui::CollapsingHeader::new(title).id_salt(salt).default_open(open)
}

const OPEN: &str = "stitch_control_open";

/// The closed parts start open (the tests and the pictures of the windows).
#[cfg(test)]
pub fn open_folded(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(OPEN), true));
}

/// What happened to the fields of a part.
#[derive(Debug, Clone, Copy, Default)]
pub struct Fields {
    /// A value changed.
    pub changed: bool,
    /// A drag or the typing of a value ended, or a click made the change:
    /// the undo step is complete.
    pub done: bool,
}

impl Fields {
    /// The change of a number field.
    pub fn number(&mut self, r: &egui::Response) {
        self.changed |= r.changed();
        self.done |= r.drag_stopped() || r.lost_focus();
    }

    /// The change of a box, a button or a list.
    pub fn click(&mut self, changed: bool) {
        self.changed |= changed;
        self.done |= changed;
    }
}

/// Puts the changes of the fields `f` in the object `id`: one undo step
/// with the name `label` for all changes of the part `key` until the user
/// lets go.
pub fn keep(st: &mut AppState, id: ObjectId, label: &str, key: &str, f: Fields, set: impl FnOnce(&mut ObjectKind)) {
    if f.changed {
        st.doc
            .edit_merged(label.to_string(), MergeKey::new(format!("{}:sc:{key}", id.0)), |d| {
                if let Some(o) = d.object_mut(id) {
                    set(&mut o.kind);
                }
            });
    }
    if f.done {
        st.doc.end_merge();
    }
}

/// A length field.
pub fn length_field(ui: &mut egui::Ui, f: &mut Fields, value: &mut f64, range: RangeInclusive<f64>, tip: &str) {
    let speed = (range.end() - range.start()) / 200.0;
    let r = ui.add(
        drag(value)
            .range(range)
            .clamp_existing_to_range(false)
            .speed(speed)
            .length(),
    );
    f.number(&r);
    if !tip.is_empty() {
        r.on_hover_text(tip);
    }
}

/// The list of how many times a stitch sews: 1, 3, 5 … up to `most`. A
/// number that is not in the list (from a file) shows as the engine sews it.
pub fn times_combo(ui: &mut egui::Ui, salt: &str, times: &mut u32, most: u32, tip: &str) -> bool {
    let now = (*times).clamp(1, emb_stitch::running::MAX_REPEATS) | 1;
    let mut changed = false;
    egui::ComboBox::from_id_salt(ui.id().with(salt))
        .selected_text(format!("{now}×"))
        .width(44.0)
        .show_ui(ui, |ui| {
            for n in (1..=most).step_by(2) {
                if ui.selectable_label(n == now, format!("{n}×")).clicked() && n != now {
                    *times = n;
                    changed = true;
                }
            }
        })
        .response
        .on_hover_text(tip);
    changed
}

/// The pattern of a sculpture run: the box **Own pattern** and its two kinds
/// of stitches.
pub fn sculpt_fields(ui: &mut egui::Ui, p: &mut RunningParams) -> Fields {
    let mut f = Fields::default();
    let mut own = p.sculpt.is_some();
    if ui
        .checkbox(&mut own, tr("Own pattern"))
        .on_hover_text(tr(
            "Set the two kinds of stitches of the sculpture run. Off: a triple stitch and a single stitch in turn.",
        ))
        .changed()
    {
        p.sculpt = own.then(|| Sculpt::with_length(p.stitch_length_mm));
        f.click(true);
    }
    let Some(s) = &mut p.sculpt else { return f };
    for (salt, label, part) in [
        ("sculpt_1", tr("First stitches"), &mut s.first),
        ("sculpt_2", tr("Second stitches"), &mut s.second),
    ] {
        let SculptPart {
            stitch_mm,
            times,
            in_a_row,
        } = part;
        ui.horizontal(|ui| {
            crate::kit::field(ui, label);
            length_field(
                ui,
                &mut f,
                stitch_mm,
                0.5..=Sculpt::MAX_STITCH_MM,
                tr("The length of these stitches."),
            );
            f.click(times_combo(
                ui,
                salt,
                times,
                emb_stitch::running::MAX_REPEATS,
                tr("How many times each of these stitches sews."),
            ));
            let r = ui.add(
                drag(in_a_row)
                    .range(1..=Sculpt::MAX_IN_A_ROW)
                    .clamp_existing_to_range(false)
                    .speed(0.05)
                    .suffix(format!(" {}", tr("in a row"))),
            );
            f.number(&r);
            r.on_hover_text(tr("How many of these stitches come one after the other."));
        });
    }
    f
}

/// Shorter stitches on curves: the box and the distance from the line.
pub fn curve_gap_fields(ui: &mut egui::Ui, gap: &mut f64) -> Fields {
    let mut f = Fields::default();
    let mut on = *gap > 0.0;
    ui.horizontal_wrapped(|ui| {
        let help = tr(
            "Where the line bends, the stitches get shorter, so no stitch is farther from the line than this distance. Off: all stitches have the set length, and tight curves get corners.",
        );
        if ui.checkbox(&mut on, tr("Shorter stitches on curves")).on_hover_text(help).changed() {
            *gap = if on { DEFAULT_CURVE_GAP_MM } else { 0.0 };
            f.click(true);
        }
        if on {
            length_field(ui, &mut f, gap, 0.02..=1.0, help);
        }
    });
    f
}

/// The distance that the box **Shorter stitches on curves** starts with, mm.
pub const DEFAULT_CURVE_GAP_MM: f64 = 0.1;

fn run_params(k: &mut ObjectKind) -> Option<&mut RunningParams> {
    match k {
        ObjectKind::Running { params, .. } => Some(params),
        _ => None,
    }
}

/// The pattern of the sculpture run `id`.
pub fn sculpt_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, params: &RunningParams) {
    if params.style != RunStyle::Sculpture {
        return;
    }
    let mut p = params.clone();
    let f = sculpt_fields(ui, &mut p);
    keep(st, id, tr("Change sculpture run"), "sculpt", f, |k| {
        if let Some(r) = run_params(k) {
            r.sculpt = p.sculpt;
        }
    });
}

/// The curve gap of the line `id`.
pub fn curve_gap_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, params: &RunningParams) {
    let mut gap = params.curve_gap_mm;
    let f = curve_gap_fields(ui, &mut gap);
    keep(st, id, tr("Change stitches on curves"), "curve", f, |k| {
        if let Some(r) = run_params(k) {
            r.curve_gap_mm = gap;
        }
    });
}
