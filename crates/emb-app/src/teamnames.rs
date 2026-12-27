//! The Team names window (P4 Milestone 6, ADR 0020): the columns (lettering
//! objects of the design), the list of names with quantities, a pasted or
//! CSV import, and the output: one machine file for each name (one step),
//! or all names in one design in a new tab.

use crate::workspace::Length;
use std::path::{Path, PathBuf};

use eframe::egui;
use emb_model::{HoopSelection, MergeKey, ObjectKind, TeamColumn, TeamNames, TeamRow};

use crate::a11y::Named;
use crate::app::AppState;
use crate::i18n::tr;

/// Space between the names in the all-in-one design, in mm.
const LAYOUT_GAP_MM: f64 = 10.0;

#[derive(Debug, Clone, Default)]
pub struct TeamNamesWindow {
    pub open: bool,
    /// Text to import.
    pub paste: String,
    /// The first line of an import is a header.
    pub header: bool,
}

/// A file name part from a name: no characters that file systems refuse.
fn file_part(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let t = t.trim().to_string();
    if t.is_empty() { "name".into() } else { t }
}

/// The characters 0x80 to 0x9F of Windows-1252; the others are Latin-1.
const WINDOWS_1252: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";

/// The text of a file of a spreadsheet: UTF-8, or the letters of Windows
/// (Western Europe) if it is not.
fn text_of(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes
            .iter()
            .map(|&b| match b {
                0x80..=0x9f => WINDOWS_1252.chars().nth(usize::from(b - 0x80)).unwrap_or(' '),
                b => char::from(b),
            })
            .collect(),
    }
}

impl AppState {
    pub fn open_team_names(&mut self) {
        self.fonts.start_scan();
        self.team_window.open = true;
        if self.doc.design().team_names.is_none()
            && let Some(id) = self.selection.single()
            && matches!(
                self.doc.design().object(id).map(|o| &o.kind),
                Some(ObjectKind::Lettering(_))
            )
        {
            self.team_add_column(id);
        }
    }

    /// Changes the team names of the design (merged while `key` is the same).
    fn set_team_names(&mut self, tn: TeamNames, key: Option<&str>) {
        match key {
            Some(k) => self
                .doc
                .edit_merged(tr("Change team names"), MergeKey::new(format!("team-{k}")), |d| {
                    d.team_names = Some(tn)
                }),
            None => self.doc.edit(tr("Change team names"), |d| d.team_names = Some(tn)),
        }
    }

    /// Makes lettering object `id` a column of the team names.
    pub fn team_add_column(&mut self, id: emb_model::ObjectId) {
        let mut tn = self.doc.design().team_names.clone().unwrap_or_default();
        if tn.columns.iter().any(|c| c.object == id) {
            return;
        }
        // The titles are in the language of the program: they are text of
        // the user (the window edits them), so a saved design keeps them.
        // "Number" is a count in other windows, so the key is "Player
        // number".
        let title = if tn.columns.is_empty() {
            tr("Name")
        } else {
            tr("Player number")
        };
        tn.columns.push(TeamColumn {
            object: id,
            title: title.into(),
            max_width_mm: None,
            shown_height_mm: None,
        });
        tn.fit_rows();
        self.set_team_names(tn, None);
    }

