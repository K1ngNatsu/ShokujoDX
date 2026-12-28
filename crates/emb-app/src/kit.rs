//! The parts that all windows share, so that the same thing looks the same
//! everywhere (ADR 0252): the main button of a window, joined buttons for
//! one choice, the text colors and the counts of things.

use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, vec2};

use crate::i18n::tr;

/// The height of the buttons at the end of a window.
const BUTTON_H: f32 = 26.0;
/// The least width of the buttons at the end of a window.
const BUTTON_W: f32 = 84.0;

/// The fill of the main button and of the File button. High contrast has
/// its own mark color.
pub fn accent(v: &egui::Visuals) -> Color32 {
    let high = v.override_text_color.is_some();
    match (high, v.dark_mode) {
        (true, _) => v.selection.bg_fill,
        (false, true) => Color32::from_rgb(0, 104, 150),
        (false, false) => Color32::from_rgb(0, 95, 140),
    }
}

/// Black or white: the one that is easier to read on `fill`.
pub fn text_on(fill: Color32) -> Color32 {
    if contrast(fill, Color32::WHITE) >= contrast(fill, Color32::BLACK) {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

/// The contrast of two colors as WCAG counts it: 1 to 21. Text needs 4.5.
pub fn contrast(a: Color32, b: Color32) -> f64 {
    let lum = |c: Color32| {
        let [r, g, b, _] = c.to_array().map(|x| {
            let x = f64::from(x) / 255.0;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (lum(a) + 0.05, lum(b) + 0.05);
    if a > b { a / b } else { b / a }
}

/// The main button of a window: the action that the window is for. Its
/// text names the action. A window has one.
pub fn main_button(ui: &mut egui::Ui, enabled: bool, text: impl Into<String>) -> egui::Response {
    let fill = accent(ui.visuals());
    let text = RichText::new(text.into());
    let button = if enabled {
        egui::Button::new(text.color(text_on(fill))).fill(fill)
    } else {
        egui::Button::new(text)
    };
    ui.add_enabled(enabled, button.min_size(vec2(BUTTON_W, BUTTON_H)))
}

/// The other buttons at the end of a window (Cancel, Close).
pub fn button(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    ui.add(egui::Button::new(text.into()).min_size(vec2(BUTTON_W, BUTTON_H)))
}

/// A screen that is less wide than this is a phone that is held upright.
pub const PHONE_W: f32 = 480.0;

/// The program shows on a phone that is held upright: windows have one
/// column, and their rows go on in a next line (ADR 0351).
pub fn on_phone(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < PHONE_W
}

/// A row of controls. On a phone, the controls with no room go to a next
/// line.
pub fn row<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    if on_phone(ui.ctx()) {
        ui.horizontal_wrapped(add)
    } else {
        ui.horizontal(add)
    }
}

/// On a phone, the next control of a [`row`] starts a new line: before a
/// control of more than one part (a list, a slider with its value), which
/// egui does not move to the next line.
pub fn next_line(ui: &mut egui::Ui) {
    if on_phone(ui.ctx()) && ui.layout().main_wrap() {
        ui.end_row();
    }
}

/// A form with a label and a control in each row of `grid`. On a phone, the
/// control is under its label.
pub fn form(ui: &mut egui::Ui, grid: egui::Grid, add: impl FnOnce(&mut egui::Ui)) {
    if on_phone(ui.ctx()) {
        ui.vertical(add);
    } else {
        grid.show(ui, add);
    }
}

/// The width of a picture that is `want` points wide on a large screen.
pub fn picture_width(ui: &egui::Ui, want: f32) -> f32 {
    if on_phone(ui.ctx()) {
        want.min(ui.available_width())
    } else {
        want
    }
}

/// One choice of a few, as joined buttons with a line round them: the
/// value, its name and its tooltip (or no text). `true` after a change.
pub fn choice<T: Copy + PartialEq>(ui: &mut egui::Ui, value: &mut T, options: &[(T, &str, &str)]) -> bool {
    let mut changed = false;
    // A row that is wider than the screen (a phone, a long translation) is a
    // list.
    let pad = 2.0 * ui.spacing().button_padding.x;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let width = |name: &str| {
        let text = ui
            .painter()
            .layout_no_wrap(name.to_string(), font.clone(), egui::Color32::PLACEHOLDER);
        (text.size().x + pad).max(36.0)
    };
    let all = options.iter().map(|(_, name, _)| width(name)).sum::<f32>();
    let phone = on_phone(ui.ctx());
    let room = ui.ctx().content_rect().width() - 60.0;
    if phone && all > ui.available_size_before_wrap().x {
        next_line(ui);
    }
    if all > if phone { room.min(ui.available_width()) } else { room } {
        let now = options
            .iter()
            .find(|(v, ..)| v == value)
            .map_or(tr("(choose)"), |(_, name, _)| *name);
        let id = ui.next_auto_id();
        ui.skip_ahead_auto_ids(1);
        egui::ComboBox::from_id_salt(id).selected_text(now).show_ui(ui, |ui| {
            for (v, name, tip) in options {
                let r = ui.selectable_value(value, *v, *name);
                changed |= r.changed();
                if !tip.is_empty() {
                    r.on_hover_text(*tip);
                }
            }
        });
        return changed;
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = -1.0;
        ui.horizontal(|ui| {
            for (i, (v, name, tip)) in options.iter().enumerate() {
                let on = *v == *value;
                let r = segment(ui, name, on, i == 0, i + 1 == options.len(), true);
                let r = if tip.is_empty() { r } else { r.on_hover_text(*tip) };
                if r.clicked() && !on {
                    *value = *v;
                    changed = true;
                }
            }
        });
    });
    changed
}

/// The label of a field in a panel. All labels of a panel have one width, so
/// the sliders and the values begin at one line (ADR 0255). A long label
/// goes on in a second line.
pub fn field(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    // From the width of the panel, not from the rest of a row.
    let width = (ui.max_rect().width() * 0.34).clamp(84.0, 132.0);
    let height = ui.spacing().interact_size.y;
    let layout = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true);
    ui.allocate_ui_with_layout(vec2(width, height), layout, |ui| {
        ui.set_min_width(width);
        ui.set_max_width(width);
        ui.add(egui::Label::new(text.into()).wrap())
    })
    .inner
}

/// One button of a row of joined buttons.
pub fn segment(ui: &mut egui::Ui, name: &str, on: bool, first: bool, last: bool, enabled: bool) -> egui::Response {
    let (fill, line) = {
        let v = ui.visuals();
        let line = Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color);
        (if on { accent(v) } else { v.widgets.inactive.weak_bg_fill }, line)
    };
    let text = if on {
        RichText::new(name).color(text_on(fill))
    } else {
        RichText::new(name)
    };
    let round = CornerRadius {
        nw: if first { 4 } else { 0 },
        sw: if first { 4 } else { 0 },
        ne: if last { 4 } else { 0 },
        se: if last { 4 } else { 0 },
    };
    let button = egui::Button::new(text)
        .fill(fill)
        .stroke(line)
        .corner_radius(round)
        .min_size(vec2(36.0, 22.0));
    crate::a11y::named_toggle(ui.add_enabled(enabled, button), name, on)
}

/// `one` for one thing, else `many` with the number: "1 object",
/// "3 objects".
pub fn count(n: usize, one: &str, many: &'static str) -> String {
    if n == 1 {
        tr(one).to_string()
    } else {
        crate::i18n::fill(many, &[&n])
    }
}

/// The unit of a quantity field: " piece" or " pieces".
pub fn pieces(n: u32) -> &'static str {
    if n == 1 { tr(" piece") } else { tr(" pieces") }
}

