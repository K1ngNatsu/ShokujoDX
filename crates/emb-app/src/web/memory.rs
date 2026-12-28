//! Large designs in a page (ADR 0393): the browser closes a page that takes
//! too much memory, with no word. The 3D look takes most of it, so a design
//! that is too large for it shows flat.

use std::cell::Cell;

use crate::app::AppState;
use crate::file::Notice;
use crate::i18n::{fill, tr};

/// The memory of the 3D look for one stitch, in MB (measured).
const LOOK_MB: f64 = 0.0016;

/// The memory of the program now, in MB. (It does not get smaller.)
fn used_mb() -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let pages = core::arch::wasm32::memory_size(0) as f64;
    pages * 65_536.0 / 1e6
}

/// The most memory that the program takes for the 3D look, in MB.
fn limit_mb() -> f64 {
    let limit = match (super::touch_device(), super::page_width() < 700.0) {
        (true, true) => 600.0,
        (true, false) => 900.0,
        _ => 3000.0,
    };
    // Chrome and Edge say how many GB the device has.
    let device = web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w.navigator(), &"deviceMemory".into()).ok())
        .and_then(|m| m.as_f64());
    if device.is_some_and(|gb| gb <= 4.0) {
        limit / 2.0
    } else {
        limit
    }
}

/// Each frame: the 3D look goes off when it takes too much memory, one time
/// for each design.
pub(super) fn poll(st: &mut AppState) {
    thread_local! {
        static TOLD: Cell<Option<u64>> = const { Cell::new(None) };
        static SEEN: Cell<Option<u64>> = const { Cell::new(None) };
        static LIMIT: Cell<f64> = const { Cell::new(0.0) };
    }
    if !st.show_thread_look || TOLD.get() == Some(st.doc_id) {
        return;
    }
    if LIMIT.get() == 0.0 {
        LIMIT.set(limit_mb());
    }
    let stitches = st.shown_plan().plan.stitches.records.len();
    let used = used_mb();
    // The surface of a design that is already there is in the memory.
    let new = SEEN.replace(Some(st.doc_id)) != Some(st.doc_id) && stitches > 0;
    if stitches == 0 {
        SEEN.set(None);
    }
    #[allow(clippy::cast_precision_loss)]
    let more = if new { stitches as f64 * LOOK_MB } else { 0.0 };
    if used + more <= LIMIT.get() {
        return;
    }
    TOLD.set(Some(st.doc_id));
    st.show_thread_look = false;
    st.show_plan = true;
    st.notice = Some(Notice {
        title: tr("This design is large for the browser").into(),
        lines: vec![
            fill(
                "The design has {} stitches. The 3D look needs more memory than a page can have on this device, so the canvas shows the flat view.",
                &[&stitches],
            ),
            tr("Save your design. If the page is slow, save and load the page again: that gives the memory back. The desktop program has no such limit.").into(),
        ],
    });
}
