//! Object Properties panel.

use crate::workspace::Length;
use std::ops::RangeInclusive;

use eframe::egui::{self, Vec2};
use emb_model::{
    ColumnPattern, CrossStyle, FillParams, FillPattern, MergeKey, ObjectId, ObjectKind, RunStyle, RunningParams,
    SatinParams, Underlay,
};

use crate::i18n::tr;
use crate::stitch_types::column_params;

use crate::app::AppState;
use crate::words;

/// What the slider of a parameter shows: the key of its undo step, its
/// label, its range (mm), and the word for a value with its tooltip.
struct Param<'a> {
    key: &'a str,
    label: &'a str,
    range: RangeInclusive<f64>,
    word: (fn(f64) -> &'static str, &'a str),
}

/// A slider for one parameter. A drag is one undo step; see `Document::edit_merged`.
fn param_slider(
    ui: &mut egui::Ui,
    st: &mut AppState,
    id: ObjectId,
    param: Param,
    value: f64,
    set: impl FnOnce(&mut ObjectKind, f64),
) {
    let Param {
        key,
        label,
        range,
        word: (word, help),
    } = param;
    let mut v = value;
    // Wrapped: in a translation the word after the slider can go past the
    // edge of the panel.
    ui.horizontal_wrapped(|ui| {
        crate::kit::field(ui, label).on_hover_text(help);
        let resp = ui.add(
            crate::workspace::slider(&mut v, range)
                .clamping(egui::SliderClamping::Edits)
                .fixed_decimals(2)
                // In the units of the program; a typed value can have a
                // decimal comma (German, Spanish) and a unit.
                .length(),
        );
        words::after_slider(ui, &resp, word(v));
        if resp.changed() {
            st.doc.edit_merged(
                crate::i18n::fill("Change {}", &[&crate::i18n::in_sentence(label)]),
                MergeKey::new(format!("{}:{key}", id.0)),
                |d| {
                    if let Some(o) = d.object_mut(id) {
                        set(&mut o.kind, v);
                    }
                },
            );
            if !crate::number_field::dragging(&resp) {
                // A click or a key press is one step of its own.
                st.doc.end_merge();
            }
        }
        if resp.drag_stopped() {
            st.doc.end_merge();
        }
    });
}

/// Thread picker that applies to all `ids` as one undo step.
fn thread_picker(ui: &mut egui::Ui, st: &mut AppState, ids: &[ObjectId]) {
    let design = st.doc.design();
    let threads = design.threads.clone();
    let used: Vec<_> = design.objects_of(ids).into_iter().map(|o| o.thread).collect();
    let current = match used.as_slice() {
        [first, rest @ ..] if rest.iter().all(|t| t == first) => threads.iter().find(|t| t.id == *first),
        _ => None,
    };
    let now = current.map_or(emb_model::Rgb(128, 128, 128), |t| t.color);
    let name = current.map_or_else(|| tr("(mixed)").to_string(), |t| t.name.clone());
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Thread"));
        let color = crate::color_pick::swatch(ui, now, 18.0, false, tr("Change the thread"));
        let text = ui.add(egui::Button::new(format!(
            "{name}  {}",
            egui_phosphor::regular::CARET_DOWN
        )));
        let resp = (color | text).on_hover_text(tr(
            "Click to change the thread: a thread of the design, a thread of the chart, or any color.",
        ));
        crate::color_pick::thread_box(&resp, st, ids, now);
    });
}

pub fn properties(ui: &mut egui::Ui, st: &mut AppState) {
    if st.sketch.is_some() {
        crate::sketch::edit_panel(ui, st);
        return;
    }
    object_properties(ui, st);
    if st.doc.design().backdrop.is_some() {
        ui.separator();
        crate::backdrop::panel(ui, st);
    }
}

/// A part of Object Properties that folds, with a separator line over it
/// (ADR 0246). The open parts stay for each kind of object (`kind`, in the
/// memory of egui). Their ids do not come from the place of the panel, so
/// a part stays open or folded when the dock changes or when the panel
/// opens over the canvas.
fn part<R>(
    ui: &mut egui::Ui,
    title: &str,
    key: &str,
    kind: &str,
    open: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    ui.separator();
    let size = egui::TextStyle::Body.resolve(ui.style()).size + 1.5;
    let scope = egui::UiBuilder::new().id(egui::Id::new(("properties_part", key, kind)));
    ui.scope_builder(scope, |ui| {
        let r = egui::CollapsingHeader::new(egui::RichText::new(title).strong().size(size))
            .id_salt("part")
            .default_open(open)
            .show_unindented(ui, add);
        crate::kit::tell_open(ui, &r.header_response);
        r.body_returned
    })
    .inner
}

/// The title of the part of Object Properties with the settings of the
/// kind of an object.
fn settings_title(kind: &ObjectKind) -> &'static str {
    match kind {
        ObjectKind::Lettering(_) => tr("Lettering"),
        ObjectKind::Vector { .. } => tr("Artwork"),
        ObjectKind::Sketch(_) => tr("Sketch"),
        _ => tr("Stitch settings"),
    }
}

/// For a selection that is one group: a button for each of its objects,
/// which selects that object alone (as a double-click on the canvas).
fn group_members(ui: &mut egui::Ui, st: &mut AppState, ids: &[emb_model::ObjectId]) {
    let d = st.doc.design();
    let groups: Vec<Option<u32>> = ids.iter().map(|id| d.object(*id).and_then(|o| o.group)).collect();
    let Some(Some(g)) = groups.first().copied() else { return };
    if groups.iter().any(|x| *x != Some(g)) {
        return;
    }
    ui.strong(tr("Objects of the group"));
    let rows: Vec<(emb_model::ObjectId, String)> = ids
        .iter()
        .filter_map(|id| {
            let o = d.object(*id)?;
            let n = d.index_of(*id).map_or(0, |i| i + 1);
            let thread = d.thread(o.thread).map(|t| t.name.clone()).unwrap_or_default();
            Some((
                *id,
                format!(
                    "#{n} {} ({thread})",
                    o.name.clone().unwrap_or_else(|| tr(o.type_name()).to_string())
                ),
            ))
        })
        .collect();
    let mut pick = None;
    for (id, text) in &rows {
        if ui
            .button(text)
            .on_hover_text(tr("Select this object alone to edit it."))
            .clicked()
        {
            pick = Some(*id);
        }
    }
    ui.weak(tr("Or double-click an object of the group on the canvas."));
    if let Some(id) = pick {
        st.selection.enter(id, g);
    }
    ui.separator();
}

fn object_properties(ui: &mut egui::Ui, st: &mut AppState) {
    if st.selection.len() > 1 {
        let ids = st.selection.in_sew_order(st.doc.design());
        ui.heading(crate::i18n::fill("{} objects", &[&(ids.len())]));
        thread_picker(ui, st, &ids);
        // The stitch settings first; the property bar has the position
        // and the size too (ADR 0246).
        part(ui, tr("Stitch settings"), "settings", "several", true, |ui| {
            crate::multi_props::section(ui, st, &ids)
        });
        part(ui, tr("Machine Functions"), "functions", "several", true, |ui| {
            crate::functions::section(ui, st)
        });
        part(ui, tr("Position and size"), "transform", "several", false, |ui| {
            transform_section(ui, st, &ids)
        });
        ui.separator();
        group_members(ui, st, &ids);
        return;
    }
    let Some(id) = st.selection.single() else {
        ui.weak(tr("Select an object to see its properties."));
        return;
    };
    let Some(obj) = st.doc.design().object(id).cloned() else {
        ui.weak(tr("Select an object to see its properties."));
        return;
    };

    ui.horizontal(|ui| {
        ui.heading(tr(obj.type_name()));
        // The nodes of the object: the Reshape tool (as in the object menu).
        if st.tool != crate::draw::Tool::Reshape
            && crate::reshape::can_edit_nodes(st)
            && ui
                .button(tr("Edit Nodes"))
                .on_hover_text(crate::draw::Tool::Reshape.tooltip())
                .clicked()
        {
            crate::reshape::edit_nodes(st);
        }
    });
    thread_picker(ui, st, &[id]);
    let kind = obj.type_name();
    part(ui, settings_title(&obj.kind), "settings", kind, true, |ui| {
        crate::multi_props::stitch_type_row(ui, st);
        stitch_settings(ui, st, id, &obj);
        crate::sketch::made_from_sketch_ui(ui, st, id);
    });
    part(ui, tr("Machine Functions"), "functions", kind, true, |ui| {
        crate::functions::section(ui, st);
        if obj.kind.sews() {
            crate::stitch_functions::section(ui, st, id);
        }
    });
    part(ui, tr("Position and size"), "transform", kind, false, |ui| {
        transform_section(ui, st, &[id])
    });
}