/// The colors of the program: those of egui, with text that is easy to
/// read. Hints and units have a contrast of 4.5 or more (ADR 0252).
pub fn visuals(theme: egui::Theme) -> egui::Visuals {
    let mut v = theme.default_visuals();
    let (text, button, weak) = if v.dark_mode { (190, 210, 150) } else { (45, 40, 98) };
    v.widgets.noninteractive.fg_stroke.color = Color32::from_gray(text);
    v.widgets.inactive.fg_stroke.color = Color32::from_gray(button);
    v.weak_text_color = Some(Color32::from_gray(weak));
    v
}

/// A window of the program. All windows look the same (ADR 0254): the
/// title at the left, the × at the right, a line under them, and no
/// triangle that folds the window. It takes the settings of
/// `egui::Window` that the program uses.
pub struct Window<'a> {
    window: egui::Window<'a>,
    title: String,
    open: Option<&'a mut bool>,
}

/// The height of the title of a window.
const TITLE_H: f32 = 20.0;

impl<'a> Window<'a> {
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        Window {
            window: egui::Window::new(title.clone()).title_bar(false).collapsible(false),
            title,
            open: None,
        }
    }

    fn map(self, f: impl FnOnce(egui::Window<'a>) -> egui::Window<'a>) -> Self {
        Window {
            window: f(self.window),
            ..self
        }
    }

    pub fn id(self, id: egui::Id) -> Self {
        self.map(|w| w.id(id))
    }

    /// The window has a ×, which sets `open` to false.
    pub fn open(self, open: &'a mut bool) -> Self {
        Window {
            open: Some(open),
            ..self
        }
    }

    pub fn resizable(self, on: impl Into<egui::Vec2b>) -> Self {
        self.map(|w| w.resizable(on))
    }

    pub fn anchor(self, align: egui::Align2, offset: impl Into<egui::Vec2>) -> Self {
        self.map(|w| w.anchor(align, offset))
    }

    pub fn pivot(self, pivot: egui::Align2) -> Self {
        self.map(|w| w.pivot(pivot))
    }

    pub fn current_pos(self, pos: impl Into<egui::Pos2>) -> Self {
        self.map(|w| w.current_pos(pos))
    }

    pub fn default_pos(self, pos: impl Into<egui::Pos2>) -> Self {
        self.map(|w| w.default_pos(pos))
    }

    pub fn default_width(self, width: f32) -> Self {
        self.map(|w| w.default_width(width))
    }

    pub fn default_height(self, height: f32) -> Self {
        self.map(|w| w.default_height(height + TITLE_H))
    }

    pub fn default_size(self, size: impl Into<egui::Vec2>) -> Self {
        self.map(|w| w.default_size(size))
    }

    pub fn min_size(self, size: impl Into<egui::Vec2>) -> Self {
        self.map(|w| w.min_size(size))
    }

    pub fn max_width(self, width: f32) -> Self {
        self.map(|w| w.max_width(width))
    }

    pub fn drag_area(self, area: egui::WindowDrag) -> Self {
        self.map(|w| w.drag_area(area))
    }

    pub fn show<R>(
        self,
        ctx: &egui::Context,
        content: impl FnOnce(&mut egui::Ui) -> R,
    ) -> Option<egui::InnerResponse<Option<R>>> {
        let Window { window, title, open } = self;
        if open.as_deref() == Some(&false) {
            return None;
        }
        let has_close = open.is_some();
        let mut close = false;
        let shown = window.show(ctx, |ui| {
            // The place of the title; the × goes to the right edge when the
            // width of the contents is known.
            let galley = title_galley(ui, &title);
            let least = galley.size().x + if has_close { TITLE_H + 8.0 } else { 0.0 };
            let (at, _) = ui.allocate_exact_size(vec2(least, TITLE_H), egui::Sense::hover());
            ui.painter().galley(
                egui::pos2(at.left(), at.center().y - galley.size().y / 2.0),
                galley,
                Color32::PLACEHOLDER,
            );
            ui.separator();
            let r = scroll_on_phone(ui, content);
            if has_close {
                // On a phone, contents that are wider than the screen do not
                // take the × away with them.
                let right = ui.min_rect().right().min(ui.ctx().content_rect().right() - 8.0);
                close = close_button(ui, egui::pos2(right - TITLE_H / 2.0, at.center().y)).clicked();
            }
            r
        });
        if close && let Some(open) = open {
            *open = false;
        }
        shown
    }
}

