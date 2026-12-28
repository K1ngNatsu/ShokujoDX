//! The controls of the panels that are not plain buttons (drop-down
//! lists, pickers and small forms).

use emb_model::stitch_type::{StitchType, TypeGroup};

use super::*;
use crate::workspace::Length;

// ---- Custom controls ----

pub(super) fn select_by(ui: &mut egui::Ui, st: &mut AppState, _s: &SelInfo) {
    dropdown(
        ui,
        ph::PALETTE,
        tr("By Color"),
        tr("Select all objects of a color."),
        true,
        |ui| {
            let threads = st.doc.design().threads.clone();
            for t in threads {
                if ui.button(&t.name).clicked() {
                    st.select_by_thread(t.id);
                }
            }
        },
    );
    dropdown(
        ui,
        ph::SHAPES,
        tr("By Type"),
        tr(
            "Select all objects of a stitch type: each line, column and fill type. The number shows how many the design has.",
        ),
        true,
        |ui| {
            for (label, name) in [
                (tr("Running lines"), "Running"),
                (tr("Satin columns"), "Satin"),
                (tr("Fills"), "Fill"),
            ] {
                if ui.button(label).clicked() {
                    st.select_by_type(name);
                }
            }
            ui.separator();
            let counts = st.stitch_type_counts();
            for group in TypeGroup::ALL {
                let title = match group {
                    TypeGroup::Line => tr("Line types"),
                    TypeGroup::Border => tr("Lines sewn as columns"),
                    TypeGroup::Column => tr("Column types"),
                    TypeGroup::Fill => tr("Fill types"),
                    TypeGroup::Other => tr("Other objects"),
                };
                ui.menu_button(title, |ui| {
                    egui::ScrollArea::vertical().max_height(480.0).show(ui, |ui| {
                        for t in StitchType::all().into_iter().filter(|t| t.group == group) {
                            let n = counts.get(&t).copied().unwrap_or(0);
                            let label = match n {
                                0 => tr(t.name).to_string(),
                                n => format!("{} ({n})", tr(t.name)),
                            };
                            if ui.add_enabled(n > 0, egui::Button::new(label)).clicked() {
                                st.select_stitch_type(t);
                                ui.close();
                            }
                        }
                    });
                });
            }
        },
    );
}

/// The outline type of the selected lines and the column type of the
/// selected columns, each one undo step.
pub(super) fn stitch_types(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    use emb_model::ColumnPattern;
    dropdown(
        ui,
        ph::WAVE_TRIANGLE,
        tr("Outline Type"),
        tr("Sew the selected lines as a plain line, or as a column of a stitch type along the line."),
        s.lines > 0,
        |ui| {
            let ids = st.selection.in_sew_order(st.doc.design());
            let mut pick = None;
            if ui
                .button(tr("Line"))
                .on_hover_text(tr(crate::words::OUTLINE_HELP))
                .clicked()
            {
                pick = Some(None);
            }
            for p in ColumnPattern::ALL {
                if ui
                    .button(tr(p.name()))
                    .on_hover_text(crate::words::column_help(&p))
                    .clicked()
                {
                    pick = Some(Some(p));
                }
            }
            if let Some(p) = pick {
                let n = crate::stitch_types::set_outline(st, &ids, p);
                st.message = crate::i18n::fill(
                    "Outline type of {} lines: {}.",
                    &[&n, &(p.map_or(tr("Line"), |p| tr(p.name())))],
                );
            }
        },
    );
    dropdown(
        ui,
        ph::SPIRAL,
        tr("Fill Type"),
        tr("The stitch type of the selected fills."),
        s.fills > 0,
        |ui| {
            let ids = st.selection.in_sew_order(st.doc.design());
            for p in emb_model::FillPattern::all() {
                if ui
                    .button(tr(p.name()))
                    .on_hover_text(crate::words::fill_help(&p))
                    .clicked()
                {
                    let n = crate::stitch_types::set_fill(st, &ids, p.clone());
                    st.message = crate::i18n::fill("Fill type of {} fills: {}.", &[&n, &tr(p.name())]);
                    if p == (emb_model::FillPattern::Columns {
                        column: ColumnPattern::Satin,
                    }) {
                        st.message.push(' ');
                        st.message.push_str(tr(
                            "Its stitches go at one angle: Artwork > Convert > To Satin makes a column that turns with the shape.",
                        ));
                    }
                }
            }
        },
    );
    dropdown(
        ui,
        ph::WAVE_SQUARE,
        tr("Column Type"),
        tr("The stitch type of the selected satin columns and of lines with a width."),
        s.columns > 0,
        |ui| {
            let ids = st.selection.in_sew_order(st.doc.design());
            for p in ColumnPattern::ALL {
                if ui
                    .button(tr(p.name()))
                    .on_hover_text(crate::words::column_help(&p))
                    .clicked()
                {
                    let n = crate::stitch_types::set_column(st, &ids, p);
                    st.message = crate::i18n::fill("Column type of {} objects: {}.", &[&n, &tr(p.name())]);
                }
            }
        },
    );
}

