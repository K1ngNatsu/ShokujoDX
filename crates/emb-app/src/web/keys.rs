//! The keys of the program that a browser also has: Ctrl+D would make a
//! bookmark, Ctrl+K would go to the address. (eframe keeps only some of them
//! from the browser, `should_prevent_default_for_key`.)

use eframe::egui::Key;
use wasm_bindgen::JsCast;

use crate::shortcuts::{Keys, owned};

/// `true`: the program does something with this press, the browser must not.
fn ours(e: &web_sys::KeyboardEvent) -> bool {
    let cmd = e.ctrl_key() || e.meta_key();
    // AltGr types a character.
    if (cmd && e.alt_key()) || e.get_modifier_state("AltGraph") {
        return false;
    }
    let Some(key) = Key::from_name(&e.key()).or_else(|| Key::from_name(&e.code())) else {
        return false;
    };
    let function = matches!(e.key().as_bytes(), [b'F', b'1'..=b'9', ..]);
    if !(cmd || e.alt_key() || function) {
        return false;
    }
    match key {
        // The browser makes the events of the clipboard from these.
        Key::C | Key::X | Key::V if cmd => false,
        // The help, the ribbon, and the size of the text.
        Key::F1 | Key::F6 => true,
        Key::Plus | Key::Minus | Key::Equals | Key::Num0 if cmd => true,
        // The search in the text and the source of the page: it has neither.
        Key::F | Key::G | Key::U if cmd => true,
        _ => owned(Keys {
            cmd,
            shift: e.shift_key(),
            alt: e.alt_key(),
            key,
        }),
    }
}

pub(super) fn listen() {
    let Some(w) = web_sys::window() else { return };
    let on = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(|e: web_sys::KeyboardEvent| {
        if ours(&e) {
            e.prevent_default();
        }
    });
    // Before the canvas, which stops the event.
    let _ = w.add_event_listener_with_callback_and_bool("keydown", on.as_ref().unchecked_ref(), true);
    on.forget();
}
