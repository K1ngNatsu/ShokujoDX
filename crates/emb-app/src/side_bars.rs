//! The icon bars of the side panels (ADR 0246).
//!
//! Sequence and Object Properties have a column at the full height at each
//! side of the canvas. The other side panels are icons on a narrow bar at
//! the edge of the window, on the side of their column
//! (`app::SIDE_GROUPS`). A click on an icon opens its panel over the
//! canvas, next to the bar. A click on the canvas, on the ribbon or on
//! another panel closes it, and the pin puts it in the dock as a tab of
//! its column. The × of that tab puts it back on its bar
//! (`Settings::rail_panels`).
//!
//! A tall narrow screen has all the side panels under the canvas and no
//! bars (ADR 0186), and the button that hides the side panels hides the
//! bars too.
//!
//! A tab bar of egui_dock does not make its titles shorter: titles that do
//! not fit go past its end, and the bar scrolls. So after a pin, the
//! column gets wide enough for the titles of its tabs (`fit_column`), but
//! the canvas keeps half of the dock. In a column that is still too
//! narrow, the tabs that are not in front show only their icon
//! (`short_titles`).

use eframe::egui::{self, Id, LayerId, Order, Pos2, Rect, Sense, Vec2};
use egui_dock::{DockState, Node, TabViewer};
use egui_phosphor::regular as ph;

use crate::app::{AppState, Side, Tab, side_of};
use crate::i18n::tr;

/// The width of an icon bar with icons only (points).
pub const BAR_W: f32 = 36.0;

/// The width of an icon bar with the names of the panels (points).
pub const NAMES_W: f32 = 64.0;

/// The width of the icon bars now.
pub fn bar_width(st: &AppState) -> f32 {
    if st.settings.rail_names { NAMES_W } else { BAR_W }
}

/// The least width of a panel that is open over the canvas (points).
const MIN_W: f32 = 260.0;

/// The margins of the title of a tab of the dock (egui_dock 0.21).
const TAB_MARGIN: f32 = 16.0;

/// The × of a tab: only the tab in front of a column has it.
const TAB_CLOSE: f32 = 24.0;

/// The icon bars and the side panel that is open over the canvas.
#[derive(Debug, Clone)]
pub struct Bars {
    /// The side panel that is open over the canvas.
    pub open: Option<Tab>,
    /// The width of that panel (points); the user drags its inner edge.
    pub width: f32,
    /// Put the open panel in front of the windows in the next frame.
    raise: bool,
    /// The places of the icon bars in this frame.
    rects: Vec<Rect>,
    /// The place of the dock in this frame: the open panel is over it.
    pub area: Rect,
    /// The panels that the user pinned: when the dock shows them, their
    /// columns get wide enough for the titles of their tabs (`fit_column`).
    pub fit: Vec<Tab>,
    /// The tabs that show only their icon (`short_titles`).
    pub short: Vec<Tab>,
}

impl Default for Bars {
    fn default() -> Self {
        Bars {
            open: None,
            // The table of the Stitch List fits in Japanese.
            width: 420.0,
            raise: false,
            rects: Vec::new(),
            area: Rect::NOTHING,
            fit: Vec::new(),
            short: Vec::new(),
        }
    }
}

/// The width of a title of a tab, with its margins (points).
fn title_width(ctx: &egui::Context, title: &str) -> f32 {
    let font = egui::TextStyle::Button.resolve(&ctx.global_style());
    let text = ctx.fonts_mut(|f| f.layout_no_wrap(title.to_owned(), font, egui::Color32::WHITE));
    text.size().x + TAB_MARGIN
}

/// The width of the tabs of a column with these titles: one of them is
/// in front and has its ×.
pub fn tabs_width<'a>(ctx: &egui::Context, titles: impl IntoIterator<Item = &'a str>) -> f32 {
    titles.into_iter().map(|t| title_width(ctx, t)).sum::<f32>() + TAB_CLOSE
}