/// The stitch settings of the object `id` (`obj`): the settings of its
/// kind. For several objects, `multi_props` gives the changes to the
/// others.
pub(crate) fn stitch_settings(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, obj: &emb_model::DesignObject) {
    match &obj.kind {
        ObjectKind::Lettering(l) => crate::lettering::properties(ui, st, id, l),
        ObjectKind::Running { params, .. } => {
            outline_type_ui(ui, st, id, params);
            if let Some(r) = &params.ripple {
                ripple_section(ui, st, id, r, params.stitch_length_mm);
                crate::stitch_control::curve_gap_ui(ui, st, id, params);
            } else if let Some(r) = &params.motif {
                motif_run_section(ui, st, id, r, params.stitch_length_mm);
            } else {
                match &params.border {
                    None => {
                        // The pattern of a sculpture run has its own lengths.
                        let own = params.style == emb_model::RunStyle::Sculpture && params.sculpt.is_some();
                        if !own {
                            param_slider(
                                ui,
                                st,
                                id,
                                Param {
                                    key: "len",
                                    label: tr("Stitch length"),
                                    range: 1.0..=7.0,
                                    word: (words::length, tr(words::LENGTH_HELP)),
                                },
                                params.stitch_length_mm,
                                |k, v| {
                                    if let ObjectKind::Running { params, .. } = k {
                                        params.stitch_length_mm = v;
                                    }
                                },
                            );
                        }
                        let mut p = params.clone();
                        let changed = ui.horizontal(|ui| crate::draw::run_type_combo(ui, &mut p)).inner;
                        if changed {
                            st.doc.edit(tr("Change run type"), |d| {
                                if let Some(ObjectKind::Running { params, .. }) = d.object_mut(id).map(|o| &mut o.kind)
                                {
                                    *params = p;
                                }
                            });
                        }
                        crate::stitch_control::sculpt_ui(ui, st, id, params);
                        crate::effects_ui::running_effects(ui, st, id, params);
                    }
                    Some(border) => {
                        param_slider(
                            ui,
                            st,
                            id,
                            Param {
                                key: "width",
                                label: tr("Width"),
                                range: 0.5..=12.0,
                                word: (words::width, tr(words::WIDTH_HELP)),
                            },
                            border.width_mm,
                            |k, v| {
                                if let ObjectKind::Running { params, .. } = k
                                    && let Some(b) = params.border.as_mut()
                                {
                                    b.width_mm = v;
                                }
                            },
                        );
                        crate::effects_ui::corner_ui(ui, st, id, border);
                        column_section(ui, st, id, &border.column, false);
                    }
                }
            }
        }
        ObjectKind::Satin { params, .. } => column_section(ui, st, id, params, true),
        ObjectKind::Fill { params, .. } => fill_section(ui, st, id, params),
        ObjectKind::Applique { pieces, params } => crate::applique::properties(ui, st, id, pieces, params),
        ObjectKind::Stitches { path, trims } => {
            let subs = emb_stitch::stitch_subpaths(path);
            let n: usize = subs.iter().map(Vec::len).sum();
            ui.label(crate::i18n::fill(
                "{} needle points in {} parts ({} trims).",
                &[&n, &(subs.len()), &(trims.len())],
            ));
            ui.weak(
                tr("Stitches from a machine file are sewn as they are. Reshape moves, adds and deletes single needle points. Scaling changes the stitch length and density."),
            );
        }
        ObjectKind::Vector { path, style } => crate::vectors::properties(ui, st, id, path, style),
        ObjectKind::CrossStitch(x) => crate::cross::properties(ui, st, id, x),
        ObjectKind::Bling(b) => crate::bling::properties(ui, st, id, b),
        ObjectKind::Sketch(s) => crate::sketch::properties(ui, st, id, s),
    }
}

fn underlay_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, current: &Underlay) {
    let mut value = current.clone();
    let kind = st.doc.design().object(id).map(|o| o.kind.clone());
    let fill = matches!(kind, Some(ObjectKind::Fill { .. }));
    let mut f = crate::stitch_control::Fields::default();
    f.click(underlay_combo(
        ui,
        "props_underlay",
        &mut value,
        Some(&|u| crate::stitch_control::start_layers(u, fill, kind.as_ref())),
    ));
    f.join(crate::stitch_control::layers_fields(ui, &mut value, fill));
    crate::stitch_control::keep(st, id, tr("Change underlay"), "underlay", f, |k| {
        if let ObjectKind::Fill { params, .. } = k {
            params.underlay = value;
        } else if let Some(c) = column_params(k) {
            c.underlay = value;
        }
    });
}

/// The outline type of a line: a plain run, or a column type with a width.
fn outline_type_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, params: &RunningParams) {
    let ripple = params.ripple.is_some();
    let motif = params.motif.is_some() && !ripple;
    let current = params
        .border
        .as_ref()
        .map(|b| b.column.pattern)
        .filter(|_| !motif && !ripple);
    let mut pick: Option<Option<ColumnPattern>> = None;
    let mut motif_run = false;
    let mut make_ripple = false;
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Outline type")).on_hover_text(tr(words::OUTLINE_HELP));
        let shown = if ripple {
            "Ripple"
        } else if motif {
            "Motif run"
        } else {
            current.map_or("Line", |p| p.name())
        };
        egui::ComboBox::from_id_salt("outline_type")
            .selected_text(tr(shown))
            .show_ui(ui, |ui| {
                let line = current.is_none() && !motif && !ripple;
                if ui.selectable_label(line, tr("Line")).clicked() && !line {
                    pick = Some(None);
                }
                if ui
                    .selectable_label(ripple, tr("Ripple"))
                    .on_hover_text(tr(words::RIPPLE_HELP))
                    .clicked()
                    && !ripple
                {
                    make_ripple = true;
                }
                if ui
                    .selectable_label(motif, tr("Motif run"))
                    .on_hover_text(tr("A motif repeated along the line."))
                    .clicked()
                    && !motif
                {
                    motif_run = true;
                }
                for p in ColumnPattern::ALL {
                    let on = current.is_some_and(|c| c.same_type(&p));
                    if ui
                        .selectable_label(on, tr(p.name()))
                        .on_hover_text(words::column_help(&p))
                        .clicked()
                        && !on
                    {
                        pick = Some(Some(p));
                    }
                }
            });
    });
    if let Some(choice) = pick {
        crate::stitch_types::set_outline(st, &[id], choice);
    }
    if motif_run {
        st.apply_motif(&[id], &emb_model::Motif::default());
    }
    if make_ripple {
        crate::stitch_types::set_ripple(st, &[id], Some(emb_model::Ripple::default()));
    }
}

/// Changes the ripple of the line `id`; a drag is one undo step.
fn edit_ripple(st: &mut AppState, id: ObjectId, key: &str, label: &str, f: &dyn Fn(&mut emb_model::Ripple)) {
    st.doc.edit_merged(
        label.to_string(),
        MergeKey::new(format!("{}:ripple:{key}", id.0)),
        |d| {
            if let Some(ObjectKind::Running { params, .. }) = d.object_mut(id).map(|o| &mut o.kind)
                && let Some(r) = params.ripple.as_mut()
            {
                f(r);
            }
        },
    );
}

/// The settings of a ripple stitch.
fn ripple_section(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, r: &emb_model::Ripple, len: f64) {
    let mut lines = r.lines;
    let mut end = r.end_percent;
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Lines")).on_hover_text(tr("The number of lines, the line itself included."));
        let resp = ui.add(crate::workspace::slider(&mut lines, 1..=100).clamping(egui::SliderClamping::Edits));
        if resp.changed() {
            edit_ripple(st, id, "lines", "Change ripple lines", &|r| r.lines = lines);
            if !crate::number_field::dragging(&resp) {
                st.doc.end_merge();
            }
        }
        if resp.drag_stopped() {
            st.doc.end_merge();
        }
    });
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Size of the last line")).on_hover_text(tr(
            "0 %: the lines go to the point. 100 %: all lines have the size of the line.",
        ));
        let resp = ui.add(
            crate::workspace::slider(&mut end, 0.0..=200.0)
                .clamping(egui::SliderClamping::Edits)
                .suffix(" %")
                .fixed_decimals(0),
        );
        if resp.changed() {
            edit_ripple(st, id, "end", "Change ripple size", &|r| r.end_percent = end);
            if !crate::number_field::dragging(&resp) {
                st.doc.end_merge();
            }
        }
        if resp.drag_stopped() {
            st.doc.end_merge();
        }
    });
    // The point, as an offset from the middle of the line.
    if let Some(middle) = st
        .doc
        .design()
        .object(id)
        .and_then(|o| o.control_bbox())
        .map(|b| b.center())
    {
        let off = r.target.map_or(emb_geom::Point::ZERO, |c| c - middle);
        let (mut x, mut y) = (off.x, off.y);
        let (mut changed, mut stop, mut middle_again) = (false, false, false);
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Point")).on_hover_text(tr(
                "Where the lines get smaller to, measured from the middle of the line (right, down).",
            ));
            for v in [&mut x, &mut y] {
                let resp = ui.add(crate::workspace::drag(v).speed(0.2).length().fixed_decimals(1));
                changed |= resp.changed();
                stop |= resp.drag_stopped() || resp.lost_focus();
            }
            middle_again = r.target.is_some() && ui.small_button(tr("Middle")).clicked();
        });
        if middle_again {
            st.doc.edit(tr("Ripple point"), |d| {
                if let Some(ObjectKind::Running { params, .. }) = d.object_mut(id).map(|o| &mut o.kind)
                    && let Some(r) = params.ripple.as_mut()
                {
                    r.target = None;
                }
            });
        } else if changed {
            let c = middle + emb_geom::Point::new(x, y);
            edit_ripple(st, id, "target", "Ripple point", &|r| r.target = Some(c));
        }
        if stop {
            st.doc.end_merge();
        }
    }
    let mut remove = false;
    ui.horizontal(|ui| {
        if r.guide.is_empty() {
            ui.weak(tr("No guide line.")).on_hover_text(tr(
                "To add one, select this line and a guide line, then Stitches > Direction > Ripple Guide.",
            ));
        } else {
            ui.label(crate::i18n::fill("Guide line: {} points", &[&(r.guide.len())]));
            remove = ui.button(tr("Remove guide")).clicked();
        }
    });
    if remove {
        st.doc.edit(tr("Remove ripple guide"), |d| {
            if let Some(ObjectKind::Running { params, .. }) = d.object_mut(id).map(|o| &mut o.kind)
                && let Some(r) = params.ripple.as_mut()
            {
                r.guide.clear();
            }
        });
    }
    param_slider(
        ui,
        st,
        id,
        Param {
            key: "len",
            label: tr("Stitch length"),
            range: 1.0..=7.0,
            word: (words::length, tr(words::LENGTH_HELP)),
        },
        len,
        |k, v| {
            if let ObjectKind::Running { params, .. } = k {
                params.stitch_length_mm = v;
            }
        },
    );
}

