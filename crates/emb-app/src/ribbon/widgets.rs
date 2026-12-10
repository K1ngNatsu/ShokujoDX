//! The buttons and panels of the ribbon, and the help that is made from
//! the panels.

use super::*;

// ---- Widgets ----

pub(super) const LARGE: Vec2 = vec2(60.0, 68.0);
pub(super) const SMALL_H: f32 = 22.0;
pub(super) const ROW_GAP: f32 = 1.0;
pub(super) const CONTENT_H: f32 = 3.0 * SMALL_H + 2.0 * ROW_GAP;
pub(super) const TITLE_H: f32 = 15.0;

thread_local! {
    /// Button rectangles by name, in the order that they draw: a lesson
    /// marks them (ADR 0177), and tests click them.
    pub static RECTS: std::cell::RefCell<Vec<(String, Rect)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Keep the rectangles in `RECTS` in this frame: in the tests, and
    /// while a lesson shows.
    pub static RECORD: std::cell::Cell<bool> = const { std::cell::Cell::new(cfg!(test)) };
}

#[cfg(test)]
thread_local! {
    /// The width of the panels of the tab that showed last.
    pub static PANELS_W: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

/// The start of the name of the place of a panel in `RECTS` (then its title).
pub const PANEL_KEY: &str = "panel: ";

/// The start of the name in `RECTS` of the arrow of a drop-down button,
/// for each command under it that the button does not show (then its
/// name): a lesson marks the arrow; a test clicks the arrow, then the
/// command in the menu.
pub const MORE_KEY: &str = "more: ";

/// The rectangle of the ribbon button `label` in the last frame (while
/// `RECORD` is on): the first one (a tab) or the last one (a command,
/// after the tabs).
pub fn button_rect(label: &str, last: bool) -> Option<Rect> {
    RECTS.with(|r| {
        let r = r.borrow();
        let mut it = r.iter().filter(|(l, _)| l == label).map(|(_, rect)| *rect);
        if last { it.next_back() } else { it.next() }
    })
}

pub(super) fn note_rect(label: &str, rect: Rect) {
    if RECORD.with(std::cell::Cell::get) {
        RECTS.with(|r| r.borrow_mut().push((label.to_string(), rect)));
    }
}

/// Paints the background of a button for its state.
pub(super) fn frame(ui: &egui::Ui, rect: Rect, resp: &egui::Response, on: bool, enabled: bool) {
    let v = ui.visuals();
    let fill = if on {
        v.selection.bg_fill.gamma_multiply(0.45)
    } else if enabled && resp.hovered() {
        v.widgets.hovered.weak_bg_fill
    } else {
        return;
    };
    let stroke = if on {
        Stroke::new(1.0, v.selection.stroke.color.gamma_multiply(0.6))
    } else {
        Stroke::NONE
    };
    ui.painter().rect(rect, 4.0, fill, stroke, egui::StrokeKind::Inside);
}

pub(super) fn colors(ui: &egui::Ui, enabled: bool) -> (Color32, Color32) {
    let v = ui.visuals();
    let fg = if enabled {
        v.text_color()
    } else {
        v.weak_text_color().gamma_multiply(0.6)
    };
    (fg, v.panel_fill)
}

pub(super) fn tooltip(resp: egui::Response, ctx: &egui::Context, cmd: Cmd) -> egui::Response {
    let (_, name, tip) = cmd.meta();
    let text = match cmd.keys(ctx) {
        Some(k) => format!("{name} ({k})\n{tip}\nF1: help"),
        None => format!("{name}\n{tip}\nF1: help"),
    };
    resp.on_hover_text(&text).on_disabled_hover_text(text)
}

/// The id of the first ribbon button that can take the keyboard focus (F6).
pub(super) const FIRST_BUTTON: &str = "ribbon_first_button";

/// Keeps the id of the first button of the frame that can take the focus.
pub(super) fn note_focus(ui: &egui::Ui, resp: &egui::Response) {
    if resp.sense.senses_click() {
        let key = egui::Id::new(FIRST_BUTTON);
        let pass = ui.ctx().cumulative_pass_nr();
        ui.ctx().data_mut(|d| {
            let have = d.get_temp::<(u64, egui::Id)>(key);
            if have.is_none_or(|(p, _)| p != pass) {
                d.insert_temp(key, (pass, resp.id));
            }
        });
    }
}

/// F6: the keyboard focus goes to the first ribbon button. Then Tab and
/// Shift+Tab go from button to button, and Enter or Space runs one.
pub fn focus_ribbon(ctx: &egui::Context) -> bool {
    let id = ctx.data(|d| d.get_temp::<(u64, egui::Id)>(egui::Id::new(FIRST_BUTTON)));
    match id {
        Some((_, id)) => {
            ctx.memory_mut(|m| m.request_focus(id));
            true
        }
        None => false,
    }
}

pub(super) fn sense(enabled: bool) -> Sense {
    if enabled { Sense::click() } else { Sense::hover() }
}

/// The widest that a large button gets, so that its name has two lines at
/// most.
pub(super) const LARGE_MAX_W: f32 = 120.0;

/// The width of a large button and the font size of its name: two lines
/// at most (the button gets wider for a long name, also of a folded panel),
/// and no word wider than the button (a long word of a translation makes
/// the text smaller), so no word breaks in its middle.
pub(super) fn large_fit(ui: &egui::Ui, label: &str) -> (f32, f32) {
    let painter = ui.painter();
    let color = ui.visuals().text_color();
    let rows = |size: f32, w: f32| {
        painter
            .layout(label.to_string(), FontId::proportional(size), color, w - 4.0)
            .rows
            .len()
    };
    let widest = |size: f32| {
        label
            .split_whitespace()
            .map(|w| {
                painter
                    .layout_no_wrap(w.to_string(), FontId::proportional(size), color)
                    .size()
                    .x
            })
            .fold(0.0, f32::max)
    };
    let mut size = 11.5;
    while size > 8.5 && widest(size) > LARGE.x - 4.0 {
        size -= 0.5;
    }
    let mut w = LARGE.x.max((widest(size) + 4.0).min(LARGE_MAX_W));
    while w < LARGE_MAX_W && rows(size, w) > 2 {
        w += 4.0;
    }
    (w.ceil(), size)
}

/// A large button: the icon above the name (two lines at most).
pub(super) fn large(ui: &mut egui::Ui, icon: Icon, label: &str, on: bool, enabled: bool) -> egui::Response {
    let (w, size) = large_fit(ui, label);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, LARGE.y), sense(enabled));
    let resp = crate::a11y::named_toggle(resp, label, on);
    note_focus(ui, &resp);
    note_rect(label, rect);
    frame(ui, rect, &resp, on, enabled);
    let (fg, bg) = colors(ui, enabled);
    let icon_rect = Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 20.0), Vec2::splat(28.0));
    icons::paint(ui.painter(), icon_rect, icon, fg, bg);
    // Each line of the name is centered (a short second line too); the
    // rows of a centered layout go round x = 0.
    let mut job = egui::text::LayoutJob::simple(label.to_string(), FontId::proportional(size), fg, w - 4.0);
    job.halign = egui::Align::Center;
    let galley = ui.painter().layout_job(job);
    let pos = egui::pos2(rect.center().x, rect.top() + 38.0);
    ui.painter().galley(pos, galley, fg);
    resp
}

