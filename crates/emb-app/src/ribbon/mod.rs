//! The ribbon: tabs at the top of the window with the commands in panels,
//! as in CAD programs. See ADR 0010.
//!
//! - The File button opens the application menu (`file_menu`): groups at
//!   the left (new, open, save, import, export, send, print, manage,
//!   close), the commands of a group at the right. Next to it are New,
//!   Open, Save, Undo and Redo.
//! - Each tab has panels. A panel has large buttons (icon above the name)
//!   and columns of up to three small buttons (icon left of the name). The
//!   panel name is below its buttons.
//! - Double-click a tab, or click the arrow at the right, to hide the panels
//!   and get more space for the design. Click a tab to show them again.
//! - Commands that need a selection are dimmed when there is none.
//!
//! The files: `commands` (the commands and their names), `run` (what
//! they can do and do), `tabs` (the panels of each tab), `widgets` (the
//! buttons and panels), `controls` (the other controls of the panels),
//! `file_menu` (the File menu) and the drawing of the ribbon here.

use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, Vec2, vec2};
use egui_phosphor::regular as ph;
use emb_model::{HoopSelection, ObjectKind, RunPass, Step};
use serde::{Deserialize, Serialize};

use crate::actions::Align;
use crate::app::AppState;
use crate::draw::Tool;
use crate::file::Pending;
use crate::functions::Func;
use crate::i18n::tr;
use crate::icons::{self, Drawing, Icon};
use crate::stitch_functions::AtStitch;
use crate::vectors::ArtworkImport;
use crate::viewing::{Travel, ViewFilter};

mod commands;
mod controls;
mod file_menu;
mod run;
mod tabs;
#[cfg(test)]
mod tests;
mod widgets;

pub use commands::*;
#[cfg(test)]
pub(crate) use controls::look_menu;
use controls::*;
pub use file_menu::{FILE_GROUPS, file_commands, show_file_group};
#[cfg(test)]
pub use file_menu::{FilePage, open_file_menu};
pub use run::*;
pub use tabs::*;
pub use widgets::*;

/// The tabs of the ribbon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum RibbonTab {
    #[default]
    Digitize,
    /// Lettering and personalization (monograms, team names).
    Lettering,
    /// The stitch types, their direction and the machine functions.
    Stitches,
    Artwork,
    /// Specialty decoration (P9): cross stitch and rhinestones.
    Specialty,
    Edit,
    Arrange,
    Color,
    /// The machine, the hoop, the hoopings and the fabric. The settings of
    /// v0.8 can have its two earlier names.
    #[serde(alias = "Design", alias = "Hooping")]
    Hoop,
    View,
    /// Machine files, prints, orders and the product.
    Output,
    /// Help, tutorials and the start page (P10 Milestone 4).
    Help,
    /// Sketch mode (P14 Milestone 2): it shows only while a sketch is open.
    Sketch,
}

impl RibbonTab {
    pub const ALL: [RibbonTab; 13] = [
        RibbonTab::Digitize,
        RibbonTab::Stitches,
        RibbonTab::Lettering,
        RibbonTab::Artwork,
        RibbonTab::Specialty,
        RibbonTab::Edit,
        RibbonTab::Arrange,
        RibbonTab::Color,
        RibbonTab::Hoop,
        RibbonTab::View,
        RibbonTab::Output,
        RibbonTab::Help,
        RibbonTab::Sketch,
    ];