/// Keep originals and the overlap amount of the shaping commands.
pub(super) fn shaping_options(ui: &mut egui::Ui, st: &mut AppState, _s: &SelInfo) {
    ui.vertical(|ui| {
        ui.checkbox(&mut st.shaping.keep_originals, tr("Keep originals"))
            .on_hover_text(tr("The selected objects stay; the result comes after them."));
        ui.checkbox(&mut st.shaping.linked, tr("Keep linked")).on_hover_text(tr(
            "Flatten, Divide and Remove overlaps are cut again when their objects move or the objects that cut \
             change shape. Unlink ends it.",
        ));
        ui.horizontal(|ui| {
            ui.label(tr("Overlap")).on_hover_text(tr(
                "How far a cut piece goes under the shape that cut it, so no fabric shows between the pieces. \
                 Also for Remove overlaps and the knife.",
            ));
            ui.add(
                crate::workspace::drag(&mut st.shaping.overlap_mm)
                    .range(0.0..=5.0)
                    .clamp_existing_to_range(false)
                    .speed(0.05)
                    .fixed_decimals(1)
                    .length(),
            );
        });
    });
}

pub(super) fn rotate_skew(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    let (mut sx, mut sy, mut rot) = st.arrange_values;
    ui.horizontal(|ui| {
        ui.add(
            crate::workspace::drag(&mut rot)
                .range(-360.0..=360.0)
                .clamp_existing_to_range(false)
                .suffix("°"),
        );
        let r = small(
            ui,
            Icon::Glyph(ph::ARROW_CLOCKWISE),
            tr("Rotate"),
            false,
            s.n > 0,
            false,
        )
        .on_hover_text(tr("Turn the selection by this angle (clockwise)."));
        if r.clicked() {
            st.rotate_selection(rot);
        }
    });
    ui.horizontal(|ui| {
        ui.add(
            crate::workspace::drag(&mut sx)
                .range(-80.0..=80.0)
                .clamp_existing_to_range(false)
                .suffix("° X"),
        );
        ui.add(
            crate::workspace::drag(&mut sy)
                .range(-80.0..=80.0)
                .clamp_existing_to_range(false)
                .suffix("° Y"),
        );
    });
    let r = small(ui, Icon::Glyph(ph::PARALLELOGRAM), tr("Skew"), false, s.n > 0, false)
        .on_hover_text(tr("Slant the selection by these angles."));
    if r.clicked() {
        st.skew_selection(sx, sy);
    }
    st.arrange_values = (sx, sy, rot);
}

/// Show all and the Show colors menu, in one column.
pub(super) fn show_colors(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    cmd_button(ui, st, s, Cmd::ShowAll, false);
    dropdown(
        ui,
        ph::PALETTE,
        tr("Show Colors"),
        tr("Show or hide each color."),
        true,
        |ui| {
            let threads = st.doc.design().threads.clone();
            for t in threads {
                let mut on = st.view_filter.threads.as_ref().is_none_or(|s| s.contains(&t.id));
                if ui.checkbox(&mut on, &t.name).changed() {
                    let all: std::collections::BTreeSet<_> = st.doc.design().threads.iter().map(|t| t.id).collect();
                    let set = st.view_filter.threads.get_or_insert(all.clone());
                    if on {
                        set.insert(t.id);
                    } else {
                        set.remove(&t.id);
                    }
                    if *set == all {
                        st.view_filter.threads = None;
                    }
                }
            }
        },
    );
}