/// A small button: the icon left of the name. `menu` adds a down arrow.
pub(super) fn small(ui: &mut egui::Ui, icon: Icon, label: &str, on: bool, enabled: bool, menu: bool) -> egui::Response {
    let font = FontId::proportional(12.5);
    let (fg, bg) = colors(ui, enabled);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
    let arrow = if menu { 12.0 } else { 0.0 };
    let size = vec2(4.0 + 17.0 + 5.0 + galley.size().x + arrow + 6.0, SMALL_H);
    let (rect, resp) = ui.allocate_exact_size(size, sense(enabled));
    let resp = crate::a11y::named_toggle(resp, label, on);
    note_focus(ui, &resp);
    note_rect(label, rect);
    frame(ui, rect, &resp, on, enabled);
    let icon_rect = Rect::from_center_size(egui::pos2(rect.left() + 12.5, rect.center().y), Vec2::splat(16.0));
    icons::paint(ui.painter(), icon_rect, icon, fg, bg);
    let text_pos = egui::pos2(rect.left() + 26.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(text_pos, galley, fg);
    if menu {
        ui.painter().text(
            egui::pos2(rect.right() - 9.0, rect.center().y),
            Align2::CENTER_CENTER,
            ph::CARET_DOWN,
            FontId::proportional(10.0),
            fg,
        );
    }
    resp
}

/// A button with only an icon (the quick-access buttons).
pub(super) fn icon_button(ui: &mut egui::Ui, icon: Icon, label: &str, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(SMALL_H), sense(enabled));
    let resp = crate::a11y::named(resp, label);
    note_focus(ui, &resp);
    note_rect(label, rect);
    frame(ui, rect, &resp, false, enabled);
    let (fg, bg) = colors(ui, enabled);
    icons::paint(ui.painter(), rect.shrink(3.0), icon, fg, bg);
    resp
}

