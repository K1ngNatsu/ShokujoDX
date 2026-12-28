//! The File menu (the owner's request of 2026-12-07: the long list was
//! hard to read). At the left, a column of groups (New, Open, Save, Import,
//! Export, Send, Print, Manage, Close); at the right, the commands of the
//! group under the pointer, each with its icon, its name and a line that
//! says what it does; at the bottom, Options and Exit. When the menu
//! opens, the right side shows the recent designs.
//!
//! A click on New, Open, Save or Close does that command at once when the
//! pointer is on it; with a keyboard or a touch screen (no pointer that
//! stops on it), the first click shows its commands and the second does
//! the command. A group shows its commands when the pointer stops on it,
//! or goes over it up or down; a pointer that goes to the right, to a
//! command, does not change the group.
//!
//! The menu fits the screen: the commands take the width that is left at
//! the right of the groups, and both sides scroll on a low screen. On a
//! narrow screen (a phone held upright) the menu has one column: first the
//! groups, then a tap on a group shows its commands with a row at the top
//! that goes back to the groups.

use super::*;

/// The width of the column of groups.
const GROUPS_W: f32 = 150.0;
/// The width of the commands at the right.
const PAGE_W: f32 = 390.0;
/// The least width of the commands next to the groups: with less room to
/// the right edge of the screen, the menu has one column.
const NARROW_PAGE_W: f32 = 260.0;
/// The space between the menu and the edge of the screen.
const SCREEN_GAP: f32 = 4.0;
/// The height of a group button.
const GROUP_H: f32 = 34.0;
/// The least height of the two sides, so that the menu does not change its
/// size from page to page (a longer page scrolls). The longest page has room
/// here with names on two lines, as some languages have them.
const MIN_H: f32 = 480.0;
/// The size of the icon of a group and of a command.
const ICON_SIZE: f32 = 22.0;
/// The space round the text of a command.
const PAD: f32 = 6.0;

/// What the right side of the File menu shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilePage {
    #[default]
    Recent,
    New,
    Open,
    Save,
    Import,
    Export,
    Send,
    Print,
    Manage,
    Close,
}