/// The motif of an object, and a button to the Motifs window.
pub(crate) fn motif_row(ui: &mut egui::Ui, st: &mut AppState, m: &emb_model::Motif) {
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Motif")).on_hover_text(tr(words::MOTIF_HELP));
        crate::motifs::preview(ui, m, Vec2::new(60.0, 22.0), ui.visuals().text_color());
        ui.label(crate::i18n::tr(&m.name));
        if ui.button(tr("Motifs…")).on_hover_text(tr(words::MOTIF_HELP)).clicked() {
            st.motifs_window.open = true;
        }
    });
}

/// The settings of a motif run.
fn motif_run_section(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, r: &emb_model::MotifRun, len: f64) {
    motif_row(ui, st, &r.motif);
    let set = |k: &mut ObjectKind, f: &dyn Fn(&mut emb_model::MotifRun)| {
        if let ObjectKind::Running { params, .. } = k
            && let Some(r) = params.motif.as_mut()
        {
            f(r);
        }
    };
    param_slider(
        ui,
        st,
        id,
        Param {
            key: "motif_len",
            label: tr("Motif length"),
            range: 1.0..=30.0,
            word: (words::length, tr(words::LENGTH_HELP)),
        },
        r.length_mm,
        |k, v| set(k, &|r| r.length_mm = v),
    );
    param_slider(
        ui,
        st,
        id,
        Param {
            key: "motif_height",
            label: tr("Motif height"),
            range: 0.5..=20.0,
            word: (words::width, tr(words::WIDTH_HELP)),
        },
        r.height_mm,
        |k, v| set(k, &|r| r.height_mm = v),
    );
    param_slider(
        ui,
        st,
        id,
        Param {
            key: "motif_gap",
            label: tr("Gap"),
            range: 0.0..=15.0,
            word: (words::open_spacing, tr(words::SPACING_HELP)),
        },
        r.gap_mm,
        |k, v| set(k, &|r| r.gap_mm = v),
    );
    param_slider(
        ui,
        st,
        id,
        Param {
            key: "len",
            label: tr("Longest stitch"),
            range: 1.0..=7.0,
            word: (words::length, tr(words::LENGTH_HELP)),
        },
        len,
        |k, v| {
            if let ObjectKind::Running { params, .. } = k {
                params.stitch_length_mm = v;
            }
        },
    );
}

/// A slider for a whole number of a column type. A drag is one undo step.
fn count_slider(
    ui: &mut egui::Ui,
    st: &mut AppState,
    id: ObjectId,
    label: &str,
    value: u32,
    range: RangeInclusive<u32>,
    set: impl FnOnce(&mut ColumnPattern, u32),
) {
    let mut v = value;
    ui.horizontal(|ui| {
        crate::kit::field(ui, label);
        let resp = ui.add(crate::workspace::slider(&mut v, range).clamping(egui::SliderClamping::Edits));
        if resp.changed() {
            st.doc.edit_merged(
                crate::i18n::fill("Change {}", &[&crate::i18n::in_sentence(label)]),
                MergeKey::new(format!("{}:{label}", id.0)),
                |d| {
                    if let Some(c) = d.object_mut(id).and_then(|o| column_params(&mut o.kind)) {
                        set(&mut c.pattern, v);
                    }
                },
            );
            if !crate::number_field::dragging(&resp) {
                st.doc.end_merge();
            }
        }
        if resp.drag_stopped() {
            st.doc.end_merge();
        }
    });
}

/// The column type and its settings, for a satin column or a line with a border.
fn column_section(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, params: &SatinParams, column: bool) {
    let mut pick = None;
    ui.horizontal(|ui| {
        crate::kit::field(ui, if column { tr("Column type") } else { tr("Stitches") })
            .on_hover_text(tr(words::COLUMN_HELP));
        egui::ComboBox::from_id_salt("column_type")
            .selected_text(tr(params.pattern.name()))
            .show_ui(ui, |ui| {
                for p in ColumnPattern::ALL {
                    let on = params.pattern.same_type(&p);
                    if ui
                        .selectable_label(on, tr(p.name()))
                        .on_hover_text(words::column_help(&p))
                        .clicked()
                        && !on
                    {
                        pick = Some(p);
                    }
                }
            })
            .response
            .on_hover_text(words::column_help(&params.pattern));
    });
    if let Some(p) = pick {
        crate::stitch_types::set_column(st, &[id], p);
    }
    let pattern = params.pattern;
    let set_spacing = |k: &mut ObjectKind, v: f64| {
        if let Some(c) = column_params(k) {
            c.spacing_mm = v;
        }
    };
    match pattern {
        ColumnPattern::Satin
        | ColumnPattern::Raised { .. }
        | ColumnPattern::Tatami { .. }
        | ColumnPattern::Contour { .. } => param_slider(
            ui,
            st,
            id,
            Param {
                key: "density",
                label: tr("Density"),
                range: 0.2..=1.5,
                word: (words::density, tr(words::DENSITY_HELP)),
            },
            params.spacing_mm,
            set_spacing,
        ),
        ColumnPattern::Zigzag
        | ColumnPattern::EStitch
        | ColumnPattern::Square
        | ColumnPattern::Coil
        | ColumnPattern::String { .. } => {
            let label = match pattern {
                ColumnPattern::Zigzag | ColumnPattern::String { .. } => tr("Spacing"),
                ColumnPattern::EStitch => tr("Prong spacing"),
                ColumnPattern::Square => tr("Tooth width"),
                _ => tr("Loop spacing"),
            };
            param_slider(
                ui,
                st,
                id,
                Param {
                    key: "density",
                    label,
                    range: 0.5..=5.0,
                    word: (words::open_spacing, tr(words::SPACING_HELP)),
                },
                params.spacing_mm,
                set_spacing,
            );
        }
        // The motif sets its own length from the width.
        ColumnPattern::Motif { .. } => {}
        ColumnPattern::ProgramSplit { .. } => param_slider(
            ui,
            st,
            id,
            Param {
                key: "density",
                label: tr("Density"),
                range: 0.2..=1.5,
                word: (words::density, tr(words::DENSITY_HELP)),
            },
            params.spacing_mm,
            set_spacing,
        ),
    }
    param_slider(
        ui,
        st,
        id,
        Param {
            key: "pull",
            label: tr("Pull compensation"),
            range: 0.0..=1.0,
            word: (words::pull, tr(words::PULL_HELP)),
        },
        params.pull_compensation_mm,
        |k, v| {
            if let Some(c) = column_params(k) {
                c.pull_compensation_mm = v;
            }
        },
    );
    match pattern {
        ColumnPattern::Satin | ColumnPattern::Raised { .. } | ColumnPattern::Square => param_slider(
            ui,
            st,
            id,
            Param {
                key: "split",
                label: tr("Split stitches over"),
                range: 1.0..=12.0,
                word: (words::split, tr(words::SPLIT_HELP)),
            },
            params.split_mm,
            |k, v| {
                if let Some(c) = column_params(k) {
                    c.split_mm = v;
                }
            },
        ),
        ColumnPattern::Tatami { stitch_mm } | ColumnPattern::Contour { stitch_mm } => param_slider(
            ui,
            st,
            id,
            Param {
                key: "pattern_len",
                label: tr("Stitch length"),
                range: 1.0..=7.0,
                word: (words::length, tr(words::LENGTH_HELP)),
            },
            stitch_mm,
            |k, v| {
                if let Some(c) = column_params(k)
                    && let ColumnPattern::Tatami { stitch_mm } | ColumnPattern::Contour { stitch_mm } = &mut c.pattern
                {
                    *stitch_mm = v;
                }
            },
        ),
        _ => {}
    }
    if matches!(
        pattern,
        ColumnPattern::Satin | ColumnPattern::Raised { .. } | ColumnPattern::Zigzag
    ) {
        lean_slider(ui, st, id, params.lean_deg);
    }
    if let Some(b) = params.active_band() {
        ui.weak(crate::i18n::fill("Band {} of {}", &[&(b.index + 1), &b.count]))
            .on_hover_text(tr(
                "This column sews one band of the width. Stitches > Patterns and Colors > Bands changes the bands.",
            ));
    }
    if let ColumnPattern::ProgramSplit { scale } = pattern {
        let name = params.split_pattern.clone().unwrap_or_default().name;
        split_pattern_ui(ui, st, id, &name, scale, true);
    }
    if let ColumnPattern::Motif { aspect } = pattern {
        motif_row(ui, st, &params.motif.clone().unwrap_or_default());
        fill_free_slider(ui, st, id, tr("Motif length"), aspect, 0.3..=4.0, |k, v| {
            if let Some(c) = column_params(k)
                && let ColumnPattern::Motif { aspect } = &mut c.pattern
            {
                *aspect = v;
            }
        });
    }
    if let ColumnPattern::String { chord_mm } = pattern {
        param_slider(
            ui,
            st,
            id,
            Param {
                key: "chord",
                label: tr("Chord length"),
                range: 1.0..=12.0,
                word: (words::width, tr(words::CHORD_HELP)),
            },
            chord_mm,
            |k, v| {
                if let Some(c) = column_params(k)
                    && let ColumnPattern::String { chord_mm } = &mut c.pattern
                {
                    *chord_mm = v;
                }
            },
        );
    }
    if let ColumnPattern::Raised { layers } = pattern {
        count_slider(ui, st, id, tr("Layers"), layers, 1..=5, |p, v| {
            if let ColumnPattern::Raised { layers } = p {
                *layers = v;
            }
        });
    }
    if column {
        let mut liquid = params.liquid;
        if ui
            .checkbox(&mut liquid, tr("Liquid"))
            .on_hover_text(tr(words::LIQUID_HELP))
            .changed()
        {
            st.doc.edit(tr("Change liquid"), |d| {
                if let Some(c) = d.object_mut(id).and_then(|o| column_params(&mut o.kind)) {
                    c.liquid = liquid;
                }
            });
        }
    }
    if matches!(pattern, ColumnPattern::Satin | ColumnPattern::Raised { .. }) {
        let mut short = params.short_stitches;
        if ui
            .checkbox(&mut short, tr("Short stitches at curves"))
            .on_hover_text(tr(words::SHORT_HELP))
            .changed()
        {
            st.doc.edit(tr("Change short stitches"), |d| {
                if let Some(c) = d.object_mut(id).and_then(|o| column_params(&mut o.kind)) {
                    c.short_stitches = short;
                }
            });
        }
    }
    let is_satin = matches!(
        st.doc.design().object(id).map(|o| &o.kind),
        Some(ObjectKind::Satin { .. })
    );
    if pattern.is_satin() {
        let mut puff = params.puff;
        if ui
            .checkbox(&mut puff, tr("Puff (3D foam)"))
            .on_hover_text(tr(words::PUFF_HELP))
            .changed()
        {
            crate::stitch_types::set_puff(st, &[id], puff);
        }
    }
    if is_satin && pattern.is_satin() {
        let mut omit = params.omit_last;
        if ui
            .checkbox(&mut omit, tr("Omit last stitch"))
            .on_hover_text(
                tr("The column ends one stitch early, on the other side. Use it where a column joins the next column, for a smoother join."),
            )
            .changed()
        {
            st.doc.edit(tr("Change last stitch"), |d| {
                if let Some(c) = d.object_mut(id).and_then(|o| column_params(&mut o.kind)) {
                    c.omit_last = omit;
                }
            });
        }
    }
    crate::effects_ui::column_effects(ui, st, id, params);
    crate::stitch_control::column_ui(ui, st, id, params);
    if params.active_band().is_some_and(|b| !b.sews_underlay()) {
        ui.weak(tr("The first band sews the underlay of the whole column."));
    } else {
        underlay_ui(ui, st, id, &params.underlay);
    }
}