pub(super) fn cmd_button(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo, cmd: Cmd, big: bool) {
    let (icon, label, _) = cmd.meta();
    let enabled = st.can(cmd, s);
    let on = st.is_on(cmd);
    let resp = if big {
        large(ui, icon, label, on, enabled)
    } else {
        small(ui, icon, label, on, enabled, false)
    };
    let ctx = ui.ctx().clone();
    let resp = tooltip(resp, &ctx, cmd);
    if resp.hovered() {
        st.hover_cmd = Some(cmd);
    }
    if resp.clicked() {
        st.run(cmd, &ctx);
    }
}

/// A drop-down button of the Sketch tab (v0.3 plan, Stage 4): a large
/// button that runs the command it shows, and an arrow at its right that
/// opens a menu of all of `cmds`. The button shows the command in use, else
/// the last one picked from the menu, else the first. `key` keeps the last
/// pick.
pub(super) fn split_large(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo, key: &'static str, cmds: &[Cmd]) {
    let id = ui.id().with(("split", key));
    let picked: usize = ui
        .data(|d| d.get_temp(id))
        .unwrap_or(0)
        .min(cmds.len().saturating_sub(1));
    let shown = cmds.iter().position(|c| st.is_on(*c)).unwrap_or(picked);
    let Some(&cmd) = cmds.get(shown) else { return };
    let ctx = ui.ctx().clone();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        cmd_button(ui, st, s, cmd, true);
        let enabled = cmds.iter().any(|c| st.can(*c, s));
        let (rect, resp) = ui.allocate_exact_size(vec2(12.0, LARGE.y), sense(enabled));
        let more = crate::i18n::fill("More: {}", &[&cmd.meta().1]);
        let resp = crate::a11y::named(resp, &more).on_hover_text(&more);
        for c in cmds.iter().filter(|c| **c != cmd) {
            note_rect(&format!("{MORE_KEY}{}", c.meta().1), rect);
        }
        note_focus(ui, &resp);
        frame(ui, rect, &resp, false, enabled);
        let (fg, _) = colors(ui, enabled);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            ph::CARET_DOWN,
            FontId::proportional(10.0),
            fg,
        );
        egui::Popup::menu(&resp).show(|ui| {
            for (i, c) in cmds.iter().enumerate() {
                let (icon, label, _) = c.meta();
                let r = small(ui, icon, label, st.is_on(*c), st.can(*c, s), false);
                let r = tooltip(r, &ctx, *c);
                if r.clicked() {
                    ui.data_mut(|d| d.insert_temp(id, i));
                    st.run(*c, &ctx);
                    ui.close();
                }
            }
        });
    });
}

/// A small button that opens a menu.
pub(super) fn dropdown(
    ui: &mut egui::Ui,
    icon: &'static str,
    label: &str,
    tip: &str,
    enabled: bool,
    content: impl FnOnce(&mut egui::Ui),
) {
    let resp = small(ui, Icon::Glyph(icon), label, false, enabled, true).on_hover_text(tip);
    egui::Popup::menu(&resp).show(content);
}

