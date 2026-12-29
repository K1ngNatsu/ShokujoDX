//! Files in and out of the page. A file that the user gives is in
//! `/Uploads` on the disk of the page, and a file that the program writes
//! for the user goes in `/Downloads` (`crate::dialog`): it is a download at
//! the end of the frame. The designs that the user opens or saves stay in
//! `/Designs`, in this browser.

use std::path::{Path, PathBuf};

use eframe::egui;
use emb_geom::fs;
use emb_model::project;
use wasm_bindgen::{JsCast, JsValue};

use crate::app::AppState;
use crate::file::{Notice, Pending};
use crate::i18n::tr;

use super::{call, later, page_object, wait};

const UPLOADS: &str = "/Uploads";
const DESIGNS: &str = "/Designs";

/// The folder of the designs that stay in this browser.
pub fn design_folder() -> PathBuf {
    PathBuf::from(DESIGNS)
}

/// The folder of the library: the same one.
pub fn library_folder() -> Option<PathBuf> {
    Some(design_folder())
}

/// The names (with the extensions) of the files of a dialog.
pub type Filters = Vec<(String, Vec<String>)>;

/// Asks the browser for files; `then` gets their paths in a later frame.
/// With no answer (the user closed the question), nothing happens.
pub fn ask_upload(filters: Filters, many: bool, then: impl FnOnce(&mut AppState, Vec<PathBuf>) + 'static) {
    wasm_bindgen_futures::spawn_local(async move {
        let mut dialog = rfd::AsyncFileDialog::new();
        for (name, extensions) in &filters {
            dialog = dialog.add_filter(name, extensions);
        }
        let files = if many {
            dialog.pick_files().await
        } else {
            dialog.pick_file().await.map(|f| vec![f])
        };
        let mut read = Vec::new();
        for f in files.unwrap_or_default() {
            read.push((f.file_name(), f.read().await));
        }
        if !read.is_empty() {
            later(move |st| take(st, read, then));
        }
    });
}

/// Puts the files that came in `/Uploads`, and gives their paths to `then`.
fn take(st: &mut AppState, files: Vec<(String, Vec<u8>)>, then: impl FnOnce(&mut AppState, Vec<PathBuf>)) {
    // The files of the last question are not needed any more.
    if let Ok(old) = fs::read_dir(UPLOADS) {
        for e in old.flatten() {
            fs::remove_file(e.path()).ok();
        }
    }
    let mut paths = Vec::new();
    for (name, bytes) in files {
        match put_upload(&name, &bytes) {
            Ok(p) => paths.push(p),
            Err(e) => st.message = e,
        }
    }
    if !paths.is_empty() {
        then(st, paths);
    }
}

fn put_upload(name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let path = Path::new(UPLOADS).join(name);
    fs::write(&path, bytes).map_err(|e| format!("{name}: {e}"))?;
    Ok(path)
}

/// A file to open (File > Open, a drop): a design or a machine file stays
/// in `/Designs`, so it is in the list of the recent designs at the next
/// visit; another file is an upload.
pub(super) fn keep_upload(name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let path = Path::new(name);
    let design = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(project::FILE_EXTENSION))
        || crate::file::machine_ext(path).is_some();
    if !design {
        return put_upload(name, bytes);
    }
    let same = |p: &Path| fs::read(p).is_ok_and(|b| b == bytes);
    let path = free(name, same);
    if !fs::there(&path) {
        write_design(&path, bytes)?;
    }
    Ok(path)
}

fn write_design(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let write = || {
        fs::create_dir_all(path.parent().unwrap_or(Path::new(DESIGNS)))?;
        fs::write(path, bytes)
    };
    write().map_err(|e| format!("{}: {e}", path.display()))
}

/// The path of the design file `name`: in `/Designs`, or if another design
/// has that name, in `/Designs/2` and so on, so the design keeps its name.
/// `ours` says if a file that is there can be used.
fn free(name: &str, ours: impl Fn(&Path) -> bool) -> PathBuf {
    let folder = Path::new(DESIGNS);
    (1..)
        .map(|n| match n {
            1 => folder.join(name),
            n => folder.join(n.to_string()).join(name),
        })
        .find(|p| !fs::there(p) || ours(p))
        .unwrap_or_else(|| folder.join(name))
}