    fn fonts_fn(&mut self) -> impl FnMut(&emb_model::FontRef) -> Option<emb_letter::AnyFont> + '_ {
        |r| self.fonts.get(r)
    }

    /// Writes a machine file for each name (each row, once) to `folder`, in
    /// the formats of the output profile (or the machine format). Returns
    /// the files.
    pub fn team_save_each(&mut self, folder: &Path) -> Result<Vec<PathBuf>, String> {
        let d = self.doc.design().clone();
        let tn = d
            .team_names
            .clone()
            .filter(|t| !t.rows.is_empty())
            .ok_or(tr("The list has no names."))?;
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let opts = d
            .machine
            .as_deref()
            .and_then(|m| self.machines.get(m))
            .map(emb_stitch::PlanOptions::for_machine)
            .unwrap_or_default()
            .with_hoop(&d, &self.hoops);
        let mut formats: Vec<String> = self
            .settings
            .output
            .formats
            .iter()
            .filter(|e| emb_formats::WRITE_EXTENSIONS.contains(&e.as_str()))
            .cloned()
            .collect();
        if formats.is_empty() {
            let def = d
                .machine
                .as_deref()
                .and_then(|m| self.machines.get(m))
                .map(|m| m.default_format.clone())
                .unwrap_or_else(|| "dst".into());
            formats.push(def);
        }
        let base = file_part(&d.name);
        let date = crate::output::local_stamp();
        let machine = self.machine_for_files(d.machine.as_deref());
        let mut written: Vec<PathBuf> = Vec::new();
        let mut knife: Option<String> = None;
        let mut used = std::collections::HashSet::new();
        // One cache for all the names: the other objects are the same.
        let mut cache = emb_stitch::StitchCache::default();
        for row in &tn.rows {
            let rd = emb_letter::teamnames::row_design(&d, &tn, row, &mut self.fonts_fn())?;
            let plan = emb_stitch::build_plan(&rd, &opts, &mut cache);
            let mut name = format!("{base} - {}", file_part(row.label()));
            let mut n = 2;
            while !used.insert(name.to_lowercase()) {
                name = format!("{base} - {} ({n})", file_part(row.label()));
                n += 1;
            }
            let needles = self.catalogs().needle_plan(&rd, &plan.stitches);
            if let (Some(m), HoopSelection::Preset { id }) = (&machine, &rd.hoop.selection)
                && self
                    .hoops
                    .get(id)
                    .is_some_and(|h| m.knife_out(&plan.stitches, h).is_some())
            {
                knife = Some(crate::export::knife_out());
            }
            for ext in &formats {
                let bytes = emb_formats::write_machine_with(
                    ext,
                    &plan.stitches,
                    &name,
                    &date,
                    machine.as_ref(),
                    needles.as_ref(),
                )
                .ok_or_else(|| crate::export::not_written(ext, &plan.stitches, machine.as_ref()))?;
                let path = folder.join(format!("{name}.{ext}"));
                std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
                written.push(path);
            }
        }
        // What the files do not have, as for each other output.
        let mut notes = crate::export::format_notes(&d, &self.machines, &formats, &self.settings.quiet_checks);
        notes.extend(knife);
        if !notes.is_empty() {
            self.notice = Some(crate::file::Notice {
                title: "Notes on the files".into(),
                lines: notes,
            });
        }
        Ok(written)
    }

    /// All names in one design, in a new tab.
    pub fn team_layout(&mut self) -> Result<(), String> {
        let d = self.doc.design().clone();
        let tn = d
            .team_names
            .clone()
            .filter(|t| !t.rows.is_empty())
            .ok_or(tr("The list has no names."))?;
        // The names go inside the safety margin of the hoop (Design Info
        // warns of stitches outside it).
        let width = match &d.hoop.selection {
            HoopSelection::Preset { id } => self.hoops.get(id).map_or(200.0, |h| h.width_mm),
            HoopSelection::OpenField => 200.0,
        } - 2.0 * self.margin_mm;
        let mut all = emb_letter::teamnames::layout_design(&d, &tn, &mut self.fonts_fn(), width, LAYOUT_GAP_MM)?;
        all.name = crate::i18n::fill("{} (all names)", &[&d.name]);
        self.start_design(all);
        self.message = crate::i18n::fill(
            "{} names in one design. Check that they fit the hoop.",
            &[&(tn.total())],
        );
        Ok(())
    }

    /// Shows a row in the design: the column objects get its values.
    pub fn team_show_row(&mut self, i: usize) -> Result<(), String> {
        let d = self.doc.design().clone();
        let tn = d.team_names.clone().ok_or(tr("No team names."))?;
        let row = tn.rows.get(i).ok_or(tr("No such row."))?.clone();
        // Show every column, also an empty one, so that the objects stay.
        let filled = TeamRow {
            values: row
                .values
                .iter()
                .zip(&tn.columns)
                .map(|(v, c)| {
                    if v.trim().is_empty() {
                        c.title.clone()
                    } else {
                        v.clone()
                    }
                })
                .collect(),
            quantity: 1,
        };
        let rd = emb_letter::teamnames::row_design(&d, &tn, &filled, &mut self.fonts_fn())?;
        self.doc.edit(tr("Show name"), |dd| {
            let mut tn = tn;
            for c in &mut tn.columns {
                if let (Some(o), Some(n)) = (rd.object(c.object), dd.object_mut(c.object)) {
                    // The text of a long name is smaller: the other names
                    // start from the height of before.
                    if let (ObjectKind::Lettering(old), ObjectKind::Lettering(new)) = (&n.kind, &o.kind) {
                        let full = c.full_height(old.height_mm);
                        c.shown_height_mm = (new.height_mm < full).then_some((full, new.height_mm));
                    }
                    n.kind = o.kind.clone();
                }
            }
            dd.team_names = Some(tn);
        });
        Ok(())
    }
}