/// A group of the File menu: its page, icon and name, the command that a
/// click on it does (if any), and its commands with their names in the
/// menu.
pub struct FileGroup {
    pub page: FilePage,
    pub icon: &'static str,
    pub name: fn() -> &'static str,
    pub main: Option<Cmd>,
    pub items: fn() -> Vec<(Cmd, &'static str)>,
}

/// The commands of the File menu with the names of their groups, for Find a
/// Command.
pub fn file_commands() -> Vec<(Cmd, &'static str)> {
    FILE_GROUPS
        .iter()
        .flat_map(|g| {
            let name = (g.name)();
            let here = (g.items)().into_iter().filter(|(cmd, _)| cmd.here());
            here.map(move |(cmd, _)| (cmd, name))
        })
        .collect()
}

/// The groups of the File menu, in their order.
pub const FILE_GROUPS: [FileGroup; 9] = [
    FileGroup {
        page: FilePage::New,
        icon: ph::FILE_PLUS,
        name: || tr("New"),
        main: Some(Cmd::New),
        items: || vec![(Cmd::New, tr("New")), (Cmd::NewFromTemplate, tr("New from Template…"))],
    },
    FileGroup {
        page: FilePage::Open,
        icon: ph::FOLDER_OPEN,
        name: || tr("Open"),
        main: Some(Cmd::Open),
        items: || vec![(Cmd::Open, tr("Open…")), (Cmd::Library, tr("Design Library"))],
    },
    FileGroup {
        page: FilePage::Save,
        icon: ph::FLOPPY_DISK,
        name: || tr("Save"),
        main: Some(Cmd::Save),
        items: || {
            vec![
                (Cmd::Save, tr("Save")),
                (Cmd::SaveAs, tr("Save As…")),
                (Cmd::SaveAsTemplate, tr("Save as Template…")),
            ]
        },
    },
    FileGroup {
        page: FilePage::Import,
        icon: ph::FILE_ARROW_DOWN,
        name: || tr("Import"),
        main: None,
        items: || {
            vec![
                (Cmd::Import, tr("Import a File…")),
                (Cmd::PictureWizard, tr("Picture to Design…")),
                (Cmd::ImportSvg, tr("Import Artwork (SVG, PDF, DXF)…")),
                (Cmd::ImportSvgLines, tr("Import Artwork as Lines…")),
                (Cmd::ImportSvgVectors, tr("Import Artwork as Vectors…")),
                (Cmd::InsertMachineFile, tr("Insert Machine File…")),
                (Cmd::LoadPicture, tr("Load Backdrop Picture…")),
            ]
        },
    },
    FileGroup {
        page: FilePage::Export,
        icon: ph::EXPORT,
        name: || tr("Export"),
        main: None,
        items: || {
            vec![
                (Cmd::Export, tr("Export Machine File…")),
                (Cmd::ExportSvg, tr("Export Design Picture (SVG)…")),
                (Cmd::ExportOutlines, tr("Export Outlines (SVG, PDF, DXF)…")),
                (Cmd::ExportInkstitch, tr("Export for Ink/Stitch (SVG)…")),
                (Cmd::CutterFile, tr("Appliqué Cutter File (SVG, DXF)…")),
                (Cmd::PatternSheet, tr("Appliqué Pattern Sheet (PDF)…")),
            ]
        },
    },
    FileGroup {
        page: FilePage::Send,
        icon: ph::USB,
        name: || tr("Send"),
        main: None,
        items: || {
            vec![
                (Cmd::SendToUsb, tr("Send to USB")),
                (Cmd::SendToUsbChoose, tr("Send to USB Stick…")),
                (Cmd::SendByEmail, tr("Send by Email…")),
            ]
        },
    },
    FileGroup {
        page: FilePage::Print,
        icon: ph::PRINTER,
        name: || tr("Print"),
        main: None,
        items: || {
            vec![
                (Cmd::PrintPreview, tr("Print Preview…")),
                (Cmd::ReportSettings, tr("Report Settings…")),
                (Cmd::OutputDesign, tr("Output Design…")),
                (Cmd::BatchOutput, tr("Batch Output…")),
            ]
        },
    },
    FileGroup {
        page: FilePage::Manage,
        icon: ph::ARCHIVE,
        name: || tr("Manage"),
        main: None,
        items: || {
            let mut all = vec![
                (Cmd::Assets, tr("My Assets…")),
                (Cmd::CheckUpdates, tr("Check for Updates…")),
                (Cmd::About, tr("About…")),
            ];
            if crate::web::ON {
                all.insert(1, (Cmd::BrowserData, tr("Data in This Browser…")));
            }
            all
        },
    },
    FileGroup {
        page: FilePage::Close,
        icon: ph::X,
        name: || tr("Close"),
        main: Some(Cmd::Close),
        items: || vec![(Cmd::Close, tr("Close")), (Cmd::CloseAll, tr("Close All"))],
    },
];

/// The key of the page that shows, in the memory of egui while the menu is
/// open.
fn page_key() -> egui::Id {
    egui::Id::new("file_menu_page")
}

/// The key of the one-column menu (a narrow screen): `true` while it shows
/// the commands of a group, not the groups.
fn narrow_key() -> egui::Id {
    egui::Id::new("file_menu_narrow")
}

/// The id of the popup of the File menu.
pub(super) fn menu_id() -> egui::Id {
    egui::Id::new("file_menu")
}

/// Opens the File menu on `page` (for the pictures of the windows).
#[cfg(test)]
pub fn open_file_menu(ctx: &egui::Context, page: FilePage) {
    egui::Popup::open_id(ctx, menu_id());
    ctx.data_mut(|d| d.insert_temp(page_key(), page));
}

/// Opens the File menu with the commands of the group `name` (Show Me).
pub fn show_file_group(ctx: &egui::Context, name: &str) {
    let Some(g) = FILE_GROUPS.iter().find(|g| (g.name)() == name) else {
        return;
    };
    egui::Popup::open_id(ctx, menu_id());
    ctx.data_mut(|d| {
        d.insert_temp(page_key(), g.page);
        d.insert_temp(narrow_key(), true);
    });
}

/// The menu shows the recent designs again when it opens next.
pub(super) fn forget_page(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<FilePage>(page_key());
        d.remove::<FilePage>(page_key().with("press"));
        d.remove::<bool>(narrow_key());
    });
}

