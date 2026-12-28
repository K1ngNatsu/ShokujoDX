//! The settings of P25 (stitch control) in Object Properties: curves and
//! the pattern of a run, the layers of an underlay, the rows of a fill,
//! the density of a column, the corners of a line with a width, the
//! sections of a fill.
//!
//! Each part is a function that draws fields for a value and tells what
//! happened to them ([`Fields`]), so a window with no design (the Lettering
//! window, the property bar) can use it too. [`keep`] puts the value in the
//! object: a drag of a field is one undo step.

use std::ops::RangeInclusive;

use eframe::egui;
use emb_model::{
    ColumnPattern, Corner, CornerLimits, DensityStep, FillParams, FillPattern, LineBorder, MergeKey, ObjectId,
    ObjectKind, RowEnds, RowOffsets, RunStyle, RunningParams, SatinGeometry, SatinParams, Sculpt, SculptPart, Underlay,
    UnderlayLayer,
};

use crate::app::AppState;
use crate::i18n::tr;
use crate::workspace::{Length, drag};

/// A part of the panel that is closed at the start.
pub fn folded(ui: &egui::Ui, title: &str, salt: &str) -> Folded {
    let open = ui.ctx().data(|d| d.get_temp(egui::Id::new(OPEN)).unwrap_or(false));
    Folded(egui::CollapsingHeader::new(title).id_salt(salt).default_open(open))
}

/// A part of [`folded`]. The screen reader and a lesson see if it is open.
#[must_use = "call show"]
pub struct Folded(egui::CollapsingHeader);

impl Folded {
    pub fn show<R>(self, ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> egui::CollapsingResponse<R> {
        let r = self.0.show(ui, body);
        crate::kit::tell_open(ui, &r.header_response);
        r
    }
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
    /// A field is in a drag: its changes join into one undo step.
    pub dragging: bool,
}

impl Fields {
    /// The change of a number field.
    pub fn number(&mut self, r: &egui::Response) {
        self.changed |= r.changed();
        self.done |= r.drag_stopped() || r.lost_focus();
        self.dragging |= crate::number_field::dragging(r);
    }

    /// Adds what happened to the fields `other`.
    pub fn join(&mut self, other: Fields) {
        self.changed |= other.changed;
        self.done |= other.done;
        self.dragging |= other.dragging;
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

/// The layers that **Own layers** starts with: those that the setting `from`
/// sews on the object `kind` (its columns, or with `fill` its fills; of
/// lettering, those of most of its letters), or with no object on a shape of
/// a usual size. The stitches stay the same until the user changes a layer:
/// with no underlay, the list starts empty.
pub fn start_layers(from: &Underlay, fill: bool, kind: Option<&ObjectKind>) -> Vec<UnderlayLayer> {
    let with = |kind: &ObjectKind| {
        let mut kind = kind.clone();
        match &mut kind {
            ObjectKind::Fill { params, .. } => params.underlay = from.clone(),
            ObjectKind::Satin { params, .. } => params.underlay = from.clone(),
            ObjectKind::Running { params, .. } => {
                if let Some(b) = &mut params.border {
                    b.column.underlay = from.clone();
                }
            }
            ObjectKind::Lettering(l) => {
                if fill {
                    l.fill.underlay = from.clone();
                } else {
                    l.satin.underlay = from.clone();
                }
                l.apply_params();
            }
            _ => {}
        }
        emb_stitch::object::main_underlay_layers(&kind, from, fill)
    };
    kind.and_then(with)
        .or_else(|| with(&usual_shape(fill)))
        .unwrap_or_default()
}

/// A fill of 20 mm or a column 4 mm wide.
fn usual_shape(fill: bool) -> ObjectKind {
    use emb_geom::{Path, Point};
    if fill {
        ObjectKind::Fill {
            outer: Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(20.0, 20.0))),
            holes: Vec::new(),
            params: FillParams::default(),
        }
    } else {
        let line = Path::new().move_to(Point::ZERO).line_to(Point::new(20.0, 0.0));
        ObjectKind::Satin {
            geometry: SatinGeometry::from_centerline(&line, 4.0),
            params: SatinParams::default(),
        }
    }
}

/// The layer that **Add layer** puts at the end of the list.
fn new_layer(fill: bool) -> UnderlayLayer {
    if fill {
        UnderlayLayer::tatami(0.5, 2.0, 90.0)
    } else {
        UnderlayLayer::CENTER_WALK
    }
}

fn layer_name(l: &UnderlayLayer) -> &'static str {
    match l {
        UnderlayLayer::CenterWalk { .. } => tr("Center run"),
        UnderlayLayer::EdgeWalk { .. } => tr("Edge run"),
        UnderlayLayer::Zigzag { .. } => tr("Zigzag"),
        UnderlayLayer::Tatami { .. } => tr("Rows"),
    }
}

