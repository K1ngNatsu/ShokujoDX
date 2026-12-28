//! The desktop in place of the web version (`web/mod.rs`): the same names,
//! so the rest of the program has one code. They do what a page does not
//! need to do here: nothing.

use std::path::{Path, PathBuf};

use eframe::egui;

use crate::app::AppState;

#[cfg(test)]
mod import_list;

/// This is not the web version.
pub const ON: bool = false;

/// A text field needs no field of a page over it (`true`: it changed the text).
pub fn native_text(_: &egui::Ui, _: &egui::Response, _: &mut String, _multiline: bool) -> bool {
    false
}

/// The window of the system says if a finger touches the screen.
pub fn touch_hint(_: &mut egui::RawInput) -> bool {
    false
}

/// The window of the system tells a pen from the palm.
pub fn pen_filter(_: &egui::Context, _: &mut egui::RawInput) {}

pub fn poll(_: &mut AppState, _: &egui::Context) {}

/// The computer has a font for Japanese characters.
pub fn cjk_font() -> Option<&'static [u8]> {
    None
}

/// The bytes of a help picture. (In a page: the size of the picture while it
/// is on its way.)
pub fn help_picture(bytes: &'static [u8]) -> Result<std::borrow::Cow<'static, [u8]>, [f32; 2]> {
    Ok(bytes.into())
}

/// The files that the user dropped on the window.
pub fn dropped(ctx: &egui::Context) -> Vec<PathBuf> {
    ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect())
}

/// The dialog of the system asks for the file to open.
pub fn open_dialog() -> bool {
    false
}

/// The system opens the file, the folder or the link.
pub fn show(_: &Path) -> bool {
    false
}

/// `true` in a page, which says then that the command needs this program.
pub fn desktop_only() -> bool {
    false
}

/// The program finds the fonts of the computer itself.
pub fn font_buttons(_: &mut eframe::egui::Ui) {}

/// The data are files in the folders of the user.
pub fn open_data() {}

/// The program reads the clipboard itself.
pub fn paste_picture() -> bool {
    false
}

/// The user chooses the folders of the library.
pub fn library_folder() -> Option<PathBuf> {
    None
}

pub fn add_designs(_: &mut AppState) {}

/// Does `task` and goes on with its result.
pub fn ask<T: crate::background::Task>(
    st: &mut AppState,
    _label: &'static str,
    task: T,
    then: impl FnOnce(&mut AppState, T::Out) + 'static,
) {
    let out = task.run(&Default::default());
    then(st, out);
}

/// The number of this tab of a browser, and the numbers of the tabs that
/// ran when it started.
pub fn tab() -> (u32, Vec<u32>) {
    (std::process::id(), Vec::new())
}

/// The windows of the program ask here.
pub fn asking() -> bool {
    false
}

/// The disk of the user has no room: the error says it.
pub fn not_kept(_: &mut AppState, _: &Path, _why: &str) -> bool {
    false
}

/// The dialog of the system asks for the name.
pub fn save_as(_: &mut AppState) -> bool {
    false
}

pub fn after_save(_: crate::file::Pending) {}

/// The project file of the design, if it must not go in the folder of an
/// output.
pub fn home(_: &mut AppState) -> Option<PathBuf> {
    None
}

/// The file is on the disk of the user.
pub fn saved(_: &Path) {}
