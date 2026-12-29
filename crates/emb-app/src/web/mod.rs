//! The web version (roadmap P15): the program in a web page. The page
//! starts it on its canvas (`web/index.html`).
//!
//! The rest of the program is the same code as on the desktop. What a page
//! does in another way is in few places:
//! - the files are on the disk of the page (`emb_geom::fs`, `disk.rs`);
//! - a file comes in by an upload and goes out by a download (`files.rs`,
//!   behind `crate::dialog`);
//! - long work runs in a second copy of the program in a worker
//!   (`work.rs`, behind `crate::background`);
//! - the embroidery fonts come when they are needed (`parts.rs`);
//! - the pen, the text fields and the touch screen of the page (`pen.rs`,
//!   `native_text.rs`).
//!
//! On the desktop `web/off.rs` is this module: the same names, which do
//! nothing.

use wasm_bindgen::JsCast;

use crate::app::AppState;

mod data;
mod disk;
mod files;
mod import_list;
mod keys;
mod measure;
mod memory;
mod native_text;
mod parts;
mod pen;
mod update;
mod work;

pub use data::open_data;
pub use files::{
    add_designs, after_save, ask_type, ask_upload, design_folder, dropped, home, library_folder, not_kept, open_dialog,
    paste_picture, save_as, saved,
};
pub use native_text::native_text;
pub use parts::{cjk_font, font_buttons, help_picture};
pub use pen::pen_filter;
pub use update::check_for_update;
pub use work::{ask, start_task};

/// This is the web version.
pub const ON: bool = true;

/// A question or a wait of the web version is in front of the program: it
/// takes the keys (`AppState::asks`).
pub fn asking() -> bool {
    work::asking() || files::asking()
}

/// The context of the program: an upload wakes it, as the program draws a
/// frame only after an input (with no move of the pointer, the file waited
/// for one).
static CONTEXT: std::sync::OnceLock<eframe::egui::Context> = std::sync::OnceLock::new();

/// Asks for a frame of the program.
fn wake() {
    if let Some(ctx) = CONTEXT.get() {
        ctx.request_repaint();
    }
}

type Step = Box<dyn FnOnce(&mut AppState)>;

thread_local! {
    /// What the next frame does with the program: the answers of the
    /// browser come between the frames.
    static LATER: std::cell::RefCell<Vec<Step>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The runner of the program (for the steps when the page goes away).
    static RUNNER: std::cell::RefCell<Option<eframe::WebRunner>> = const { std::cell::RefCell::new(None) };
}

/// Does `step` in the next frame.
fn later(step: impl FnOnce(&mut AppState) + 'static) {
    LATER.with(|l| l.borrow_mut().push(Box::new(step)));
    wake();
}

/// The object `name` of the page (`window.name`), with its functions.
fn page_object(name: &str) -> Option<js_sys::Object> {
    let w = web_sys::window()?;
    js_sys::Reflect::get(&w, &name.into()).ok()?.dyn_into().ok()
}

/// Waits for the promise `p` of the page.
async fn wait(p: wasm_bindgen::JsValue) -> Result<wasm_bindgen::JsValue, String> {
    let p: js_sys::Promise = p.dyn_into().map_err(|_| "no promise".to_string())?;
    wasm_bindgen_futures::JsFuture::from(p)
        .await
        .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")))
}

/// Calls the function `name` of `object` of the page.
fn call(object: &js_sys::Object, name: &str, args: &[wasm_bindgen::JsValue]) -> Option<wasm_bindgen::JsValue> {
    let f: js_sys::Function = js_sys::Reflect::get(object, &name.into()).ok()?.dyn_into().ok()?;
    f.apply(object, &args.iter().cloned().collect()).ok()
}