/// Center at stitch and travel by function, in one column.
pub(super) fn cursor_tools(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    cmd_button(ui, st, s, Cmd::CenterAtCursor, false);
    function_pick(ui, st, s);
}

/// Remove guides, dark mode and the Panels menu, in one column.
pub(super) fn workspace_more(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    cmd_button(ui, st, s, Cmd::RemoveGuides, false);
    cmd_button(ui, st, s, Cmd::Toggle(Flag::DarkMode), false);
    panels_menu(ui, st, s);
}

/// The id of the Thread Look menu (the pictures of the windows open it).
pub(crate) fn look_menu() -> egui::Id {
    egui::Id::new("thread-look-menu")
}

/// Artwork, Stitches and the Thread look menu (flat or 3D, the light, the
/// fabric texture), in one column.
pub(super) fn look_column(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    cmd_button(ui, st, s, Cmd::Toggle(Flag::Artwork), false);
    cmd_button(ui, st, s, Cmd::Toggle(Flag::Stitches), false);
    let (icon, label, tip) = Cmd::Toggle(Flag::ThreadLook).meta();
    let resp = small(ui, icon, label, st.show_thread_look, true, true).on_hover_text(tip);
    note_command(Cmd::Toggle(Flag::ThreadLook), resp.rect);
    egui::Popup::menu(&resp)
        .id(look_menu())
        .show(|ui| crate::viewtools::look_ui(ui, st));
}

/// The Light menu: the light presets and the light (ADR 0129).
pub(super) fn light_column(ui: &mut egui::Ui, st: &mut AppState, _s: &SelInfo) {
    let resp = small(ui, Icon::Glyph(ph::SUN), tr("Lighting"), false, true, true).on_hover_text(tr(
        "The light of the 3D look: presets (from the top left, flat from above, low from the side, two lights), its direction and height. Hold L and drag on the design to move it.",
    ));
    egui::Popup::menu(&resp).show(|ui| {
        let mut s = st.settings.clone();
        crate::viewer::light_ui(ui, &mut s.look.light);
        st.set_settings(s);
    });
}

/// The crosshair, and the menus of the snap directions and of the zero of
/// the rulers, in one column (P30 Milestone 2).
pub(super) fn pointer_column(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    cmd_button(ui, st, s, Cmd::Toggle(Flag::Crosshair), false);
    let one_way = st.is_on(Cmd::Toggle(Flag::SnapX)) || st.is_on(Cmd::Toggle(Flag::SnapY));
    let resp = small(
        ui,
        Icon::Glyph(ph::ARROWS_OUT_CARDINAL),
        tr("Snap in"),
        one_way,
        true,
        true,
    )
    .on_hover_text(tr(
        "Snap in one direction only, and the scroll at the edge of the canvas.",
    ));
    cmd_menu(
        &resp,
        st,
        s,
        &[
            Cmd::Toggle(Flag::SnapX),
            Cmd::Toggle(Flag::SnapY),
            Cmd::Toggle(Flag::EdgeScroll),
        ],
    );
    let resp = small(
        ui,
        Icon::Glyph(ph::RULER),
        tr("Ruler Zero"),
        st.doc.design().ruler_zero.is_some(),
        true,
        true,
    )
    .on_hover_text(tr(
        "The place where the rulers, the grid and the X and Y fields count from. Or drag from the corner where the rulers meet.",
    ));
    cmd_menu(&resp, st, s, &[Cmd::RulerZeroAtSelection, Cmd::ResetRulerZero]);
}

/// The menu of commands under a button of a column.
fn cmd_menu(resp: &egui::Response, st: &mut AppState, s: &SelInfo, cmds: &[Cmd]) {
    let ctx = resp.ctx.clone();
    for cmd in cmds {
        note_way(*cmd, resp.rect);
    }
    egui::Popup::menu(resp).show(|ui| {
        for &cmd in cmds {
            let (_, label, tip) = cmd.meta();
            let text = if st.is_on(cmd) {
                format!("✔ {label}")
            } else {
                label.to_string()
            };
            let r = ui
                .add_enabled(st.can(cmd, s), egui::Button::new(text))
                .on_hover_text(tip)
                .on_disabled_hover_text(st.why_not(cmd, s).unwrap_or(tip));
            note_rect(label, r.rect);
            note_command(cmd, r.rect);
            if r.hovered() {
                st.hover_cmd = Some(cmd);
            }
            if r.clicked() {
                st.run(cmd, &ctx);
            }
        }
    });
}