/// Opens an uploaded file (as a drop on the window of the desktop).
pub(super) fn open(st: &mut AppState, path: &Path) {
    st.open_from_outside(path);
}

/// File > Open: asks the browser for files and opens them.
pub fn open_dialog() -> bool {
    let mut all = vec![project::FILE_EXTENSION];
    all.extend(emb_formats::READ_EXTENSIONS);
    all.extend(emb_formats::artwork::ARTWORK_EXTENSIONS);
    all.extend(crate::backdrop::FILE_TYPES);
    let all = all.into_iter().map(String::from).collect();
    ask_upload(
        vec![(tr("All files that the program reads").into(), all)],
        true,
        |st, paths| {
            for p in keep(st, &paths) {
                open(st, &p);
            }
        },
    );
    true
}

/// Keeps the uploads `paths` that are designs (see [`keep_upload`]).
fn keep(st: &mut AppState, paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut kept = Vec::new();
    for p in paths {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match keep_upload(&name, &fs::read(p).unwrap_or_default()) {
            Ok(p) => kept.push(p),
            Err(e) => st.message = e,
        }
    }
    kept
}

/// Library > Add folder: designs of the user for the designs that stay in
/// this browser.
pub fn add_designs(_: &mut AppState) {
    let mut all = vec![project::FILE_EXTENSION.to_string()];
    all.extend(emb_formats::READ_EXTENSIONS.iter().map(ToString::to_string));
    ask_upload(
        vec![(tr("Designs and machine files").into(), all)],
        true,
        |st, paths| {
            keep(st, &paths);
            st.scan_library();
        },
    );
}

/// The project file of the design in this browser: an output goes out as a
/// zip file, and the design must not think that it is in it.
pub fn home(st: &mut AppState) -> Option<PathBuf> {
    st.file_path.clone().or_else(|| {
        let name = format!(
            "{}.{}",
            crate::teamnames::file_part(&st.doc.design().name),
            project::FILE_EXTENSION
        );
        let path = free(&name, |_| false);
        fs::create_dir_all(path.parent()?).ok()?;
        Some(path)
    })
}

/// Output > Paste Picture: asks the browser for the picture of the clipboard
/// (a paste with the keys comes by itself, `web/files.js`).
pub fn paste_picture() -> bool {
    let Some(p) = page_object("shokujodxDisk").and_then(|d| call(&d, "pastePicture", &[])) else {
        return false;
    };
    wasm_bindgen_futures::spawn_local(async move {
        let bytes = wait(p).await.ok().and_then(|b| b.dyn_into::<js_sys::Uint8Array>().ok());
        later(move |st| match bytes {
            Some(b) => st.import_bitmap_bytes(b.to_vec(), tr("Pasted picture")),
            None => st.message = tr("The clipboard has no picture. Copy a picture first.").into(),
        });
    });
    true
}

/// A picture that the user pastes with the keys. (egui tells the program
/// only a paste of text.)
pub(super) fn listen_for_paste() {
    let on = wasm_bindgen::closure::Closure::<dyn FnMut(js_sys::Uint8Array)>::new(|bytes: js_sys::Uint8Array| {
        let bytes = bytes.to_vec();
        later(move |st| {
            if st.kiosk.is_none() {
                st.import_bitmap_bytes(bytes, tr("Pasted picture"));
            }
        });
    });
    if let Some(page) = page_object("shokujodxDisk") {
        call(&page, "onPicture", &[on.as_ref().clone()]);
    }
    on.forget();
}