/// The layers that **Own layers** starts with, for the underlay setting that
/// was selected before.
pub type StartLayers<'a> = &'a dyn Fn(&Underlay) -> Vec<emb_model::UnderlayLayer>;

/// A labeled list of the underlay settings; with `own`, also **Own layers**
/// (the caller shows their fields). Returns `true` if the user
/// selected another one. Custom layers show only when the value has them.
pub fn underlay_combo(ui: &mut egui::Ui, salt: &str, value: &mut Underlay, own: Option<StartLayers<'_>>) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Underlay")).on_hover_text(tr(words::UNDERLAY_HELP));
        egui::ComboBox::from_id_salt(salt)
            .selected_text(words::underlay(value))
            .show_ui(ui, |ui| {
                for u in [
                    Underlay::Light,
                    Underlay::Auto,
                    Underlay::Heavy,
                    Underlay::Double,
                    Underlay::Lace,
                    Underlay::None,
                    Underlay::Custom(Vec::new()),
                ] {
                    if own.is_none() && matches!(u, Underlay::Custom(_)) {
                        continue;
                    }
                    let on = std::mem::discriminant(value) == std::mem::discriminant(&u);
                    if ui
                        .selectable_label(on, words::underlay(&u))
                        .on_hover_text(words::underlay_help(&u))
                        .clicked()
                        && !on
                    {
                        *value = match (&u, own) {
                            (Underlay::Custom(_), Some(own)) => Underlay::Custom(own(value)),
                            _ => u,
                        };
                        changed = true;
                    }
                }
            })
            .response
            .on_hover_text(words::underlay_help(value));
    });
    changed
}

/// The change from slant `from` to slant `to` (degrees, horizontal and
/// vertical, in screen directions) about `anchor` (design coordinates), in
/// design coordinates. `rot` is the design rotation.
fn slant_change(
    rot: emb_geom::Transform,
    anchor: emb_geom::Point,
    from: (f64, f64),
    to: (f64, f64),
) -> emb_geom::Transform {
    use emb_geom::Transform;
    let skew = |(h, v): (f64, f64)| Transform {
        a: 1.0,
        b: emb_geom::math::tan(v.to_radians()),
        c: -emb_geom::math::tan(h.to_radians()),
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };
    let a = rot.apply(anchor);
    let about = |t: Transform| {
        Transform::translate(-a.x, -a.y)
            .then(t)
            .then(Transform::translate(a.x, a.y))
    };
    let undo = about(skew(from)).inverse().unwrap_or(Transform::IDENTITY);
    let inv = rot.inverse().unwrap_or(Transform::IDENTITY);
    rot.then(undo).then(about(skew(to))).then(inv)
}

/// Nine points in a square: the Scale from point of the selection. Returns
/// the point that was clicked.
fn scale_from_picker(ui: &mut egui::Ui, on: crate::manipulate::ScaleFrom) -> Option<crate::manipulate::ScaleFrom> {
    const STEP: f32 = 10.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(3.0 * STEP + 4.0, 3.0 * STEP + 4.0), egui::Sense::hover());
    let stroke = ui.visuals().widgets.inactive.fg_stroke;
    ui.painter().rect_stroke(
        rect.shrink(STEP / 2.0 + 2.0),
        0.0,
        egui::Stroke::new(1.0, stroke.color.gamma_multiply(0.5)),
        egui::StrokeKind::Middle,
    );
    let mut picked = None;
    for (p, name) in crate::manipulate::ScaleFrom::ALL {
        let c = rect.center() + egui::vec2(f32::from(p.x) * STEP, f32::from(p.y) * STEP);
        let id = ui.id().with(("scale_from", p.x, p.y));
        let r = ui.interact(
            egui::Rect::from_center_size(c, egui::Vec2::splat(STEP)),
            id,
            egui::Sense::click(),
        );
        let name = tr(name);
        let selected = p == on;
        r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, name));
        let color = if selected || r.hovered() {
            ui.visuals().selection.bg_fill
        } else {
            stroke.color
        };
        if selected {
            ui.painter().circle_filled(c, 3.5, color);
        } else {
            ui.painter().circle_stroke(c, 2.5, egui::Stroke::new(1.0, color));
        }
        if r.on_hover_text(name).clicked() {
            picked = Some(p);
        }
    }
    picked
}

/// The lock of the proportions: one lock for the property bar and Object
/// Properties.
fn lock_id() -> egui::Id {
    egui::Id::new("lock_ratio")
}

/// The place (from the hoop center) and the size of the objects `ids`, as
/// fields: in one row of the property bar (`bar`), or as a grid in Object
/// Properties.
pub fn box_fields(ui: &mut egui::Ui, st: &mut AppState, ids: &[ObjectId], bar: bool) {
    use emb_geom::{Point, Transform};
    use emb_model::edit::scale_about;

    let design = st.doc.design();
    let Some(b) = design.bbox_of(ids) else { return };
    let rot = design.rotation_transform();
    let inv = rot.inverse().unwrap_or(Transform::IDENTITY);
    let hoop_c = design.ruler_origin();
    let quarter = matches!(
        design.rotation,
        emb_model::Rotation::Deg90 | emb_model::Rotation::Deg270
    );
    let c = b.center();
    // The point that stays when the size changes.
    let anchor = st.settings.scale_from.point(design, b);
    let offset = rot.apply(c) - hoop_c;
    let (w, h) = if quarter {
        (b.height(), b.width())
    } else {
        (b.width(), b.height())
    };
    let key_base = format!("props-transform-{}", ids.first().map(|i| i.0).unwrap_or(0));

    let lock = ui.data_mut(|d| *d.get_persisted_mut_or(lock_id(), true));

    let mut new_x = offset.x;
    let mut new_y = offset.y;
    let mut new_w = w;
    let mut new_h = h;
    let mut stop = false;
    let mut changed: Option<&str> = None;
    let mut fields = |ui: &mut egui::Ui| {
        let mut field = |ui: &mut egui::Ui, label: &str, v: &mut f64, min: f64, which: &'static str| {
            ui.label(label);
            let r = ui.add(
                crate::workspace::drag(v)
                    .speed(0.1)
                    .range(min..=10_000.0)
                    // A straight line has no height: show 0, do not change it.
                    .clamp_existing_to_range(false)
                    .length()
                    .fixed_decimals(1),
            );
            if r.changed() {
                changed = Some(which);
            }
            if r.drag_stopped() || r.lost_focus() {
                stop = true;
            }
        };
        field(ui, "X", &mut new_x, -10_000.0, "x");
        field(ui, "Y", &mut new_y, -10_000.0, "y");
        if !bar {
            ui.end_row();
        }
        field(ui, "W", &mut new_w, 0.5, "w");
        field(ui, "H", &mut new_h, 0.5, "h");
    };
    if bar {
        fields(ui);
        // The lock of the proportions, beside the size.
        let icon = if lock {
            egui_phosphor::regular::LOCK_SIMPLE
        } else {
            egui_phosphor::regular::LOCK_SIMPLE_OPEN
        };
        let r = ui
            .selectable_label(lock, icon)
            .on_hover_text(tr("Keep proportions: the width and the height change together."));
        if crate::a11y::named_toggle(r, tr("Lock the proportions"), lock).clicked() {
            ui.data_mut(|d| d.insert_persisted(lock_id(), !lock));
        }
    } else {
        egui::Grid::new("transform_grid")
            .num_columns(4)
            .spacing([6.0, 4.0])
            .show(ui, fields);
    }

    if let Some(which) = changed {
        let t = match which {
            "x" | "y" => {
                let target = inv.apply(hoop_c + Point::new(new_x, new_y));
                let d = target - c;
                Transform::translate(d.x, d.y)
            }
            _ => {
                // Screen factors, then map to design axes.
                let (mut fx, mut fy) = (new_w / w.max(1e-9), new_h / h.max(1e-9));
                if lock {
                    let f = if which == "w" { fx } else { fy };
                    fx = f;
                    fy = f;
                }
                // A line has no height or width; do not scale that axis.
                if w < 1e-9 {
                    fx = 1.0;
                }
                if h < 1e-9 {
                    fy = 1.0;
                }
                let (sx, sy) = if quarter { (fy, fx) } else { (fx, fy) };
                scale_about(anchor, sx, sy)
            }
        };
        let label = if matches!(which, "x" | "y") { "Move" } else { "Resize" };
        let ids = ids.to_vec();
        st.warn_sketch_scale(&ids, &t);
        st.doc
            .edit_merged(label, MergeKey::new(format!("{key_base}-{which}")), |d| {
                d.transform_objects(&ids, &t)
            });
    }
    if stop {
        st.doc.end_merge();
    }
}