/// The mark in the memory of egui that a window scrolls on a phone (the
/// tests of the windows).
#[cfg(test)]
pub const PHONE_SCROLLS: &str = "a window scrolls on a phone";

/// The contents of a window. On a phone, contents that are larger than the
/// screen scroll, so each control stays in reach.
fn scroll_on_phone<R>(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if !on_phone(ui.ctx()) {
        return content(ui);
    }
    let screen = ui.ctx().content_rect();
    let edges = ui.spacing().window_margin.sum() + egui::Vec2::splat(8.0);
    // (The title is above the contents, and the window can end lower than it
    // starts.)
    let room = vec2(
        screen.width() - edges.x,
        (screen.height() - edges.y - TITLE_H - 16.0).max(120.0),
    );
    let id = ui.id().with("larger than a phone");
    // The directions that scroll, and those that were too large in the last
    // frame: the first frames of a window do not have its size yet.
    let (was, before, last): (egui::Vec2b, egui::Vec2b, egui::Vec2) =
        ui.ctx().data(|d| d.get_temp(id)).unwrap_or_default();
    let (size, r) = if was.any() {
        let out = egui::ScrollArea::new(was)
            .id_salt("phone")
            .max_width(room.x)
            .max_height(room.y)
            .show(ui, |ui| {
                if was.x {
                    // (A part that scrolls to the side has no width of its own.)
                    ui.set_max_width(room.x);
                }
                content(ui)
            });
        (out.content_size, out.inner)
    } else {
        let out = ui.scope(content);
        (out.response.rect.size(), out.inner)
    };
    // A direction that scrolls goes on to scroll while the window is open: a
    // window that changes between the two would jump.
    let over = egui::Vec2b::new(size.x > room.x + 1.0, size.y > room.y + 1.0);
    let now = egui::Vec2b::new(was.x || (over.x && before.x), was.y || (over.y && before.y));
    #[cfg(test)]
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new(PHONE_SCROLLS), (now, size - room)));
    // (egui puts a window in the screen with the size of the frame before.)
    if (now, over) != (was, before) || (size - last).length() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(id, (now, over, size)));
        ui.ctx().request_repaint();
    }
    r
}

