//! File > Data in This Browser: the designs and the settings that this
//! browser keeps for the program (ADR 0390), how much room they take, and
//! all of them out as one file, in again, or gone.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

use eframe::egui;
use emb_geom::fs;
use wasm_bindgen::JsValue;

use crate::app::AppState;
use crate::i18n::{fill, tr};

use super::{call, disk, later, page_object, wait};

/// The first name in the export file: it says what the file is.
const MARK: &str = "ShokujoDX data.txt";

/// What waits for a second click.
#[derive(Clone, PartialEq)]
enum Sure {
    Delete(PathBuf),
    DeleteAll,
}

/// A design that this browser keeps.
struct Kept {
    path: PathBuf,
    name: String,
    len: u64,
    modified: Option<std::time::SystemTime>,
}

struct Data {
    designs: Vec<Kept>,
    sure: Option<Sure>,
}

thread_local! {
    static OPEN: RefCell<Option<Data>> = const { RefCell::new(None) };
    /// The page loads again with other data: the program must not write its
    /// own over them.
    static LEAVING: Cell<bool> = const { Cell::new(false) };
}

/// The page loads again, and what the program knows now must go.
pub(super) fn leaving() -> bool {
    LEAVING.get()
}

/// Opens the window.
pub fn open_data() {
    OPEN.with(|o| *o.borrow_mut() = Some(read()));
}

fn read() -> Data {
    let mut paths = Vec::new();
    super::files::all_files(&super::design_folder(), &mut paths);
    let mut designs: Vec<Kept> = paths
        .into_iter()
        .filter_map(|path| {
            let m = fs::metadata(&path).ok()?;
            Some(Kept {
                name: path.file_name()?.to_string_lossy().into_owned(),
                len: m.len(),
                modified: m.modified().ok(),
                path,
            })
        })
        .collect();
    designs.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
    Data { designs, sure: None }
}

/// `9.7 GB`, `12.3 MB`, `45 KB`.
fn size(bytes: f64) -> String {
    if bytes >= 1e9 {
        format!("{:.1} GB", bytes / 1e9)
    } else if bytes >= 1e6 {
        format!("{:.1} MB", bytes / 1e6)
    } else {
        format!("{:.0} KB", (bytes / 1e3).ceil())
    }
}

/// The window, if it is open.
pub(super) fn window(st: &mut AppState, ctx: &egui::Context) {
    let Some(mut data) = OPEN.with(|o| o.borrow_mut().take()) else {
        return;
    };
    let mut open = true;
    crate::kit::Window::new(tr("Data in This Browser"))
        .open(&mut open)
        .default_width(460.0)
        .show(ctx, |ui| contents(ui, st, &mut data));
    if open {
        OPEN.with(|o| *o.borrow_mut() = Some(data));
    }
}

fn contents(ui: &mut egui::Ui, st: &mut AppState, data: &mut Data) {
    let state = disk::state();
    ui.label(tr(
        "Your files stay on this device: the page sends them nowhere. The browser keeps your designs, settings, fonts and assets for this page.",
    ));
    ui.add_space(4.0);
    match state.problem.as_str() {
        "off" => {
            let text = tr("This browser keeps no data for this page. All is gone when you close the page.");
            ui.colored_label(ui.visuals().warn_fg_color, text);
        }
        _ => {
            let used = size(state.used);
            ui.label(if state.limit > 0.0 {
                fill("Used: {} of about {}.", &[&used, &size(state.limit)])
            } else {
                fill("Used: {}.", &[&used])
            });
            if state.persisted {
                ui.label(tr("The browser keeps the data until you delete them."));
            } else {
                ui.label(tr(
                    "The browser can delete the data when it needs room, and Safari deletes them after 7 days with no visit (not if the page is on the Home Screen). Save each design as a file too.",
                ));
                if crate::kit::button(ui, tr("Keep the Data"))
                    .on_hover_text(tr("Ask the browser to keep the data of this page."))
                    .clicked()
                {
                    disk::keep();
                }
            }
        }
    }
    ui.separator();
    ui.strong(tr("Designs"));
    if data.designs.is_empty() {
        ui.weak(tr("No designs. A design that you open or save stays here."));
    }
    let mut act: Option<(usize, u8)> = None;
    egui::ScrollArea::vertical()
        .id_salt("web_data_designs")
        .max_height(240.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for (i, d) in data.designs.iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(&d.name).on_hover_text(tr("Open this design.")).clicked() {
                        act = Some((i, 0));
                    }
                    ui.weak(size(d.len as f64));
                    if let Some(t) = d.modified {
                        let t: chrono::DateTime<chrono::Local> = t.into();
                        ui.weak(t.format("%Y-%m-%d %H:%M").to_string());
                    }
                    if ui.button(tr("Download")).clicked() {
                        act = Some((i, 1));
                    }
                    let sure = data.sure == Some(Sure::Delete(d.path.clone()));
                    let text = if sure { tr("Delete for Good") } else { tr("Delete") };
                    if ui.button(text).clicked() {
                        act = Some((i, if sure { 3 } else { 2 }));
                    }
                });
            }
        });
    if let Some((i, what)) = act {
        let d = &data.designs[i];
        match what {
            0 => st.open_any(&d.path.clone()),
            1 => match fs::read(&d.path) {
                Ok(b) => super::files::download_or_tell(st, &d.name, &b),
                Err(e) => st.message = e.to_string(),
            },
            2 => data.sure = Some(Sure::Delete(d.path.clone())),
            _ => {
                fs::remove_file(&d.path).ok();
                *data = read();
            }
        }
    }
    ui.separator();
    super::parts::offline_ui(ui);
    ui.separator();
    crate::kit::row(ui, |ui| {
        if crate::kit::button(ui, tr("Export All"))
            .on_hover_text(tr(
                "Download one zip file with all designs, settings, fonts and assets of this browser: a backup, or for another device.",
            ))
            .clicked()
        {
            act_on_all(st, "export");
        }
        if crate::kit::button(ui, tr("Import All…"))
            .on_hover_text(tr(
                "Take in the zip file of Export All. A file here with the same name is replaced. The page loads again.",
            ))
            .clicked()
        {
            act_on_all(st, "import");
        }
        let sure = data.sure == Some(Sure::DeleteAll);
        let text = if sure {
            tr("Delete All for Good")
        } else {
            tr("Delete All")
        };
        if crate::kit::button(ui, text)
            .on_hover_text(tr(
                "Delete all designs, settings, fonts and assets of this browser. The page loads again as on a first visit.",
            ))
            .clicked()
        {
            if sure {
                act_on_all(st, "delete");
            } else {
                data.sure = Some(Sure::DeleteAll);
            }
        }
    });
    if data.sure == Some(Sure::DeleteAll) {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            tr("This cannot be undone. Export All first if you want to keep something."),
        );
    }
}