/// Position, size, rotation and mirror for the selection, in screen
/// directions (the design-level rotation is taken into account).
/// X and Y are the center of the selection, measured from the hoop center.
fn transform_section(ui: &mut egui::Ui, st: &mut AppState, ids: &[ObjectId]) {
    box_fields(ui, st, ids, false);
    let design = st.doc.design();
    let Some(b) = design.bbox_of(ids) else { return };
    let rot = design.rotation_transform();
    // The point that stays when the slant changes.
    let anchor = st.settings.scale_from.point(design, b);
    let key_base = format!("props-transform-{}", ids.first().map(|i| i.0).unwrap_or(0));
    let mut lock = ui.data_mut(|d| *d.get_persisted_mut_or(lock_id(), true));
    ui.horizontal(|ui| {
        if ui.checkbox(&mut lock, tr("Keep proportions")).changed() {
            ui.data_mut(|d| d.insert_persisted(lock_id(), lock));
        }
        ui.add_space(12.0);
        ui.label(tr("Scale from")).on_hover_text(tr(
            "The point that stays in place when you change the size here or with the handles on the canvas. \
             Alt while you drag a handle: from the opposite side.",
        ));
        if let Some(from) = scale_from_picker(ui, st.settings.scale_from) {
            let mut s = st.settings.clone();
            s.scale_from = from;
            st.set_settings(s);
        }
    });

    // Slant (owner request, 2026-11-13, ADR 0092): in screen directions,
    // about the Scale from point. The fields show the slant of the change
    // in progress, and go back to 0 when it ends.
    let slant_id = ui.id().with(("slant", key_base.as_str()));
    let (h0, v0): (f64, f64) = ui.data(|d| d.get_temp(slant_id).unwrap_or((0.0, 0.0)));
    let (mut h1, mut v1) = (h0, v0);
    let mut slant_stop = false;
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Slant")).on_hover_text(tr(
            "Slant the selection, in degrees: ↔ moves the top to the right, ↕ moves the right side down. The Scale from point stays.",
        ));
        for (v, arrow) in [(&mut h1, "↔"), (&mut v1, "↕")] {
            ui.label(arrow);
            let r = ui.add(
                crate::workspace::drag(v)
                    .speed(0.5)
                    .range(-60.0..=60.0)
                    .suffix("°")
                    .fixed_decimals(1),
            );
            if r.drag_stopped() || r.lost_focus() {
                slant_stop = true;
            }
        }
    });
    if (h1, v1) != (h0, v0) {
        let t = slant_change(rot, anchor, (h0, v0), (h1, v1));
        let ids = ids.to_vec();
        st.warn_sketch_scale(&ids, &t);
        st.doc
            .edit_merged(tr("Slant"), MergeKey::new(format!("{key_base}-slant")), |d| {
                d.transform_objects(&ids, &t)
            });
        ui.data_mut(|d| d.insert_temp(slant_id, (h1, v1)));
    }
    if slant_stop {
        ui.data_mut(|d| d.remove::<(f64, f64)>(slant_id));
        st.doc.end_merge();
    }

    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Rotate"));
        for (text, deg) in [("⟲ 90°", -90.0), ("⟲ 15°", -15.0), ("⟳ 15°", 15.0), ("⟳ 90°", 90.0)] {
            if ui.small_button(text).clicked() {
                st.rotate_selection(deg);
            }
        }
    });
    // The row can be wider than a narrow panel: it goes on in a new line.
    ui.horizontal_wrapped(|ui| {
        crate::kit::field(ui, tr("Mirror"));
        if ui.small_button(tr("↔ Left-right")).clicked() {
            st.mirror_selection(true);
        }
        if ui.small_button(tr("↕ Up-down")).clicked() {
            st.mirror_selection(false);
        }
        if ui.small_button(tr("Center in Hoop")).clicked() {
            st.center_in_hoop();
        }
    });
}

