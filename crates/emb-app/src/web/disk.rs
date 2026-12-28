//! The disk of the page (ADR 0390): `emb_geom::fs` on the files that
//! `web/files.js` keeps in the memory of the page and in the storage of the
//! browser.

use std::rc::Rc;

use emb_geom::fs::page::{Disk, Stat};
use wasm_bindgen::{JsCast, JsValue};

use crate::app::AppState;
use crate::i18n::tr;

use super::{call, page_object};

/// `window.shokujodxDisk` (`web/files.js`).
struct PageDisk(js_sys::Object);

impl Disk for PageDisk {
    fn stat(&self, path: &str) -> Option<Stat> {
        let s: js_sys::Array = call(&self.0, "stat", &[path.into()])?.dyn_into().ok()?;
        let n = |i| s.get(i).as_f64().unwrap_or(0.0);
        Some(Stat {
            folder: n(0) != 0.0,
            len: n(1) as u64,
            modified_ms: n(2),
        })
    }

    fn list(&self, path: &str) -> Vec<String> {
        call(&self.0, "list", &[path.into()])
            .and_then(|l| l.dyn_into::<js_sys::Array>().ok())
            .map(|l| l.iter().filter_map(|n| n.as_string()).collect())
            .unwrap_or_default()
    }

    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let bytes: js_sys::Uint8Array = call(&self.0, "read", &[path.into()])?.dyn_into().ok()?;
        Some(bytes.to_vec())
    }

    fn put(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), String> {
        let bytes = bytes.map_or(JsValue::NULL, |b| js_sys::Uint8Array::from(b).into());
        match call(&self.0, "put", &[path.into(), bytes]).and_then(|r| r.as_string()) {
            Some(r) if r.is_empty() => Ok(()),
            _ => Err(tr("The storage of the browser is full.").into()),
        }
    }

    fn remove(&self, path: &str) {
        call(&self.0, "remove", &[path.into()]);
    }
}

/// The state of the storage (`disk.state` of `web/files.js`).
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct State {
    /// Why the storage does not keep the files: "" (it does), "off" (a
    /// private window, or a browser that does not let the page) or "full".
    pub problem: String,
    pub used: f64,
    /// The room for the files (0: the browser does not say).
    pub limit: f64,
    /// The browser keeps the files also when its own room gets small.
    pub persisted: bool,
    /// The number of this tab, and of the tabs that ran when it started.
    pub me: u32,
    pub running: Vec<u32>,
}

/// The state of the storage now.
pub fn state() -> State {
    page_object("shokujodxDisk")
        .and_then(|d| call(&d, "state", &[]))
        .and_then(|s| s.as_string())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// At the start of the program: its files are on the disk of the page.
pub(super) fn start() {
    let Some(d) = page_object("shokujodxDisk") else {
        return;
    };
    // Another tab changed a file, or the storage has a problem.
    let on = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(super::wake);
    call(&d, "onchange", &[on.as_ref().clone()]);
    on.forget();
    emb_geom::fs::set_disk(Rc::new(PageDisk(d)));
    for folder in [super::design_folder(), crate::dialog::output_folder("".as_ref())] {
        emb_geom::fs::create_dir_all(folder).ok();
    }
}

/// All changes go to the storage now (the page goes away).
pub(super) fn flush() {
    if let Some(d) = page_object("shokujodxDisk") {
        call(&d, "flush", &[]);
    }
}

/// Asks the browser to keep the files (it can ask the user).
pub fn keep() {
    if let Some(d) = page_object("shokujodxDisk") {
        call(&d, "keep", &[]);
    }
}

/// Tells the user one time when the storage does not keep the files.
pub(super) fn poll(st: &mut AppState, ctx: &eframe::egui::Context) {
    thread_local! {
        static TOLD: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
        static NEXT: std::cell::Cell<Option<crate::clock::Instant>> = const { std::cell::Cell::new(None) };
    }
    let now = crate::clock::Instant::now();
    if let Some(t) = NEXT.get().filter(|t| now < *t) {
        // A change that came with this frame shows a little later.
        ctx.request_repaint_after(t - now);
        return;
    }
    NEXT.set(Some(now + crate::clock::Duration::from_secs(1)));
    let problem = state().problem;
    if let Some(d) = page_object("shokujodxDisk") {
        let lost = !problem.is_empty() && !st.unsaved_tabs().is_empty() && !super::data::leaving();
        call(&d, "unsaved", &[lost.into()]);
    }
    // A notice that is open stays: this one comes after it.
    if st.notice.is_some() {
        return;
    }
    let new = TOLD.with(|t| t.replace(problem.clone()) != problem);
    if !new {
        return;
    }
    match problem.as_str() {
        "off" => {
            st.notice = Some(crate::file::Notice {
                title: tr("Nothing stays in this browser").into(),
                lines: vec![tr(
                "This browser keeps no data for this page (a private window does that). Your settings and designs are gone when you close the page: save each design as a file.",
            )
            .into()],
            })
        }
        "full" => {
            st.notice = Some(crate::file::Notice {
                title: tr("The storage of the browser is full").into(),
                lines: vec![
                    tr("Your last changes are not kept in this browser. Save your design as a file now, then delete designs or fonts in File > Data in This Browser.").into(),
                ],
            })
        }
        _ => {}
    }
}
