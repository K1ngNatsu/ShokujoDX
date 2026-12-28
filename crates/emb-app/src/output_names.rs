//! The names of the output files and the saved output profiles (P28
//! Milestone 5, ADR 0275).

use std::path::{Path, PathBuf};

use eframe::egui;
use emb_model::Design;
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::i18n::{fill, tr};
use crate::output::OutputProfile;

/// The running number in the file names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NameNumber {
    #[default]
    Off,
    /// The number after the name: `rose 0012`.
    After,
    /// The number in place of the name: `0012`, for machines that show
    /// short names only.
    Only,
}

/// The largest running number.
pub const MAX_NUMBER: u32 = 99_999_999;
/// The most characters of the text before the names.
const MAX_PREFIX: usize = 40;

/// A saved output profile: the settings of Output Design with a name, and
/// maybe its folder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedProfile {
    pub name: String,
    pub profile: OutputProfile,
    pub folder: Option<PathBuf>,
}

/// The number as text.
fn number_text(p: &OutputProfile, n: u32) -> String {
    format!("{n:0width$}", width = usize::from(p.number_digits.clamp(1, 8)))
}

/// The text before the names, as a part of a file name. A space at its end
/// stays: the name comes after it.
fn prefix_text(p: &OutputProfile) -> String {
    let text = emb_model::order::file_text(&p.name_prefix);
    if !text.is_empty() && p.name_prefix.ends_with(' ') {
        text + " "
    } else {
        text
    }
}

/// The name of the output files of `design`: the order number, the text
/// before the names, the name and the running number, as the profile says.
pub fn output_name(design: &Design, p: &OutputProfile, name: &str) -> String {
    let prefix = prefix_text(p);
    let number = number_text(p, p.next_number);
    let name = match p.name_number {
        NameNumber::Off => format!("{prefix}{name}"),
        NameNumber::After => format!("{prefix}{name} {number}"),
        NameNumber::Only => format!("{prefix}{number}"),
    };
    match design.order.as_ref().map(|o| o.file_part()) {
        Some(part) if p.order_in_names && !part.is_empty() && !name.starts_with(&part) => {
            format!("{part} {name}")
        }
        _ => name,
    }
}

/// `true` if a file with the stem `stem` has the number `n`.
fn has_number(stem: &str, p: &OutputProfile, n: u32) -> bool {
    let prefix = prefix_text(p).to_lowercase();
    let stem = stem.to_lowercase();
    let number = number_text(p, n);
    let needle = match p.name_number {
        NameNumber::Off => return false,
        NameNumber::After if !stem.contains(&prefix) => return false,
        NameNumber::After => format!(" {number}"),
        NameNumber::Only => format!("{prefix}{number}"),
    };
    stem.match_indices(&needle).any(|(at, _)| {
        let before = stem[..at].chars().next_back();
        let after = stem[at + needle.len()..].chars().next();
        // "A-1042 0012 worksheet": the number is a word of its own, or it
        // has the number of a hooping after it ("0012_1").
        (p.name_number == NameNumber::After || before.is_none_or(char::is_whitespace))
            && after.is_none_or(|c| c.is_whitespace() || c == '.' || c == '_')
    })
}

/// The first number from the next one of the profile such that it and the
/// `count - 1` after it are not in the file names of `folder`.
fn free_number(folder: &Path, p: &OutputProfile, count: u32) -> u32 {
    let stems: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| f.path().file_stem().map(|s| s.to_string_lossy().into_owned()))
        .collect();
    let mut start = p.next_number.min(MAX_NUMBER);
    let mut n = start;
    // Each step passes a file, so the search ends.
    while n < start.saturating_add(count) && n < MAX_NUMBER {
        if stems.iter().any(|s| has_number(s, p, n)) {
            start = n + 1;
        }
        n += 1;
    }
    start.min(MAX_NUMBER)
}