/// The Team names window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.team_window.open {
        return;
    }
    let mut open = true;
    let mut tn = st.doc.design().team_names.clone().unwrap_or_default();
    let before = tn.clone();
    let (mut save_each, mut layout, mut show, mut add_col, mut import_file) = (false, false, None, false, false);
    let mut w = st.team_window.clone();
    let selected_lettering = st.selection.single().filter(|id| {
        matches!(
            st.doc.design().object(*id).map(|o| &o.kind),
            Some(ObjectKind::Lettering(_))
        ) && !tn.columns.iter().any(|c| c.object == *id)
    });
    crate::dock::docked(
        crate::kit::Window::new(tr("Team Names")).id(egui::Id::new("Team Names")),
        ctx,
        egui::Id::new("Team Names"),
        st.canvas_rect,
    )
    .open(&mut open)
    .default_width(460.0)
    .show(ctx, |ui| {
        // Not "Columns": that is the word for satin columns in some
        // languages.
        ui.strong(tr("List columns"));
        if tn.columns.is_empty() {
            ui.weak(tr(
                "Select a lettering object of the design (for example the name) and add it as a column.",
            ));
        }
        let mut remove = None;
        for (i, c) in tn.columns.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut c.title).desired_width(130.0));
                let mut fit = c.max_width_mm.is_some();
                if ui
                    .checkbox(&mut fit, tr("Fit to width"))
                    .on_hover_text(tr("A longer text gets smaller, so that it is at most this wide."))
                    .changed()
                {
                    c.max_width_mm = fit.then_some(80.0);
                }
                if let Some(m) = &mut c.max_width_mm {
                    ui.add(
                        crate::workspace::drag(m)
                            .range(5.0..=400.0)
                            .clamp_existing_to_range(false)
                            .speed(0.5)
                            .length(),
                    );
                }
                if ui.small_button(tr("Remove")).clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            tn.columns.remove(i);
            for r in &mut tn.rows {
                if i < r.values.len() {
                    r.values.remove(i);
                }
            }
        }
        add_col = ui
            .add_enabled(
                selected_lettering.is_some(),
                egui::Button::new(tr("Add the selected lettering as a column")),
            )
            .clicked();
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong(tr("Names"));
            ui.weak(crate::i18n::fill(
                "{} rows, {} to sew",
                &[&(tn.rows.len()), &(tn.total())],
            ));
        });
        let ncol = tn.columns.len();
        let mut delete = None;
        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
            egui::Grid::new("team_rows").striped(true).show(ui, |ui| {
                for c in &tn.columns {
                    ui.strong(&c.title);
                }
                ui.strong(tr("Qty"));
                ui.end_row();
                for (i, r) in tn.rows.iter_mut().enumerate() {
                    r.values.resize(ncol.max(1), String::new());
                    for v in r.values.iter_mut().take(ncol.max(1)) {
                        ui.add(egui::TextEdit::singleline(v).desired_width(120.0));
                    }
                    ui.add(
                        crate::workspace::drag(&mut r.quantity)
                            .range(1..=999)
                            .clamp_existing_to_range(false),
                    );
                    if ui
                        .small_button(tr("Show"))
                        .on_hover_text(tr("Show this name in the design."))
                        .clicked()
                    {
                        show = Some(i);
                    }
                    if ui
                        .small_button(egui_phosphor::regular::X)
                        .on_hover_text(tr("Delete this row."))
                        .named(tr("Delete this row."))
                        .clicked()
                    {
                        delete = Some(i);
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(i) = delete {
            tn.rows.remove(i);
        }
        ui.horizontal(|ui| {
            if ui.button(tr("Add a row")).clicked() {
                tn.rows.push(TeamRow {
                    values: vec![String::new(); ncol.max(1)],
                    quantity: 1,
                });
            }
            import_file = ui.button(tr("Import CSV…")).clicked();
        });
        let paste = ui.collapsing(tr("Paste a list"), |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut w.paste)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .hint_text(tr("One name for each line. Columns: tab, comma or semicolon.")),
            );
            ui.horizontal(|ui| {
                ui.checkbox(&mut w.header, tr("The first line is a header"));
                if crate::kit::main_button(ui, true, tr("Add These Names")).clicked() {
                    tn.import_text(&w.paste, w.header);
                    w.paste.clear();
                }
            });
        });
        crate::kit::tell_open(ui, &paste.header_response);
        ui.separator();
        ui.horizontal(|ui| {
            let ready = !tn.rows.is_empty() && !tn.columns.is_empty();
            save_each = ui
                .add_enabled(ready, egui::Button::new(tr("Save each name…")))
                .on_hover_text(tr("One machine file for each name, in a folder, in one step."))
                .clicked();
            layout = ui
                .add_enabled(ready, egui::Button::new(tr("All in one design")))
                .on_hover_text(tr(
                    "All names in one design (a new tab), color by color, for one hooping.",
                ))
                .clicked();
        });
    });
    w.open = open;
    st.team_window = w;
    if tn != before {
        let typing = ctx.memory(|m| m.focused().is_some());
        st.set_team_names(tn, Some("list"));
        if !typing {
            st.doc.end_merge_of(&MergeKey::new("team-list"));
        }
    }
    if add_col && let Some(id) = selected_lettering {
        st.team_add_column(id);
    }
    if import_file
        && let Some(p) = rfd::FileDialog::new()
            .set_title(tr("Import names"))
            .add_filter(tr("Name lists"), &["csv", "txt", "tsv"])
            .set_directory(st.dialog_dir())
            .pick_file()
    {
        match std::fs::read(&p).map(|b| text_of(&b)) {
            Ok(text) => {
                let mut tn = st.doc.design().team_names.clone().unwrap_or_default();
                let n = tn.import_text(&text, st.team_window.header);
                st.set_team_names(tn, None);
                st.message = crate::i18n::fill("{} names added from {}", &[&n, &(p.display())]);
            }
            Err(e) => st.message = format!("{}: {e}", p.display()),
        }
    }
    if let Some(i) = show
        && let Err(e) = st.team_show_row(i)
    {
        st.message = e;
    }
    if save_each
        && let Some(folder) = rfd::FileDialog::new()
            .set_title(tr("Save each name: folder"))
            .set_directory(st.dialog_dir())
            .pick_folder()
    {
        st.message = match st.team_save_each(&folder) {
            Ok(files) => crate::i18n::fill("Saved {} files in {}", &[&files.len(), &folder.display()]),
            Err(e) => e,
        };
    }
    if layout && let Err(e) = st.team_layout() {
        st.message = e;
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Point;
    use emb_model::{FontRef, HoopCatalog, MachineCatalog};

    use super::*;
    use crate::lettering::LetteringDialog;

    fn team(st: &mut AppState) {
        st.add_lettering(LetteringDialog::new(
            Point::new(0.0, 0.0),
            "NAME",
            FontRef::embroidery("Block Sans", ""),
            12.0,
        ));
        let id = st.doc.design().objects()[0].id;
        st.selection.set(id);
        st.open_team_names();
        let mut tn = st.doc.design().team_names.clone().unwrap();
        let names: Vec<String> = (1..=20).map(|i| format!("Player {i}")).collect();
        tn.import_text(&names.join("\n"), false);
        st.set_team_names(tn, None);
    }

    #[test]
    fn twenty_names_export_in_one_step() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        team(&mut st);
        assert_eq!(st.doc.design().team_names.as_ref().unwrap().rows.len(), 20);
        let dir = std::env::temp_dir().join(format!("emb-team-{}", std::process::id()));
        let files = st.team_save_each(&dir).unwrap();
        assert_eq!(files.len(), 20, "one file for each name");
        for f in &files {
            let bytes = std::fs::read(f).unwrap();
            let ext = f.extension().unwrap().to_string_lossy().to_string();
            let s = emb_formats::read_machine(&ext, &bytes).unwrap();
            assert!(s.stitch_count() > 100, "{}", f.display());
        }
        assert!(files[0].file_name().unwrap().to_string_lossy().contains("Player 1"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn all_in_one_design_and_show() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        team(&mut st);
        st.team_show_row(2).unwrap();
        let ObjectKind::Lettering(l) = &st.doc.design().objects()[0].kind else {
            panic!()
        };
        assert_eq!(l.text, "Player 3");
        st.team_layout().unwrap();
        assert_eq!(st.tab_count(), 2);
        assert_eq!(st.doc.design().objects().len(), 20);
        assert!(st.doc.design().team_names.is_none());
        // The rows of names are not wider than the hoop in its safety
        // margin (twenty names are higher than the hoop: the program says
        // to check that they fit).
        let d = st.doc.design();
        let hoop = match &d.hoop.selection {
            HoopSelection::Preset { id } => st.hoops.get(id).map(|h| h.width_mm),
            HoopSelection::OpenField => None,
        }
        .unwrap_or(200.0);
        let width = d.extents().unwrap().width();
        assert!(width <= hoop - 2.0 * st.margin_mm + 1e-6, "{width} mm in {hoop} mm");
    }

    /// The titles of new columns are in the language of the program.
    #[test]
    fn the_column_titles_are_in_the_language_of_the_program() {
        for (lang, titles) in [
            ("en", ["Name", "Player number"]),
            ("de", ["Name", "Spielernummer"]),
            ("ja", ["名前", "背番号"]),
        ] {
            crate::i18n::set_language(lang);
            let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
            for text in ["NAME", "00"] {
                st.add_lettering(LetteringDialog::new(
                    Point::new(0.0, 0.0),
                    text,
                    FontRef::embroidery("Block Sans", ""),
                    12.0,
                ));
                let id = st.doc.design().objects().last().unwrap().id;
                st.team_add_column(id);
            }
            crate::i18n::set_language("en");
            let tn = st.doc.design().team_names.clone().unwrap();
            let now: Vec<&str> = tn.columns.iter().map(|c| c.title.as_str()).collect();
            assert_eq!(now, titles, "{lang}");
        }
    }

    #[test]
    fn the_window_draws() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        team(&mut st);
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| window(ui.ctx(), &mut st));
            out.textures_delta.clear();
        }
        assert!(st.team_window.open);
        assert_eq!(
            st.doc.design().team_names.as_ref().unwrap().rows.len(),
            20,
            "drawing changes nothing"
        );
    }

    #[test]
    fn show_of_a_long_name_does_not_shrink_the_next_names() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        team(&mut st);
        let mut tn = st.doc.design().team_names.clone().unwrap();
        tn.columns[0].max_width_mm = Some(30.0);
        tn.rows[0].values[0] = "Maximiliana Longname".into();
        tn.rows[1].values[0] = "Al".into();
        st.set_team_names(tn, None);
        st.team_show_row(0).unwrap();
        st.team_show_row(1).unwrap();
        let ObjectKind::Lettering(l) = &st.doc.design().objects()[0].kind else {
            panic!()
        };
        assert!((l.height_mm - 12.0).abs() < 1e-9, "{}", l.height_mm);
    }

    #[test]
    fn a_list_with_the_letters_of_windows_reads() {
        assert_eq!(text_of(b"M\xfcller\x80"), "Müller€");
        assert_eq!(text_of("Müller".as_bytes()), "Müller");
        assert_eq!(WINDOWS_1252.chars().count(), 32);
    }
}
