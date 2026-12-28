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

/// The place of the button (or the item of an open menu) of `cmd` on the
/// ribbon in the last frame. Not by its name: a tab, and in a translation
/// also another command, can have the same name.
pub fn command_rect(cmd: Cmd) -> Option<Rect> {
    button_rect(&format!("cmd: {cmd:?}"), true)
}

/// The place of the arrow or the button that has `cmd` in its menu.
pub fn way_rect(cmd: Cmd) -> Option<Rect> {
    button_rect(&format!("way: {cmd:?}"), true)
}

/// The place of `cmd` in the open File menu (not of the button next to the
/// File button).
pub fn file_item_rect(cmd: Cmd) -> Option<Rect> {
    button_rect(&format!("item: {cmd:?}"), true)
}

/// The place of the small button of `cmd` next to the File button.
pub fn quick_rect(cmd: Cmd) -> Option<Rect> {
    button_rect(&format!("quick: {cmd:?}"), true)
}

/// Keeps the place for [`quick_rect`].
pub(super) fn note_quick(cmd: Cmd, rect: Rect) {
    if RECORD.with(std::cell::Cell::get) {
        note_rect(&format!("quick: {cmd:?}"), rect);
    }
}

/// Keeps the place for [`command_rect`].
pub(super) fn note_command(cmd: Cmd, rect: Rect) {
    if RECORD.with(std::cell::Cell::get) {
        note_rect(&format!("cmd: {cmd:?}"), rect);
    }
}

/// Keeps the place for [`way_rect`].
pub(super) fn note_way(cmd: Cmd, rect: Rect) {
    if RECORD.with(std::cell::Cell::get) {
        note_rect(&format!("way: {cmd:?}"), rect);
        note_rect(&format!("{MORE_KEY}{}", cmd.meta().1), rect);
    }
}