/// The File menu.
pub(super) fn file_menu(ui: &mut egui::Ui, st: &mut AppState) {
    let ctx = ui.ctx().clone();
    let s = SelInfo::of(st);
    let mut page = ctx.data(|d| d.get_temp::<FilePage>(page_key())).unwrap_or_default();
    // The page when the pointer went down: on a touch screen, the pointer
    // comes to a group in the same frame as the press.
    let press_key = page_key().with("press");
    if ui.input(|i| i.pointer.any_pressed()) {
        ctx.data_mut(|d| d.insert_temp(press_key, page));
    }
    let at_press = ctx.data(|d| d.get_temp::<FilePage>(press_key));
    let mut close = false;
    let gap = 2.0 * ui.spacing().item_spacing.x;
    let (width, height) = room(ui);
    let height = (GROUP_H * FILE_GROUPS.len() as f32).max(MIN_H).min(height);
    if width < GROUPS_W + gap + NARROW_PAGE_W {
        close |= one_column(ui, st, &s, &mut page, width.min(PAGE_W), height);
    } else {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(GROUPS_W);
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::ScrollArea::vertical()
                    .id_salt("file_menu_groups")
                    .max_height(height)
                    .show(ui, |ui| {
                        for g in &FILE_GROUPS {
                            // A click on a group whose commands did not show
                            // before the click (a keyboard, a touch screen)
                            // shows them; the next click does its command.
                            let before = page;
                            let r = group_button(ui, g, page == g.page, GROUPS_W);
                            if r.hovered() && page != g.page && !goes_right(ui) {
                                page = g.page;
                            }
                            if r.clicked() {
                                let shown = if r.clicked_by(egui::PointerButton::Primary) {
                                    at_press == Some(g.page)
                                } else {
                                    before == g.page
                                };
                                page = g.page;
                                if let Some(cmd) = g.main.filter(|c| shown && st.can(*c, &s)) {
                                    st.run(cmd, &ctx);
                                    close = true;
                                }
                            }
                        }
                    });
            });
            // A separator in a row takes all the height that it can get:
            // this one has the height of the page.
            ui.add_sized(vec2(gap, height), egui::Separator::default().vertical());
            ui.vertical(|ui| {
                ui.set_width((width - GROUPS_W - gap).min(PAGE_W));
                ui.set_min_height(height);
                egui::ScrollArea::vertical()
                    .id_salt("file_menu_page")
                    .max_height(height)
                    .show(ui, |ui| {
                        close |= show_page(ui, st, &s, page, true);
                    });
            });
        });
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // (The browser closes a page.)
            if !crate::web::ON && ui.button(crate::i18n::fill("{}  Exit", &[&(ph::SIGN_OUT)])).clicked() {
                st.request(Pending::Quit);
                close = true;
            }
            let options = Cmd::Options;
            let b = egui::Button::new(format!("{}  {}", ph::GEAR, tr("Options…")));
            if ui.add(b).on_hover_text(options.meta().2).clicked() {
                st.run(options, &ctx);
                close = true;
            }
        });
    });
    ctx.data_mut(|d| d.insert_temp(page_key(), page));
    if close {
        ui.close();
    }
}

/// The width and the height that the menu has from where it starts to the
/// right edge and to the bottom of the screen, less its frame, the row of
/// Options and Exit, and a small space at the edge.
fn room(ui: &egui::Ui) -> (f32, f32) {
    let screen = ui.ctx().content_rect();
    let frame = ui.spacing().menu_margin.sum();
    let at = ui.cursor().min;
    let bottom_row = ui.spacing().interact_size.y + 3.0 * ui.spacing().item_spacing.y + 8.0;
    let width = screen.right() - at.x - frame.x / 2.0 - SCREEN_GAP;
    let height = screen.bottom() - at.y - frame.y / 2.0 - bottom_row - SCREEN_GAP;
    (width.max(GROUPS_W), height.max(3.0 * GROUP_H))
}