/// No settings were in the storage of the page when the program started: a
/// first visit (the program saves its settings while it starts).
static FRESH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Starts the program on the canvas `shokujodx` of the page.
pub fn start() {
    if web_sys::window().is_none() {
        return work::serve();
    }
    disk::start();
    let settings = crate::workspace::settings_path();
    let fresh = !settings.is_some_and(emb_geom::fs::is_file);
    FRESH.store(fresh, std::sync::atomic::Ordering::Relaxed);
    show_panics();
    files::listen_for_paste();
    pen::listen_for_pen();
    keys::listen();
    keep_when_hidden();
    let mut options = eframe::WebOptions::default();
    // `?gl=1`: WebGL2 only, as in a browser with no WebGPU (a measure).
    if measure::param("gl").is_some()
        && let eframe::egui_wgpu::WgpuSetup::CreateNew(new) = &mut options.wgpu_options.wgpu_setup
    {
        new.instance_descriptor.backends = eframe::egui_wgpu::wgpu::Backends::GL;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let Some(document) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        let Some(canvas) = document
            .get_element_by_id("shokujodx")
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
        else {
            return;
        };
        // The first picture of the program has its characters.
        if crate::workspace::Settings::load().language == "ja" {
            parts::japanese().await;
        }
        let runner = eframe::WebRunner::new();
        RUNNER.with(|r| *r.borrow_mut() = Some(runner.clone()));
        let started = runner
            .start(
                canvas,
                options,
                Box::new(|cc| Ok(Box::new(crate::app::EmbApp::new(cc)))),
            )
            .await;
        // The loader of the page (the logo that fills with the download)
        // goes when the program runs (`window.shokujodxStarted` lets the
        // needle and the star light up first), or shows why it did not
        // start.
        if let Some(loading) = document.get_element_by_id("loading") {
            match started {
                Ok(()) => match page_function("shokujodxStarted") {
                    Some((w, f)) => {
                        let _ = f.call0(&w);
                    }
                    None => loading.set_class_name("done"),
                },
                Err(e) => {
                    let why = format!("{e:?}");
                    if let Some((w, f)) = page_function("shokujodxFailed") {
                        let _ = f.call1(&w, &why.as_str().into());
                    } else if let Some(status) = document.get_element_by_id("status") {
                        status.set_text_content(Some(&format!("The program did not start: {why}")));
                    }
                }
            }
        }
    });
}

/// An error that stops the program shows on the page, with its text: the
/// page stopped with no word before (the owner, 2026-11-25: "the site
/// froze"). eframe puts its hook over this one and calls it.
fn show_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        let Some(document) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        let Ok(note) = document.create_element("div") else {
            return;
        };
        let _ = note.set_attribute(
            "style",
            "position:fixed;left:0;right:0;top:0;z-index:30;padding:12px 16px;             background:#b00020;color:#fff;font:15px system-ui,sans-serif;cursor:pointer",
        );
        let _ = note.set_attribute("onclick", "location.reload()");
        note.set_text_content(Some(&format!(
            "The program stopped because of an error. Tap here to reload the page.              Please send this text to the developer: {info}"
        )));
        if let Some(body) = document.body() {
            let _ = body.append_child(&note);
        }
    }));
}

/// The page goes away (another tab, another app, the reload): the open
/// designs and the settings go to the disk of the page now. A phone stops a
/// hidden page with no more word, and a hidden page draws no frames.
fn keep_when_hidden() {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let on = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(|| {
        let hidden = web_sys::window().and_then(|w| w.document()).is_some_and(|d| d.hidden());
        if !hidden || data::leaving() {
            return;
        }
        let runner = RUNNER.with(|r| r.borrow().clone());
        if let Some(mut app) = runner.as_ref().and_then(|r| r.app_mut::<crate::app::EmbApp>()) {
            app.keep_for_later();
        }
        disk::flush();
    });
    let _ = document.add_event_listener_with_callback("visibilitychange", on.as_ref().unchecked_ref());
    on.forget();
}

/// The number of this tab, and the numbers of the tabs that ran when it
/// started (`web/files.js`: each tab holds a lock).
pub fn tab() -> (u32, Vec<u32>) {
    static TAB: std::sync::OnceLock<(u32, Vec<u32>)> = std::sync::OnceLock::new();
    TAB.get_or_init(|| {
        let s = disk::state();
        (s.me, s.running)
    })
    .clone()
}

/// Opens a link of the web or of the mail program in the browser. A file of
/// the program is a download; for a folder, the window of the data in this
/// browser opens.
pub fn show(path: &std::path::Path) -> bool {
    let text = path.to_string_lossy();
    if ["https:", "mailto:"].iter().any(|s| text.starts_with(s)) {
        if let Some(w) = web_sys::window() {
            let _ = w.open_with_url_and_target(&text, "_blank");
        }
    } else if path.starts_with(crate::dialog::DOWNLOADS) {
        // It is a download already.
    } else if let Ok(bytes) = emb_geom::fs::read(path) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        later(move |st| files::download_or_tell(st, &name, &bytes));
    } else {
        open_data();
    }
    true
}