/// Keeps the place for [`file_item_rect`].
pub(super) fn note_file_item(cmd: Cmd, rect: Rect) {
    if RECORD.with(std::cell::Cell::get) {
        note_rect(&format!("item: {cmd:?}"), rect);
    }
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

/// The tooltip of a command: its name and keys, what to do first if it
/// cannot run now (`why`), and what it does.
pub(super) fn tooltip(
    resp: egui::Response,
    ctx: &egui::Context,
    cmd: Cmd,
    why: Option<&'static str>,
) -> egui::Response {
    let (_, name, tip) = cmd.meta();
    let text = match cmd.keys(ctx) {
        Some(k) => format!("{name} ({k})\n{tip}\nF1: help"),
        None => format!("{name}\n{tip}\nF1: help"),
    };
    // A gray button of the ribbon only feels the pointer (`sense`): for egui
    // it is not disabled, so it has the tooltip of a button that works.
    let show = |ui: &mut egui::Ui| {
        ui.set_max_width(ui.spacing().tooltip_width);
        if let Some(why) = why {
            ui.strong(why);
        }
        ui.label(&text);
    };
    if why.is_some() {
        // The screen reader knows too that the button does not work now.
        ctx.accesskit_node_builder(resp.id, |b| b.set_disabled());
    }
    resp.on_hover_ui(show).on_disabled_hover_ui(show)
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

/// A large button: the icon above the text (two lines at most). `label` is
/// its name for the screen reader, the lessons and the tests; `text` is
/// what it shows (a command that opens a window has "…").
pub(super) fn large(ui: &mut egui::Ui, icon: Icon, label: &str, text: &str, on: bool, enabled: bool) -> egui::Response {
    let (w, size) = large_fit(ui, text);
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
    let mut job = egui::text::LayoutJob::simple(text.to_string(), FontId::proportional(size), fg, w - 4.0);
    job.halign = egui::Align::Center;
    let galley = ui.painter().layout_job(job);
    let pos = egui::pos2(rect.center().x, rect.top() + 38.0);
    ui.painter().galley(pos, galley, fg);
    resp
}

/// A small button: the icon left of the name. `menu` adds a down arrow.
pub(super) fn small(ui: &mut egui::Ui, icon: Icon, label: &str, on: bool, enabled: bool, menu: bool) -> egui::Response {
    small_text(ui, icon, label, label, on, enabled, menu)
}

/// As [`small`], with a text that is not the name (as for [`large`]).
fn small_text(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    text: &str,
    on: bool,
    enabled: bool,
    menu: bool,
) -> egui::Response {
    let font = FontId::proportional(12.5);
    let (fg, bg) = colors(ui, enabled);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, fg);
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
        large(ui, icon, label, &cmd.button_text(), on, enabled)
    } else {
        small_text(ui, icon, label, &cmd.button_text(), on, enabled, false)
    };
    note_command(cmd, resp.rect);
    let ctx = ui.ctx().clone();
    let resp = tooltip(resp, &ctx, cmd, st.why_not(cmd, s));
    if resp.hovered() {
        st.hover_cmd = Some(cmd);
    }
    if resp.clicked() {
        st.run(cmd, &ctx);
        if cmd.opens_window() {
            close_folded(&ctx);
        }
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
            note_way(*c, rect);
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
                note_command(*c, r.rect);
                let r = tooltip(r, &ctx, *c, st.why_not(*c, s));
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

/// How much room a panel takes (ADR 0253).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fit {
    /// All names show.
    Full,
    /// The small buttons are icons; the large ones keep their names.
    Icons,
    /// One button with the name of the panel; a click shows the panel.
    Folded,
}

/// How the panels of `tab` show, so that they fit in `width`. The panels
/// that are not `main` give way first, from the right: first the names of
/// their small buttons go, then they fold. A panel never folds into a
/// button that is as wide as the panel. Before the widths of all panels
/// are known, all show in full.
pub(super) fn fit_panels(ui: &egui::Ui, st: &AppState, tab: RibbonTab, width: f32) -> Vec<Fit> {
    let panels = tab.panels_in(st.settings.simple_mode);
    let known = |i: usize, f: Fit| st.ribbon_widths.get(&(tab, i, f)).copied();
    let full: Option<Vec<f32>> = (0..panels.len()).map(|i| known(i, Fit::Full)).collect();
    let mut fit = vec![Fit::Full; panels.len()];
    let Some(full) = full else { return fit };
    let w = |i: usize, f: Fit| match f {
        Fit::Full => full[i],
        Fit::Icons => known(i, f).unwrap_or_else(|| full[i] - names_width(ui, &panels[i])),
        Fit::Folded => known(i, f).unwrap_or(FOLDED_W),
    };
    let mut order: Vec<usize> = (0..panels.len()).rev().filter(|i| !panels[*i].main).collect();
    order.extend((0..panels.len()).rev().filter(|i| panels[*i].main));
    let mut total: f32 = full.iter().sum();
    for to in [Fit::Icons, Fit::Folded] {
        for &i in &order {
            if total <= width {
                break;
            }
            let less = w(i, fit[i]) - w(i, to);
            if less > 8.0 {
                total -= less;
                fit[i] = to;
            }
        }
    }
    // The panels that fold last can leave room for the others: first a
    // folded panel opens, then the names come back.
    for (from, to) in [
        (Fit::Folded, Fit::Icons),
        (Fit::Folded, Fit::Full),
        (Fit::Icons, Fit::Full),
    ] {
        for &i in order.iter().rev() {
            let more = w(i, to) - w(i, fit[i]);
            if fit[i] == from && total + more <= width {
                total += more;
                fit[i] = to;
            }
        }
    }
    fit
}

/// The width of the names of the small buttons of `p`.
fn names_width(ui: &egui::Ui, p: &Panel) -> f32 {
    let one = |c: &Cmd| {
        let font = FontId::proportional(12.5);
        let text = ui.painter().layout_no_wrap(c.button_text(), font, Color32::WHITE);
        32.0 + text.size().x - SMALL_H
    };
    p.items
        .iter()
        .map(|item| match item {
            Small(cs) => cs.iter().map(one).fold(0.0, f32::max),
            _ => 0.0,
        })
        .sum()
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

/// The key of the pass that showed the popup of a folded panel last.
fn open_key() -> egui::Id {
    egui::Id::new("folded_panel_open")
}

/// The key that closes the popup of a folded panel in the next pass.
fn close_key() -> egui::Id {
    egui::Id::new("folded_panel_close")
}

/// The popup of a folded panel, the File menu or a list shows: Esc closes
/// it, and no other thing takes that Esc (`AppState::handle_shortcuts`).
pub fn menu_is_open(ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    egui::Popup::is_any_open(ctx)
        || ctx
            .data(|d| d.get_temp::<u64>(open_key()))
            .is_some_and(|l| l + 1 >= pass)
}

/// The place of the popup of a folded panel that shows.
pub fn folded_popup(ctx: &egui::Context) -> Option<Rect> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| {
        let last = d.get_temp::<u64>(open_key())?;
        (last + 1 >= pass).then(|| d.get_temp::<Rect>(open_key()))?
    })
}