/// Overview, the Views menu (split view, new view, other design) and
/// Previous view, in one column.
pub(super) fn views_column(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    cmd_button(ui, st, s, Cmd::Toggle(Flag::Overview), false);
    let resp = small(
        ui,
        Icon::Glyph(ph::COLUMNS),
        tr("Views"),
        st.show_split || st.beside.pair.is_some(),
        true,
        true,
    )
    .on_hover_text(tr(
        "More views: the split view, new views of the design, and another design next to it.",
    ));
    cmd_menu(
        &resp,
        st,
        s,
        &[Cmd::Toggle(Flag::SplitView), Cmd::NewView, Cmd::OtherDesign],
    );
    cmd_button(ui, st, s, Cmd::PreviousView, false);
}

/// View > Panels: open and close each panel.
pub(super) fn panels_menu(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    // The way to the command in the menu (a lesson, Show Me).
    let row = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width().min(90.0), SMALL_H));
    note_way(Cmd::ResetPanels, row);
    dropdown(
        ui,
        ph::SIDEBAR_SIMPLE,
        tr("Panels"),
        tr("Open and close the panels."),
        true,
        |ui| {
            for (tab, name) in crate::viewtools::PANELS {
                let mut on = st.panel_shown(tab);
                if ui.checkbox(&mut on, tr(name)).changed() {
                    st.set_panel_shown(tab, on);
                }
            }
            ui.separator();
            cmd_button(ui, st, s, Cmd::ResetPanels, false);
        },
    );
}

/// The kind of function that travel by function goes to.
pub(super) fn function_pick(ui: &mut egui::Ui, st: &mut AppState, _s: &SelInfo) {
    let tip = crate::i18n::fill(
        "Travel by function: the functions that Shift+Page Up and Shift+Page Down go to. Now: {}.",
        &[&st.function_travel.label()],
    );
    dropdown(ui, ph::FLOW_ARROW, tr("Functions"), &tip, true, |ui| {
        for f in crate::viewtools::FunctionTravel::ALL {
            if ui.selectable_label(st.function_travel == f, f.label()).clicked() {
                st.function_travel = f;
            }
        }
    });
}

/// Hoop > Fabric and Styles: apply a favorite style to the selection.
pub(super) fn favorites(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    let names: Vec<String> = st.settings.favorite_styles.iter().map(|f| f.name.clone()).collect();
    let mut apply = None;
    dropdown(
        ui,
        ph::STAR,
        tr("Favorites"),
        tr("Your favorite styles, for all designs. Make a style a favorite with its star in the Styles panel."),
        true,
        |ui| {
            if names.is_empty() {
                ui.weak(tr("No favorites. Click the star of a style in the Styles panel."));
            }
            for (i, name) in names.iter().enumerate() {
                if ui
                    .add_enabled(s.n > 0, egui::Button::new(format!("{}  {name}", i + 1)))
                    .on_disabled_hover_text(tr("Select objects first"))
                    .clicked()
                {
                    apply = Some(i);
                    ui.close();
                }
            }
        },
    );
    if let Some(i) = apply {
        st.apply_favorite(i);
    }
}

pub(super) fn chart_pick(ui: &mut egui::Ui, st: &mut AppState, _s: &SelInfo) {
    ui.label(tr("Thread Chart"));
    let shown = st.chart().map(|c| c.name.clone()).unwrap_or_default();
    let names: Vec<String> = st.charts.iter().map(|c| c.name.clone()).collect();
    egui::ComboBox::from_id_salt("ribbon_chart")
        .selected_text(shown)
        .width(150.0)
        .show_ui(ui, |ui| {
            for (i, n) in names.iter().enumerate() {
                ui.selectable_value(&mut st.chart_index, i, n);
            }
        });
}