/// The largest distance of a layer from the edge that the fields give, mm.
const MAX_INSET_MM: f64 = 5.0;

/// The layers of **Own layers**, in the order to sew: their kind, distance
/// from the edge, spacing, angle and stitch length; up, down, remove, add.
/// Nothing for the other underlays.
pub fn layers_fields(ui: &mut egui::Ui, u: &mut Underlay, fill: bool) -> Fields {
    let mut f = Fields::default();
    let Underlay::Custom(layers) = u else { return f };
    let n = layers.len();
    let mut swap = None;
    let mut remove = None;
    for (i, layer) in layers.iter_mut().enumerate().take(UnderlayLayer::MAX_LAYERS) {
        ui.push_id(("underlay_layer", i), |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("{}.", i + 1));
                f.click(kind_combo(ui, layer, fill));
                let button = |icon: &str| egui::Button::new(icon.to_string()).small();
                let up = ui.add_enabled(i > 0, button(egui_phosphor::regular::ARROW_UP));
                if up.on_hover_text(tr("Sew earlier")).clicked() {
                    swap = Some(i - 1);
                }
                let down = ui.add_enabled(i + 1 < n, button(egui_phosphor::regular::ARROW_DOWN));
                if down.on_hover_text(tr("Sew later")).clicked() {
                    swap = Some(i);
                }
                let gone = ui.add(button(egui_phosphor::regular::TRASH));
                if gone.on_hover_text(tr("Remove")).clicked() {
                    remove = Some(i);
                }
            });
            ui.indent("fields", |ui| layer_fields(ui, &mut f, layer, fill));
        });
    }
    if let Some(i) = swap {
        layers.swap(i, i + 1);
        f.click(true);
    }
    if let Some(i) = remove {
        layers.remove(i);
        f.click(true);
    }
    let add = ui.add_enabled(
        n < UnderlayLayer::MAX_LAYERS,
        egui::Button::new(tr("Add layer")).small(),
    );
    if add.clicked() {
        layers.push(new_layer(fill));
        f.click(true);
    }
    f
}

/// The kind of a layer: a layer that changes its kind keeps the settings
/// that both kinds have.
fn kind_combo(ui: &mut egui::Ui, layer: &mut UnderlayLayer, fill: bool) -> bool {
    let (inset, spacing) = match *layer {
        UnderlayLayer::CenterWalk { .. } => (0.4, 2.0),
        UnderlayLayer::EdgeWalk { inset_mm, .. } => (inset_mm, 2.0),
        UnderlayLayer::Zigzag { inset_mm, spacing_mm } => (inset_mm, spacing_mm),
        UnderlayLayer::Tatami {
            inset_mm, spacing_mm, ..
        } => (inset_mm, spacing_mm),
    };
    let kinds = if fill {
        vec![
            UnderlayLayer::edge_walk(inset),
            UnderlayLayer::tatami(inset, spacing, 90.0),
        ]
    } else {
        vec![
            UnderlayLayer::CENTER_WALK,
            UnderlayLayer::edge_walk(inset),
            UnderlayLayer::Zigzag {
                inset_mm: inset,
                spacing_mm: spacing,
            },
        ]
    };
    let mut changed = false;
    egui::ComboBox::from_id_salt(ui.id().with("kind"))
        .selected_text(layer_name(layer))
        .width(110.0)
        .show_ui(ui, |ui| {
            for k in kinds {
                let on = std::mem::discriminant(&k) == std::mem::discriminant(layer);
                if ui.selectable_label(on, layer_name(&k)).clicked() && !on {
                    *layer = k;
                    changed = true;
                }
            }
        });
    changed
}