/// The tabs of each column of side panels whose titles do not fit (after
/// `fit_column`, the canvas keeps half of the dock): the tabs that are not
/// in front show only their icon in the next frame, from the last tab,
/// until the titles fit. The tooltip and the screen reader have the name.
pub fn short_titles(dock: &DockState<Tab>, st: &mut AppState, ctx: &egui::Context) {
    let mut short = Vec::new();
    if active(st) {
        for (_, leaf) in dock.iter_leaves() {
            let width = leaf.rect().width();
            if width <= 0.0 || !leaf.tabs.iter().any(|t| side_of(*t).is_some()) {
                continue;
            }
            let names: Vec<String> = leaf
                .tabs
                .iter()
                .map(|t| st.panel_title(*t).text().to_string())
                .collect();
            let mut need = tabs_width(ctx, names.iter().map(String::as_str));
            for (i, t) in leaf.tabs.iter().enumerate().rev() {
                if need <= width {
                    break;
                }
                if i != leaf.active.0 {
                    need -= title_width(ctx, &names[i]) - title_width(ctx, icon(*t));
                    short.push(*t);
                }
            }
        }
    }
    st.bars.short = short;
}

/// After a pin, when the dock shows the pinned panel: makes its column
/// wide enough for the titles of its tabs. The canvas keeps half of the
/// width of the dock. This is done one time: the user can drag the column
/// narrower again. One column in a frame: the next column gets the places
/// of the frame after this change.
pub fn fit_column(dock: &mut DockState<Tab>, st: &mut AppState, ctx: &egui::Context) {
    if st.bars.fit.is_empty() {
        return;
    }
    // A panel that is on its bar again does not wait; a panel that is not
    // in the dock yet is there in the next frame.
    let gone = st.panels_below || st.side_hidden;
    let mut fit = std::mem::take(&mut st.bars.fit);
    fit.retain(|t| !gone && !st.on_bar(*t));
    let Some(path) = fit.iter().find_map(|t| dock.find_tab(t)) else {
        st.bars.fit = fit;
        return;
    };
    // The other panels of that column need no other change.
    fit.retain(|t| {
        dock.find_tab(t)
            .is_none_or(|p| (p.surface, p.node) != (path.surface, path.node))
    });
    st.bars.fit = fit;
    let Some(canvas) = dock.find_tab(&Tab::Canvas).and_then(|p| dock[p.surface][p.node].rect()) else {
        return;
    };
    let tree = &dock[path.surface];
    let (Some(leaf), Some(parent)) = (tree[path.node].get_leaf(), path.node.parent()) else {
        return;
    };
    let have = leaf.rect().width();
    let names: Vec<String> = leaf
        .tabs()
        .iter()
        .map(|t| st.panel_title(*t).text().to_string())
        .collect();
    let need = tabs_width(ctx, names.iter().map(String::as_str));
    // 2 points more: the dock puts its splits at whole points.
    let grow = (need + 2.0 - have).min(canvas.width() - st.bars.area.width() / 2.0);
    if grow <= 0.0 || have <= 0.0 {
        return;
    }
    // The fraction of a split is the part of its left child.
    let scale = (have + grow) / have;
    if let Node::Horizontal(split) = &mut dock[path.surface][parent] {
        split.fraction = if path.node.is_left() {
            split.fraction * scale
        } else {
            1.0 - (1.0 - split.fraction) * scale
        }
        .clamp(0.05, 0.95);
    }
}

/// The icon bars show: the side panels are at the sides of the canvas, and
/// the user did not hide them.
pub fn active(st: &AppState) -> bool {
    !st.panels_below && !st.side_hidden
}

/// The panel is on an icon bar that shows (simple mode shows the panels of
/// the simple tasks only).
pub fn on_shown_bar(st: &AppState, tab: Tab) -> bool {
    active(st)
        && st.on_bar(tab)
        && st.panel_shown(tab)
        && (!st.settings.simple_mode || crate::viewtools::SIMPLE_PANELS.contains(&tab))
}

