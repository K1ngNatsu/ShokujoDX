//! The text fields of the page over the text fields of the program, on a
//! touch screen.

use wasm_bindgen::JsCast;

use super::{CONTEXT, touch_device};

/// A text field of the page over a text field of the program, on a touch
/// screen (the owner, 2026-11-25). egui types into a hidden field of one
/// pixel, and the handwriting of an iPad (Scribble) did not reach the text:
/// the letters written with the pen were lost, and the program stopped
/// answering. A real field of the page takes the handwriting, the keyboard,
/// dictation and corrections of the system; the program copies its text
/// each frame.
struct NativeText {
    /// The egui text field under it.
    id: eframe::egui::Id,
    element: web_sys::HtmlTextAreaElement,
    /// The text that the program has (to know which side changed it).
    known: String,
    /// The last pass that drew the field (`Context::cumulative_pass_nr`).
    pass: u64,
    /// The field of the page lost the focus: the user tapped somewhere else.
    blurred: std::rc::Rc<std::cell::Cell<bool>>,
    _on_blur: wasm_bindgen::closure::Closure<dyn FnMut()>,
}

impl Drop for NativeText {
    fn drop(&mut self) {
        self.element.remove();
    }
}

thread_local! {
    static NATIVE_TEXT: std::cell::RefCell<Option<NativeText>> = const { std::cell::RefCell::new(None) };
}

/// On a touch screen: while the egui text field of `response` has the
/// focus, a field of the page with the same `text` lies over it (see
/// [`NativeText`]). Call it after the text field, each frame. A field of
/// one line (`multiline` false) gets no new lines. `true`: the user changed
/// the text there.
pub fn native_text(
    ui: &eframe::egui::Ui,
    response: &eframe::egui::Response,
    text: &mut String,
    multiline: bool,
) -> bool {
    if !touch_device() {
        return false;
    }
    let ctx = ui.ctx();
    // The focus now: a `request_focus` after the field in this frame counts.
    let focused = ctx.memory(|m| m.has_focus(response.id));
    NATIVE_TEXT.with(|cell| {
        let mut slot = cell.borrow_mut();
        let ours = slot.as_ref().is_some_and(|n| n.id == response.id);
        if ours && (slot.as_ref().is_some_and(|n| n.blurred.get()) || !focused) {
            // The user tapped somewhere else, or closed the keyboard.
            *slot = None;
            response.surrender_focus();
            return false;
        }
        if !focused {
            return false;
        }
        if !ours {
            // Not while a pointer is down: the browser gives the canvas the
            // focus when that pointer goes up (eframe), and the field would
            // go at once (the tap that opened the window).
            if ui.input(|i| i.pointer.any_down() || i.any_touches()) {
                ctx.request_repaint();
                return false;
            }
            *slot = make_native_text(response.id, text, ui.visuals());
        }
        let Some(n) = slot.as_mut() else { return false };
        n.pass = ctx.cumulative_pass_nr();
        place_native_text(&n.element, response.rect, ctx);
        let mut value = n.element.value();
        if !multiline && value.contains(['\n', '\r']) {
            value = value.replace(['\n', '\r'], "");
            n.element.set_value(&value);
        }
        if value != n.known {
            text.clone_from(&value);
            n.known = value;
            return true;
        }
        if *text != n.known {
            n.element.set_value(text);
            n.known.clone_from(text);
        }
        false
    })
}

/// A field of the page with `text`, with the colors of `visuals`, and the
/// focus.
fn make_native_text(id: eframe::egui::Id, text: &str, visuals: &eframe::egui::Visuals) -> Option<NativeText> {
    let document = web_sys::window()?.document()?;
    let element = document
        .create_element("textarea")
        .ok()?
        .dyn_into::<web_sys::HtmlTextAreaElement>()
        .ok()?;
    let css = |c: eframe::egui::Color32| format!("rgb({},{},{})", c.r(), c.g(), c.b());
    let style = element.style();
    for (k, v) in [
        ("position", "fixed".to_string()),
        ("z-index", "20".to_string()),
        ("box-sizing", "border-box".to_string()),
        ("margin", "0".to_string()),
        ("padding", "2px 4px".to_string()),
        ("resize", "none".to_string()),
        // 16 px or more: Safari does not zoom the page into the field.
        ("font", "16px system-ui, sans-serif".to_string()),
        ("background", css(visuals.extreme_bg_color)),
        ("color", css(visuals.text_color())),
        ("border", format!("1px solid {}", css(visuals.selection.stroke.color))),
        ("border-radius", "2px".to_string()),
        ("outline", "none".to_string()),
    ] {
        let _ = style.set_property(k, &v);
    }
    let _ = element.set_attribute("autocapitalize", "off");
    element.set_class_name(NATIVE_TEXT_CLASS);
    element.set_value(text);
    let blurred = std::rc::Rc::new(std::cell::Cell::new(false));
    let on_blur = {
        let blurred = blurred.clone();
        wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
            blurred.set(true);
            if let Some(ctx) = CONTEXT.get() {
                ctx.request_repaint();
            }
        })
    };
    let _ = element.add_event_listener_with_callback("blur", on_blur.as_ref().unchecked_ref());
    // Each change of the text: a frame, which copies it.
    let on_input = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
        if let Some(ctx) = CONTEXT.get() {
            ctx.request_repaint();
        }
    });
    let _ = element.add_event_listener_with_callback("input", on_input.as_ref().unchecked_ref());
    on_input.forget();
    document.body()?.append_child(&element).ok()?;
    let options = web_sys::FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = element.focus_with_options(&options);
    let end = text.encode_utf16().count() as u32;
    let _ = element.set_selection_range(end, end);
    Some(NativeText {
        id,
        element,
        known: text.to_string(),
        pass: 0,
        blurred,
        _on_blur: on_blur,
    })
}

/// The class of the fields of [`NativeText`]: the pen events on them are
/// for the field, not for the program.
pub(super) const NATIVE_TEXT_CLASS: &str = "shokujodx-native-text";

/// Puts the field of the page over `rect` (egui points) of the canvas.
fn place_native_text(element: &web_sys::HtmlTextAreaElement, rect: eframe::egui::Rect, ctx: &eframe::egui::Context) {
    let origin = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("shokujodx"))
        .map(|c| c.get_bounding_client_rect())
        .map_or((0.0, 0.0), |r| (r.left() as f32, r.top() as f32));
    let zoom = ctx.zoom_factor();
    let style = element.style();
    for (k, v) in [
        ("left", origin.0 + rect.min.x * zoom),
        ("top", origin.1 + rect.min.y * zoom),
        ("width", rect.width() * zoom),
        ("height", rect.height() * zoom),
    ] {
        let _ = style.set_property(k, &format!("{v}px"));
    }
}

/// The field of the page goes when the program no longer draws its text
/// field (its window closed).
pub(super) fn drop_stale(ctx: &eframe::egui::Context) {
    let now = ctx.cumulative_pass_nr();
    NATIVE_TEXT.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.as_ref().is_some_and(|n| now > n.pass + 1) {
            *slot = None;
        }
    });
}