/// The fill type and its settings.
fn fill_section(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, params: &FillParams) {
    let mut pick = None;
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Fill type")).on_hover_text(tr(words::FILL_HELP));
        egui::ComboBox::from_id_salt("fill_type")
            .selected_text(tr(params.pattern.name()))
            .show_ui(ui, |ui| {
                for p in FillPattern::all() {
                    let on = params.pattern.same_type(&p);
                    if ui
                        .selectable_label(on, tr(p.name()))
                        .on_hover_text(words::fill_help(&p))
                        .clicked()
                        && !on
                    {
                        pick = Some(p);
                    }
                }
            })
            .response
            .on_hover_text(words::fill_help(&params.pattern));
    });
    if let Some(p) = pick {
        crate::stitch_types::set_fill(st, &[id], p);
    }
    // A satin fill sews all its stitches at one angle: To Satin makes the
    // fill again as a column that turns with its shape (a ring column for a
    // ring; the owner's request of 2026-12-07).
    if params.pattern
        == (FillPattern::Columns {
            column: ColumnPattern::Satin,
        })
        && st.selection.single() == Some(id)
    {
        let cmd = crate::ribbon::Cmd::Convert(emb_model::ConvertTo::Satin);
        let (_, title, help) = cmd.meta();
        if ui
            .button(crate::i18n::fill("{}: a column that turns with the shape", &[&title]))
            .on_hover_text(help)
            .clicked()
        {
            st.convert_vectors(emb_model::ConvertTo::Satin);
        }
    }
    let pattern = &params.pattern;
    let set_fill = |k: &mut ObjectKind, f: &dyn Fn(&mut FillParams)| {
        if let ObjectKind::Fill { params, .. } = k {
            f(params);
        }
    };
    let column = match pattern {
        FillPattern::Columns { column } => Some(*column),
        _ => None,
    };
    let satin_like = column.is_some_and(|c| !c.is_open());
    type Word = fn(f64) -> &'static str;
    let spacing: Option<(&str, Word, RangeInclusive<f64>)> = match pattern {
        FillPattern::CrossStitch { .. } => None,
        FillPattern::Columns { column } => Some(match column {
            ColumnPattern::EStitch => (tr("Prong spacing"), words::open_spacing, 0.5..=5.0),
            ColumnPattern::Coil => (tr("Loop spacing"), words::open_spacing, 0.5..=5.0),
            ColumnPattern::Zigzag => (tr("Spacing"), words::open_spacing, 0.5..=5.0),
            _ => (tr("Density"), words::density, 0.2..=1.5),
        }),
        FillPattern::IslandCoil => Some((tr("Ring width"), words::open_spacing, 0.8..=5.0)),
        FillPattern::String => Some((tr("Point spacing"), words::open_spacing, 0.5..=5.0)),
        FillPattern::Maze | FillPattern::Stipple { .. } => Some((tr("Spacing"), words::open_spacing, 0.5..=5.0)),
        FillPattern::Laydown { .. } => Some((tr("Spacing"), words::open_spacing, 0.8..=5.0)),
        FillPattern::Motif { .. } => Some((tr("Row spacing"), words::open_spacing, 1.0..=30.0)),
        FillPattern::DoubleSquare { .. } => Some((tr("Spacing"), words::open_spacing, 0.3..=3.0)),
        FillPattern::Tartan { .. } => Some((tr("Row spacing"), words::open_spacing, 0.4..=3.0)),
        FillPattern::Meander { .. } => Some((tr("Tile size"), words::open_spacing, 0.8..=8.0)),
        FillPattern::Mesh { .. } => Some((tr("Hole size"), words::open_spacing, 0.8..=5.0)),
        _ => Some((tr("Density"), words::density, 0.2..=1.0)),
    };
    if let Some((label, word, range)) = spacing {
        param_slider(
            ui,
            st,
            id,
            Param {
                key: "density",
                label,
                range,
                word: (word, tr(words::DENSITY_HELP)),
            },
            params.spacing_mm,
            |k, v| set_fill(k, &|p| p.spacing_mm = v),
        );
    }
    let length: Option<(&str, Word, RangeInclusive<f64>)> = match pattern {
        FillPattern::CrossStitch { .. } | FillPattern::ProgramSplit { .. } | FillPattern::FlexiSplit { .. } => None,
        FillPattern::UserSplit { .. } => Some((tr("Longest stitch"), words::length, 1.0..=12.0)),
        FillPattern::Columns { .. } if satin_like => Some((tr("Split stitches over"), words::split, 1.0..=12.0)),
        FillPattern::Columns { .. } => None,
        FillPattern::IslandCoil => Some((tr("Loop spacing"), words::length, 1.0..=7.0)),
        FillPattern::Motif { .. } => Some((tr("Longest stitch"), words::length, 1.0..=7.0)),
        _ => Some((tr("Stitch length"), words::length, 1.0..=7.0)),
    };
    if let Some((label, word, range)) = length {
        param_slider(
            ui,
            st,
            id,
            Param {
                key: "len",
                label,
                range,
                word: (word, tr(words::LENGTH_HELP)),
            },
            params.stitch_length_mm,
            |k, v| set_fill(k, &|p| p.stitch_length_mm = v),
        );
    }
    if satin_like
        || matches!(
            pattern,
            FillPattern::Tatami
                | FillPattern::Florentine { .. }
                | FillPattern::Square
                | FillPattern::DoubleSquare { .. }
                | FillPattern::ProgramSplit { .. }
                | FillPattern::FlexiSplit { .. }
                | FillPattern::UserSplit { .. }
                | FillPattern::Tartan { .. }
                | FillPattern::Gradient { .. }
        )
    {
        param_slider(
            ui,
            st,
            id,
            Param {
                key: "pull",
                label: tr("Pull compensation"),
                range: 0.0..=1.0,
                word: (words::pull, tr(words::PULL_HELP)),
            },
            params.pull_compensation_mm,
            |k, v| set_fill(k, &|p| p.pull_compensation_mm = v),
        );
    }
    let uses_angle = match pattern {
        FillPattern::Tatami
        | FillPattern::Contour
        | FillPattern::Columns { .. }
        | FillPattern::Square
        | FillPattern::DoubleSquare { .. }
        | FillPattern::Laydown { .. }
        | FillPattern::ProgramSplit { .. }
        | FillPattern::FlexiSplit { .. }
        | FillPattern::UserSplit { .. }
        | FillPattern::Tartan { .. }
        | FillPattern::Gradient { .. }
        | FillPattern::Meander { .. }
        | FillPattern::Mesh { .. } => true,
        FillPattern::Florentine { guide } => guide.is_empty(),
        FillPattern::Guided { guides } => guides.is_empty(),
        _ => false,
    };
    // A direction line sets the stitch angle instead.
    if let Some(dir) = &params.direction {
        let mut angle = dir.angle_deg;
        let mut remove = false;
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Angle to the direction line"))
                .on_hover_text(tr("90°: the stitches go square across the direction line."));
            let resp = ui.add(
                crate::workspace::slider(&mut angle, 1.0..=179.0)
                    .clamping(egui::SliderClamping::Edits)
                    .suffix("°")
                    .fixed_decimals(0),
            );
            remove = ui
                .small_button(tr("Remove line"))
                .on_hover_text(tr("The stitches go at the fill angle again."))
                .clicked();
            if resp.changed() {
                st.doc.edit_merged(
                    tr("Change direction angle"),
                    MergeKey::new(format!("{}:dir", id.0)),
                    |d| {
                        if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind)
                            && let Some(dir) = &mut params.direction
                        {
                            dir.angle_deg = angle;
                        }
                    },
                );
                if !crate::number_field::dragging(&resp) {
                    st.doc.end_merge();
                }
            }
            if resp.drag_stopped() {
                st.doc.end_merge();
            }
        });
        if remove {
            st.doc.edit(tr("Remove direction line"), |d| {
                if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                    params.direction = None;
                }
            });
        }
    }
    if uses_angle && params.direction.is_none() {
        let mut angle = params.angle_deg;
        ui.horizontal_wrapped(|ui| {
            crate::kit::field(ui, tr("Angle")).on_hover_text(tr(words::ANGLE_HELP));
            let resp = ui.add(
                crate::workspace::slider(&mut angle, 0.0..=179.0)
                    .clamping(egui::SliderClamping::Edits)
                    .suffix("°")
                    .fixed_decimals(0),
            );
            words::after_slider(ui, &resp, words::angle(angle));
            if resp.changed() {
                st.doc
                    .edit_merged(tr("Change angle"), MergeKey::new(format!("{}:angle", id.0)), |d| {
                        if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                            params.angle_deg = angle;
                        }
                    });
                if !crate::number_field::dragging(&resp) {
                    st.doc.end_merge();
                }
            }
            if resp.drag_stopped() {
                st.doc.end_merge();
            }
        });
    }
    match pattern {
        FillPattern::Columns {
            column: ColumnPattern::Raised { layers },
        } => fill_slider(
            ui,
            st,
            id,
            FillSetting {
                label: tr("Layers"),
                range: 1.0..=5.0,
                suffix: "",
            },
            f64::from(*layers),
            |p, v| {
                if let FillPattern::Columns {
                    column: ColumnPattern::Raised { layers },
                } = p
                {
                    *layers = v.round() as u32;
                }
            },
        ),
        FillPattern::DoubleSquare { angle_deg } => fill_slider(
            ui,
            st,
            id,
            FillSetting {
                label: tr("Second layer"),
                range: 0.0..=179.0,
                suffix: "°",
            },
            *angle_deg,
            |p, v| {
                if let FillPattern::DoubleSquare { angle_deg } = p {
                    *angle_deg = v;
                }
            },
        ),
        FillPattern::Mesh { angle_deg } => fill_slider(
            ui,
            st,
            id,
            FillSetting {
                label: tr("Second layer"),
                range: 30.0..=150.0,
                suffix: "°",
            },
            *angle_deg,
            |p, v| {
                if let FillPattern::Mesh { angle_deg } = p {
                    *angle_deg = v;
                }
            },
        ),
        FillPattern::Laydown { layers, angle_deg } => {
            fill_slider(
                ui,
                st,
                id,
                FillSetting {
                    label: tr("Layers"),
                    range: 1.0..=2.0,
                    suffix: "",
                },
                f64::from(*layers),
                |p, v| {
                    if let FillPattern::Laydown { layers, .. } = p {
                        *layers = v.round() as u32;
                    }
                },
            );
            if *layers >= 2 {
                fill_slider(
                    ui,
                    st,
                    id,
                    FillSetting {
                        label: tr("Second layer"),
                        range: 0.0..=179.0,
                        suffix: "°",
                    },
                    *angle_deg,
                    |p, v| {
                        if let FillPattern::Laydown { angle_deg, .. } = p {
                            *angle_deg = v;
                        }
                    },
                );
            }
        }
        FillPattern::CrossStitch { cell_mm, style, passes } => {
            fill_slider(
                ui,
                st,
                id,
                FillSetting {
                    label: tr("Cross size"),
                    range: 1.0..=8.0,
                    suffix: " mm",
                },
                *cell_mm,
                |p, v| {
                    if let FillPattern::CrossStitch { cell_mm, .. } = p {
                        *cell_mm = v;
                    }
                },
            );
            let mut new_style = *style;
            let mut bold = *passes >= 3;
            let mut changed = false;
            ui.horizontal(|ui| {
                crate::kit::field(ui, tr("Crosses"));
                for (s, name) in [
                    (CrossStyle::Full, "X"),
                    (CrossStyle::Diagonal, "/"),
                    (CrossStyle::Upright, "+"),
                ] {
                    changed |= ui.selectable_value(&mut new_style, s, name).changed();
                }
                changed |= ui
                    .checkbox(&mut bold, tr("Bold"))
                    .on_hover_text(tr("Each leg three times, for a thicker cross."))
                    .changed();
            });
            if changed {
                st.doc.edit(tr("Change crosses"), |d| {
                    if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind)
                        && let FillPattern::CrossStitch { style, passes, .. } = &mut params.pattern
                    {
                        *style = new_style;
                        *passes = if bold { 3 } else { 1 };
                    }
                });
            }
        }
        FillPattern::Motif {
            motif,
            length_mm,
            height_mm,
            stagger,
            gradient,
            globe,
        } => {
            motif_row(ui, st, motif);
            fill_slider(
                ui,
                st,
                id,
                FillSetting {
                    label: tr("Motif length"),
                    range: 1.0..=30.0,
                    suffix: " mm",
                },
                *length_mm,
                |p, v| {
                    if let FillPattern::Motif { length_mm, .. } = p {
                        *length_mm = v;
                    }
                },
            );
            fill_slider(
                ui,
                st,
                id,
                FillSetting {
                    label: tr("Motif height"),
                    range: 0.5..=20.0,
                    suffix: " mm",
                },
                *height_mm,
                |p, v| {
                    if let FillPattern::Motif { height_mm, .. } = p {
                        *height_mm = v;
                    }
                },
            );
            fill_slider(
                ui,
                st,
                id,
                FillSetting {
                    label: tr("Row offset"),
                    range: 0.0..=1.0,
                    suffix: " of a motif",
                },
                *stagger,
                |p, v| {
                    if let FillPattern::Motif { stagger, .. } = p {
                        *stagger = v;
                    }
                },
            );
            fill_slider(
                ui,
                st,
                id,
                FillSetting {
                    label: tr("Gradient"),
                    range: 0.25..=4.0,
                    suffix: " × size",
                },
                *gradient,
                |p, v| {
                    if let FillPattern::Motif { gradient, .. } = p {
                        *gradient = v;
                    }
                },
            );
            let mut ball = *globe;
            if ui
                .checkbox(&mut ball, tr("3D warp (ball)"))
                .on_hover_text(tr("The rows bend like a ball: large in the middle, small at the edge."))
                .changed()
            {
                st.doc.edit(tr("Change 3D warp"), |d| {
                    if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind)
                        && let FillPattern::Motif { globe, .. } = &mut params.pattern
                    {
                        *globe = ball;
                    }
                });
            }
        }
        FillPattern::Stipple { style } => {
            let mut new_style = *style;
            let mut changed = false;
            ui.horizontal(|ui| {
                crate::kit::field(ui, tr("Line"));
                for (s, name) in [
                    (RunStyle::Run, tr("Run")),
                    (RunStyle::Backstitch, tr("Backstitch")),
                    (RunStyle::Stemstitch, tr("Stem stitch")),
                ] {
                    changed |= ui.selectable_value(&mut new_style, s, name).changed();
                }
            });
            if changed {
                st.doc.edit(tr("Change stipple line"), |d| {
                    if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                        params.pattern = FillPattern::Stipple { style: new_style };
                    }
                });
            }
        }
        _ => {}
    }
    match pattern {
        FillPattern::ProgramSplit { pattern: pat, scale } | FillPattern::FlexiSplit { pattern: pat, scale } => {
            split_pattern_ui(ui, st, id, &pat.name, *scale, false)
        }
        FillPattern::UserSplit { lines } => {
            ui.horizontal(|ui| {
                if lines.is_empty() {
                    ui.weak(tr("No split lines: the rows are split at the stitch length."))
                        .on_hover_text(tr(words::SPLIT_LINES_HELP));
                } else {
                    ui.label(crate::i18n::fill("{} split lines", &[&(lines.len())]))
                        .on_hover_text(tr(words::SPLIT_LINES_HELP));
                    if ui.button(tr("Remove Split Lines")).clicked() {
                        st.doc.edit(tr("Remove Split Lines"), |d| {
                            if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                                params.pattern = FillPattern::UserSplit { lines: Vec::new() };
                            }
                        });
                    }
                }
            });
        }
        FillPattern::Radial { center } => radial_center_ui(ui, st, id, *center, false),
        FillPattern::Circular { center } => radial_center_ui(ui, st, id, *center, true),
        FillPattern::Meander { tile } => {
            let mut new_tile = *tile;
            let mut changed = false;
            ui.horizontal(|ui| {
                crate::kit::field(ui, tr("Tiles")).on_hover_text(tr(words::TILE_HELP));
                for t in emb_model::MeanderTile::ALL {
                    changed |= ui.selectable_value(&mut new_tile, t, tr(t.name())).changed();
                }
            });
            if changed {
                st.doc.edit(tr("Change meander tiles"), |d| {
                    if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                        params.pattern = FillPattern::Meander { tile: new_tile };
                    }
                });
            }
        }
        FillPattern::Guided { guides } => {
            ui.horizontal(|ui| {
                if guides.is_empty() {
                    ui.weak(tr("No guide lines: the rows are straight."))
                        .on_hover_text(tr(words::GUIDE_HELP));
                } else {
                    ui.label(crate::i18n::fill("{} guide lines", &[&(guides.len())]))
                        .on_hover_text(tr(words::GUIDE_HELP));
                    if ui.button(tr("Remove Guides")).clicked() {
                        st.doc.edit(tr("Remove guide lines"), |d| {
                            if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                                params.pattern = FillPattern::Guided { guides: Vec::new() };
                            }
                        });
                    }
                }
            });
        }
        FillPattern::Tartan { sett, color } => {
            let code = sett.colors.get(*color as usize).cloned().unwrap_or_default();
            let (name, _) = emb_model::tartan::code_color(&code);
            ui.label(crate::i18n::fill("Sett: {}", &[&sett.text()]));
            ui.horizontal(|ui| {
                ui.weak(crate::i18n::fill("This fill sews the stripes of {}.", &[&tr(&name)]));
                if ui.button(tr("Tartan…")).clicked() {
                    st.color_fills.open = true;
                    st.color_fills.gradient = false;
                }
            });
        }
        FillPattern::Gradient { stops, color, .. } => {
            let at = stops.get(*color as usize).copied().unwrap_or(0.0) * 100.0;
            ui.horizontal(|ui| {
                ui.weak(crate::i18n::fill(
                    "Color {} of {}, at {} %.",
                    &[&(*color + 1), &stops.len(), &format!("{at:.0}")],
                ));
                if ui.button(tr("Gradient…")).clicked() {
                    st.color_fills.open = true;
                    st.color_fills.gradient = true;
                }
            });
        }
        FillPattern::Florentine { guide } => {
            ui.horizontal(|ui| {
                if guide.is_empty() {
                    ui.weak(tr("No guide line: the rows are straight."))
                        .on_hover_text(tr(words::GUIDE_HELP));
                } else {
                    ui.label(crate::i18n::fill("Guide line: {} points", &[&(guide.len())]))
                        .on_hover_text(tr(words::GUIDE_HELP));
                    if ui.button(tr("Remove guide")).clicked() {
                        st.doc.edit(tr("Remove guide line"), |d| {
                            if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                                params.pattern = FillPattern::Florentine { guide: Vec::new() };
                            }
                        });
                    }
                }
            });
        }
        _ => {}
    }
    if pattern.takes_stamps() {
        stamps_ui(ui, st, id, params);
    }
    crate::effects_ui::fill_effects(ui, st, id, params);
    crate::stitch_control::rows_ui(ui, st, id, params);
    crate::stitch_control::sections_ui(ui, st, id, params);
    underlay_ui(ui, st, id, &params.underlay);
    crate::stitch_control::by_section_ui(ui, st, id, params);
}