fn layer_fields(ui: &mut egui::Ui, f: &mut Fields, layer: &mut UnderlayLayer, fill: bool) {
    let standard = if fill {
        emb_stitch::object::UNDERLAY_LEN_MM
    } else {
        emb_stitch::satin::WALK_LEN_MM
    };
    let row = |ui: &mut egui::Ui, f: &mut Fields, label: &str, v: &mut f64, range, tip: &str| {
        ui.horizontal(|ui| {
            crate::kit::field(ui, label);
            length_field(ui, f, v, range, tip);
        });
    };
    let stitch = |ui: &mut egui::Ui, f: &mut Fields, v: &mut f64| {
        // 0 is the standard length: the field shows it.
        let mut shown = if *v > 0.0 { *v } else { standard };
        let before = shown;
        row(ui, f, tr("Stitch length"), &mut shown, 0.5..=12.0, "");
        if shown != before {
            *v = shown;
        }
    };
    let edge = tr("The distance from the edge of the object. A negative number puts the layer past the edge.");
    let inset = |ui: &mut egui::Ui, f: &mut Fields, v: &mut f64| {
        row(ui, f, tr("From the edge"), v, -2.0..=MAX_INSET_MM, edge);
    };
    match layer {
        UnderlayLayer::CenterWalk { stitch_mm } => stitch(ui, f, stitch_mm),
        UnderlayLayer::EdgeWalk { inset_mm, stitch_mm } => {
            inset(ui, f, inset_mm);
            stitch(ui, f, stitch_mm);
        }
        UnderlayLayer::Zigzag { inset_mm, spacing_mm } => {
            inset(ui, f, inset_mm);
            row(ui, f, tr("Spacing"), spacing_mm, 0.3..=10.0, "");
        }
        UnderlayLayer::Tatami {
            inset_mm,
            spacing_mm,
            angle_deg,
            stitch_mm,
        } => {
            inset(ui, f, inset_mm);
            row(ui, f, tr("Spacing"), spacing_mm, 0.3..=10.0, "");
            ui.horizontal(|ui| {
                crate::kit::field(ui, tr("Angle"));
                let r = ui.add(
                    drag(angle_deg)
                        .range(-180.0..=180.0)
                        .clamp_existing_to_range(false)
                        .speed(1.0)
                        .max_decimals(1)
                        .suffix("°"),
                );
                f.number(&r);
                r.on_hover_text(tr("The angle to the rows of the fill."));
            });
            stitch(ui, f, stitch_mm);
        }
    }
}

/// The list of underlays and the fields of **Own layers** for the lettering
/// `l`. Returns `true` while a field is dragged.
pub fn underlay_fields(ui: &mut egui::Ui, salt: &str, l: &mut emb_model::Lettering, fill: bool) -> bool {
    let mut value = if fill {
        l.fill.underlay.clone()
    } else {
        l.satin.underlay.clone()
    };
    let start = |from: &Underlay| start_layers(from, fill, Some(&ObjectKind::Lettering(Box::new(l.clone()))));
    crate::panels::underlay_combo(ui, salt, &mut value, Some(&start));
    let u = if fill {
        &mut l.fill.underlay
    } else {
        &mut l.satin.underlay
    };
    *u = value;
    if matches!(u, Underlay::Custom(_)) {
        ui.weak(tr("All letters sew these layers, narrow and wide ones."));
    }
    ui.push_id(salt, |ui| layers_fields(ui, u, fill)).inner.dragging
}

/// Underlay for each section of a fill.
pub fn by_section_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, params: &FillParams) {
    if !params.pattern.has_rows() || params.underlay == Underlay::None {
        return;
    }
    let mut on = params.underlay_by_section;
    let mut f = Fields::default();
    let r = ui.checkbox(&mut on, tr("Underlay for each section")).on_hover_text(tr(
        "Each part of the fill sews its underlay and then its rows. Off: the underlay of the whole shape sews first.",
    ));
    f.click(r.changed());
    keep(st, id, tr("Change underlay"), "by_section", f, |k| {
        if let ObjectKind::Fill { params, .. } = k {
            params.underlay_by_section = on;
        }
    });
}

/// The part **Rows** of a fill with straight rows: the offsets of the
/// needle points, their random part, the ends of the rows, and the pull
/// compensation of the other end and in percent.
pub fn rows_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, params: &FillParams) {
    if !params.pattern.has_rows() {
        return;
    }
    let mut p = params.clone();
    let f = folded(ui, tr("Rows"), "sc_rows")
        .show(ui, |ui| rows_fields(ui, &mut p))
        .body_returned
        .unwrap_or_default();
    keep(st, id, tr("Change rows"), "rows", f, |k| {
        if let ObjectKind::Fill { params, .. } = k {
            params.row_offsets = p.row_offsets;
            params.row_random_percent = p.row_random_percent;
            params.row_ends = p.row_ends;
            params.pull_b_mm = p.pull_b_mm;
            params.pull_percent = p.pull_percent;
        }
    });
}

/// How much shorter the short rows of staggered ends are at the start, mm.
const DEFAULT_SHORT_MM: f64 = 0.5;

