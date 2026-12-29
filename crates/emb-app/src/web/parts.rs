//! The embroidery fonts and the pictures of the help of a page come when they
//! are needed (ADR 0392): the program has only the fonts of its samples in
//! it, and `web/parts.js` gives the others.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use emb_letter::bundled;
use emb_model::ObjectKind;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use crate::app::AppState;
use crate::i18n::{fill, tr};

use super::{call, later, page_object, wait, wake};

/// The download of all fonts for work with no internet.
#[derive(Clone, PartialEq, Default)]
pub(super) enum Offline {
    /// The number of the fonts that this browser has is not known yet.
    #[default]
    Unknown,
    /// The number of the fonts that are here, and `true` while others come.
    Have(usize, bool),
    Failed(String),
}

thread_local! {
    /// The files of the fonts of the computer that the page asked for.
    static FILES: RefCell<HashSet<PathBuf>> = RefCell::default();
    /// The fonts that are on their way.
    static COMING: RefCell<HashSet<usize>> = RefCell::default();
    /// The state of the design whose fonts are here or on their way.
    static SEEN: Cell<Option<(u64, u64)>> = const { Cell::new(None) };
    static OFFLINE: RefCell<Offline> = RefCell::default();
    /// The language of its help pictures.
    static OFFLINE_LANG: RefCell<String> = RefCell::default();
}

/// Asks for the fonts that the program needs: those of the open design, the
/// last font of the user, and those that a list shows.
pub(super) fn poll(st: &mut AppState) {
    let state = (st.doc_id, st.doc.state_id());
    if SEEN.replace(Some(state)) != Some(state) {
        let mut fonts = vec![st.letter_font.clone()];
        let d = st.doc.design();
        fonts.extend(d.objects().iter().filter_map(|o| match &o.kind {
            ObjectKind::Lettering(l) if !l.from_shapes() => Some(l.font.clone()),
            _ => None,
        }));
        fonts.extend(d.monograms.iter().map(|m| m.spec.font.clone()));
        fonts.dedup();
        for f in fonts {
            st.fonts.want(&f);
        }
    }
    for path in st.fonts.take_wanted_files() {
        if FILES.with(|c| c.borrow_mut().insert(path.clone())) {
            wasm_bindgen_futures::spawn_local(computer_font(path));
        }
    }
    for i in st.fonts.take_wanted() {
        if COMING.with(|c| c.borrow_mut().insert(i)) {
            wasm_bindgen_futures::spawn_local(get(i));
        }
    }
}

/// The bytes of the part `name`.
async fn part(name: &str) -> Result<Vec<u8>, String> {
    let page = page_object("shokujodxParts").and_then(|p| call(&p, "get", &[name.into()]));
    let got = wait(page.ok_or("the page is older than the program")?).await?;
    let bytes = got.dyn_into::<js_sys::Uint8Array>().map_err(|_| "no bytes")?;
    Ok(bytes.to_vec())
}

/// A help picture that the page asked for.
enum Picture {
    Coming,
    Here(Vec<u8>),
    /// It did not come (no internet). The next try is after some time.
    Failed(crate::clock::Instant),
}

thread_local! {
    static PICTURES: RefCell<HashMap<&'static str, Picture>> = RefCell::default();
}