/// The program-split pattern and its scale, of a fill (or of a column).
fn split_pattern_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, current: &str, scale: f64, column: bool) {
    let mut pick = None;
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Pattern")).on_hover_text(tr(words::SPLIT_PATTERN_HELP));
        egui::ComboBox::from_id_salt("split_pattern")
            .selected_text(tr(current))
            .height(360.0)
            .show_ui(ui, |ui| {
                // A picture of each pattern: its needle points.
                egui::Grid::new("split_pattern_grid")
                    .spacing([6.0, 6.0])
                    .show(ui, |ui| {
                        for (i, p) in emb_model::split::split_patterns().into_iter().enumerate() {
                            let on = p.name == current;
                            let clicked = crate::item_pictures::cell(ui, on, &p.name, |painter, rect, ink| {
                                crate::item_pictures::pattern(painter, rect, &p, 4.0, ink)
                            })
                            .clicked();
                            if clicked && !on {
                                pick = Some(p);
                            }
                            if i % crate::item_pictures::COLUMNS == crate::item_pictures::COLUMNS - 1 {
                                ui.end_row();
                            }
                        }
                    });
            });
        if ui
            .small_button(tr("Families…"))
            .on_hover_text(tr(
                "Make a pattern of your own from a family: choose the family and change its numbers.",
            ))
            .clicked()
        {
            st.families_window.show(emb_model::family::Kind::Split);
        }
    });
    if let Some(p) = pick {
        st.doc
            .edit(crate::i18n::fill("Pattern {}", &[&crate::i18n::tr(&p.name)]), |d| {
                let Some(o) = d.object_mut(id) else { return };
                match &mut o.kind {
                    ObjectKind::Fill { params, .. } => match &mut params.pattern {
                        FillPattern::ProgramSplit { pattern, .. } | FillPattern::FlexiSplit { pattern, .. } => {
                            *pattern = p
                        }
                        _ => {}
                    },
                    k => {
                        if let Some(c) = column_params(k) {
                            c.split_pattern = Some(p);
                        }
                    }
                }
            });
    }
    let set = move |k: &mut ObjectKind, v: f64| match k {
        ObjectKind::Fill { params, .. } => match &mut params.pattern {
            FillPattern::ProgramSplit { scale, .. } | FillPattern::FlexiSplit { scale, .. } => *scale = v,
            _ => {}
        },
        k => {
            if column
                && let Some(c) = column_params(k)
                && let ColumnPattern::ProgramSplit { scale } = &mut c.pattern
            {
                *scale = v;
            }
        }
    };
    let mut v = scale;
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Pattern size"));
        let resp = ui.add(
            crate::workspace::slider(&mut v, 0.5..=4.0)
                .clamping(egui::SliderClamping::Edits)
                .suffix(" ×")
                .fixed_decimals(2),
        );
        if resp.changed() {
            st.doc.edit_merged(
                tr("Change pattern size"),
                MergeKey::new(format!("{}:split_scale", id.0)),
                |d| {
                    if let Some(o) = d.object_mut(id) {
                        set(&mut o.kind, v);
                    }
                },
            );
            if !crate::number_field::dragging(&resp) {
                st.doc.end_merge();
            }
        }
        if resp.drag_stopped() {
            st.doc.end_merge();
        }
    });
}

/// The carving stamps of a fill: add, size, turn, move and remove.
fn stamps_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, params: &FillParams) {
    ui.separator();
    ui.strong(tr("Carving stamps")).on_hover_text(tr(words::STAMP_HELP));
    let middle = st
        .doc
        .design()
        .object(id)
        .and_then(|o| o.control_bbox())
        .map(|b| b.center())
        .unwrap_or_default();
    let mut remove = None;
    for (i, s) in params.stamps.iter().enumerate() {
        ui.horizontal(|ui| {
            crate::kit::field(ui, crate::i18n::tr(&s.stamp.name));
            if ui.small_button(tr("Remove")).clicked() {
                remove = Some(i);
            }
        });
        let fields = [
            (tr("Size"), s.size_mm, 2.0..=150.0, " mm"),
            (tr("Turn"), s.angle_deg, -180.0..=180.0, "°"),
            (tr("Right"), s.center.x - middle.x, -150.0..=150.0, " mm"),
            (tr("Down"), s.center.y - middle.y, -150.0..=150.0, " mm"),
        ];
        for (k, (label, value, range, suffix)) in fields.into_iter().enumerate() {
            let mut v = value;
            ui.horizontal(|ui| {
                crate::kit::field(ui, label);
                let resp = ui.add(
                    crate::workspace::slider(&mut v, range)
                        .clamping(egui::SliderClamping::Edits)
                        .unit_decimals(suffix, 1),
                );
                if resp.changed() {
                    st.doc.edit_merged(
                        tr("Change stamp"),
                        MergeKey::new(format!("{}:stamp:{i}:{k}", id.0)),
                        |d| {
                            if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind)
                                && let Some(s) = params.stamps.get_mut(i)
                            {
                                match k {
                                    0 => s.size_mm = v,
                                    1 => s.angle_deg = v,
                                    2 => s.center.x = middle.x + v,
                                    _ => s.center.y = middle.y + v,
                                }
                            }
                        },
                    );
                    if !crate::number_field::dragging(&resp) {
                        st.doc.end_merge();
                    }
                }
                if resp.drag_stopped() {
                    st.doc.end_merge();
                }
            });
        }
    }
    if let Some(i) = remove {
        st.doc.edit(tr("Remove stamp"), |d| {
            if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind)
                && i < params.stamps.len()
            {
                params.stamps.remove(i);
            }
        });
    }
    let mut add = None;
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("add_stamp")
            .selected_text(tr("Add a stamp…"))
            .height(360.0)
            .show_ui(ui, |ui| {
                // A picture of each stamp: its lines.
                egui::Grid::new("stamp_grid").spacing([6.0, 6.0]).show(ui, |ui| {
                    for (i, s) in emb_model::split::stamps().into_iter().enumerate() {
                        let clicked = crate::item_pictures::cell(ui, false, &s.name, |painter, rect, ink| {
                            crate::item_pictures::stamp(painter, rect, &s, ink)
                        })
                        .clicked();
                        if clicked {
                            add = Some(s);
                        }
                        if i % crate::item_pictures::COLUMNS == crate::item_pictures::COLUMNS - 1 {
                            ui.end_row();
                        }
                    }
                });
            });
        if ui
            .small_button(tr("Families…"))
            .on_hover_text(tr(
                "Make a stamp of your own from a family: choose the family and change its numbers.",
            ))
            .clicked()
        {
            st.families_window.show(emb_model::family::Kind::Stamp);
        }
    });
    if let Some(stamp) = add {
        let size = st
            .doc
            .design()
            .object(id)
            .and_then(|o| o.control_bbox())
            .map_or(20.0, |b| (b.width().min(b.height()) * 0.6).max(5.0));
        st.doc
            .edit(crate::i18n::fill("Stamp {}", &[&crate::i18n::tr(&stamp.name)]), |d| {
                if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                    params.stamps.push(emb_model::StampPlacement {
                        stamp,
                        center: middle,
                        size_mm: size,
                        angle_deg: 0.0,
                    });
                }
            });
    }
}