/// The files that the user dropped on the page, when they are read (the
/// browser reads a file in the background, so they come in a later frame).
pub fn dropped(ctx: &egui::Context) -> Vec<PathBuf> {
    thread_local! {
        static READY: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    for file in ctx.input(|i| i.raw.dropped_files.clone()) {
        wasm_bindgen_futures::spawn_local(async move {
            let name = file
                .path()
                .file_name()
                .map_or_else(|| "file".into(), |n| n.to_string_lossy().into_owned());
            let got = file.bytes_async().await;
            later(
                move |st| match got.map_err(|e| e.to_string()).and_then(|b| keep_upload(&name, &b)) {
                    Ok(p) => READY.with(|r| r.borrow_mut().push(p)),
                    Err(e) => st.message = format!("{name}: {e}"),
                },
            );
        });
    }
    READY.with(|r| std::mem::take(&mut *r.borrow_mut()))
}

/// The files in `/Downloads` go to the user: each one is a download, and a
/// folder is one zip file.
pub(super) fn send_downloads(st: &mut AppState) {
    let Ok(all) = fs::read_dir(crate::dialog::DOWNLOADS) else {
        return;
    };
    for e in all.flatten() {
        let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
        let bytes = if fs::is_dir(&path) {
            let files: Vec<(String, Vec<u8>)> = fs::read_dir(&path)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|f| Some((f.file_name().to_string_lossy().into_owned(), fs::read(f.path()).ok()?)))
                .collect();
            for (f, _) in &files {
                fs::remove_file(path.join(f)).ok();
            }
            if files.is_empty() {
                continue;
            }
            crate::share::zip(&files)
        } else {
            let bytes = fs::read(&path).unwrap_or_default();
            fs::remove_file(&path).ok();
            bytes
        };
        if let Err(e) = download(&name, &bytes) {
            st.message = format!("{name}: {e}");
        }
    }
}

/// As [`download`]; an error is the message.
pub(super) fn download_or_tell(st: &mut AppState, name: &str, bytes: &[u8]) {
    if let Err(e) = download(name, bytes) {
        st.message = format!("{name}: {e}");
    }
}

/// Gives `bytes` to the browser as a download with the name `name`.
fn download(name: &str, bytes: &[u8]) -> Result<(), String> {
    let page = page_object("shokujodxDisk").ok_or("no page")?;
    call(
        &page,
        "download",
        &[name.into(), js_sys::Uint8Array::from(bytes).into()],
    )
    .map(|_| ())
    .ok_or_else(|| "no download".into())
}

/// The question for the name of a design to save.
#[derive(Default)]
struct NameAsk {
    name: String,
    /// The tab of the design.
    doc: u64,
    /// What waits for the save (the design closes).
    after: Option<Pending>,
}

thread_local! {
    static ASK: std::cell::RefCell<Option<NameAsk>> = const { std::cell::RefCell::new(None) };
}

/// File > Save As, or the first save of a design: the browser asks for the
/// file (Chrome and Edge), or the program asks for the name. The save comes
/// in a later frame, so this is `false`.
pub fn save_as(st: &mut AppState) -> bool {
    let name = st.doc.design().name.clone();
    ASK.with(|a| {
        *a.borrow_mut() = Some(NameAsk {
            name: name.clone(),
            doc: st.doc_id,
            after: None,
        });
    });
    let file = format!("{name}.{}", project::FILE_EXTENSION);
    let asked = page_object("shokujodxDisk").and_then(|d| {
        let label = tr("Embroidery project");
        let ext = format!(".{}", project::FILE_EXTENSION);
        call(&d, "askSave", &[file.into(), label.into(), ext.into()]).map(|p| (d, p))
    });
    let Some((page, answer)) = asked.filter(|(_, p)| !p.is_undefined()) else {
        return false;
    };
    // The question of the browser is open: not the one of the program.
    let waits = ASK.with(|a| a.borrow_mut().take());
    PICKING.with(|p| *p.borrow_mut() = waits);
    let doc = st.doc_id;
    wasm_bindgen_futures::spawn_local(async move {
        let answer = wait(answer).await.unwrap_or(JsValue::UNDEFINED);
        later(move |st| {
            let ask = PICKING.with(|p| p.borrow_mut().take()).unwrap_or_default();
            // `null`: the user closed the question.
            if answer.is_null() || st.doc_id != doc {
                return;
            }
            let part = |k: &str| js_sys::Reflect::get(&answer, &k.into()).ok();
            let text = |k: &str| part(k).and_then(|v| v.as_string());
            // The browser cannot ask here: the program does.
            let (Some(name), Some(handle)) = (text("name"), part("handle")) else {
                ASK.with(|a| *a.borrow_mut() = Some(ask));
                return;
            };
            // The design that is in this file already, or a new one.
            let old = text("path").map(PathBuf::from);
            let path = old.unwrap_or_else(|| {
                let own = st.file_path.clone();
                let file = crate::file::with_ext(Path::new(&name), project::FILE_EXTENSION);
                free(&file.to_string_lossy(), |p| own.as_deref() == Some(p))
            });
            call(&page, "link", &[path.display().to_string().into(), handle]);
            finish_save(st, &path, ask.after);
        });
    });
    false
}