/// Gives the profile the next number that no file of `folder` has. `false`:
/// there is no larger number.
pub fn next_free_number(folder: &Path, p: &mut OutputProfile) -> bool {
    let n = p.next_number;
    let free = free_number(folder, p, 1);
    p.next_number = if free > n { free } else { n.saturating_add(1) };
    n < MAX_NUMBER && p.next_number <= MAX_NUMBER
}

impl AppState {
    /// The output profile for `count` designs in `folder`: with a running
    /// number, the profile has the first free one, and the numbers are
    /// used up in the settings (and in the saved profile that is chosen).
    pub fn take_output_numbers(&mut self, folder: &Path, count: usize) -> OutputProfile {
        let mut p = self.settings.output.clone();
        if p.name_number == NameNumber::Off || count == 0 {
            return p;
        }
        let count = u32::try_from(count).unwrap_or(u32::MAX);
        p.next_number = free_number(folder, &p, count);
        let next = p.next_number.saturating_add(count).min(MAX_NUMBER);
        let mut s = self.settings.clone();
        s.output.next_number = next;
        let chosen = s.output_profile.clone();
        if let Some(saved) = s.output_profiles.iter_mut().find(|x| x.name == chosen) {
            saved.profile.next_number = next;
        }
        self.set_settings(s);
        p
    }

    /// The saved profile that is chosen.
    pub fn chosen_profile(&self) -> Option<&SavedProfile> {
        let name = &self.settings.output_profile;
        self.settings.output_profiles.iter().find(|p| p.name == *name)
    }

    /// Chooses the saved profile `name` (empty: none). Returns its folder,
    /// if it has one that is there.
    pub fn choose_profile(&mut self, name: &str) -> Option<PathBuf> {
        let mut s = self.settings.clone();
        s.output_profile = name.to_string();
        let saved = s.output_profiles.iter().find(|p| p.name == name).cloned();
        if let Some(p) = &saved {
            s.output = p.profile.clone();
        }
        self.set_settings(s);
        saved?.folder.filter(|f| f.is_dir())
    }

    /// Saves the settings of now as the profile `name` (a profile with the
    /// name gets them), and chooses it.
    pub fn save_profile(&mut self, name: &str, folder: Option<PathBuf>) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let mut s = self.settings.clone();
        let new = SavedProfile {
            name: name.to_string(),
            profile: s.output.clone(),
            folder,
        };
        match s.output_profiles.iter_mut().find(|p| p.name == name) {
            Some(p) => *p = new,
            None => s.output_profiles.push(new),
        }
        s.output_profile = name.to_string();
        self.set_settings(s);
    }

    pub fn delete_profile(&mut self, name: &str) {
        let mut s = self.settings.clone();
        s.output_profiles.retain(|p| p.name != name);
        if s.output_profile == name {
            s.output_profile.clear();
        }
        self.set_settings(s);
    }

    /// Output Now: the files of the profile in its folder, or in the folder
    /// of the last output, with no window. With no folder, or if a question
    /// is open, the window comes.
    pub fn output_now(&mut self) {
        let folder = self
            .chosen_profile()
            .and_then(|p| p.folder.clone())
            .or_else(|| self.settings.output_folder.clone())
            .filter(|f| cfg!(target_arch = "wasm32") || f.is_dir());
        self.open_output_dialog();
        let Some((folder, dlg)) = folder.zip(self.output.as_mut()) else {
            return;
        };
        let folder = crate::dialog::output_folder(&folder);
        dlg.folder = folder.clone();
        let name = dlg.name.trim().to_string();
        if name.is_empty() || self.output_in_the_way(&folder, &name).is_some() {
            return;
        }
        match self.queue_output_to(&folder, &name, false, true) {
            Ok(()) => {
                self.output = None;
                self.message = fill("The files of {} go to {}.", &[&name, &folder.display()]);
            }
            Err(e) => {
                self.output = None;
                self.notice = Some(crate::file::Notice {
                    title: "Output not written".into(),
                    lines: vec![e],
                });
            }
        }
    }
}