    /// The tabs that show: all, or (simple mode) the tabs of the simple
    /// tasks. The Sketch tab shows only in sketch mode (`show`).
    pub fn visible(simple: bool) -> &'static [RibbonTab] {
        const NORMAL: [RibbonTab; 12] = [
            RibbonTab::Digitize,
            RibbonTab::Stitches,
            RibbonTab::Lettering,
            RibbonTab::Artwork,
            RibbonTab::Specialty,
            RibbonTab::Edit,
            RibbonTab::Arrange,
            RibbonTab::Color,
            RibbonTab::Hoop,
            RibbonTab::View,
            RibbonTab::Output,
            RibbonTab::Help,
        ];
        const SIMPLE: [RibbonTab; 7] = [
            RibbonTab::Digitize,
            RibbonTab::Lettering,
            RibbonTab::Edit,
            RibbonTab::Hoop,
            RibbonTab::View,
            RibbonTab::Output,
            RibbonTab::Help,
        ];
        if simple { &SIMPLE } else { &NORMAL }
    }

    /// The panels of the tab in simple mode (large buttons only), or all.
    fn panels_in(self, simple: bool) -> &'static [Panel] {
        if !simple {
            return self.panels();
        }
        match self {
            RibbonTab::Digitize => S_DIGITIZE,
            RibbonTab::Lettering => S_LETTERING,
            RibbonTab::Edit => S_EDIT,
            RibbonTab::View => S_VIEW,
            RibbonTab::Hoop => S_HOOP,
            RibbonTab::Output => S_OUTPUT,
            _ => self.panels(),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RibbonTab::Digitize => tr("Digitize"),
            RibbonTab::Lettering => tr("Lettering"),
            RibbonTab::Artwork => tr("Artwork"),
            RibbonTab::Specialty => tr("Specialty"),
            RibbonTab::Edit => tr("Edit"),
            RibbonTab::Arrange => tr("Arrange"),
            RibbonTab::Color => tr("Color"),
            RibbonTab::View => tr("View"),
            RibbonTab::Stitches => tr("Stitches"),
            RibbonTab::Hoop => tr("Hoop"),
            RibbonTab::Output => tr("Output"),
            RibbonTab::Help => tr("Help"),
            RibbonTab::Sketch => tr("Sketch"),
        }
    }

    fn panels(self) -> &'static [Panel] {
        match self {
            RibbonTab::Digitize => DIGITIZE,
            RibbonTab::Lettering => LETTERING,
            RibbonTab::Artwork => ARTWORK,
            RibbonTab::Specialty => SPECIALTY,
            RibbonTab::Edit => EDIT,
            RibbonTab::Arrange => ARRANGE,
            RibbonTab::Color => COLOR,
            RibbonTab::View => VIEW,
            RibbonTab::Stitches => STITCHES,
            RibbonTab::Hoop => HOOP,
            RibbonTab::Output => OUTPUT,
            RibbonTab::Help => HELP,
            RibbonTab::Sketch => SKETCH,
        }
    }
}

/// The commands and the panels (English titles) of `tab` in simple mode.
pub fn simple_commands(tab: RibbonTab) -> Vec<Cmd> {
    let items = tab.panels_in(true).iter().flat_map(|p| p.items);
    items
        .flat_map(|item| match item {
            Large(c) => std::slice::from_ref(c),
            Small(cs) | Custom(_, cs) => cs,
        })
        .copied()
        .collect()
}

/// See [`simple_commands`].
pub fn simple_panels(tab: RibbonTab) -> Vec<&'static str> {
    tab.panels_in(true).iter().map(|p| p.title).collect()
}

// ---- The ribbon ----

/// What the right end of the top row shows: the commands that users look
/// for in each tab (ADR 0253).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Right {
    /// The search field, Export and Send to USB with their names.
    Full,
    /// The search as an icon.
    Names,
    /// Icons only.
    Icons,
}

/// The two commands at the right end of the top row.
const DELIVER: [Cmd; 2] = [Cmd::Export, Cmd::SendToUsb];
/// The width of the search field.
const SEARCH_W: f32 = 168.0;

impl Right {
    /// The width of this end.
    fn width(self, ui: &egui::Ui) -> f32 {
        let name = |c: Cmd| {
            let font = FontId::proportional(12.5);
            let text = ui.painter().layout_no_wrap(c.button_text(), font, Color32::WHITE);
            text.size().x + 34.0
        };
        // The gear and the arrow that folds the ribbon.
        let two = 2.0 * (SMALL_H + 4.0) + 14.0;
        match self {
            Right::Full => two + SEARCH_W + 4.0 + DELIVER.map(name).iter().sum::<f32>(),
            Right::Names => two + SMALL_H + 4.0 + DELIVER.map(name).iter().sum::<f32>(),
            Right::Icons => two + 3.0 * (SMALL_H + 4.0),
        }
    }