pub fn rows_fields(ui: &mut egui::Ui, p: &mut FillParams) -> Fields {
    let mut f = Fields::default();
    if p.pattern.has_row_offsets() {
        offsets_fields(ui, &mut f, &mut p.row_offsets);
        ui.horizontal(|ui| {
            let tip = tr(
                "Moves the needle points in the rows at random, so they make no pattern of lines. The same object always gets the same stitches.",
            );
            crate::kit::field(ui, tr("Random")).on_hover_text(tip);
            percent_field(ui, &mut f, &mut p.row_random_percent, 0.0..=100.0, tip);
        });
    }
    ends_fields(ui, &mut f, &mut p.row_ends);
    ui.horizontal(|ui| {
        let tip = tr("Makes each row longer at both ends, in percent of its length. Long rows pull the fabric more than short rows.");
        crate::kit::field(ui, tr("Pull in percent")).on_hover_text(tip);
        percent_field(ui, &mut f, &mut p.pull_percent, 0.0..=10.0, tip);
    });
    let mut other = p.pull_b_mm.is_some();
    ui.horizontal_wrapped(|ui| {
        let tip = tr("Pull compensation of its own for the end that the angle of the rows points to.");
        if ui
            .checkbox(&mut other, tr("Other pull at the far end"))
            .on_hover_text(tip)
            .changed()
        {
            p.pull_b_mm = other.then_some(p.pull_compensation_mm);
            f.click(true);
        }
        if let Some(b) = &mut p.pull_b_mm {
            length_field(ui, &mut f, b, 0.0..=1.5, tip);
        }
    });
    f
}

/// A number field in percent.
fn percent_field(ui: &mut egui::Ui, f: &mut Fields, value: &mut f64, range: RangeInclusive<f64>, tip: &str) {
    let speed = (range.end() - range.start()) / 200.0;
    let r = ui.add(
        drag(value)
            .range(range)
            .clamp_existing_to_range(false)
            .speed(speed)
            .max_decimals(1)
            .suffix(" %"),
    );
    f.number(&r);
    if !tip.is_empty() {
        r.on_hover_text(tip);
    }
}

/// The offsets of the needle points: standard, two steps or a list.
fn offsets_fields(ui: &mut egui::Ui, f: &mut Fields, offsets: &mut Option<RowOffsets>) {
    let names = [tr("Standard"), tr("Two steps"), tr("List")];
    let tip = tr(
        "Where the needle points of each row are against the row before, in percent of the stitch length. Equal offsets make lines and patterns in the fill.",
    );
    let now = match offsets {
        None => 0,
        Some(RowOffsets::Step { .. }) => 1,
        Some(RowOffsets::List { .. }) => 2,
    };
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Offset of the rows")).on_hover_text(tip);
        egui::ComboBox::from_id_salt("sc_offsets")
            .selected_text(names[now])
            .show_ui(ui, |ui| {
                for (k, name) in names.iter().enumerate() {
                    if ui.selectable_label(k == now, *name).clicked() && k != now {
                        *offsets = match k {
                            0 => None,
                            1 => Some(RowOffsets::default()),
                            _ => Some(as_list(&offsets.clone().unwrap_or_default())),
                        };
                        f.click(true);
                    }
                }
            })
            .response
            .on_hover_text(tip);
    });
    match offsets {
        None => {}
        Some(RowOffsets::Step {
            forward_percent,
            back_percent,
        }) => {
            ui.horizontal(|ui| {
                crate::kit::field(ui, tr("Forward, back"));
                let forward = tr("From a forward row to the next row.");
                percent_field(ui, f, forward_percent, 0.0..=100.0, forward);
                percent_field(ui, f, back_percent, 0.0..=100.0, tr("From a back row to the next row."));
            });
        }
        Some(RowOffsets::List { offsets_percent }) => {
            ui.horizontal(|ui| {
                crate::kit::field(ui, tr("Offset list"));
                if let Some(new) = number_list(ui, "sc_offset_list", offsets_percent) {
                    *offsets_percent = new;
                    f.click(true);
                }
            });
        }
    }
}

/// The first four offsets as a list.
fn as_list(from: &RowOffsets) -> RowOffsets {
    RowOffsets::List {
        offsets_percent: (0..4).map(|k| (from.phase(k) * 1000.0).round() / 10.0).collect(),
    }
}

/// A text field with percent numbers (0 to 100) and spaces between them. It
/// gives the new list when the user ends the text and it has a number.
fn number_list(ui: &mut egui::Ui, salt: &str, list: &[f64]) -> Option<Vec<f64>> {
    let id = ui.id().with(salt);
    let shown = list.iter().map(f64::to_string).collect::<Vec<_>>().join("  ");
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| shown.clone());
    let r = ui
        .add(egui::TextEdit::singleline(&mut text).id(id.with("text")).desired_width(150.0))
        .on_hover_text(tr(
            "One number for each row, 0 to 100, with a space between them. After the last number the list starts again.",
        ));
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    if !r.lost_focus() || text == shown {
        return None;
    }
    let new = parse_list(&text);
    (!new.is_empty() && new != list).then_some(new)
}