fn title_galley(ui: &egui::Ui, title: &str) -> std::sync::Arc<egui::Galley> {
    let color = ui.visuals().strong_text_color();
    ui.painter()
        .layout_no_wrap(title.to_string(), egui::FontId::proportional(15.0), color)
}

/// The × of a window, with its middle at `at`.
fn close_button(ui: &mut egui::Ui, at: egui::Pos2) -> egui::Response {
    let rect = egui::Rect::from_center_size(at, egui::Vec2::splat(TITLE_H));
    let r = ui.interact(rect, ui.id().with("close"), egui::Sense::click());
    let r = crate::a11y::named(r, tr("Close window"));
    if r.hovered() || r.has_focus() {
        ui.painter()
            .rect_filled(rect, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    ui.painter().text(
        at,
        egui::Align2::CENTER_CENTER,
        egui_phosphor::regular::X,
        egui::FontId::proportional(14.0),
        ui.visuals().text_color(),
    );
    r
}

/// A folded part of a window for more settings.
pub fn folded(ui: &egui::Ui, title: impl Into<egui::WidgetText>) -> egui::CollapsingHeader {
    let open = ui
        .ctx()
        .data(|d| d.get_temp(egui::Id::new(OPEN_PARTS)))
        .unwrap_or(false);
    egui::CollapsingHeader::new(title).default_open(open)
}

/// The mark in the memory of egui that opens the parts of [`folded`] (the
/// pictures of the windows).
pub const OPEN_PARTS: &str = "open the folded parts";

/// The screen reader and a lesson see if the part of the header `r` is open:
/// a click on a part that is open folds it (the step `unfold`).
pub fn tell_open(ui: &egui::Ui, r: &egui::Response) {
    let open = egui::collapsing_header::CollapsingState::load(ui.ctx(), r.id).is_some_and(|s| s.is_open());
    ui.ctx().accesskit_node_builder(r.id, |n| n.set_expanded(open));
}

/// The title of a window that waits for an answer (`egui::Modal`), with a
/// × at the right. `true` after a click on the ×.
pub fn modal_title(ui: &mut egui::Ui, title: &str) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        let galley = title_galley(ui, title);
        ui.add(egui::Label::new(galley).selectable(false));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(TITLE_H), egui::Sense::hover());
            close = close_button(ui, rect.center()).clicked();
        });
    });
    ui.separator();
    close
}

