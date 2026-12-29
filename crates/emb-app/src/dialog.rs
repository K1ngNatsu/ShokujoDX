//! The file dialogs. On the desktop, `FileDialog` is the dialog of the
//! system (`rfd::FileDialog`). A page has no dialog that waits, so in the
//! web version (P15, ADR 0390) the same names do this:
//!
//! - **A file to save** is a download: `save_file` gives a path in
//!   [`DOWNLOADS`] on the disk of the page, and the file that the program
//!   writes there goes to the user at the end of the frame.
//! - A file with more than one type goes through [`save_then`]: a page asks
//!   for the type in a window of the program.
//! - **A folder to write to** is one zip file: [`folder_to_write`] and
//!   [`output_folder`] give a folder in [`DOWNLOADS`], and its files go to
//!   the user as one download.
//! - **A file to open** is an upload, which comes in a later frame:
//!   [`open_then`] and [`open_many_then`] go on with its path then. So a new
//!   command that opens a file uses these, not `pick_file`.
//! - `pick_file`, `pick_files` and `pick_folder` give nothing and say that
//!   the command needs the desktop program.
//!
//! The program reads and writes the paths with `emb_geom::fs` and
//! `emb_geom::file`, as all other files.

use std::path::{Path, PathBuf};

use crate::app::AppState;

#[cfg(not(target_arch = "wasm32"))]
pub use rfd::FileDialog;

#[cfg(target_arch = "wasm32")]
pub use page::FileDialog;

/// The folder on the disk of the page for the files that go to the user.
pub const DOWNLOADS: &str = "/Downloads";
/// The folder of the files that go out in one zip file.
const ZIP_FOLDER: &str = "/Downloads/ShokujoDX files.zip";

/// Asks with `dialog` for a file to open, and gives its path to `then`: on
/// the desktop at once, in a browser in a later frame.
pub fn open_then(dialog: FileDialog, st: &mut AppState, then: impl FnOnce(&mut AppState, PathBuf) + 'static) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = dialog.pick_file() {
        then(st, p);
    }
    #[cfg(target_arch = "wasm32")]
    dialog.upload(st, false, |st, all| {
        if let Some(p) = all.into_iter().next() {
            then(st, p);
        }
    });
}

/// As [`open_then`] for more files.
pub fn open_many_then(dialog: FileDialog, st: &mut AppState, then: impl FnOnce(&mut AppState, Vec<PathBuf>) + 'static) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(all) = dialog.pick_files() {
        then(st, all);
    }
    #[cfg(target_arch = "wasm32")]
    dialog.upload(st, true, then);
}

/// Asks with `dialog` for the name of a new file with more than one type, and
/// gives its path to `then`. A download has no question for its type, so a
/// page asks for it in a small window.
pub fn save_then(dialog: FileDialog, st: &mut AppState, then: impl FnOnce(&mut AppState, PathBuf) + 'static) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = dialog.save_file() {
        then(st, p);
    }
    #[cfg(target_arch = "wasm32")]
    dialog.ask_type(st, then);
}

/// Asks with `dialog` for a folder to read. In a browser, for the files of
/// the folder: they are in one folder on the disk of the page then.
pub fn open_folder_then(dialog: FileDialog, st: &mut AppState, then: impl FnOnce(&mut AppState, PathBuf) + 'static) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = dialog.pick_folder() {
        then(st, p);
    }
    #[cfg(target_arch = "wasm32")]
    dialog.upload(st, true, |st, all| {
        if let Some(folder) = all.first().and_then(|p| p.parent()) {
            then(st, folder.to_path_buf());
        }
    });
}

/// Asks with `dialog` for a folder for new files. In a browser: the folder
/// of one zip file, with no question.
pub fn folder_to_write(dialog: FileDialog) -> Option<PathBuf> {
    #[cfg(not(target_arch = "wasm32"))]
    return dialog.pick_folder();
    #[cfg(target_arch = "wasm32")]
    {
        let _ = dialog;
        Some(PathBuf::from(ZIP_FOLDER))
    }
}

/// The folder of an output with no question: `folder`, or in a browser the
/// folder of the zip file (see [`folder_to_write`]).
pub fn output_folder(folder: &Path) -> PathBuf {
    if crate::web::ON {
        PathBuf::from(ZIP_FOLDER)
    } else {
        folder.to_path_buf()
    }
}

/// The path of the download `name` (in a browser).
#[cfg(target_arch = "wasm32")]
pub fn download_path(name: &str) -> PathBuf {
    Path::new(DOWNLOADS).join(name)
}

/// The dialogs of the web version (see the module).
#[cfg(target_arch = "wasm32")]
mod page {
    use super::*;

    #[derive(Debug, Default, Clone)]
    pub struct FileDialog {
        /// The filters: a name and the extensions.
        filters: Vec<(String, Vec<String>)>,
        title: String,
        file_name: Option<String>,
    }