pub(super) fn colorway_pick(ui: &mut egui::Ui, st: &mut AppState, _s: &SelInfo) {
    let d = st.doc.design();
    let names: Vec<String> = d.colorways.iter().map(|c| c.name.clone()).collect();
    let current = d.colorway;
    ui.label(tr("Current"));
    let shown = names
        .get(current)
        .cloned()
        .unwrap_or_else(|| tr("Design colors").into());
    egui::ComboBox::from_id_salt("ribbon_colorway")
        .selected_text(shown)
        .width(150.0)
        .show_ui(ui, |ui| {
            if names.is_empty() {
                ui.weak(tr("Only the design colors. Click New colorway to add one."));
            }
            for (i, n) in names.iter().enumerate() {
                if ui.selectable_label(i == current, n).clicked() {
                    st.switch_colorway(i);
                }
            }
        });
}

/// View > Fabric: the Fabric command over the background color, in one
/// column (the View tab is wide already).
pub(super) fn fabric_column(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    cmd_button(ui, st, s, Cmd::Fabric, false);
    background_pick(ui, st, s);
}

/// The background color (the fabric color) and No Background.
pub(super) fn background_pick(ui: &mut egui::Ui, st: &mut AppState, _s: &SelInfo) {
    let bg = st.doc.design().background;
    let mut rgb = bg.unwrap_or(emb_model::Rgb(255, 255, 255));
    let r = ui
        .horizontal(|ui| {
            ui.label(tr("Background"));
            crate::color_pick::button(ui, &mut rgb)
        })
        .inner
        .on_hover_text(tr("The fabric color inside the hoop. It changes with the colorway."));
    if r.changed() {
        st.doc
            .edit_merged(tr("Background color"), emb_model::MergeKey::new("background"), |d| {
                d.set_background_color(Some(rgb))
            });
    }
    let enabled = bg.is_some();
    let r = small(ui, Icon::Glyph(ph::X), tr("No Background"), false, enabled, false)
        .on_hover_text(tr("No fabric color: the canvas shows the design on white."));
    if r.clicked() {
        st.doc.edit(tr("Background color"), |d| d.set_background_color(None));
    }
}

/// The machine and hoop of the design.
/// The zoom factor list.
pub(super) fn zoom_factor(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    ui.vertical(|ui| {
        ui.label(tr("Zoom"));
        crate::corners::zoom_combo(ui, st);
        ui.horizontal(|ui| {
            for (cmd, text) in [(Cmd::ZoomTwice(false), "½×"), (Cmd::ZoomTwice(true), "2×")] {
                let (_, label, tip) = cmd.meta();
                let r = ui.small_button(text).on_hover_text(tip);
                note_rect(label, r.rect);
                note_command(cmd, r.rect);
                if r.clicked() && st.can(cmd, s) {
                    st.run(cmd, &ui.ctx().clone());
                }
            }
        });
    });
}

/// The fabric of the design, and a list to apply a style to the selection.
pub(super) fn style_picker(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    let styles: Vec<String> = st.doc.design().styles.iter().map(|x| x.name.clone()).collect();
    let mut apply = None;
    egui::Grid::new("style_picker")
        .num_columns(2)
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            ui.label(tr("Fabric"));
            ui.label(st.fabric_name());
            ui.end_row();
            ui.label(tr("Style"));
            ui.add_enabled_ui(s.n > 0 && !styles.is_empty(), |ui| {
                egui::ComboBox::from_id_salt("apply_style")
                    .selected_text(if styles.is_empty() {
                        tr("No styles")
                    } else {
                        tr("Apply to selection")
                    })
                    .width(160.0)
                    .show_ui(ui, |ui| {
                        for (i, name) in styles.iter().enumerate() {
                            if ui.selectable_label(false, name).clicked() {
                                apply = Some(i);
                            }
                        }
                    })
                    .response
                    .on_hover_text(tr("Give the selected objects the settings of a style."));
            });
            ui.end_row();
        });
    if let Some(i) = apply {
        st.apply_style(i);
    }
}