/// The menu in one column (a narrow screen): the groups, or the commands
/// of `page` with a row at the top that goes back to the groups. Returns
/// `true` if a command ran.
fn one_column(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo, page: &mut FilePage, width: f32, height: f32) -> bool {
    let ctx = ui.ctx().clone();
    let mut commands = ctx.data(|d| d.get_temp::<bool>(narrow_key())).unwrap_or(false);
    let mut ran = false;
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 0.0;
        let group = FILE_GROUPS.iter().find(|g| g.page == *page).filter(|_| commands);
        if let Some(g) = group {
            if back_button(ui, g, width).clicked() {
                commands = false;
            }
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("file_menu_page")
                .max_height(height - GROUP_H)
                .show(ui, |ui| {
                    ran = show_page(ui, st, s, *page, false);
                });
        } else {
            egui::ScrollArea::vertical()
                .id_salt("file_menu_groups")
                .max_height(height)
                .show(ui, |ui| {
                    for g in &FILE_GROUPS {
                        if group_button(ui, g, false, width).clicked() {
                            *page = g.page;
                            commands = true;
                        }
                    }
                });
        }
    });
    ctx.data_mut(|d| d.insert_temp(narrow_key(), commands));
    ran
}

/// The row at the top of the commands of a group in the one-column menu:
/// an arrow to the left and the name of the group. A click goes back to
/// the groups.
fn back_button(ui: &mut egui::Ui, g: &FileGroup, width: f32) -> egui::Response {
    let name = (g.name)();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, GROUP_H), Sense::click());
    let resp = crate::a11y::named(resp, tr("Back to the groups"));
    note_rect("File > Back", rect);
    frame(ui, rect, &resp, false, true);
    let (fg, _) = colors(ui, true);
    let mid = rect.center().y;
    ui.painter().text(
        egui::pos2(rect.left() + PAD + ICON_SIZE / 2.0, mid),
        Align2::CENTER_CENTER,
        ph::CARET_LEFT,
        FontId::proportional(16.0),
        fg,
    );
    ui.painter().text(
        egui::pos2(rect.left() + ICON_SIZE + 2.5 * PAD, mid),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(16.0),
        ui.visuals().strong_text_color(),
    );
    resp
}

/// `true` if the pointer goes to the right in this frame (to a command):
/// then the group under it does not show its commands yet. When the pointer
/// stops, the next frame (in a short time) shows them.
fn goes_right(ui: &egui::Ui) -> bool {
    let d = ui.input(|i| i.pointer.delta());
    let right = d.x > 0.0 && 2.0 * d.x >= d.y.abs();
    if right {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
    }
    right
}

/// A group button `width` wide: its icon, its name and an arrow.
fn group_button(ui: &mut egui::Ui, g: &FileGroup, on: bool, width: f32) -> egui::Response {
    let name = (g.name)();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, GROUP_H), Sense::click());
    let resp = crate::a11y::named(resp, name);
    note_rect(&format!("File > {name}"), rect);
    frame(ui, rect, &resp, on, true);
    let (fg, _) = colors(ui, true);
    let p = ui.painter();
    let mid = rect.center().y;
    p.text(
        egui::pos2(rect.left() + PAD + ICON_SIZE / 2.0, mid),
        Align2::CENTER_CENTER,
        g.icon,
        FontId::proportional(ICON_SIZE),
        fg,
    );
    let text = RichText::new(name).size(14.0);
    let text = if on { text.strong() } else { text };
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        width - ICON_SIZE - 4.0 * PAD - 10.0,
        egui::TextStyle::Body,
    );
    let at = egui::pos2(rect.left() + ICON_SIZE + 2.5 * PAD, mid - galley.size().y / 2.0);
    ui.painter().galley(at, galley, fg);
    ui.painter().text(
        egui::pos2(rect.right() - PAD, mid),
        Align2::RIGHT_CENTER,
        ph::CARET_RIGHT,
        FontId::proportional(11.0),
        ui.visuals().weak_text_color(),
    );
    resp
}