    impl FileDialog {
        pub fn new() -> Self {
            FileDialog::default()
        }

        pub fn add_filter(mut self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
            self.filters
                .push((name.into(), extensions.iter().map(ToString::to_string).collect()));
            self
        }

        pub fn set_title(mut self, title: impl Into<String>) -> Self {
            self.title = title.into();
            self
        }

        pub fn set_directory<P: AsRef<Path>>(self, _path: P) -> Self {
            self
        }

        pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
            self.file_name = Some(name.into());
            self
        }

        pub(super) fn upload(
            self,
            _: &mut AppState,
            many: bool,
            then: impl FnOnce(&mut AppState, Vec<PathBuf>) + 'static,
        ) {
            crate::web::ask_upload(self.filters, many, then);
        }

        pub(super) fn ask_type(self, st: &AppState, then: impl FnOnce(&mut AppState, PathBuf) + 'static) {
            let name = download_name(self.file_name.as_deref(), &self.title, &self.filters);
            crate::web::ask_type(st, self.title, name, self.filters, then);
        }

        /// A file to open needs [`open_then`] in a browser.
        pub fn pick_file(self) -> Option<PathBuf> {
            crate::web::not_in_the_browser();
            None
        }

        pub fn pick_files(self) -> Option<Vec<PathBuf>> {
            crate::web::not_in_the_browser();
            None
        }

        /// A folder to write to needs [`folder_to_write`] in a browser.
        pub fn pick_folder(self) -> Option<PathBuf> {
            crate::web::not_in_the_browser();
            None
        }

        /// The download with the file name of the dialog, with the extension
        /// of the first filter if it has none.
        pub fn save_file(self) -> Option<PathBuf> {
            Some(download_path(&download_name(
                self.file_name.as_deref(),
                &self.title,
                &self.filters,
            )))
        }
    }
}

/// The name of a download (see `FileDialog::save_file`).
#[cfg(any(target_arch = "wasm32", test))]
fn download_name(file_name: Option<&str>, title: &str, filters: &[(String, Vec<String>)]) -> String {
    let mut name = file_name
        .filter(|n| !n.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| if title.is_empty() { "file".into() } else { title.into() })
        .replace([':', '/', '\\'], "");
    if Path::new(&name).extension().is_none()
        && let Some(ext) = filters.first().and_then(|(_, e)| e.first())
    {
        name = format!("{name}.{ext}");
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_has_the_name_of_the_dialog_and_an_extension() {
        let pdf = vec![("PDF".to_string(), vec!["pdf".to_string()])];
        assert_eq!(download_name(Some("Rose chart.pdf"), "Chart", &pdf), "Rose chart.pdf");
        assert_eq!(download_name(Some("Rose chart"), "Chart", &pdf), "Rose chart.pdf");
        assert_eq!(download_name(None, "Quote: sheet", &pdf), "Quote sheet.pdf");
        assert_eq!(download_name(None, "", &[]), "file");
        assert_eq!(download_name(Some("a/b"), "", &pdf), "ab.pdf", "no folder in the name");
    }

    /// The files of the program go through `emb_geom::fs` and
    /// `emb_geom::file`, and its dialogs through this module, so they work
    /// in a browser too (ADR 0390). The files here run only on the desktop:
    /// the start, the crash report, the USB stick, the update, and the code
    /// of tests.
    #[test]
    fn the_program_uses_its_own_files() {
        const DESKTOP: [&str; 13] = [
            "crash.rs",
            "icons.rs",
            "one_program.rs",
            "packaging.rs",
            "pictures.rs",
            "probe.rs",
            "readme_pictures.rs",
            "send.rs",
            "startup.rs",
            "tests.rs",
            "update.rs",
            "view_bench.rs",
            "off.rs",
        ];
        const CALLS: [&str; 6] = [
            "std::fs",
            ".exists()",
            "path.is_file()",
            "path.is_dir()",
            "rfd::FileDialog::",
            "std::process::id",
        ];
        fn look(dir: &Path, bad: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let path = e.path();
                let name = e.file_name().to_string_lossy().into_owned();
                if path.is_dir() {
                    look(&path, bad);
                } else if name.ends_with(".rs") && !DESKTOP.iter().any(|d| name.ends_with(d)) {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let code = text.split("\n#[cfg(test)]").next().unwrap_or_default();
                    for (n, line) in code.lines().enumerate() {
                        let line = line.trim();
                        if !line.starts_with("//") && CALLS.iter().any(|c| line.contains(c)) {
                            bad.push(format!("{name}:{}: {line}", n + 1));
                        }
                    }
                }
            }
        }
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut bad = Vec::new();
        for c in ["emb-app", "emb-letter", "emb-library", "emb-model"] {
            look(&crates.join(c).join("src"), &mut bad);
        }
        assert!(bad.is_empty(), "a browser cannot do this:\n{}", bad.join("\n"));
    }
}