/// `true`: the command needs the desktop program, and a message says it.
pub fn desktop_only() -> bool {
    not_in_the_browser();
    true
}

/// Says that a command needs the desktop program.
pub fn not_in_the_browser() {
    later(|st| {
        st.message = crate::i18n::tr(
            "This command needs the desktop program. In the browser, File > Open uploads a file, and Save and Export download one.",
        )
        .to_string();
    });
}

/// The function `name` of the page (`window.name`), if the page has it.
fn page_function(name: &str) -> Option<(web_sys::Window, js_sys::Function)> {
    let w = web_sys::window()?;
    let f = js_sys::Reflect::get(&w, &name.into()).ok()?.dyn_into().ok()?;
    Some((w, f))
}

/// `true` if the main pointer of the device is a finger (a phone or a
/// tablet), not a mouse.
fn touch_device() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(pointer: coarse)").ok().flatten())
        .is_some_and(|m| m.matches())
}

/// On a touch device, the first frame gets a touch that stops at once:
/// egui then knows the touch screen before the first real touch, so a
/// finger drags each scroll area from the start (egui scrolls with a drag
/// only on a touch screen), and the sizes for fingers apply. It gives
/// `true` in that frame: the program is a touch screen from the start
/// (`AppState::touch_seen`; the touch that stops at once is not a finger
/// for `canvas::Touches`).
pub fn touch_hint(raw: &mut eframe::egui::RawInput) -> bool {
    use eframe::egui::{Event, Pos2, TouchDeviceId, TouchId, TouchPhase};
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !DONE.swap(true, std::sync::atomic::Ordering::Relaxed) && touch_device() {
        raw.events.push(Event::Touch {
            device_id: TouchDeviceId(0),
            id: TouchId(0),
            phase: TouchPhase::Cancel,
            pos: Pos2::ZERO,
            force: None,
        });
        return true;
    }
    false
}

/// The width of the page in CSS pixels.
fn page_width() -> f64 {
    web_sys::window()
        .and_then(|w| w.inner_width().ok())
        .and_then(|v| v.as_f64())
        .unwrap_or(1024.0)
}

/// The first visit on a touch screen (P15 step 3): larger controls on a
/// tablet (text size 125 %), simple mode on a phone (large buttons, fewer
/// tools) and the quality Fast of the 3D look (less memory and work; View >
/// Thread Look > Quality changes it). Only with no saved settings, so a
/// choice of the user stays.
fn touch_defaults(st: &mut AppState) {
    if !FRESH.load(std::sync::atomic::Ordering::Relaxed) || !touch_device() {
        return;
    }
    let mut s = st.settings.clone();
    if page_width() < 700.0 {
        s.simple_mode = true;
        s.look.set_quality(crate::viewtools::Quality::Fast);
    } else {
        s.text_scale = 1.25;
    }
    // The first question shows the mode of now ("Show me the basics").
    if let Some(step) = &mut st.ask_machine {
        step.simple = s.simple_mode;
    }
    st.set_settings(s);
}

/// A message has the name of a file of the page, not its folder: the user
/// does not know the folders of the page.
fn short_paths(st: &mut AppState) {
    for folder in ["/Designs/", crate::dialog::DOWNLOADS, "/Uploads/"] {
        let folder = format!("{}/", folder.trim_end_matches('/'));
        if st.message.contains(&folder) {
            st.message = st.message.replace(&folder, "");
        }
    }
}

/// Each frame: the answers of the browser, the downloads, the measures and
/// the windows of the web version.
pub fn poll(st: &mut AppState, ctx: &eframe::egui::Context) {
    CONTEXT.get_or_init(|| ctx.clone());
    native_text::drop_stale(ctx);
    pen::poll(ctx);
    memory::poll(st);
    update::window(ctx);
    work::poll();
    work::window(ctx);
    data::window(st, ctx);
    parts::poll(st);
    parts::poll_japanese(st, ctx);
    files::name_window(st, ctx);
    files::type_window(st, ctx);
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !STARTED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        touch_defaults(st);
        measure::first_frame(st);
    }
    measure::frame(st, ctx);
    for step in LATER.with(|l| std::mem::take(&mut *l.borrow_mut())) {
        step(st);
    }
    disk::poll(st, ctx);
    short_paths(st);
    // A job writes more files of the folder of its output.
    if st.jobs.active() == 0 {
        files::send_downloads(st);
    }
}