/// The row of the saved profiles in the Output Design window. `folder` is
/// the folder of the window; `new`: the name of a new profile.
pub fn profiles_ui(ui: &mut egui::Ui, st: &mut AppState, folder: &mut PathBuf, new: &mut String) {
    crate::kit::row(ui, |ui| {
        ui.label(tr("Profile"));
        let now = st.settings.output_profile.clone();
        let mut choose = None;
        let chosen = st.chosen_profile().cloned();
        let changed = chosen
            .as_ref()
            .is_some_and(|p| p.profile != st.settings.output || p.folder.as_ref().is_some_and(|f| f != folder));
        let shown = match &chosen {
            Some(p) if changed => format!("{} *", p.name),
            Some(p) => p.name.clone(),
            None => tr("Not saved").to_string(),
        };
        egui::ComboBox::from_id_salt("output_profile")
            .selected_text(shown)
            .width(180.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(chosen.is_none(), tr("Not saved")).clicked() {
                    choose = Some(String::new());
                }
                for p in &st.settings.output_profiles {
                    if ui.selectable_label(p.name == now, &p.name).clicked() {
                        choose = Some(p.name.clone());
                    }
                }
            })
            .response
            .on_hover_text(tr("Saved settings of this window, for example one for each machine."));
        if let Some(name) = choose
            && let Some(f) = st.choose_profile(&name)
        {
            *folder = f;
        }
        if changed
            && ui
                .button(tr("Save"))
                .on_hover_text(tr("Keep the changes in this profile."))
                .clicked()
        {
            st.save_profile(&now, Some(folder.clone()));
        }
        ui.menu_button(tr("Save As…"), |ui| {
            ui.set_min_width(220.0);
            ui.label(tr("Name of the profile"));
            ui.add(egui::TextEdit::singleline(new).char_limit(60));
            ui.weak(tr("The profile keeps the files, the names and the folder."));
            if ui
                .add_enabled(!new.trim().is_empty(), egui::Button::new(tr("Save")))
                .clicked()
            {
                st.save_profile(new, Some(folder.clone()));
                new.clear();
                ui.close();
            }
        });
        if chosen.is_some() && ui.button(tr("Delete")).clicked() {
            st.delete_profile(&now);
        }
    });
}