/// Opens the panel `tab` of an icon bar over the canvas.
pub fn open(st: &mut AppState, tab: Tab) {
    st.bars.open = Some(tab);
    st.bars.raise = true;
}

/// The icon of a side panel.
pub fn icon(tab: Tab) -> &'static str {
    match tab {
        Tab::Properties => ph::SLIDERS_HORIZONTAL,
        Tab::Sequence => ph::LIST_NUMBERS,
        Tab::Styles => ph::PAINT_BRUSH,
        Tab::Threads => ph::PALETTE,
        Tab::StitchList => ph::LIST_DASHES,
        Tab::DesignInfo => ph::INFO,
        Tab::Clipart => ph::IMAGES,
        Tab::Exports => ph::EXPORT,
        _ => ph::SQUARE,
    }
}

/// The tooltip of the icon of a side panel (translated).
fn about(tab: Tab) -> &'static str {
    match tab {
        Tab::Properties => tr("Show the Object Properties panel: the settings of the selected objects."),
        Tab::Sequence => tr("Show the Sequence panel: the objects in their sew order, in color blocks."),
        Tab::Styles => tr("Show the Styles panel: the current properties, and named sets of stitch settings to apply."),
        Tab::Threads => tr("Show the Threads panel: thread names and colors, charts and colorways."),
        Tab::StitchList => tr("Show the Stitch list panel: every stitch, jump, trim, stop and color change."),
        Tab::DesignInfo => {
            tr("Show the Design Info panel: the size, the stitches, the threads and the warnings of the design.")
        }
        Tab::Clipart => tr("Show the Clipart panel: embroidery designs to add to your design."),
        Tab::Exports => tr("Show the Exports panel: the machine files that are made now, and the files made before."),
        _ => "",
    }
}

/// Draws the icon bars at the right and the left edge of `ui` (before the
/// dock, so the dock has the rest of the place).
pub fn bars(ui: &mut egui::Ui, st: &mut AppState) {
    st.bars.rects.clear();
    if !active(st) {
        st.bars.open = None;
        return;
    }
    for side in [Side::Right, Side::Left] {
        let tabs: Vec<Tab> = side.panels().iter().copied().filter(|t| on_shown_bar(st, *t)).collect();
        if tabs.is_empty() {
            continue;
        }
        let panel = match side {
            Side::Right => egui::Panel::right("side_bar_right"),
            Side::Left => egui::Panel::left("side_bar_left"),
        };
        let frame = egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(4, 6));
        let shown = panel
            .resizable(false)
            .exact_size(bar_width(st))
            .frame(frame)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for tab in tabs {
                    bar_button(ui, st, tab);
                }
                // A right click on the bar hides or shows the names.
                let rest = ui.available_rect_before_wrap();
                let r = ui.interact(rest, ui.id().with("rest"), Sense::click());
                r.context_menu(|ui| names_menu(ui, st));
            });
        st.bars.rects.push(shown.response.rect);
    }
    // A panel that left its bar (pinned, closed, simple mode) is not open.
    if st.bars.open.is_some_and(|t| !on_shown_bar(st, t)) {
        st.bars.open = None;
    }
}