/// The numbers of a text, at most as many as a list has. One comma in a
/// word is a decimal comma ("12,5"); more commas are spaces ("0,50,25").
fn parse_list(text: &str) -> Vec<f64> {
    text.split(|c: char| c.is_whitespace() || c == ';')
        .map(|w| w.trim_matches(',').trim_end_matches('%'))
        .flat_map(|w| {
            if w.matches(',').count() > 1 {
                w.split(',').map(str::to_string).collect::<Vec<_>>()
            } else {
                vec![w.replace(',', ".")]
            }
        })
        .filter_map(|w| w.parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, 100.0))
        .take(RowOffsets::MAX_LIST)
        .collect()
}

/// The ends of the rows.
fn ends_fields(ui: &mut egui::Ui, f: &mut Fields, ends: &mut RowEnds) {
    let choices = [
        (
            RowEnds::Square,
            tr("Square ends"),
            tr("Each row ends on the edge, with two needle points at each turn."),
        ),
        (
            RowEnds::Slanted,
            tr("Slanted ends"),
            tr("One needle point at each turn: less thread and fewer holes at the edge. Good below a border."),
        ),
        (
            RowEnds::Staggered {
                short_mm: DEFAULT_SHORT_MM,
            },
            tr("Staggered ends"),
            tr(
                "Each second row ends a little before the edge, so the edge is softer and its needle points are not in one line.",
            ),
        ),
    ];
    let same = |a: &RowEnds, b: &RowEnds| std::mem::discriminant(a) == std::mem::discriminant(b);
    let (name, tip) = choices
        .iter()
        .find(|c| same(&c.0, ends))
        .map_or(("", ""), |c| (c.1, c.2));
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Row ends"));
        egui::ComboBox::from_id_salt("sc_row_ends")
            .selected_text(name)
            .show_ui(ui, |ui| {
                for (e, name, tip) in choices {
                    let on = same(&e, ends);
                    if ui.selectable_label(on, name).on_hover_text(tip).clicked() && !on {
                        *ends = e;
                        f.click(true);
                    }
                }
            })
            .response
            .on_hover_text(tip);
        if let RowEnds::Staggered { short_mm } = ends {
            length_field(
                ui,
                f,
                short_mm,
                0.1..=3.0,
                tr("How far the short rows end before the edge."),
            );
        }
    });
}

/// The part **Density and repeats** of a column: how many times each stitch
/// sews and, for satin, the spacing for the thread, the table of **Auto
/// spacing** and the short stitches.
pub fn column_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, params: &SatinParams) {
    let weight = st
        .doc
        .design()
        .object(id)
        .and_then(|o| st.doc.design().thread(o.thread))
        .map(|t| t.weight);
    let mut p = params.clone();
    let f = folded(ui, tr("Density and repeats"), "sc_column")
        .show(ui, |ui| column_fields(ui, &mut p, weight))
        .body_returned
        .unwrap_or_default();
    keep(st, id, tr("Change satin settings"), "column", f, |k| {
        if let Some(c) = crate::stitch_types::column_params(k) {
            c.repeats = p.repeats;
            c.thread_percent = p.thread_percent;
            c.spacing_table = p.spacing_table;
            c.short_distance_mm = p.short_distance_mm;
            c.short_percent = p.short_percent;
        }
    });
}