/// A column of controls with the height of three small buttons.
pub(super) fn column(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        add(ui);
    });
}

/// The panels of `tab` that fold into one button, so that the panels fit
/// in `width` (the panels on the right fold first). Before the widths of
/// all panels are known, none folds.
pub(super) fn folded_panels(st: &AppState, tab: RibbonTab, width: f32) -> Vec<bool> {
    let n = tab.panels_in(st.settings.simple_mode).len();
    let w = |i: usize, f: bool| st.ribbon_widths.get(&(tab, i, f)).copied();
    let mut folded = vec![false; n];
    let Some(mut total) = (0..n).map(|i| w(i, false)).sum::<Option<f32>>() else {
        return folded;
    };
    for i in (0..n).rev() {
        if total <= width {
            break;
        }
        total -= w(i, false).unwrap_or(0.0) - w(i, true).unwrap_or(FOLDED_W);
        folded[i] = true;
    }
    folded
}

/// The width of a folded panel before it is measured.
pub(super) const FOLDED_W: f32 = LARGE.x + 13.0;

/// A command as the help shows it.
pub struct HelpCommand {
    pub label: &'static str,
    pub tip: &'static str,
    pub keys: Option<String>,
}

/// A ribbon panel as the help shows it.
pub struct HelpPanel {
    pub title: &'static str,
    pub commands: Vec<HelpCommand>,
}

/// The panels and commands of a ribbon tab, for its help topic.
pub fn help_panels(tab: RibbonTab, ctx: &egui::Context) -> Vec<HelpPanel> {
    tab.panels()
        .iter()
        .map(|p| HelpPanel {
            title: tr(p.title),
            commands: p
                .items
                .iter()
                .flat_map(|item| match item {
                    Large(c) => std::slice::from_ref(c),
                    Small(cs) | Custom(_, cs) => cs,
                })
                .map(|&cmd| {
                    let (_, label, tip) = cmd.meta();
                    HelpCommand {
                        label,
                        tip,
                        keys: cmd.keys(ctx),
                    }
                })
                .collect(),
        })
        .collect()
}

/// The ribbon tab that has the command: `open` if it has it (a command can
/// be on two tabs), else the first tab with it.
pub fn tab_of(cmd: Cmd, open: RibbonTab) -> Option<RibbonTab> {
    let has = |t: &RibbonTab| {
        t.panels().iter().any(|p| {
            p.items.iter().any(|item| match item {
                Large(c) => *c == cmd,
                Small(cs) | Custom(_, cs) => cs.contains(&cmd),
            })
        })
    };
    if has(&open) {
        return Some(open);
    }
    RibbonTab::ALL.into_iter().find(has)
}

/// The icon of a panel: the icon of its first button, else of the first
/// command of its other controls.
pub(super) fn panel_icon(p: &Panel) -> Icon {
    let first = |custom: bool| {
        p.items.iter().find_map(|item| match item {
            Large(c) if !custom => Some(c.meta().0),
            Small(cs) if !custom => cs.first().map(|c| c.meta().0),
            Custom(_, cs) if custom => cs.first().map(|c| c.meta().0),
            _ => None,
        })
    };
    first(false)
        .or_else(|| first(true))
        .unwrap_or(Icon::Glyph(ph::DOTS_THREE))
}