/// Closes the popup of a folded panel (a command of it opened a window).
pub(super) fn close_folded(ctx: &egui::Context) {
    if folded_popup(ctx).is_some() {
        ctx.data_mut(|d| d.insert_temp(close_key(), true));
    }
}

/// The space between the popup of a folded panel and the edge of the screen.
const SCREEN_EDGE: f32 = 12.0;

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
    // A list in it (a popup in the memory of egui) was open before this
    // pass: a click in the list is not a click elsewhere. The File menu can
    // open in this pass, before the panels draw: it closes the panel.
    let list_key = key.with("list");
    let list_open = ctx.data(|d| d.get_temp::<bool>(list_key)).unwrap_or(false);
    let any = egui::Popup::is_any_open(&ctx);
    ctx.data_mut(|d| d.insert_temp(list_key, any));
    let file_menu = egui::Popup::is_id_open(&ctx, file_menu::menu_id());
    // (Only the panel that is open takes the key: more than one can be
    // folded.)
    let close = open && ctx.data_mut(|d| d.remove_temp::<bool>(close_key())).is_some();
    if close || file_menu {
        open = false;
    }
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
        .show(|ui| {
            // On a phone the panel can be wider than the screen: it scrolls.
            ui.set_max_width((ctx.content_rect().width() - 2.0 * SCREEN_EDGE).max(120.0));
            egui::ScrollArea::horizontal().show(ui, |ui| ui.with_layout(layout, content));
        });
    let rect = area.as_ref().map_or(Rect::NOTHING, |a| a.response.rect);
    if area.is_some_and(|a| a.response.clicked_elsewhere()) && !resp.clicked() && !list_open {
        shown = false;
    }
    // Only an open popup keeps a value (Esc closes it in `show`).
    if open && shown {
        ctx.data_mut(|d| {
            d.insert_temp(key, pass);
            d.insert_temp(open_key(), pass);
            d.insert_temp(open_key(), rect);
        });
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
                let label = folded_label(p);
                large(ui, panel_icon(p), &label, &label, false, true)
            })
            .inner
            .on_hover_text(crate::i18n::fill(
                "The {} tools (the window is too narrow to show them all)",
                &[&tr(p.title)],
            ));
        holding_popup(&resp, egui::Layout::left_to_right(egui::Align::Min), |ui| {
            panel(ui, st, s, p, false)
        });
        // The button has the title of the panel: the row of the titles
        // stays empty here.
        ui.allocate_exact_size(vec2(LARGE.x, TITLE_H), Sense::hover());
    });
    let (r, _) = ui.allocate_exact_size(vec2(11.0, LARGE.y + TITLE_H), Sense::hover());
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().vline(r.center().x, r.y_range().shrink(3.0), stroke);
}

/// A panel: its buttons and controls over its title. `icons`: the small
/// buttons show no names (a narrow window).
pub(super) fn panel(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo, p: &Panel, icons: bool) {
    let shown = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        let content = ui
            .horizontal_top(|ui| {
                ui.set_min_height(LARGE.y.max(CONTENT_H));
                for item in p.items {
                    match item {
                        Large(cmd) if !cmd.here() => {}
                        Large(cmd) => cmd_button(ui, st, s, *cmd, true),
                        Small(cmds) => column(ui, |ui| {
                            for cmd in cmds.iter().filter(|c| c.here()) {
                                if icons {
                                    icon_cmd(ui, st, s, *cmd);
                                } else {
                                    cmd_button(ui, st, s, *cmd, false);
                                }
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
        // A title that is longer than its buttons is cut, not the panel wider.
        let wide = if icons {
            content.width().max(galley.size().x.min(content.width() + 34.0))
        } else {
            content.width().max(galley.size().x)
        };
        let (r, _) = ui.allocate_exact_size(vec2(wide, TITLE_H), Sense::hover());
        let galley = if galley.size().x > wide {
            let font = FontId::proportional(11.0);
            let mut job = egui::text::LayoutJob::simple_singleline(tr(p.title).to_string(), font, color);
            job.wrap = egui::text::TextWrapping::truncate_at_width(wide);
            ui.painter().layout_job(job)
        } else {
            galley
        };
        ui.painter().galley(r.center() - galley.size() / 2.0, galley, color);
    });
    // The place of the panel, for the pictures of the tutorials.
    note_rect(&format!("{PANEL_KEY}{}", tr(p.title)), shown.response.rect);
    // A line between the panels.
    let (r, _) = ui.allocate_exact_size(vec2(11.0, LARGE.y + TITLE_H), Sense::hover());
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().vline(r.center().x, r.y_range().shrink(3.0), stroke);
}