pub fn column_fields(ui: &mut egui::Ui, p: &mut SatinParams, weight: Option<u16>) -> Fields {
    let mut f = Fields::default();
    ui.horizontal(|ui| {
        let tip = tr(
            "How many times each stitch sews on the same needle points, for thick lines. The underlay sews one time.",
        );
        crate::kit::field(ui, tr("Repeat each stitch")).on_hover_text(tip);
        f.click(times_combo(ui, "sc_repeats", &mut p.repeats, 5, tip));
    });
    if !matches!(p.pattern, ColumnPattern::Satin | ColumnPattern::Raised { .. }) {
        return f;
    }
    ui.horizontal_wrapped(|ui| {
        let tip = tr("The spacing in percent, for a thread that is not 40 weight: a thin thread needs less spacing, a thick thread more.");
        crate::kit::field(ui, tr("Spacing for the thread")).on_hover_text(tip);
        percent_field(ui, &mut f, &mut p.thread_percent, 50.0..=200.0, tip);
        if let Some(w) = weight {
            let percent = (100.0 * emb_model::thread::width_factor(w)).round();
            let help = crate::i18n::fill("The thread of the object has the weight {}: {} %.", &[&w, &percent]);
            if ui.small_button(tr("From the thread")).on_hover_text(help).clicked() && p.thread_percent != percent {
                p.thread_percent = percent;
                f.click(true);
            }
        }
    });
    if p.auto_spacing {
        table_fields(ui, &mut f, &mut p.spacing_table);
    }
    if p.short_stitches {
        use emb_stitch::satin::{MAX_SHORT_DIST_MM, MAX_SHORT_INSET, SHORT_DIST_MM, SHORT_INSET};
        ui.horizontal(|ui| {
            let tip = tr(
                "Where the needle points of one side are nearer than this, each second stitch of that side is short.",
            );
            crate::kit::field(ui, tr("Short stitches below")).on_hover_text(tip);
            let mut v = if p.short_distance_mm > 0.0 {
                p.short_distance_mm
            } else {
                SHORT_DIST_MM
            };
            let before = v;
            length_field(ui, &mut f, &mut v, 0.05..=MAX_SHORT_DIST_MM, tip);
            if v != before {
                p.short_distance_mm = v;
            }
        });
        ui.horizontal(|ui| {
            let tip = tr("How much shorter the short stitches are, in percent of the width of the column.");
            crate::kit::field(ui, tr("Shorter by")).on_hover_text(tip);
            let mut v = if p.short_percent > 0.0 {
                p.short_percent
            } else {
                100.0 * SHORT_INSET
            };
            let before = v;
            percent_field(ui, &mut f, &mut v, 1.0..=100.0 * MAX_SHORT_INSET, tip);
            if v != before {
                p.short_percent = v;
            }
        });
    }
    f
}

/// The table of **Auto spacing**: a box for a table of the user, and its
/// lines.
fn table_fields(ui: &mut egui::Ui, f: &mut Fields, table: &mut Vec<DensityStep>) {
    let mut own = !table.is_empty();
    let tip = tr(
        "Set the spacing of Auto spacing at each width of the column. Between two lines the spacing changes evenly.",
    );
    if ui
        .checkbox(&mut own, tr("Own table for auto spacing"))
        .on_hover_text(tip)
        .changed()
    {
        *table = if own { SatinParams::standard_table() } else { Vec::new() };
        f.click(true);
    }
    if table.is_empty() {
        return;
    }
    let n = table.len();
    let mut remove = None;
    ui.indent("sc_table", |ui| {
        for (i, line) in table.iter_mut().enumerate().take(SatinParams::MAX_TABLE) {
            ui.horizontal(|ui| {
                ui.label(tr("Width"));
                length_field(ui, f, &mut line.width_mm, 0.0..=20.0, "");
                ui.label(tr("Spacing"));
                percent_field(ui, f, &mut line.percent, 25.0..=400.0, "");
                let trash = egui::Button::new(egui_phosphor::regular::TRASH).small();
                if ui.add_enabled(n > 1, trash).on_hover_text(tr("Remove")).clicked() {
                    remove = Some(i);
                }
            });
        }
        let add = egui::Button::new(tr("Add line")).small();
        if ui.add_enabled(n < SatinParams::MAX_TABLE, add).clicked() {
            let last = table[n - 1];
            table.push(DensityStep {
                width_mm: last.width_mm + 1.0,
                ..last
            });
            f.click(true);
        }
    });
    if let Some(i) = remove {
        table.remove(i);
        f.click(true);
    }
}

/// The corners of a new column of fixed width, in the property bar.
pub fn corner_combo(ui: &mut egui::Ui, corner: &mut Corner) {
    let name = |c: Corner| match c {
        Corner::Mitre => tr("Mitre"),
        Corner::Cap => tr("Cap"),
        Corner::Lap => tr("Lap"),
    };
    ui.label(tr("Corners"));
    egui::ComboBox::from_id_salt("bar_corner")
        .selected_text(name(*corner))
        .width(80.0)
        .show_ui(ui, |ui| {
            for c in [Corner::Mitre, Corner::Cap, Corner::Lap] {
                ui.selectable_value(corner, c, name(c));
            }
        })
        .response
        .on_hover_text(tr(
            "Mitre: a satin column with two sides. Cap and Lap: a line with a width, so the corners can change later in Object Properties.",
        ));
}