/// The settings of the file names. `sample`: a name with these settings.
pub fn names_ui(ui: &mut egui::Ui, p: &mut OutputProfile, sample: &str) {
    crate::kit::row(ui, |ui| {
        ui.label(tr("Text before the names"));
        // A longer text from a settings file stays.
        let limit = MAX_PREFIX.max(p.name_prefix.chars().count());
        ui.add(
            egui::TextEdit::singleline(&mut p.name_prefix)
                .char_limit(limit)
                .desired_width(110.0),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Running number"));
        let name = |n: NameNumber| match n {
            NameNumber::Off => tr("None"),
            NameNumber::After => tr("After the name"),
            NameNumber::Only => tr("In place of the name"),
        };
        crate::kit::next_line(ui);
        egui::ComboBox::from_id_salt("output_number")
            .selected_text(name(p.name_number))
            .show_ui(ui, |ui| {
                for n in [NameNumber::Off, NameNumber::After, NameNumber::Only] {
                    ui.selectable_value(&mut p.name_number, n, name(n));
                }
            });
        if p.name_number != NameNumber::Off {
            ui.label(tr("Next"));
            ui.add(
                crate::workspace::drag(&mut p.next_number)
                    .range(0..=MAX_NUMBER)
                    .clamp_existing_to_range(false),
            );
            ui.label(tr("Digits"));
            ui.add(
                crate::workspace::drag(&mut p.number_digits)
                    .range(1..=8)
                    .clamp_existing_to_range(false),
            );
        }
    });
    if p.name_number != NameNumber::Off || !p.name_prefix.trim().is_empty() {
        ui.weak(fill("The files: {}", &[&sample]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    fn profile(number: NameNumber) -> OutputProfile {
        OutputProfile {
            name_prefix: "RF ".into(),
            name_number: number,
            next_number: 12,
            ..OutputProfile::default()
        }
    }

    #[test]
    fn names_with_a_prefix_an_order_and_a_number() {
        let mut d = Design::new("Rose");
        let name = |d: &Design, p: &OutputProfile| output_name(d, p, "rose");
        assert_eq!(name(&d, &OutputProfile::default()), "rose");
        assert_eq!(name(&d, &profile(NameNumber::Off)), "RF rose");
        let mut p = profile(NameNumber::After);
        p.name_prefix = "RF-a/b_".into();
        assert_eq!(name(&d, &p), "RF-a-b_rose 0012");
        p.name_number = NameNumber::Only;
        assert_eq!(name(&d, &p), "RF-a-b_0012");
        d.order = Some(emb_model::order::OrderInfo {
            number: "A-1".into(),
            ..Default::default()
        });
        p.order_in_names = true;
        assert_eq!(name(&d, &p), "A-1 RF-a-b_0012");
        // Values of a damaged settings file.
        p.number_digits = 0;
        p.next_number = u32::MAX;
        assert_eq!(name(&d, &p), "A-1 RF-a-b_4294967295");
    }

    #[test]
    fn a_number_that_is_there_is_passed() {
        let dir = std::env::temp_dir().join(format!("emb-numbers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["rose 0012.dst", "tulip 0013 worksheet.pdf", "x 00140.dst", "0016.dst"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let mut p = OutputProfile {
            name_number: NameNumber::After,
            next_number: 12,
            ..OutputProfile::default()
        };
        assert_eq!(free_number(&dir, &p, 1), 14);
        assert_eq!(free_number(&dir, &p, 5), 14, "0016.dst has no name before the number");
        p.name_number = NameNumber::Only;
        assert_eq!(free_number(&dir, &p, 1), 14, "each word is a number");
        assert_eq!(free_number(&dir, &p, 3), 17);
        p.next_number = MAX_NUMBER;
        assert_eq!(free_number(&dir, &p, 3), MAX_NUMBER);
        assert_eq!(free_number(&dir.join("none"), &profile(NameNumber::Only), 3), 12);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn output_counts_up_and_the_profile_keeps_its_number() {
        let mut h = Harness::new();
        let dir = std::env::temp_dir().join(format!("emb-count-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let st = &mut h.st;
        st.settings.output.name_number = NameNumber::Only;
        st.settings.output.next_number = 7;
        st.save_profile(" Topaz ", Some(dir.clone()));
        assert_eq!(st.settings.output_profile, "Topaz");
        for _ in 0..2 {
            st.queue_output_design(&dir, "rose", false).unwrap();
            st.wait_jobs();
        }
        for f in ["0007.png", "0008.png", "rose.embproj"] {
            assert!(dir.join(f).exists(), "{f}");
        }
        assert_eq!(st.settings.output.next_number, 9);
        assert_eq!(st.settings.output_profiles[0].profile.next_number, 9);
        // Another profile, and back.
        st.choose_profile("");
        st.settings.output = OutputProfile::default();
        assert_eq!(st.choose_profile("Topaz"), Some(dir.clone()));
        assert_eq!(st.settings.output.next_number, 9);
        // Output Now goes to the folder of the profile. The design keeps its
        // own file, and its changes go there too.
        let home = dir.join("home");
        std::fs::create_dir_all(&home).unwrap();
        assert!(st.save_to(&home.join("rose.embproj")));
        st.doc.edit("Notes", |d| d.notes = "new".into());
        st.output_now();
        assert_eq!(st.file_path, Some(home.join("rose.embproj")));
        assert!(!st.doc.is_modified());
        for d in [&dir, &home] {
            let saved = emb_model::project::load(&d.join("rose.embproj")).unwrap();
            assert_eq!(saved.notes, "new", "{}", d.display());
        }
        assert!(st.output.is_none(), "{:?}", st.notice);
        st.wait_jobs();
        assert!(dir.join("0009.png").exists());
        st.delete_profile("Topaz");
        assert!(st.settings.output_profiles.is_empty() && st.settings.output_profile.is_empty());
        // A folder that is gone: the window.
        std::fs::remove_dir_all(&dir).ok();
        st.output_now();
        assert!(st.output.is_some());
    }
}