/// The bytes of a help picture, or its size while it is on its way. `entry`
/// is not the picture but its address (`picture_address` in `build.rs`).
pub fn help_picture(entry: &'static [u8]) -> Result<Cow<'static, [u8]>, [f32; 2]> {
    const RETRY: crate::clock::Duration = crate::clock::Duration::from_secs(10);
    let Some(name) = std::str::from_utf8(entry).ok().and_then(|t| t.strip_prefix("file:")) else {
        return Ok(entry.into());
    };
    let number = |key: &str| -> f32 {
        let mut parts = name.split(['?', '&']);
        parts.find_map(|p| p.strip_prefix(key)?.parse().ok()).unwrap_or(100.0)
    };
    let ask = PICTURES.with_borrow_mut(|all| match all.get(name) {
        // The caller makes its texture one time: the bytes go.
        Some(Picture::Here(_)) => match all.remove(name) {
            Some(Picture::Here(bytes)) => Ok(bytes),
            _ => Err(true),
        },
        Some(Picture::Coming) => Err(false),
        Some(Picture::Failed(at)) if at.elapsed() < RETRY => Err(false),
        _ => {
            all.insert(name, Picture::Coming);
            Err(true)
        }
    });
    let ask = match ask {
        Ok(bytes) => return Ok(bytes.into()),
        Err(ask) => ask,
    };
    if ask {
        wasm_bindgen_futures::spawn_local(async move {
            let bytes = part(name).await;
            let good = bytes.as_ref().is_ok_and(|b| b.starts_with(b"\x89PNG"));
            if bytes.is_ok() && !good {
                forget(name);
            }
            later(move |st| {
                let state = match bytes {
                    Ok(b) if good => Picture::Here(b),
                    _ => {
                        st.message = tr("The picture did not come: it needs the internet the first time.").into();
                        Picture::Failed(crate::clock::Instant::now())
                    }
                };
                PICTURES.with_borrow_mut(|all| all.insert(name, state));
            });
        });
    }
    Err([number("w="), number("h=")])
}

/// The parts of each language: these stay in the browser, and the parts of an
/// older version go.
fn js_all_names() -> JsValue {
    let pictures = (crate::help::HELP_PICTURES.iter())
        .filter_map(|(_, _, entry)| std::str::from_utf8(entry).ok()?.strip_prefix("file:"));
    let all = font_names().into_iter().chain(pictures);
    all.map(JsValue::from).collect::<js_sys::Array>().into()
}

/// The addresses of the help pictures in the language of the program.
fn picture_names() -> impl Iterator<Item = &'static str> {
    let lang = crate::i18n::current();
    let names: std::collections::BTreeSet<&str> = crate::help::HELP_PICTURES.iter().map(|(_, n, _)| *n).collect();
    names.into_iter().filter_map(move |n| {
        let entry = crate::help::picture_bytes(n, lang)?;
        std::str::from_utf8(entry).ok()?.strip_prefix("file:")
    })
}

/// The font of the windows for Japanese characters (ADR 0394,
/// `tools/make-ui-font-ja.py`).
const JAPANESE: &str = "noto-sans-jp-1.ttf.z";

/// The Japanese font, if it is here.
static JAPANESE_FONT: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();

/// The font of the windows for the characters that the fonts of the program
/// do not have: a page has no font of the computer.
pub fn cjk_font() -> Option<&'static [u8]> {
    JAPANESE_FONT.get().map(Vec::as_slice)
}

/// Gets the Japanese font, if it is not here. `true`: it came now.
pub(super) async fn japanese() -> bool {
    use std::io::Read;
    thread_local! {
        static ASKED: Cell<bool> = const { Cell::new(false) };
    }
    if ASKED.replace(true) {
        return false;
    }
    let mut font = Vec::new();
    let good = match part(JAPANESE).await {
        Ok(b) => flate2::read::DeflateDecoder::new(b.as_slice())
            .read_to_end(&mut font)
            .is_ok_and(|_| emb_letter::face_names(&font, 0).is_some()),
        Err(_) => false,
    };
    if !good {
        // With no internet, or a damaged file: the next text asks again.
        forget(JAPANESE);
        ASKED.set(false);
    }
    good && JAPANESE_FONT.set(font).is_ok()
}

/// Gets the Japanese font when the program shows or gets Japanese text: its
/// language, the open design, or what the user types.
pub(super) fn poll_japanese(st: &AppState, ctx: &eframe::egui::Context) {
    use eframe::egui::{Event, ImeEvent};
    thread_local! {
        static SEEN: Cell<Option<(u64, u64)>> = const { Cell::new(None) };
        static NEXT: Cell<Option<crate::clock::Instant>> = const { Cell::new(None) };
    }
    if cjk_font().is_some() {
        return;
    }
    let cjk = |t: &str| t.chars().any(crate::help::cjk);
    let typed = ctx.input(|i| {
        i.events.iter().any(|e| match e {
            Event::Text(t) | Event::Paste(t) | Event::Ime(ImeEvent::Commit(t)) => cjk(t),
            Event::Ime(ImeEvent::Preedit { text, .. }) => cjk(text),
            _ => false,
        })
    });
    let state = (st.doc_id, st.doc.state_id());
    let d = st.doc.design();
    let shown = SEEN.replace(Some(state)) != Some(state)
        && (cjk(&d.name)
            || d.objects().iter().any(|o| {
                o.name.as_deref().is_some_and(cjk) || matches!(&o.kind, ObjectKind::Lettering(l) if cjk(&l.text))
            }));
    let now = crate::clock::Instant::now();
    if !(typed || shown || crate::i18n::current() == "ja") || NEXT.get().is_some_and(|t| now < t) {
        return;
    }
    NEXT.set(Some(now + crate::clock::Duration::from_secs(10)));
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        if japanese().await {
            crate::icons::install(&ctx);
            wake();
        }
    });
}