/// An icon with its name under it. A long name takes two lines.
fn named_icon(ui: &mut egui::Ui, icon: &str, name: &str, on: bool) -> egui::Response {
    let width = ui.available_width();
    let color = ui.visuals().text_color();
    let job = |ui: &egui::Ui, size: f32| {
        let mut job = egui::text::LayoutJob::simple(name.to_owned(), egui::FontId::proportional(size), color, width);
        job.halign = egui::Align::Center;
        job.wrap.max_rows = 2;
        job.wrap.overflow_character = Some('…');
        ui.ctx().fonts_mut(|f| f.layout_job(job))
    };
    // A long word (in Spanish or Japanese) gets smaller letters, so it does
    // not break.
    let widest = |ui: &egui::Ui| {
        let font = egui::FontId::proportional(11.0);
        name.split_whitespace()
            .map(|w| {
                ui.ctx()
                    .fonts_mut(|f| f.layout_no_wrap(w.to_owned(), font.clone(), color))
                    .size()
                    .x
            })
            .fold(1.0_f32, f32::max)
    };
    let size = (11.0 * (width - 1.0) / widest(ui)).clamp(7.5, 11.0);
    let text = job(ui, size);
    let height = 26.0 + text.size().y + 3.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let v = ui.visuals();
    let fill = if on {
        v.selection.bg_fill
    } else if resp.hovered() || resp.has_focus() {
        v.widgets.hovered.weak_bg_fill
    } else {
        egui::Color32::TRANSPARENT
    };
    let color = if on { crate::kit::text_on(fill) } else { color };
    let p = ui.painter();
    p.rect_filled(rect, 4.0, fill);
    let at = Pos2::new(rect.center().x, rect.top() + 14.0);
    p.text(
        at,
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(18.0),
        color,
    );
    p.galley_with_override_text_color(Pos2::new(rect.center().x, rect.top() + 25.0), text, color);
    resp
}

/// The menu of an icon bar: with or without the names.
fn names_menu(ui: &mut egui::Ui, st: &mut AppState) {
    let mut on = st.settings.rail_names;
    if ui.checkbox(&mut on, tr("Names under the icons")).changed() {
        let mut s = st.settings.clone();
        s.rail_names = on;
        st.set_settings(s);
        ui.close();
    }
}

/// The icon of one panel on its bar. A click opens or closes the panel.
fn bar_button(ui: &mut egui::Ui, st: &mut AppState, tab: Tab) {
    let is_open = st.bars.open == Some(tab);
    let title = st.panel_title(tab).text().to_string();
    let resp = if st.settings.rail_names {
        named_icon(ui, icon(tab), &title, is_open)
    } else {
        let text = egui::RichText::new(icon(tab)).size(18.0);
        ui.add(egui::Button::selectable(is_open, text).min_size(Vec2::splat(28.0)))
    };
    // The Exports panel: a dot while files are made.
    if tab == Tab::Exports && st.jobs.active() > 0 {
        let at = resp.rect.right_top() + egui::vec2(-5.0, 5.0);
        ui.painter().circle_filled(at, 3.5, ui.visuals().selection.bg_fill);
    }
    let resp = crate::a11y::named_toggle(resp, &title, is_open).on_hover_text(about(tab));
    resp.context_menu(|ui| names_menu(ui, st));
    if resp.clicked() {
        if is_open {
            st.bars.open = None;
        } else {
            open(st, tab);
        }
    }
}