/// The limits of the corners of a line with a width, below the kind of its
/// corners.
pub fn corner_limits_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, b: &LineBorder) {
    let mut l = b.limits;
    let mut f = Fields::default();
    let mut row = |ui: &mut egui::Ui, label: &str, tip: &str, v: &mut f64, range: RangeInclusive<f64>, suffix: &str| {
        ui.horizontal(|ui| {
            crate::kit::field(ui, label).on_hover_text(tip);
            let speed = (range.end() - range.start()) / 200.0;
            let r = ui.add(
                drag(v)
                    .range(range)
                    .clamp_existing_to_range(false)
                    .speed(speed)
                    .max_decimals(1)
                    .suffix(suffix),
            );
            f.number(&r);
            r.on_hover_text(tip);
        });
    };
    match b.corner {
        Corner::Mitre => row(
            ui,
            tr("Longest point"),
            tr(
                "How far the point of a sharp corner goes out from the line, in half widths. A longer point is cut off.",
            ),
            &mut l.mitre,
            CornerLimits::MITRES,
            "×",
        ),
        Corner::Cap | Corner::Lap => {
            row(
                ui,
                tr("Corners from"),
                tr("The line has a corner where it turns more than this. At a smaller turn the column goes round."),
                &mut l.angle_deg,
                10.0..=170.0,
                "°",
            );
            if b.corner == Corner::Lap {
                row(
                    ui,
                    tr("Overlap"),
                    tr("How far each part goes past the corner, in percent of the width. 50 % fills a square corner."),
                    &mut l.lap_percent,
                    0.0..=150.0,
                    " %",
                );
            }
        }
    }
    keep(st, id, tr("Change corners"), "corners", f, |k| {
        if let Some(b) = run_params(k).and_then(|r| r.border.as_mut()) {
            b.limits = l;
        }
    });
}

/// The part **Sections and travel** of a fill: the overlap of the parts of a
/// column fill, the angle of the parts that a direction line does not
/// reach, and the margin of the travel.
pub fn sections_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, params: &FillParams) {
    let mut p = params.clone();
    let f = folded(ui, tr("Sections and travel"), "sc_sections")
        .show(ui, |ui| sections_fields(ui, &mut p))
        .body_returned
        .unwrap_or_default();
    keep(st, id, tr("Change sections"), "sections", f, |k| {
        if let ObjectKind::Fill { params, .. } = k {
            params.section_overlap_mm = p.section_overlap_mm;
            params.travel_margin_mm = p.travel_margin_mm;
            if let (Some(d), Some(new)) = (&mut params.direction, &p.direction) {
                d.rest_angle_deg = new.rest_angle_deg;
            }
        }
    });
}