/// The part `name` that came is damaged: it does not stay in the browser.
fn forget(name: &str) {
    if let Some(p) = page_object("shokujodxParts") {
        call(&p, "forget", &[name.into()]);
    }
}

async fn get(i: usize) {
    let Some(name) = bundled::file_of(i) else { return };
    let bytes = part(name).await;
    later(move |st| {
        COMING.with(|c| c.borrow_mut().remove(&i));
        match bytes {
            Ok(b) if bundled::give(i, &b) => st.fonts.came(i),
            bad => {
                if bad.is_ok() {
                    forget(name);
                }
                st.fonts.did_not_come(i);
                st.message = fill(
                    "The font {} did not come: it needs the internet the first time.",
                    &[&bundled::EMBROIDERY[i].0],
                );
            }
        }
    });
}

/// The folder of the fonts of the computer in this browser.
fn computer_folder() -> Option<PathBuf> {
    crate::lettering::user_fonts_dir().map(|d| d.join(crate::lettering::COMPUTER_FONTS))
}

/// The file of a font of the computer goes on the disk of the page: the
/// next visits have the font with no question.
async fn computer_font(path: PathBuf) {
    let name = path
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let got = match page_object("shokujodxParts").and_then(|p| call(&p, "computerFont", &[name.into()])) {
        Some(p) => wait(p).await.ok().and_then(|b| b.dyn_into::<js_sys::Uint8Array>().ok()),
        None => None,
    };
    later(move |st| {
        let kept = got.ok_or_else(|| tr("The browser did not give the font.").to_string());
        let kept = kept.and_then(|b| keep_font(&path, &b.to_vec()));
        if let Err(e) = kept {
            FILES.with(|c| c.borrow_mut().remove(&path));
            st.message = e;
        }
    });
}

fn keep_font(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        emb_geom::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    emb_geom::fs::write(path, bytes).map_err(|e| e.to_string())
}

/// The buttons of the Fonts window for the fonts of the computer: a page
/// does not see them. Each browser can give a font file; Chrome and Edge can
/// give the list, with the permission of the user.
pub fn font_buttons(ui: &mut eframe::egui::Ui) {
    if ui
        .button(tr("Add a Font File…"))
        .on_hover_text(tr(
            "Add a TrueType or OpenType font file of this device. The browser keeps it for the next visits. Check that the license of the font lets you use it.",
        ))
        .clicked()
    {
        let kinds = ["ttf", "otf", "ttc", "otc"].map(str::to_string).to_vec();
        super::ask_upload(vec![(tr("Font files").to_string(), kinds)], true, |st, paths| {
            let Some(folder) = computer_folder() else { return };
            for p in paths {
                let good = emb_geom::fs::read(&p)
                    .map_err(|e| e.to_string())
                    .and_then(|b| match emb_letter::face_names(&b, 0) {
                        Some(_) => Ok(b),
                        None => Err(tr("This file is not a font that the program can read.").into()),
                    })
                    .and_then(|b| keep_font(&folder.join(p.file_name().unwrap_or_default()), &b));
                st.message = match good {
                    Ok(()) => tr("The font is in the list.").into(),
                    Err(e) => e,
                };
            }
            st.fonts.scan_again();
        });
    }
    let can = web_sys::window().is_some_and(|w| js_sys::Reflect::has(&w, &"queryLocalFonts".into()).unwrap_or(false));
    if can
        && ui
            .button(tr("Fonts of This Computer…"))
            .on_hover_text(tr("Ask the browser for the list of the fonts of this computer."))
            .clicked()
        && let Some(p) = page_object("shokujodxParts").and_then(|p| call(&p, "computerFonts", &[]))
    {
        wasm_bindgen_futures::spawn_local(async move {
            let list = wait(p).await.ok().and_then(|l| l.as_string());
            later(move |st| {
                let fonts: Vec<(String, String, String)> =
                    list.and_then(|l| serde_json::from_str(&l).ok()).unwrap_or_default();
                let Some(folder) = computer_folder().filter(|_| !fonts.is_empty()) else {
                    st.message = tr("The browser did not give the fonts of this computer.").into();
                    return;
                };
                let fonts = fonts
                    .into_iter()
                    .map(|(name, family, style)| {
                        (
                            emb_model::FontRef::new(&family, &style),
                            folder.join(format!("{name}.ttf")),
                        )
                    })
                    .collect();
                let n = st.fonts.add_computer_list(fonts);
                st.message = fill("{} fonts of this computer are in the list.", &[&n]);
            });
        });
    }
}