    /// The widest end that leaves `tabs` for the tabs in `width`.
    fn that_fits(ui: &egui::Ui, width: f32, tabs: f32) -> Right {
        [Right::Full, Right::Names]
            .into_iter()
            .find(|r| r.width(ui) + tabs <= width)
            .unwrap_or(Right::Icons)
    }

    /// Draws the end, from the right.
    fn show(self, ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
        let ctx = ui.ctx().clone();
        ui.spacing_mut().item_spacing.x = 4.0;
        let one = |ui: &mut egui::Ui, st: &mut AppState, cmd: Cmd, names: bool| {
            if names {
                cmd_button(ui, st, s, cmd, false);
            } else {
                icon_cmd(ui, st, s, cmd);
            }
        };
        one(ui, st, Cmd::Options, false);
        if self == Right::Full {
            let (rect, resp) = ui.allocate_exact_size(vec2(SEARCH_W, SMALL_H), Sense::click());
            let resp = crate::a11y::named(resp, Cmd::FindCommand.meta().1);
            note_rect(Cmd::FindCommand.meta().1, rect);
            note_command(Cmd::FindCommand, rect);
            let v = ui.visuals();
            let line = if resp.hovered() {
                v.widgets.hovered.bg_stroke
            } else {
                Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color)
            };
            ui.painter()
                .rect(rect, 4.0, v.extreme_bg_color, line, egui::StrokeKind::Inside);
            let color = v.weak_text_color();
            let at = egui::pos2(rect.left() + 13.0, rect.center().y);
            ui.painter().text(
                at,
                Align2::CENTER_CENTER,
                ph::MAGNIFYING_GLASS,
                FontId::proportional(14.0),
                color,
            );
            ui.painter().with_clip_rect(rect.shrink(3.0)).text(
                at + vec2(11.0, 0.0),
                Align2::LEFT_CENTER,
                tr("Find a tool or a setting"),
                FontId::proportional(12.5),
                color,
            );
            let resp = tooltip(resp, &ctx, Cmd::FindCommand, None);
            if resp.clicked() {
                st.run(Cmd::FindCommand, &ctx);
            }
        } else {
            one(ui, st, Cmd::FindCommand, false);
        }
        for cmd in DELIVER.into_iter().rev().filter(|c| c.here()) {
            one(ui, st, cmd, self != Right::Icons);
        }
    }
}

/// A screen lower than this (points) shows the tabs of the ribbon only (a
/// phone held across; P15 step 3).
const SHORT_SCREEN: f32 = 520.0;

/// Brings the mark of Show Me into view in a row that scrolls (a narrow
/// window; ADR 0380).
fn scroll_to_mark(ui: &egui::Ui, mark: Option<egui::Rect>) {
    if let Some(r) = mark
        && r.y_range().intersects(ui.max_rect().y_range())
    {
        ui.scroll_to_rect(r, None);
    }
}

/// The panels of `tab` in a row that scrolls; the panels that do not fit
/// `width` fold into one button each.
fn panels_row(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo, tab: RibbonTab, simple: bool, width: f32) {
    egui::ScrollArea::horizontal()
        .id_salt("ribbon_panels")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            let fit = fit_panels(ui, st, tab, width);
            let _row = ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (i, p) in tab.panels_in(simple).iter().enumerate() {
                    let x0 = ui.cursor().min.x;
                    match fit[i] {
                        Fit::Folded => folded_panel(ui, st, s, p),
                        f => panel(ui, st, s, p, f == Fit::Icons),
                    }
                    let w = ui.cursor().min.x - x0;
                    if st.ribbon_widths.insert((tab, i, fit[i]), w) != Some(w) {
                        ui.ctx().request_repaint();
                    }
                }
            });
            let now = ui.input(|i| i.time);
            scroll_to_mark(ui, crate::show_me::wanted(st, now));
            #[cfg(test)]
            PANELS_W.with(|w| w.set(_row.response.rect.width()));
        });
}