/// One of a few things to do, as a wide row: an icon, a name and a line
/// that says what happens.
pub fn option_row(ui: &mut egui::Ui, icon: &str, name: &str, text: &str) -> egui::Response {
    let width = ui.available_width().min(460.0);
    let body = egui::FontId::proportional(12.5);
    let v = ui.visuals();
    let (strong, weak) = (v.strong_text_color(), v.weak_text_color());
    let head = ui
        .painter()
        .layout_no_wrap(name.to_string(), egui::FontId::proportional(14.5), strong);
    let line = ui.painter().layout(text.to_string(), body, weak, width - 60.0);
    let h = 20.0 + head.size().y + line.size().y;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, h), egui::Sense::click());
    let resp = crate::a11y::named(resp, name);
    let v = ui.visuals();
    let (fill, stroke) = if resp.hovered() || resp.has_focus() {
        (v.widgets.hovered.weak_bg_fill, Stroke::new(1.0, accent(v)))
    } else {
        (v.widgets.inactive.weak_bg_fill, Stroke::NONE)
    };
    let p = ui.painter();
    p.rect(rect, 6.0, fill, stroke, egui::StrokeKind::Inside);
    p.text(
        egui::pos2(rect.left() + 26.0, rect.center().y),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(26.0),
        v.text_color(),
    );
    let top = rect.top() + 9.0;
    let h1 = head.size().y;
    p.galley(egui::pos2(rect.left() + 50.0, top), head, strong);
    p.galley(egui::pos2(rect.left() + 50.0, top + h1 + 2.0), line, weak);
    resp
}

/// The place of [`unfold`] in the memory of the window.
pub fn unfold_id() -> egui::Id {
    egui::Id::new("unfold the folded parts")
}

/// `Some(true)`: a folded part is open. The pictures of the windows set it,
/// to show what is in the part; else the user opens and closes it.
pub fn unfold(ctx: &egui::Context) -> Option<bool> {
    ctx.data(|d| d.get_temp(unfold_id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All text of the two themes and of high contrast is easy to read on
    /// its ground: the contrast is 4.5 or more.
    #[test]
    fn text_has_the_contrast_that_eyes_need() {
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            for v in [visuals(theme), crate::workspace::high_contrast(theme)] {
                for ground in [v.panel_fill, v.window_fill, v.extreme_bg_color] {
                    for text in [v.text_color(), v.weak_text_color()] {
                        let c = contrast(text, ground);
                        assert!(c >= 4.5, "{theme:?}: {text:?} on {ground:?} has {c:.1}");
                    }
                }
                let fill = accent(&v);
                let c = contrast(text_on(fill), fill);
                assert!(c >= 4.5, "{theme:?}: the main button has {c:.1}");
            }
        }
    }

    #[test]
    fn one_thing_has_no_plural() {
        assert_eq!(count(1, "1 object", "{} objects"), "1 object");
        assert_eq!(count(0, "1 object", "{} objects"), "0 objects");
        assert_eq!(count(3, "1 object", "{} objects"), "3 objects");
    }
}