thread_local! {
    /// What waits for the question of the browser.
    static PICKING: std::cell::RefCell<Option<NameAsk>> = const { std::cell::RefCell::new(None) };
}

/// The save of a design asks for its name now, and `action` (it closes the
/// design) waits for it.
pub fn after_save(action: Pending) {
    for place in [&ASK, &PICKING] {
        place.with(|a| {
            if let Some(a) = a.borrow_mut().as_mut() {
                a.after = Some(action.clone());
            }
        });
    }
}

/// `true` while the question for the name of a design or for the type of a
/// file is open.
pub(super) fn asking() -> bool {
    ASK.with(|a| a.borrow().is_some()) || TYPE.with(|a| a.borrow().is_some())
}

/// What the program does with the path of a file.
type WithPath = Box<dyn FnOnce(&mut AppState, PathBuf)>;

/// The question for the type of a file (`crate::dialog::save_then`).
struct TypeAsk {
    title: String,
    name: String,
    types: Filters,
    /// The tab of the design.
    doc: u64,
    then: WithPath,
}

thread_local! {
    static TYPE: std::cell::RefCell<Option<TypeAsk>> = const { std::cell::RefCell::new(None) };
}

/// Asks for one of `types` for the download `name`; `then` gets its path.
pub fn ask_type(
    st: &AppState,
    title: String,
    name: String,
    types: Filters,
    then: impl FnOnce(&mut AppState, PathBuf) + 'static,
) {
    let ask = TypeAsk {
        title,
        name,
        types,
        doc: st.doc_id,
        then: Box::new(then),
    };
    TYPE.with(|a| *a.borrow_mut() = Some(ask));
}

/// The window that asks for the type of a file.
pub(super) fn type_window(st: &mut AppState, ctx: &egui::Context) {
    let Some(ask) = TYPE.with(|a| a.borrow_mut().take()) else {
        return;
    };
    let (mut ext, mut close) = (None, false);
    let modal = egui::Modal::new(egui::Id::new("web_type")).show(ctx, |ui| {
        ui.set_max_width(320.0_f32.min(ctx.content_rect().width() - 40.0));
        close = crate::kit::modal_title(ui, &ask.title);
        ui.label(tr("Type"));
        for (label, all) in &ask.types {
            let button = egui::Button::new(label.as_str()).min_size(egui::vec2(ui.available_width(), 32.0));
            if ui.add(button).clicked() {
                ext = all.first().cloned();
            }
        }
    });
    match ext {
        Some(_) if st.doc_id != ask.doc => {
            st.message = tr("The design was not saved: another design is in front now. Save it again.").into();
        }
        Some(ext) => (ask.then)(st, crate::dialog::download_path(&ask.name).with_extension(ext)),
        None if close || modal.should_close() => {}
        None => TYPE.with(|a| *a.borrow_mut() = Some(ask)),
    }
}

/// The design cannot stay in this browser (its storage is full): its file
/// goes to the user in any case, so the work is not lost. The design counts
/// as not saved. `true`: the user knows it.
pub fn not_kept(st: &mut AppState, path: &Path, why: &str) -> bool {
    let bytes = project::to_string(st.doc.design()).into_bytes();
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    give(path, &name, &bytes);
    st.notice = Some(Notice {
        title: tr("The design does not stay in this browser").into(),
        lines: vec![
            why.into(),
            crate::i18n::fill(
                "You got the design as the file {}. Keep this file: when you close the page, the design here is gone. Delete designs or fonts in File > Data in This Browser to make room.",
                &[&name],
            ),
        ],
    });
    true
}