/// The popup of a folded panel under `resp`; a click on `resp` opens and
/// closes it. Unlike `egui::Popup::menu`, it keeps its own open state:
/// egui keeps one open popup in its memory, so a list (a combo box) in a
/// menu closed the menu, and the list did not show (the Machine list of a
/// folded Machine and Hoop panel). A click outside it closes it, but not a
/// click in a list that was open in it; Esc and a frame that does not show
/// it close it too. A command in it does not close it.
fn holding_popup(resp: &egui::Response, layout: egui::Layout, content: impl FnOnce(&mut egui::Ui)) {
    let ctx = resp.ctx.clone();
    let key = resp.id.with("holding_popup");
    let pass = ctx.cumulative_pass_nr();
    // The pass of the last frame that showed it open.
    let last = ctx.data(|d| d.get_temp::<u64>(key));
    let mut open = last.is_some_and(|l| l + 1 >= pass);
    // A list in it (a popup in the memory of egui) is open.
    let list_open = egui::Popup::is_any_open(&ctx);
    if resp.clicked() {
        open = !open;
        if open {
            // The other popups close, as when a menu opens.
            egui::Popup::close_all(&ctx);
        }
    }
    let mut shown = open;
    let area = egui::Popup::from_response(resp)
        .kind(egui::PopupKind::Menu)
        .layout(layout)
        .style(egui::containers::menu::menu_style)
        .gap(0.0)
        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
        .open_bool(&mut shown)
        .show(content);
    if area.is_some_and(|a| a.response.clicked_elsewhere()) && !resp.clicked() && !list_open {
        shown = false;
    }
    // Only an open popup keeps a value (Esc closes it in `show`).
    if open && shown {
        ctx.data_mut(|d| d.insert_temp(key, pass));
    } else if last.is_some() {
        ctx.data_mut(|d| d.remove::<u64>(key));
    }
}

/// The label of a folded panel: its title and a caret.
pub(super) fn folded_label(p: &Panel) -> String {
    format!("{} {}", tr(p.title), ph::CARET_DOWN)
}

/// A panel that does not fit: one large button with the panel title; a
/// click shows the panel under it.
pub(super) fn folded_panel(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo, p: &Panel) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        let resp = ui
            .horizontal_top(|ui| {
                ui.set_min_height(LARGE.y.max(CONTENT_H));
                large(ui, panel_icon(p), &folded_label(p), false, true)
            })
            .inner
            .on_hover_text(crate::i18n::fill(
                "The {} tools (the window is too narrow to show them all)",
                &[&tr(p.title)],
            ));
        holding_popup(&resp, egui::Layout::left_to_right(egui::Align::Min), |ui| {
            panel(ui, st, s, p)
        });
        let color = ui.visuals().weak_text_color();
        let galley = ui
            .painter()
            .layout_no_wrap(tr(p.title).to_string(), FontId::proportional(11.0), color);
        let (r, _) = ui.allocate_exact_size(vec2(LARGE.x.max(galley.size().x), TITLE_H), Sense::hover());
        ui.painter().galley(r.center() - galley.size() / 2.0, galley, color);
    });
    let (r, _) = ui.allocate_exact_size(vec2(11.0, LARGE.y + TITLE_H), Sense::hover());
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().vline(r.center().x, r.y_range().shrink(3.0), stroke);
}

pub(super) fn panel(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo, p: &Panel) {
    let shown = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        let content = ui
            .horizontal_top(|ui| {
                ui.set_min_height(LARGE.y.max(CONTENT_H));
                for item in p.items {
                    match item {
                        Large(cmd) => cmd_button(ui, st, s, *cmd, true),
                        Small(cmds) => column(ui, |ui| {
                            for cmd in *cmds {
                                cmd_button(ui, st, s, *cmd, false);
                            }
                        }),
                        Custom(add, _) => column(ui, |ui| add(ui, st, s)),
                    }
                }
            })
            .response
            .rect;
        let color = ui.visuals().weak_text_color();
        let galley = ui
            .painter()
            .layout_no_wrap(tr(p.title).to_string(), FontId::proportional(11.0), color);
        let (r, _) = ui.allocate_exact_size(vec2(content.width().max(galley.size().x), TITLE_H), Sense::hover());
        ui.painter().galley(r.center() - galley.size() / 2.0, galley, color);
    });
    // The place of the panel, for the pictures of the tutorials.
    note_rect(&format!("{PANEL_KEY}{}", tr(p.title)), shown.response.rect);
    // A line between the panels.
    let (r, _) = ui.allocate_exact_size(vec2(11.0, LARGE.y + TITLE_H), Sense::hover());
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().vline(r.center().x, r.y_range().shrink(3.0), stroke);
}
