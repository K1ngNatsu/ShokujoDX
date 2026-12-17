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

use eframe::egui::{self, Id, LayerId, Order, Pos2, Rect, Sense, Vec2};
use egui_dock::TabViewer;
use egui_phosphor::regular as ph;

use crate::app::{AppState, Side, Tab, side_of};
use crate::i18n::tr;

/// The width of an icon bar (points).
pub const BAR_W: f32 = 36.0;

/// The least width of a panel that is open over the canvas (points).
const MIN_W: f32 = 260.0;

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
        }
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
        let shown = panel.resizable(false).exact_size(BAR_W).frame(frame).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for tab in tabs {
                bar_button(ui, st, tab);
            }
        });
        st.bars.rects.push(shown.response.rect);
    }
    // A panel that left its bar (pinned, closed, simple mode) is not open.
    if st.bars.open.is_some_and(|t| !on_shown_bar(st, t)) {
        st.bars.open = None;
    }
}

/// The icon of one panel on its bar. A click opens or closes the panel.
fn bar_button(ui: &mut egui::Ui, st: &mut AppState, tab: Tab) {
    let is_open = st.bars.open == Some(tab);
    let title = TabViewer::title(st, &mut tab.clone()).text().to_string();
    let text = egui::RichText::new(icon(tab)).size(18.0);
    let resp = ui.add(egui::Button::selectable(is_open, text).min_size(Vec2::splat(28.0)));
    // The Exports panel: a dot while files are made.
    if tab == Tab::Exports && st.jobs.active() > 0 {
        let at = resp.rect.right_top() + egui::vec2(-5.0, 5.0);
        ui.painter().circle_filled(at, 3.5, ui.visuals().selection.bg_fill);
    }
    let resp = crate::a11y::named_toggle(resp, &title, is_open).on_hover_text(about(tab));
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
                    ui.strong(TabViewer::title(st, &mut tab).text().to_string());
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
            right.right() >= SIZE.x - 1.0 && right.width() <= BAR_W + 1.0,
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