/// The names of the files of all fonts that come when they are needed.
fn font_names() -> Vec<&'static str> {
    let fonts = (0..bundled::EMBROIDERY.len()).filter_map(bundled::file_of);
    fonts.chain([JAPANESE]).collect()
}

/// They and the pictures of the help in the language of the program.
fn names() -> Vec<&'static str> {
    font_names().into_iter().chain(picture_names()).collect()
}

fn js_names() -> JsValue {
    names().into_iter().map(JsValue::from).collect::<js_sys::Array>().into()
}

fn set(state: Offline) {
    OFFLINE.with(|o| *o.borrow_mut() = state);
    wake();
}

/// The state of the download for work with no internet; the first call
/// starts the count.
pub(super) fn offline() -> Offline {
    // Another language has other pictures.
    let lang = crate::i18n::current().to_string();
    let other = OFFLINE_LANG.with(|l| l.replace(lang.clone()) != lang);
    if other && !matches!(OFFLINE.with(|o| o.borrow().clone()), Offline::Have(_, true)) {
        set(Offline::Unknown);
    }
    let now = OFFLINE.with(|o| o.borrow().clone());
    if now == Offline::Unknown {
        set(Offline::Have(0, false));
        if let Some(p) = page_object("shokujodxParts").and_then(|p| call(&p, "have", &[js_names()])) {
            wasm_bindgen_futures::spawn_local(async move {
                if let Ok(n) = wait(p).await {
                    set(Offline::Have(n.as_f64().unwrap_or(0.0) as usize, false));
                }
            });
        }
    }
    now
}

/// Downloads all fonts and the help pictures of the language.
pub(super) fn download_all() {
    set(Offline::Have(0, true));
    let told = Closure::<dyn FnMut(f64)>::new(|n| set(Offline::Have(n as usize, true)));
    let Some(p) = page_object("shokujodxParts")
        .and_then(|p| call(&p, "all", &[js_names(), told.as_ref().clone(), js_all_names()]))
    else {
        return set(Offline::Failed("the page is older than the program".into()));
    };
    wasm_bindgen_futures::spawn_local(async move {
        let done = wait(p).await;
        drop(told);
        set(match done {
            // (The language can be another one now: the parts are counted.)
            Ok(_) => Offline::Unknown,
            Err(e) => Offline::Failed(e),
        });
    });
}

/// The part of the window of the data: work with no internet.
pub(super) fn offline_ui(ui: &mut eframe::egui::Ui) {
    let all = names().len();
    ui.strong(tr("Work with no Internet"));
    let button = |ui: &mut eframe::egui::Ui| {
        if crate::kit::button(ui, tr("Download for Offline Use"))
            .on_hover_text(tr(
                "Download all embroidery fonts and the pictures of the help now (about 35 MB), so the page has all its parts with no internet.",
            ))
            .clicked()
        {
            download_all();
        }
    };
    match offline() {
        Offline::Have(n, true) => {
            ui.add(
                eframe::egui::ProgressBar::new(n as f32 / all.max(1) as f32).text(fill("{} of {} files", &[&n, &all])),
            );
        }
        Offline::Have(n, false) if n >= all => {
            ui.label(tr(
                "All parts of the program are on this device: it works with no internet.",
            ));
        }
        Offline::Failed(e) => {
            ui.colored_label(ui.visuals().warn_fg_color, fill("The download stopped: {}", &[&e]));
            button(ui);
        }
        Offline::Have(..) | Offline::Unknown => {
            ui.label(tr(
                "The program works with no internet after the first visit. An embroidery font or a picture of the help comes when you use it the first time.",
            ));
            button(ui);
        }
    }
}