/// In a window narrower than this (points) the tabs have a row of their own
/// under the File button (a phone held upright; P15 step 3): Export, the
/// search and the options take the place at the right.
const NARROW_SCREEN: f32 = 560.0;

/// The buttons of the tabs in a row.
fn tab_buttons(ui: &mut egui::Ui, st: &mut AppState, settings: &mut crate::workspace::Settings, short: bool) {
    let sketching = st.sketch.is_some();
    if !sketching && settings.ribbon_tab == RibbonTab::Sketch {
        settings.ribbon_tab = RibbonTab::Digitize;
    }
    let mut tabs = RibbonTab::visible(settings.simple_mode).to_vec();
    if sketching {
        tabs.push(RibbonTab::Sketch);
    }
    for tab in tabs {
        let shown = if short {
            st.ribbon_peek == Some(tab)
        } else {
            !settings.ribbon_collapsed
        };
        let active = settings.ribbon_tab == tab && shown;
        let text = RichText::new(tab.label()).size(13.5);
        let text = if active { text.strong() } else { text };
        let r = ui.add(egui::Button::selectable(active, text).min_size(vec2(48.0, SMALL_H)));
        note_rect(tab.label(), r.rect);
        if active {
            let y = r.rect.bottom() - 1.0;
            let stroke = Stroke::new(2.0, ui.visuals().selection.stroke.color);
            ui.painter().hline(r.rect.x_range().shrink(6.0), y, stroke);
        }
        if short && r.clicked() {
            // A second tap on the tab closes its panels.
            st.ribbon_peek = if st.ribbon_peek == Some(tab) { None } else { Some(tab) };
            settings.ribbon_tab = tab;
        } else if r.double_clicked() {
            settings.ribbon_tab = tab;
            settings.ribbon_collapsed = !settings.ribbon_collapsed;
        } else if r.clicked() {
            settings.ribbon_tab = tab;
            settings.ribbon_collapsed = false;
        }
    }
}