/// The center of a radial or a circular fill, as an offset from the middle
/// of the shape.
fn radial_center_ui(
    ui: &mut egui::Ui,
    st: &mut AppState,
    id: ObjectId,
    center: Option<emb_geom::Point>,
    circular: bool,
) {
    let pattern = move |center| {
        if circular {
            FillPattern::Circular { center }
        } else {
            FillPattern::Radial { center }
        }
    };
    let Some(middle) = st
        .doc
        .design()
        .object(id)
        .and_then(|o| o.control_bbox())
        .map(|b| b.center())
    else {
        return;
    };
    let off = center.map_or(emb_geom::Point::ZERO, |c| c - middle);
    let (mut x, mut y) = (off.x, off.y);
    let mut changed = false;
    let mut stop = false;
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Center")).on_hover_text(tr(words::CENTER_HELP));
        for v in [&mut x, &mut y] {
            let r = ui.add(crate::workspace::drag(v).speed(0.2).length().fixed_decimals(1));
            changed |= r.changed();
            stop |= r.drag_stopped() || r.lost_focus();
        }
        if center.is_some() && ui.small_button(tr("Middle")).clicked() {
            st.doc.edit(tr("Fill center"), |d| {
                if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                    params.pattern = pattern(None);
                }
            });
        }
    });
    if changed {
        let c = middle + emb_geom::Point::new(x, y);
        st.doc
            .edit_merged(tr("Fill center"), MergeKey::new(format!("{}:radial", id.0)), |d| {
                if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                    params.pattern = pattern(Some(c));
                }
            });
    }
    if stop {
        st.doc.end_merge();
    }
}

/// What the slider of a fill type setting shows: its label, its range and
/// its unit (none: whole numbers).
struct FillSetting<'a> {
    label: &'a str,
    range: RangeInclusive<f64>,
    suffix: &'a str,
}

/// A slider for a setting of the fill type. A drag is one undo step.
fn fill_slider(
    ui: &mut egui::Ui,
    st: &mut AppState,
    id: ObjectId,
    setting: FillSetting,
    value: f64,
    set: impl FnOnce(&mut FillPattern, f64),
) {
    let FillSetting { label, range, suffix } = setting;
    let mut v = value;
    let whole = suffix.is_empty();
    ui.horizontal(|ui| {
        crate::kit::field(ui, label);
        let slider = crate::workspace::slider(&mut v, range).clamping(egui::SliderClamping::Edits);
        let slider = if whole {
            slider.step_by(1.0).fixed_decimals(0)
        } else {
            slider.unit_decimals(suffix, 1)
        };
        let resp = ui.add(slider);
        if resp.changed() {
            st.doc.edit_merged(
                crate::i18n::fill("Change {}", &[&crate::i18n::in_sentence(label)]),
                MergeKey::new(format!("{}:fill:{label}", id.0)),
                |d| {
                    if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                        set(&mut params.pattern, v);
                    }
                },
            );
            if !crate::number_field::dragging(&resp) {
                st.doc.end_merge();
            }
        }
        if resp.drag_stopped() {
            st.doc.end_merge();
        }
    });
}

/// The lean of the top stitches of a column (P22 Milestone 4, ADR 0171).
/// A band of a column of bands changes the lean of all the bands, so that
/// their stitches meet. A drag is one undo step.
fn lean_slider(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, value: f64) {
    let max = emb_model::object::MAX_LEAN_DEG;
    let mut v = value;
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Lean")).on_hover_text(tr(
            "The angle of the top stitches from square across the column. 0°: square. The underlay does not lean.",
        ));
        let resp = ui.add(
            crate::workspace::slider(&mut v, -max..=max)
                .clamping(egui::SliderClamping::Edits)
                .suffix("°")
                .fixed_decimals(0),
        );
        if resp.changed() {
            st.doc
                .edit_merged(tr("Change lean"), MergeKey::new(format!("{}:lean", id.0)), |d| {
                    for x in crate::column_bands::bands_of(d, id) {
                        if let Some(c) = d.object_mut(x).and_then(|o| column_params(&mut o.kind)) {
                            c.lean_deg = v;
                        }
                    }
                });
            if !crate::number_field::dragging(&resp) {
                st.doc.end_merge();
            }
        }
        if resp.drag_stopped() {
            st.doc.end_merge();
        }
    });
}

/// A slider for a column setting with no unit. A drag is one undo step.
fn fill_free_slider(
    ui: &mut egui::Ui,
    st: &mut AppState,
    id: ObjectId,
    label: &str,
    value: f64,
    range: RangeInclusive<f64>,
    set: impl FnOnce(&mut ObjectKind, f64),
) {
    let mut v = value;
    ui.horizontal(|ui| {
        crate::kit::field(ui, label);
        let resp = ui.add(
            crate::workspace::slider(&mut v, range)
                .clamping(egui::SliderClamping::Edits)
                .suffix(" × width")
                .fixed_decimals(1),
        );
        if resp.changed() {
            st.doc.edit_merged(
                crate::i18n::fill("Change {}", &[&crate::i18n::in_sentence(label)]),
                MergeKey::new(format!("{}:col:{label}", id.0)),
                |d| {
                    if let Some(o) = d.object_mut(id) {
                        set(&mut o.kind, v);
                    }
                },
            );
            if !crate::number_field::dragging(&resp) {
                st.doc.end_merge();
            }
        }
        if resp.drag_stopped() {
            st.doc.end_merge();
        }
    });
}

#[cfg(test)]
mod tests {
    use emb_geom::{Point, Transform};

    use super::slant_change;
    use crate::i18n::tr;

    /// Object Properties shows the stitch settings first, then the machine
    /// functions, and Position and size folded (the property bar has the
    /// same fields; ADR 0246).
    #[test]
    fn the_stitch_settings_come_first_and_the_size_is_folded() {
        use eframe::egui;
        let mut h = crate::test_util::Harness::new();
        let id = h.st.doc.design().objects()[0].id;
        h.st.selection.set_all([id]);
        let st = &mut h.st;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, crate::test_util::SCREEN)),
            ..Default::default()
        };
        let mut out = h.ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| super::properties(ui, st));
        });
        out.textures_delta.clear();
        let y = |text: &str| {
            out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos.y),
                _ => None,
            })
        };
        let settings = y(tr("Stitch settings")).expect("the stitch settings");
        let functions = y(tr("Machine Functions")).expect("the machine functions");
        let size = y(tr("Position and size")).expect("the title of the size");
        assert!(
            settings < functions && functions < size,
            "{settings} {functions} {size}"
        );
        assert!(y(tr("Density")).is_some_and(|d| d < functions), "the settings are open");
        assert!(y(tr("Keep proportions")).is_none(), "the size is folded");
    }

    #[test]
    fn slant_moves_the_top_to_the_right_about_the_point() {
        let anchor = Point::new(0.0, 0.0);
        let t = slant_change(Transform::IDENTITY, anchor, (0.0, 0.0), (45.0, 0.0));
        // The top (y less) goes right; the anchor stays.
        let top = t.apply(Point::new(0.0, -10.0));
        assert!((top.x - 10.0).abs() < 1e-9 && (top.y + 10.0).abs() < 1e-9, "{top:?}");
        assert!(t.apply(anchor).distance(anchor) < 1e-12);
        // From 45° to 30° is the same as 30° from 0°.
        let a = slant_change(Transform::IDENTITY, anchor, (45.0, 0.0), (30.0, 0.0)).apply(top);
        let b = slant_change(Transform::IDENTITY, anchor, (0.0, 0.0), (30.0, 0.0)).apply(Point::new(0.0, -10.0));
        assert!(a.distance(b) < 1e-9);
        // Vertical: the right side goes down.
        let r = slant_change(Transform::IDENTITY, anchor, (0.0, 0.0), (0.0, 45.0)).apply(Point::new(10.0, 0.0));
        assert!((r.y - 10.0).abs() < 1e-9);
    }
}