/// Draws the panel that is open over the canvas, at the side of its bar,
/// over the dock (`Bars::area`). A press outside of it, its bars, the
/// windows and the menus closes it.
pub fn flyout(ctx: &egui::Context, st: &mut AppState) {
    let Some(mut tab) = st.bars.open else {
        return;
    };
    let Some(side) = side_of(tab) else {
        st.bars.open = None;
        return;
    };
    let area = st.bars.area;
    if !area.is_positive() {
        return;
    }
    let width = st.bars.width.clamp(MIN_W, (area.width() * 0.7).max(MIN_W));
    let rect = match side {
        Side::Right => Rect::from_min_max(Pos2::new(area.right() - width, area.top()), area.right_bottom()),
        Side::Left => Rect::from_min_max(area.left_top(), Pos2::new(area.left() + width, area.bottom())),
    };
    let id = Id::new("side_panel_over_canvas");
    if std::mem::take(&mut st.bars.raise) {
        ctx.move_to_top(LayerId::new(Order::Middle, id));
    }
    let mut close = false;
    let mut pin = false;
    let style = ctx.global_style();
    // No shadow: it went over the bar of threads under the dock.
    let frame = egui::Frame::window(&style)
        .corner_radius(0)
        .shadow(egui::Shadow::NONE)
        .inner_margin(egui::Margin::same(6));
    let inner = rect.size() - frame.total_margin().sum();
    egui::Area::new(id)
        .order(Order::Middle)
        .fixed_pos(rect.min)
        .constrain(false)
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_min_size(inner);
                ui.set_max_size(inner);
                ui.horizontal(|ui| {
                    ui.strong(st.panel_title(tab).text().to_string());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let x = ui.button(ph::X).on_hover_text(tr("Close"));
                        if crate::a11y::named(x, tr("Close")).clicked() {
                            close = true;
                        }
                        let p = ui.button(ph::PUSH_PIN).on_hover_text(tr(
                            "Pin the panel: keep it open next to the canvas. The × of its tab puts it back on the bar.",
                        ));
                        if crate::a11y::named(p, tr("Pin")).clicked() {
                            pin = true;
                        }
                    });
                });
                ui.separator();
                egui::ScrollArea::new(TabViewer::scroll_bars(st, &tab))
                    .id_salt(("side_panel_over_canvas", tab))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let rest = ui.available_rect_before_wrap();
                        ui.expand_to_include_rect(rest);
                        TabViewer::ui(st, ui, &mut tab);
                    });
            });
            // The inner edge: a drag makes the panel wider or narrower.
            let edge_x = match side {
                Side::Right => rect.left(),
                Side::Left => rect.right(),
            };
            // Wider for a finger, as the separators of the docked panels
            // (the audit of 2026-12-17).
            let half = if st.touch_seen { 7.0 } else { 3.0 };
            let edge = Rect::from_x_y_ranges(edge_x - half..=edge_x + half, rect.y_range());
            let drag = ui.interact(edge, id.with("edge"), Sense::drag());
            if drag.hovered() || drag.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if drag.dragged() {
                let dx = drag.drag_delta().x;
                st.bars.width = match side {
                    Side::Right => width - dx,
                    Side::Left => width + dx,
                }
                .max(MIN_W);
            }
        });
    // A press on the canvas, the ribbon or a panel (the layers at the back)
    // closes the panel; a press on a window or a menu over it does not.
    let press = ctx.input(|i| (i.pointer.any_pressed()).then(|| i.pointer.press_origin()).flatten());
    if let Some(p) = press
        && !rect.expand(3.0).contains(p)
        && !st.bars.rects.iter().any(|r| r.contains(p))
        && ctx.layer_id_at(p).is_none_or(|l| l.order == Order::Background)
    {
        close = true;
    }
    if pin {
        st.pin_panel(tab, true);
    } else if close {
        st.bars.open = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::EmbApp;
    use eframe::egui::{Event, PointerButton};

    const SIZE: Vec2 = Vec2::new(1400.0, 900.0);

    fn app() -> (egui::Context, EmbApp) {
        let mut st = AppState::new(
            emb_model::HoopCatalog::builtin(),
            emb_model::MachineCatalog::builtin(),
            String::new(),
        );
        st.save_settings = false;
        st.show_start = false;
        st.add_sample_objects();
        let ctx = crate::test_util::ready_context();
        ctx.enable_accesskit();
        let mut app = EmbApp::for_test(st);
        frame(&ctx, &mut app, Vec::new());
        (ctx, app)
    }

    /// One frame; gives the widgets of the screen reader tree.
    fn frame(ctx: &egui::Context, app: &mut EmbApp, events: Vec<Event>) -> Vec<crate::steps::Node> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.draw(ui));
        out.textures_delta.clear();
        out.platform_output
            .accesskit_update
            .as_ref()
            .map(crate::steps::nodes_of)
            .unwrap_or_default()
    }

    fn click(ctx: &egui::Context, app: &mut EmbApp, at: Pos2) -> Vec<crate::steps::Node> {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(ctx, app, vec![Event::PointerMoved(at), button(true)]);
        frame(ctx, app, vec![button(false)]);
        frame(ctx, app, Vec::new())
    }

    /// After a pin, the column gets wide enough for the titles of its tabs,
    /// and the canvas keeps half of the dock. In Spanish on a screen of
    /// 1366 points, "Secuencia" and "Información del diseño" are wider than
    /// the column of Sequence; with "Exportaciones" too, a tab that is not
    /// in front shows its icon (the audit of 2026-12-17).
    #[test]
    fn the_titles_of_pinned_panels_fit_their_column() {
        let (ctx, mut app) = app();
        // A frame sets the language of the settings.
        app.state().settings.language = "es".into();
        let small = |ctx: &egui::Context, app: &mut EmbApp| -> Vec<crate::steps::Node> {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1366.0, 768.0))),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| app.draw(ui));
            out.textures_delta.clear();
            out.platform_output
                .accesskit_update
                .as_ref()
                .map(crate::steps::nodes_of)
                .unwrap_or_default()
        };
        let width_of = |app: &EmbApp, tab: Tab| {
            let p = app.dock().find_tab(&tab).expect("in the dock");
            app.dock()[p.surface][p.node].rect().expect("a leaf").width()
        };
        // The titles that the tabs of the column of a tab show.
        let shown = |app: &mut EmbApp, tab: Tab| -> f32 {
            let p = app.dock().find_tab(&tab).expect("in the dock");
            let tabs = app.dock()[p.surface][p.node].tabs().expect("a leaf").to_vec();
            let names: Vec<String> = tabs
                .iter()
                .map(|t| TabViewer::title(app.state(), &mut t.clone()).text().to_string())
                .collect();
            tabs_width(&ctx, names.iter().map(String::as_str))
        };
        small(&ctx, &mut app);
        assert_eq!(
            app.state().panel_title(Tab::DesignInfo).text(),
            "Información del diseño",
            "in Spanish"
        );
        let before = width_of(&app, Tab::Sequence);
        let dock = app.state().bars.area.width();

        // One pin: the column gets wider, and the titles fit.
        app.state().pin_panel(Tab::DesignInfo, true);
        small(&ctx, &mut app);
        small(&ctx, &mut app);
        let one = width_of(&app, Tab::DesignInfo);
        assert!(one > before + 1.0, "wider: {one} of {before}");
        assert!(shown(&mut app, Tab::DesignInfo) <= one + 0.5, "the titles fit");
        assert!(app.state().bars.short.is_empty(), "the whole titles");

        // Two pins in one frame, one at each side: the canvas keeps half,
        // and a tab that is not in front shows its icon.
        app.state().pin_panel(Tab::Exports, true);
        app.state().pin_panel(Tab::Threads, true);
        let mut nodes = Vec::new();
        for _ in 0..5 {
            nodes = small(&ctx, &mut app);
        }
        assert!(app.state().bars.fit.is_empty(), "done");
        let canvas = width_of(&app, Tab::Canvas);
        assert!(canvas >= dock / 2.0 - 1.0, "the canvas: {canvas} of {dock}");
        let column = width_of(&app, Tab::Exports);
        assert!(shown(&mut app, Tab::Exports) <= column + 0.5, "the titles fit");
        let short = app.state().bars.short.clone();
        assert!(!short.is_empty(), "the titles do not fit whole in {column}");
        for t in &short {
            let name = app.state().panel_title(*t).text().to_string();
            assert!(nodes.iter().any(|n| n.name == name), "the screen reader has {name}");
        }
        assert!(
            shown(&mut app, Tab::Threads) <= width_of(&app, Tab::Threads) + 0.5,
            "the right column"
        );

        // The fit is one time: a column that the user makes narrower stays
        // so.
        let p = app.dock().find_tab(&Tab::Sequence).expect("Sequence");
        let parent = p.node.parent().expect("a split");
        if let Node::Horizontal(split) = &mut app.dock_mut()[p.surface][parent] {
            split.fraction *= 0.8;
        }
        small(&ctx, &mut app);
        small(&ctx, &mut app);
        assert!(width_of(&app, Tab::Sequence) < column - 10.0, "the user's width");
        crate::i18n::set_language("en");
    }

    /// The icon of a panel on its bar opens the panel over the canvas, the
    /// icon again or a click on the canvas closes it, and the panel is not
    /// in the dock (ADR 0246).
    #[test]
    fn an_icon_opens_its_panel_over_the_canvas() {
        let (ctx, mut app) = app();
        let bars = app.state().bars.rects.clone();
        assert_eq!(bars.len(), 2, "a bar at each side");
        let right = bars[0];
        assert!(
            right.right() >= SIZE.x - 1.0 && right.width() <= NAMES_W + 1.0,
            "{right:?}"
        );
        assert!(bars[1].left() <= 1.0, "the left bar");
        // The second icon of the right bar: Threads.
        let threads = Pos2::new(right.center().x, right.top() + 6.0 + 28.0 + 4.0 + 14.0);
        let nodes = click(&ctx, &mut app, threads);
        assert_eq!(app.state().bars.open, Some(Tab::Threads));
        assert!(app.dock().find_tab(&Tab::Threads).is_none(), "not in the dock");
        assert!(nodes.iter().any(|n| n.name == tr("Pin")), "its pin");
        click(&ctx, &mut app, threads);
        assert_eq!(app.state().bars.open, None, "the icon again closes it");
        click(&ctx, &mut app, threads);
        assert_eq!(app.state().bars.open, Some(Tab::Threads));
        let canvas = app.state().bars.area.center();
        click(&ctx, &mut app, canvas);
        assert_eq!(app.state().bars.open, None, "a click on the canvas closes it");
    }

    /// The pin puts the open panel in the column of its side, and the × of
    /// its tab puts it back on its bar.
    #[test]
    fn the_pin_and_the_close_button() {
        let (ctx, mut app) = app();
        open(app.state(), Tab::DesignInfo);
        // A new area of egui takes clicks from its second frame.
        frame(&ctx, &mut app, Vec::new());
        let nodes = frame(&ctx, &mut app, Vec::new());
        let pin = nodes.iter().find(|n| n.name == tr("Pin")).expect("the pin").rect;
        click(&ctx, &mut app, pin.center());
        assert_eq!(app.state().bars.open, None);
        assert!(!app.state().on_bar(Tab::DesignInfo));
        let (d, s) = (
            app.dock().find_tab(&Tab::DesignInfo).expect("in the dock"),
            app.dock().find_tab(&Tab::Sequence).unwrap(),
        );
        assert_eq!((d.surface, d.node), (s.surface, s.node), "a tab of the Sequence column");
        // The × of its tab: egui_dock calls `on_close`, then takes the tab
        // out.
        let _ = egui_dock::TabViewer::on_close(app.state(), &mut Tab::DesignInfo);
        assert!(app.state().on_bar(Tab::DesignInfo) && app.state().panel_shown(Tab::DesignInfo));
        frame(&ctx, &mut app, Vec::new());
        assert!(app.dock().find_tab(&Tab::DesignInfo).is_none(), "back on its bar");
    }

    /// Simple mode shows the icons of its panels only, and a tall narrow
    /// screen has no bars.
    #[test]
    fn simple_mode_and_a_narrow_screen() {
        let (ctx, mut app) = app();
        app.state().settings.simple_mode = true;
        frame(&ctx, &mut app, Vec::new());
        assert!(on_shown_bar(app.state(), Tab::Threads) && on_shown_bar(app.state(), Tab::Exports));
        assert!(!on_shown_bar(app.state(), Tab::Styles) && !on_shown_bar(app.state(), Tab::DesignInfo));
        app.state().settings.simple_mode = false;
        open(app.state(), Tab::Styles);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 900.0))),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| app.draw(ui)).textures_delta.clear();
        assert!(app.state().panels_below && app.state().bars.rects.is_empty());
        assert_eq!(app.state().bars.open, None);
        assert!(app.dock().find_tab(&Tab::Styles).is_some(), "under the canvas");
    }
}