fn finish_save(st: &mut AppState, path: &Path, after: Option<Pending>) {
    if let Err(e) = fs::create_dir_all(path.parent().unwrap_or(Path::new(DESIGNS))) {
        not_kept(st, path, &e.to_string());
        return;
    }
    if st.save_to(path) {
        saved(path);
        if let Some(a) = after {
            st.perform(a);
        }
    }
}

/// The user saved the design: its file goes to the user too. In Chrome and
/// Edge it is the file that the user chose, else a download.
pub fn saved(path: &Path) {
    let Ok(bytes) = fs::read(path) else { return };
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if let Some(page) = page_object("shokujodxDisk") {
        call(&page, "keepQuietly", &[]);
    }
    give(path, &name, &bytes);
}

/// The file `name` with `bytes` goes in the file that the user chose for
/// the design `path`, or is a download.
fn give(path: &Path, name: &str, bytes: &[u8]) {
    let Some(page) = page_object("shokujodxDisk") else {
        return;
    };
    let name = name.to_string();
    let args = [
        path.display().to_string().into(),
        name.clone().into(),
        js_sys::Uint8Array::from(bytes).into(),
    ];
    let Some(p) = call(&page, "give", &args) else { return };
    wasm_bindgen_futures::spawn_local(async move {
        // The text says why the file of the user could not be written: it
        // went out as a download.
        if let Ok(why) = wait(p).await
            && let Some(why) = why.as_string().filter(|w| !w.is_empty())
        {
            later(move |st| {
                st.notice = Some(Notice {
                    title: tr("The file could not be written").into(),
                    lines: vec![
                        format!("{name}: {why}"),
                        tr("The design is a download in place of it.").into(),
                    ],
                });
            });
        }
    });
}

/// The window that asks for the name of a design to save.
pub(super) fn name_window(st: &mut AppState, ctx: &egui::Context) {
    let Some(mut ask) = ASK.with(|a| a.borrow_mut().take()) else {
        return;
    };
    let (mut save, mut close) = (false, false);
    let modal = egui::Modal::new(egui::Id::new("web_save_as")).show(ctx, |ui| {
        ui.set_max_width(420.0_f32.min(ctx.content_rect().width() - 40.0));
        close = crate::kit::modal_title(ui, tr("Save design as"));
        ui.label(tr("Name"));
        let field = ui.add(egui::TextEdit::singleline(&mut ask.name).desired_width(f32::INFINITY));
        if ui.memory(|m| m.focused().is_none()) && !super::touch_device() {
            field.request_focus();
        }
        super::native_text(ui, &field, &mut ask.name, false);
        ui.weak(tr(
            "The design stays in this browser, and the file goes to your downloads.",
        ));
        ui.add_space(8.0);
        crate::kit::row(ui, |ui| {
            let good = !ask.name.trim().is_empty();
            save = crate::kit::main_button(ui, good, tr("Save")).clicked()
                || good && ui.input(|i| i.key_pressed(egui::Key::Enter));
            close |= crate::kit::button(ui, tr("Cancel")).clicked();
        });
    });
    if save && st.doc_id != ask.doc {
        st.message = tr("The design was not saved: another design is in front now. Save it again.").into();
    } else if save {
        let name = crate::teamnames::file_part(ask.name.trim());
        let own = st.file_path.clone();
        let path = free(&format!("{name}.{}", project::FILE_EXTENSION), |p| {
            own.as_deref() == Some(p)
        });
        finish_save(st, &path, ask.after);
    } else if !close && !modal.should_close() {
        ASK.with(|a| *a.borrow_mut() = Some(ask));
    }
}

/// All files of the user on the disk of the page, for a zip file.
pub(super) fn all_files(folder: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(folder).into_iter().flatten().flatten() {
        let p = e.path();
        if fs::is_dir(&p) {
            all_files(&p, out);
        } else {
            out.push(p);
        }
    }
}