pub(super) fn machine_hoop(ui: &mut egui::Ui, st: &mut AppState, _s: &SelInfo) {
    let design = st.doc.design();
    let machine = design.machine.clone();
    let hoop = design.hoop.selection.clone();
    let hoop_name = match &hoop {
        HoopSelection::OpenField => tr("Open field").to_string(),
        HoopSelection::Preset { id } => st.hoops.get(id).map(|h| h.name.clone()).unwrap_or_else(|| id.clone()),
    };
    let (mut new_machine, mut new_hoop) = (None, None);
    egui::Grid::new("machine_hoop")
        .num_columns(2)
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            ui.label(tr("Machine"));
            // The box stays 220 points wide: a longer text ends in "…",
            // and the tooltip has all of it ("Brand · name", the audit of
            // 2026-12-08, with its formats and largest hoop). The list has
            // a search field, the user's machines and a section for each
            // brand (ADR 0239).
            let inner = 220.0 - 2.0 * ui.spacing().button_padding.x;
            ui.allocate_ui(egui::vec2(inner, ui.spacing().interact_size.y), |ui| {
                new_machine = crate::machine_list::list(ui, st, "machine", machine.as_deref(), 220.0, None).1;
            });
            ui.end_row();
            ui.label(tr("Hoop"));
            egui::ComboBox::from_id_salt("hoop")
                .selected_text(hoop_name)
                .width(220.0)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(hoop == HoopSelection::OpenField, tr("Open field"))
                        .clicked()
                    {
                        new_hoop = Some(HoopSelection::OpenField);
                    }
                    // My hoops, the hoops of the machine, then the others.
                    let groups = st.hoop_menu();
                    let headings = groups.len() > 1;
                    for (heading, list) in groups {
                        if headings {
                            ui.separator();
                            ui.weak(heading);
                        }
                        for h in list {
                            let sel = HoopSelection::Preset { id: h.id.clone() };
                            let mut text = format!(
                                "{}  ({})",
                                h.name,
                                crate::workspace::units().fmt_size_plain(h.width_mm, h.height_mm)
                            );
                            if !st.hoop_fits_machine(&h.id) {
                                text.push_str(&format!("  ⚠ {}", tr("not for this machine")));
                            }
                            if ui.selectable_label(hoop == sel, text).clicked() {
                                new_hoop = Some(sel);
                            }
                        }
                    }
                });
            ui.end_row();
        });
    if let Some(m) = new_machine {
        st.pick_machine(m);
    }
    if let Some(sel) = new_hoop {
        st.pick_hoop(sel);
    }
}

impl AppState {
    /// Takes the machine `m` for the design and for the next start.
    pub fn pick_machine(&mut self, m: String) {
        // A hoop that does not go on the new machine changes to a hoop of
        // the machine, in the same undo step.
        let hoop = self.hoop_for_machine(&m);
        if let Some(h) = &hoop {
            let name = |id: &str| self.hoops.get(id).map_or_else(|| id.to_string(), |p| p.name.clone());
            let old = match &self.doc.design().hoop.selection {
                HoopSelection::Preset { id } => name(id),
                HoopSelection::OpenField => tr("Open field").to_string(),
            };
            let machine = self.machines.get(&m).map_or_else(|| m.clone(), |x| x.name.clone());
            self.message = crate::i18n::fill(
                "The hoop {} does not go on {}: the hoop is now {}.",
                &[&old, &machine, &name(h)],
            );
            self.fit_requested = true;
        }
        // The machine that the user picks is the machine of the next start,
        // and the first of the machines that the user picked last.
        let mut s = self.settings.clone();
        s.machine = Some(m.clone());
        crate::machine_list::remember(&mut s, &m);
        if hoop.is_some() {
            s.hoop = hoop.clone();
        }
        self.set_settings(s);
        self.doc.edit(tr("Change machine"), |d| {
            d.machine = Some(m);
            if let Some(id) = hoop {
                d.hoop.selection = HoopSelection::Preset { id };
            }
        });
    }

    /// Takes the hoop `sel` for the design and for the next start.
    pub fn pick_hoop(&mut self, sel: HoopSelection) {
        if let HoopSelection::Preset { id } = &sel {
            let mut s = self.settings.clone();
            s.hoop = Some(id.clone());
            self.set_settings(s);
        }
        self.doc.edit(tr("Change hoop"), |d| {
            // In a hoop, the hoop center goes to the center of the design. Object coordinates do not change.
            if d.hoop.selection == HoopSelection::OpenField
                && let Some(e) = d.extents()
            {
                d.hoop.center = e.center();
            }
            d.hoop.selection = sel;
        });
        self.fit_requested = true;
    }
}