/// The right side: the title of the page (with `title`) and its commands
/// (or the recent designs). Returns `true` if a command ran.
fn show_page(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo, page: FilePage, title: bool) -> bool {
    let ctx = ui.ctx().clone();
    let group = FILE_GROUPS.iter().find(|g| g.page == page);
    if title {
        let title = group.map_or(tr("Recent designs"), |g| (g.name)());
        ui.add_space(2.0);
        ui.label(RichText::new(title).size(16.0).strong());
        ui.separator();
    }
    let mut ran = false;
    if let Some(g) = group {
        for (cmd, text) in (g.items)().into_iter().filter(|(cmd, _)| cmd.here()) {
            let (icon, _, tip) = cmd.meta();
            let glyph = match icon {
                Icon::Glyph(g) => g,
                Icon::Drawn(_) => "",
            };
            let enabled = st.can(cmd, s);
            let keys = cmd.keys(&ctx).unwrap_or_default();
            let mut r = page_item(ui, glyph, text, tip, &keys, enabled);
            note_file_item(cmd, r.rect);
            if crate::show_me::wants_item(st, cmd, ctx.input(|i| i.time)) {
                r.scroll_to_me(None);
            }
            if let Some(why) = st.why_not(cmd, s) {
                r = r.on_hover_text(why).on_disabled_hover_text(why);
            }
            if r.hovered() {
                st.hover_cmd = Some(cmd);
            }
            if r.clicked() {
                st.run(cmd, &ctx);
                ran = true;
            }
        }
    }
    if matches!(page, FilePage::Recent | FilePage::Open) {
        if page == FilePage::Open {
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Recent designs")).strong());
            ui.separator();
        }
        ran |= recent_designs(ui, st);
    }
    ran
}

/// The recent designs: the name of each file and its folder. Returns `true`
/// if one opened.
fn recent_designs(ui: &mut egui::Ui, st: &mut AppState) -> bool {
    let recent = st.settings.recent.clone();
    if recent.is_empty() {
        ui.weak(tr("No recent designs."));
        return false;
    }
    for path in &recent {
        let name = path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
        let folder = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
        if page_item(ui, ph::FILE, &name, &folder, "", true).clicked() {
            st.open_recent(path);
            return true;
        }
    }
    false
}

/// A command of a page: its icon at the left, its name (and keys) and a
/// line under it that says what it does.
fn page_item(ui: &mut egui::Ui, glyph: &str, name: &str, what: &str, keys: &str, enabled: bool) -> egui::Response {
    let w = ui.available_width();
    let text_x = ICON_SIZE + 3.0 * PAD;
    let keys_w = if keys.is_empty() {
        0.0
    } else {
        ui.painter()
            .layout_no_wrap(keys.to_string(), FontId::proportional(11.5), Color32::PLACEHOLDER)
            .size()
            .x
            + PAD
    };
    let (fg, _) = colors(ui, enabled);
    let weak = if enabled { ui.visuals().weak_text_color() } else { fg };
    let name_g = ui.painter().layout(
        name.to_string(),
        FontId::proportional(14.0),
        Color32::PLACEHOLDER,
        (w - text_x - PAD - keys_w).max(40.0),
    );
    let what_g = ui.painter().layout(
        what.to_string(),
        FontId::proportional(12.0),
        Color32::PLACEHOLDER,
        (w - text_x - PAD).max(40.0),
    );
    let h = (2.0 * PAD + name_g.size().y + 2.0 + what_g.size().y).max(ICON_SIZE + 2.0 * PAD);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), sense(enabled));
    let resp = crate::a11y::named(resp, name);
    note_rect(name, rect);
    if ui.is_rect_visible(rect) {
        frame(ui, rect, &resp, false, enabled);
        let p = ui.painter();
        p.text(
            egui::pos2(rect.left() + PAD + ICON_SIZE / 2.0, rect.top() + PAD + ICON_SIZE / 2.0),
            Align2::CENTER_CENTER,
            glyph,
            FontId::proportional(ICON_SIZE),
            fg,
        );
        let name_color = if enabled { ui.visuals().strong_text_color() } else { fg };
        let top = rect.top() + PAD;
        let name_h = name_g.size().y;
        p.galley(egui::pos2(rect.left() + text_x, top), name_g, name_color);
        if !keys.is_empty() {
            p.text(
                egui::pos2(rect.right() - PAD, top + name_h / 2.0),
                Align2::RIGHT_CENTER,
                keys,
                FontId::proportional(11.5),
                weak,
            );
        }
        p.galley(egui::pos2(rect.left() + text_x, top + name_h + 2.0), what_g, weak);
    }
    resp
}