/// Shows the ribbon: the tab row and the panels of the current tab.
pub fn show(ui: &mut egui::Ui, st: &mut AppState) {
    // The places of the buttons, for a lesson (ADR 0177), Show Me (ADR
    // 0380) and the tests.
    RECORD.with(|r| r.set(cfg!(test) || st.lesson.is_some() || st.shown.is_some()));
    RECTS.with(|r| r.borrow_mut().clear());
    let s = SelInfo::of(st);
    let ctx = ui.ctx().clone();
    // The command under the pointer, for F1 (set again while the buttons draw).
    st.hover_cmd = None;
    let wanted = crate::show_me::wanted(st, ctx.input(|i| i.time));
    let mut settings = st.settings.clone();
    let (tab_before, collapsed_before) = (settings.ribbon_tab, settings.ribbon_collapsed);
    // A short screen (a phone held across): the ribbon shows its tabs
    // only, and a tap on a tab shows its panels over the canvas until a
    // command runs (P15 step 3).
    let short = ctx.content_rect().height() < SHORT_SCREEN;
    let folded = settings.ribbon_collapsed || short;
    if !short {
        st.ribbon_peek = None;
    }
    let narrow = !short && ui.available_width() < NARROW_SCREEN;
    let row = ui
        .horizontal(|ui| {
            // Export, the search, the options and the arrow that folds the
            // ribbon stay at the right; the File button, the quick buttons and
            // the tabs scroll with a finger in a narrow window (ADR 0186).
            let tabs_key = egui::Id::new("ribbon_tabs_width");
            let tabs_w = ctx.data(|d| d.get_temp::<f32>(tabs_key)).unwrap_or(900.0);
            let right = Right::that_fits(ui, ui.available_width(), tabs_w);
            let width = (ui.available_width() - right.width(ui)).max(80.0);
            let tabs_shown = egui::ScrollArea::horizontal()
                .id_salt("ribbon_tabs")
                .max_width(width)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let accent = crate::kit::accent(ui.visuals());
                        let text = RichText::new(tr("File")).strong().color(crate::kit::text_on(accent));
                        let file = egui::Button::new(text).fill(accent).min_size(vec2(52.0, SMALL_H));
                        let resp = ui.add(file);
                        note_rect("File", resp.rect);
                        // A click on a group keeps the menu open; a command closes it.
                        let menu = egui::Popup::menu(&resp)
                            .id(file_menu::menu_id())
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
                        if menu.show(|ui| file_menu::file_menu(ui, st)).is_none() {
                            file_menu::forget_page(&ctx);
                        }
                        ui.add_space(6.0);
                        for cmd in QUICK {
                            let (icon, label, _) = cmd.meta();
                            let r = icon_button(ui, icon, label, st.can(cmd, &s));
                            note_quick(cmd, r.rect);
                            if tooltip(r, &ctx, cmd, st.why_not(cmd, &s)).clicked() {
                                st.run(cmd, &ctx);
                            }
                        }
                        if !narrow {
                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(4.0);
                            tab_buttons(ui, st, &mut settings, short);
                        }
                        scroll_to_mark(ui, wanted);
                    });
                });
            if !narrow {
                ctx.data_mut(|d| d.insert_temp(tabs_key, tabs_shown.content_size.x));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (glyph, tip) = if settings.ribbon_collapsed {
                    (ph::CARET_DOWN, tr("Show the ribbon"))
                } else {
                    (ph::CARET_UP, tr("Hide the ribbon (or double-click a tab)"))
                };
                if !short
                    && icon_button(ui, Icon::Glyph(glyph), tr("Collapse"), true)
                        .on_hover_text(tip)
                        .clicked()
                {
                    settings.ribbon_collapsed = !settings.ribbon_collapsed;
                }
                right.show(ui, st, &s);
            });
        })
        .response
        .rect;
    if narrow {
        egui::ScrollArea::horizontal()
            .id_salt("ribbon_tabs_row")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    tab_buttons(ui, st, &mut settings, short);
                    scroll_to_mark(ui, wanted);
                });
            });
    }
    if !folded {
        ui.add_space(2.0);
        // The width of the window, outside the scroll area (inside it the
        // width has no end).
        let width = ui.available_width();
        panels_row(ui, st, &s, settings.ribbon_tab, settings.simple_mode, width);
    } else if let Some(tab) = st.ribbon_peek {
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::new("ribbon_peek"))
            .order(egui::Order::Foreground)
            .fixed_pos(row.left_bottom() + vec2(0.0, 2.0))
            .show(&ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    let width = (screen.width() - row.left() - 24.0).max(120.0);
                    ui.set_max_width(width);
                    panels_row(ui, st, &s, tab, settings.simple_mode, width);
                });
            });
        // A tap outside the panels, their lists and the tabs closes the
        // panels: a tap whose place is under the layers of the popups (the
        // panels, their folded panels and lists are popups).
        let tap = ctx.input(|i| i.pointer.any_click().then(|| i.pointer.interact_pos()).flatten());
        if let Some(p) = tap
            && !row.contains(p)
            && ctx.layer_id_at(p).is_none_or(|l| l.order < egui::Order::Foreground)
        {
            st.ribbon_peek = None;
        }
    }
    // The ribbon state is a user setting; the folded ribbon stays after a
    // restart, the tab does not (the program starts on Digitize).
    // Only a change of the tab here: a command of the ribbon (for example
    // Start Sketch) can change the tab too.
    let mut new = st.settings.clone();
    if settings.ribbon_tab != tab_before {
        new.ribbon_tab = settings.ribbon_tab;
    }
    if settings.ribbon_collapsed != collapsed_before {
        new.ribbon_collapsed = settings.ribbon_collapsed;
    }
    st.set_settings(new);
}