fn sections_fields(ui: &mut egui::Ui, p: &mut FillParams) -> Fields {
    let mut f = Fields::default();
    if matches!(p.pattern, FillPattern::Columns { .. }) {
        ui.horizontal(|ui| {
            let tip = tr("How much more the parts of the shape overlap where one part meets the next. Use it when fabric shows between them.");
            crate::kit::field(ui, tr("Overlap of the parts")).on_hover_text(tip);
            length_field(ui, &mut f, &mut p.section_overlap_mm, 0.0..=3.0, tip);
        });
        if let Some(d) = &mut p.direction {
            let mut own = d.rest_angle_deg.is_some();
            ui.horizontal_wrapped(|ui| {
                let tip = tr("The stitch angle of the parts of the shape that the direction line does not reach. Off: the angle at the line.");
                if ui.checkbox(&mut own, tr("Own angle away from the line")).on_hover_text(tip).changed() {
                    d.rest_angle_deg = own.then_some(p.angle_deg);
                    f.click(true);
                }
                if let Some(a) = &mut d.rest_angle_deg {
                    let r = ui.add(
                        drag(a)
                            .range(0.0..=179.0)
                            .clamp_existing_to_range(false)
                            .speed(1.0)
                            .max_decimals(1)
                            .suffix("°"),
                    );
                    f.number(&r);
                    r.on_hover_text(tip);
                }
            });
        }
    }
    ui.horizontal(|ui| {
        let tip = tr("How far from the edge the travel stitches between the parts of the fill go. Use more when they show at the edge.");
        crate::kit::field(ui, tr("Travel from the edge")).on_hover_text(tip);
        // 0 is the standard margin: the field shows it.
        let mut v = p.own_travel_margin().unwrap_or(FillParams::TRAVEL_MARGIN_MM);
        let before = v;
        length_field(ui, &mut f, &mut v, 0.1..=5.0, tip);
        if v != before {
            p.travel_margin_mm = v;
            p.travel_margin_mm = p.own_travel_margin().unwrap_or(0.0);
        }
    });
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_offsets_reads_what_a_user_types() {
        assert_eq!(parse_list("0 50  25 75"), [0.0, 50.0, 25.0, 75.0]);
        assert_eq!(parse_list("0,50,25,75"), [0.0, 50.0, 25.0, 75.0]);
        assert_eq!(parse_list("0, 33,3, 66.6 %; 120 -5 x"), [0.0, 33.3, 66.6, 100.0, 0.0]);
        assert!(parse_list("none").is_empty());
        assert_eq!(parse_list(&"5 ".repeat(1000)).len(), RowOffsets::MAX_LIST);
    }

    /// **Own layers** starts with the layers that sew now, so the stitches
    /// stay the same until the user changes a layer.
    #[test]
    fn own_layers_start_with_the_stitches_of_now() {
        for fill in [false, true] {
            for from in [
                Underlay::Auto,
                Underlay::Light,
                Underlay::Heavy,
                Underlay::Double,
                Underlay::Lace,
            ] {
                let sew = |u: Underlay| {
                    let mut k = usual_shape(fill);
                    match &mut k {
                        ObjectKind::Fill { params, .. } => params.underlay = u,
                        ObjectKind::Satin { params, .. } => params.underlay = u,
                        _ => {}
                    }
                    k
                };
                let kind = sew(from.clone());
                let layers = start_layers(&from, fill, Some(&kind));
                assert!(!layers.is_empty(), "{from:?}");
                let own = sew(Underlay::Custom(layers));
                let runs = |k: &ObjectKind| emb_stitch::object::underlay_layers(k);
                assert_eq!(runs(&kind), runs(&own), "{from:?}");
            }
            assert!(start_layers(&Underlay::None, fill, None).is_empty());
        }
    }

    /// The audit of P25: also for a line with a width and for lettering.
    #[test]
    fn own_layers_of_lines_and_lettering_keep_the_stitches() {
        use emb_geom::{Path, Point};
        let sew = |kind: &ObjectKind| {
            let mut d = emb_model::Design::new("t");
            let id = d.add_object(emb_model::ThreadId(0), kind.clone());
            emb_stitch::object::stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap()
        };
        let all = [
            Underlay::None,
            Underlay::Auto,
            Underlay::Light,
            Underlay::Heavy,
            Underlay::Double,
            Underlay::Lace,
        ];
        let line = Path::new()
            .move_to(Point::ZERO)
            .line_to(Point::new(20.0, 0.0))
            .line_to(Point::new(20.0, 20.0));
        for from in all {
            for (width, corner) in [
                (1.2, emb_model::Corner::Mitre),
                (2.5, emb_model::Corner::Lap),
                (7.0, emb_model::Corner::Mitre),
            ] {
                let with = |u: Underlay| {
                    let mut b = emb_model::LineBorder::new(width, emb_model::ColumnPattern::Satin);
                    b.corner = corner;
                    b.column.underlay = u;
                    ObjectKind::Running {
                        path: line.clone(),
                        params: RunningParams {
                            border: Some(b),
                            ..RunningParams::default()
                        },
                    }
                };
                let kind = with(from.clone());
                let own = with(Underlay::Custom(start_layers(&from, false, Some(&kind))));
                assert_eq!(sew(&kind), sew(&own), "{from:?} {width}");
            }
            // Letters of one width: narrow columns, and a fill.
            for (width, fill) in [(1.2, false), (7.0, false), (0.0, true)] {
                let part = if fill {
                    ObjectKind::Fill {
                        outer: Path::ellipse(Point::ZERO, 2.0, 2.0),
                        holes: Vec::new(),
                        params: FillParams::default(),
                    }
                } else {
                    ObjectKind::Satin {
                        geometry: SatinGeometry::from_centerline(
                            &Path::new().move_to(Point::ZERO).line_to(Point::new(0.0, 20.0)),
                            width,
                        ),
                        params: SatinParams::default(),
                    }
                };
                let with = |u: Underlay| {
                    let mut l = emb_model::Lettering::new("I", Default::default(), 10.0, Point::ZERO);
                    l.letters = vec![emb_model::Letter {
                        parts: vec![part.clone()],
                        ..emb_model::Letter::default()
                    }];
                    l.fill.underlay = u.clone();
                    l.satin.underlay = u;
                    l.apply_params();
                    ObjectKind::Lettering(Box::new(l))
                };
                let kind = with(from.clone());
                let own = with(Underlay::Custom(start_layers(&from, fill, Some(&kind))));
                assert_eq!(sew(&kind), sew(&own), "{from:?} {width} {fill}");
            }
        }
    }
}