/// Export All, Import All and Delete All.
pub(super) fn act_on_all(st: &mut AppState, what: &str) {
    match what {
        "export" => {
            st.write_settings();
            let name = format!("ShokujoDX data {}.zip", chrono::Local::now().format("%Y-%m-%d"));
            super::files::download_or_tell(st, &name, &crate::share::zip(&all()));
        }
        "import" => {
            let zip = vec![(tr("Zip file").to_string(), vec!["zip".to_string()])];
            super::ask_upload(zip, false, |st, paths| {
                if let Err(e) = import(st, &paths[0]) {
                    st.message = e;
                }
            });
        }
        "delete" => leave("clear", &[]),
        // For the tests of the page.
        "offline" => super::parts::download_all(),
        _ => {}
    }
}

/// The files that belong to the user, by their paths. The backups, the
/// routes of the letters and the index of the library are made again.
fn all() -> Vec<(String, Vec<u8>)> {
    let mut paths = Vec::new();
    super::files::all_files(&super::design_folder(), &mut paths);
    if let Some(folder) = program_folder() {
        super::files::all_files(&folder, &mut paths);
        for made in ["backups", "routes", "library", "crashes"] {
            paths.retain(|p| !p.starts_with(folder.join(made)));
        }
    }
    let mut out = vec![(MARK.to_string(), crate::about::build_text().into_bytes())];
    out.extend(paths.into_iter().filter_map(|p| {
        let name = p.to_string_lossy().trim_start_matches('/').to_string();
        Some((name, fs::read(&p).ok()?))
    }));
    out
}

fn program_folder() -> Option<PathBuf> {
    crate::workspace::settings_path()?.parent().map(Path::to_path_buf)
}

/// Puts the files of the zip file `path` of [`all`] in their places, all or
/// none of them, and loads the page again. The open designs that are not saved
/// come back then (Recover Designs).
fn import(st: &mut AppState, path: &Path) -> Result<(), String> {
    let files = crate::share::unzip(&fs::read(path).map_err(|e| e.to_string())?)?;
    if !files.iter().any(|(n, _)| n == MARK) {
        return Err(tr("This is not a file of Export All.").into());
    }
    let mut roots = vec![super::design_folder()];
    roots.extend(program_folder());
    let all = super::import_list::places(files, &roots, |p| fs::metadata(p).ok().map(|m| m.is_dir()))?;
    st.write_backups(crate::backup::unix_now())?;
    let list = js_sys::Array::new();
    for (path, bytes) in &all {
        let bytes = bytes
            .as_ref()
            .map_or(JsValue::NULL, |b| js_sys::Uint8Array::from(b.as_slice()).into());
        list.push(&js_sys::Array::of2(&path.to_string_lossy().as_ref().into(), &bytes));
    }
    leave("replace", &[list.into()]);
    Ok(())
}

/// Calls the function `last` of the disk of the page, waits for it and loads
/// the page again. The program writes nothing more; with an error, it goes on.
fn leave(last: &'static str, args: &[JsValue]) {
    LEAVING.set(true);
    let done = page_object("shokujodxDisk").and_then(|d| call(&d, last, args));
    wasm_bindgen_futures::spawn_local(async move {
        if let Some(done) = done
            && let Err(e) = wait(done).await
        {
            LEAVING.set(false);
            later(move |st| {
                let why = match e.as_str() {
                    e if e.contains("full") => tr("The storage of the browser is full."),
                    e if e.contains("off") => {
                        tr("This browser keeps no data for this page. All is gone when you close the page.")
                    }
                    e => e,
                };
                st.message = fill("Nothing changed: {}", &[&why]);
            });
            return;
        }
        if let Some(w) = web_sys::window() {
            let _ = w.location().reload();
        }
    });
}
