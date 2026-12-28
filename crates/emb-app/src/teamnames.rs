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

/// The machine files of a design (the extension and the bytes of each), and
/// what they do not have.
#[derive(Debug, Default)]
pub(crate) struct MachineFiles {
    pub files: Vec<(String, Vec<u8>)>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct TeamNamesWindow {
    pub open: bool,
    /// Text to import.
    pub paste: String,
    /// The first line of an import is a header.
    pub header: bool,
    /// The name for Save Team, and the team that Save Team replaces when the
    /// user chooses it again (P32, ADR 0345).
    pub team_name: String,
    pub replace_team: Option<String>,
    /// The team that goes when the user chooses Delete again.
    pub delete_team: Option<PathBuf>,
    /// The list and the design of the last look at its letters, and what it
    /// found ([`AppState::team_letters_note`]).
    pub letters: Option<(u64, TeamNames, Option<String>)>,
    /// The library of teams, read when its part of the window is open.
    pub teams: Option<std::sync::Arc<Vec<(PathBuf, crate::teams::Team)>>>,
}

/// The most characters of one part of a file name.
const MAX_PART: usize = 60;
/// And in bytes: many systems count them, and a name with a prefix, an order
/// and a number has at most 255.
const MAX_PART_BYTES: usize = 120;
/// Names that Windows keeps for devices.
const RESERVED: [&str; 30] = [
    "con", "prn", "aux", "nul", "conin$", "conout$", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9", "com¹", "com²", "com³", "lpt¹",
    "lpt²", "lpt³",
];

/// A file name part from a name: no characters that file systems refuse, no
/// name of a device, no dot at an end, and not too long.
pub(crate) fn file_part(s: &str) -> String {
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
    let ends = |t: &str| t.trim_matches(|c: char| c == '.' || c.is_whitespace()).to_string();
    let mut bytes = 0;
    let short = |c: &char| {
        bytes += c.len_utf8();
        bytes <= MAX_PART_BYTES
    };
    let t = ends(&ends(&t).chars().take(MAX_PART).take_while(short).collect::<String>());
    let device = t.split('.').next().unwrap_or("").trim().to_lowercase();
    if t.is_empty() {
        "name".into()
    } else if RESERVED.contains(&device.as_str()) {
        format!("_{t}")
    } else {
        t
    }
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
    pub(crate) fn set_team_names(&mut self, tn: TeamNames, key: Option<&str>) {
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
            file_only: false,
        });
        tn.fit_rows();
        self.set_team_names(tn, None);
    }

    fn fonts_fn(&mut self) -> impl FnMut(&emb_model::FontRef) -> Option<emb_letter::AnyFont> + '_ {
        |r| self.fonts.get(r)
    }

    /// The machine files of the design `d` in the formats of the output profile
    /// (or the format of its machine): the extension and the bytes of each, and
    /// what the user must know of them.
    pub(crate) fn machine_files_of(
        &self,
        d: &emb_model::Design,
        name: &str,
        cache: &mut emb_stitch::StitchCache,
    ) -> Result<MachineFiles, String> {
        let opts = d
            .machine
            .as_deref()
            .and_then(|m| self.machines.get(m))
            .map(emb_stitch::PlanOptions::for_machine)
            .unwrap_or_default()
            .with_hoop(d, &self.hoops);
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
        let date = crate::output::local_stamp();
        let machine = self.machine_for_files(d.machine.as_deref());
        let plan = emb_stitch::build_plan(d, &opts, cache);
        let needles = self.catalogs().needle_plan(d, &plan.stitches);
        let mut notes = crate::export::format_notes(d, &self.machines, &formats, &self.settings.quiet_checks);
        if let (Some(m), HoopSelection::Preset { id }) = (&machine, &d.hoop.selection)
            && (self.hoops.get(id)).is_some_and(|h| m.knife_out(&plan.stitches, h).is_some())
        {
            notes.push(crate::export::knife_out());
        }
        let files = formats
            .into_iter()
            .map(|ext| {
                let bytes = emb_formats::write_machine_with(
                    &ext,
                    &plan.stitches,
                    name,
                    &date,
                    machine.as_ref(),
                    needles.as_ref(),
                )
                .ok_or_else(|| crate::export::not_written(&ext, &plan.stitches, machine.as_ref()))?;
                Ok((ext, bytes))
            })
            .collect::<Result<_, String>>()?;
        Ok(MachineFiles { files, notes })
    }

    /// Shows the notes on machine files, each one time. In a locked kiosk, they
    /// show when it is open again: they are for the shop.
    pub(crate) fn show_file_notes(&mut self, notes: impl IntoIterator<Item = String>) {
        let title = tr("Notes on the files");
        for note in notes {
            match &mut self.notice {
                Some(n) if n.title == title => {
                    if !n.lines.contains(&note) {
                        n.lines.push(note);
                    }
                }
                n => {
                    *n = Some(crate::file::Notice {
                        title: title.into(),
                        lines: vec![note],
                    })
                }
            }
        }
    }

    /// The letters of the list that the fonts of its columns do not have, and
    /// the values that are too long for a monogram: no letter goes away with no
    /// word (P32).
    pub fn team_letters_note(&mut self) -> Option<String> {
        let tn = self.doc.design().team_names.clone()?;
        let state = self.doc.state_id();
        if let Some((s, of, note)) = &self.team_window.letters
            && *s == state
            && *of == tn
        {
            return note.clone();
        }
        let mut notes: Vec<String> = Vec::new();
        for (i, c) in tn.columns.iter().enumerate().filter(|(_, c)| !c.file_only) {
            let d = self.doc.design();
            let Some(o) = d.object(c.object) else { continue };
            let ObjectKind::Lettering(l) = &o.kind else { continue };
            let font = l.font.clone();
            let style = (d.monograms.iter())
                .find(|m| Some(m.group) == o.group)
                .map(|m| m.spec.style);
            let values = || tn.rows.iter().filter_map(|r| r.values.get(i));
            if let Some(style) = style {
                let most = emb_letter::monogram::most_letters(style);
                let long: Vec<&str> = values()
                    .filter(|v| !emb_letter::monogram::left_out(v, style).is_empty())
                    .map(String::as_str)
                    .take(6)
                    .collect();
                if !long.is_empty() {
                    notes.push(crate::i18n::fill(
                        "{}: the monogram is made for up to {} letters. Longer: {}",
                        &[&c.title, &most, &long.join(", ")],
                    ));
                }
            }
            let Some(font) = self.fonts.get(&font) else { continue };
            // The layout says which characters have no letter.
            let mut all: Vec<char> = values().flat_map(|v| v.chars()).collect();
            all.sort_unstable();
            all.dedup();
            let text: String = all.into_iter().collect();
            let mut l = emb_model::Lettering::new(&text, font.source().font_ref(), 10.0, emb_geom::Point::ZERO);
            emb_letter::relayout(&mut l, font.source());
            notes.extend(l.missing_warning());
        }
        let note = (!notes.is_empty()).then(|| notes.join("\n"));
        self.team_window.letters = Some((state, tn, note.clone()));
        note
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
        emb_geom::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let base = file_part(&d.name);
        // All files or none, and no file that is not from the names of this
        // design is written over (P32, ADR 0345).
        let claim = self.output_claim(folder, &base, "team names".into());
        let mut made: crate::output_files::Made = Vec::new();
        let mut notes: Vec<String> = Vec::new();
        let mut used = std::collections::HashSet::new();
        // One cache for all the names: the other objects are the same.
        let mut cache = emb_stitch::StitchCache::default();
        for row in &tn.rows {
            let rd = emb_letter::teamnames::row_design(&d, &tn, row, &mut self.fonts_fn())?;
            let label = file_part(&tn.file_label(row));
            let mut name = format!("{base} - {label}");
            let mut n = 2;
            while !used.insert(name.to_lowercase()) {
                name = format!("{base} - {label} ({n})");
                n += 1;
            }
            let of_row = self.machine_files_of(&rd, &name, &mut cache)?;
            notes.extend(of_row.notes);
            for (ext, bytes) in of_row.files {
                made.push((folder.join(format!("{name}.{ext}")), Some(bytes)));
            }
        }
        let written = crate::output_files::put_files(made, &claim).map_err(|e| e.text())?;
        self.files_written(&written);
        // What the files do not have, as for each other output.
        self.show_file_notes(notes);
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
        // warns of stitches outside it), and those that do not fit go on in
        // the next hooping (P32, ADR 0345). A hoop with more positions and an
        // open field have one layout, only limited in its width.
        let hoop = match &d.hoop.selection {
            HoopSelection::Preset { id } => self.hoops.get(id).cloned(),
            HoopSelection::OpenField => None,
        };
        let margin = self.margin_mm;
        let one = hoop.clone().filter(|h| h.positions.is_empty());
        let hooping = |center| emb_model::hooping::Hooping {
            center,
            turned: (d.hoop.angle_deg.rem_euclid(180.0) - 90.0).abs() < 1.0,
            position: None,
        };
        let (mut all, middles) = match &one {
            Some(h) => {
                let field = hooping(emb_geom::Point::ZERO).field(h, margin);
                let page = emb_letter::teamnames::Page {
                    width_mm: field.width(),
                    height_mm: field.height(),
                    // The hoops lie next to each other on the canvas.
                    step_mm: h.width_mm.max(h.height_mm) + 40.0,
                };
                emb_letter::teamnames::layout_pages(&d, &tn, &mut self.fonts_fn(), page, LAYOUT_GAP_MM)?
            }
            None => {
                let width = hoop.as_ref().map_or(200.0, |h| h.width_mm) - 2.0 * margin;
                let all = emb_letter::teamnames::layout_design(&d, &tn, &mut self.fonts_fn(), width, LAYOUT_GAP_MM)?;
                (all, Vec::new())
            }
        };
        all.name = crate::i18n::fill("{} (all names)", &[&d.name]);
        all.hooping = None;
        if let (Some(h), true) = (&one, middles.len() > 1) {
            let far = 100_000.0;
            all.hooping = Some(emb_model::hooping::HoopingLayout {
                hoop: h.id.clone(),
                splits: middles
                    .windows(2)
                    .map(|w| {
                        let x = (w[0].x + w[1].x) / 2.0;
                        vec![
                            emb_geom::Point::new(x, w[0].y - far),
                            emb_geom::Point::new(x, w[0].y + far),
                        ]
                    })
                    .collect(),
                hoopings: middles.iter().map(|m| hooping(*m)).collect(),
                overlap_mm: 0.0,
                join_mm: 0.0,
                margin_mm: margin,
                // Each hooping is a piece of fabric of its own: no marks.
                marks: false,
            });
        }
        // A name that is larger than the hoop does not fit in any hooping.
        let large = one.as_ref().is_some_and(|h| {
            middles.iter().any(|m| {
                let field = hooping(*m).field(h, margin).expand(1e-6);
                (all.objects().iter().filter_map(|o| o.control_bbox()))
                    .filter(|b| (b.center().x - m.x).abs() < h.width_mm.max(h.height_mm) / 2.0)
                    .any(|b| !field.contains(b.min) || !field.contains(b.max))
            })
        });
        self.start_design(all);
        self.message = if large {
            tr("A name is larger than the hoop. Set Fit to width for its column, or choose a larger hoop.").into()
        } else if middles.len() > 1 {
            crate::i18n::fill(
                "{} names in {} hoopings. Output Hoopings makes a file for each hooping.",
                &[&tn.total(), &middles.len()],
            )
        } else {
            crate::i18n::fill(
                "{} names in one design. Check that they fit the hoop.",
                &[&(tn.total())],
            )
        };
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

/// What the user chose in the library of teams.
enum TeamAct {
    Open(PathBuf),
    Save,
    Delete(PathBuf),
}

/// The library of teams (P32, ADR 0345), folded.
fn teams_ui(ui: &mut egui::Ui, w: &mut TeamNamesWindow) -> Option<TeamAct> {
    let mut act = None;
    let part = crate::kit::folded(ui, tr("My teams")).show(ui, |ui| {
        let teams = w
            .teams
            .get_or_insert_with(|| {
                let dir = crate::teams::teams_dir();
                std::sync::Arc::new(dir.map(|d| crate::teams::teams_in(&d)).unwrap_or_default())
            })
            .clone();
        if teams.is_empty() {
            ui.weak(tr(
                "Save the list as a team to use it in other designs. It stays on this computer.",
            ));
        }
        egui::ScrollArea::vertical()
            .id_salt("teams")
            .max_height(140.0)
            .show(ui, |ui| {
                for (path, t) in teams.iter() {
                    ui.horizontal(|ui| {
                        ui.label(&t.name);
                        ui.weak(crate::i18n::fill("{} names", &[&t.rows.len()]));
                        if ui
                            .small_button(tr("Use"))
                            .on_hover_text(tr("The names of this team replace the list of the design."))
                            .clicked()
                        {
                            act = Some(TeamAct::Open(path.clone()));
                        }
                        let sure = w.delete_team.as_ref() == Some(path);
                        let text = if sure { tr("Delete it now") } else { tr("Delete…") };
                        if ui.small_button(text).clicked() {
                            act = sure.then(|| TeamAct::Delete(path.clone()));
                            w.delete_team = (!sure).then(|| path.clone());
                        }
                    });
                }
            });
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut w.team_name)
                    .hint_text(tr("Name of the team"))
                    .desired_width(160.0),
            );
            if ui.button(tr("Save Team")).clicked() {
                act = Some(TeamAct::Save);
            }
        });
    });
    crate::kit::tell_open(ui, &part.header_response);
    act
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
    let mut team_act = None;
    let letters_note = st.team_letters_note();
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
                if c.file_only {
                    ui.weak(tr("only in the file name"));
                    if ui.small_button(tr("Remove")).clicked() {
                        remove = Some(i);
                    }
                    return;
                }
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
        if ui
            .button(tr("Add a column for the file name"))
            .on_hover_text(tr(
                "Its values are not sewn. They go in the name of the file of each row, for example the number of an order.",
            ))
            .clicked()
        {
            tn.columns.push(TeamColumn::for_file(tr("Order")));
            tn.fit_rows();
        }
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
        team_act = teams_ui(ui, &mut w);
        ui.separator();
        if let Some(note) = &letters_note {
            ui.colored_label(ui.visuals().warn_fg_color, note);
        }
        ui.horizontal(|ui| {
            let ready = !tn.rows.is_empty() && !tn.columns.is_empty();
            save_each = ui
                .add_enabled(ready, egui::Button::new(tr("Save each name…")))
                .on_hover_text(tr("One machine file for each name, in a folder, in one step."))
                .clicked();
            layout = ui
                .add_enabled(ready, egui::Button::new(tr("All in one design")))
                .on_hover_text(tr(
                    "All names in one design (a new tab), color by color. Names that do not fit in the hoop go on in the next hooping.",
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
    if let Some(act) = team_act {
        let said = match act {
            TeamAct::Save => crate::teams::teams_dir()
                .ok_or_else(|| tr("No folder for the teams.").to_string())
                .and_then(|d| {
                    let name = st.team_window.team_name.clone();
                    st.save_team(&d, &name)
                })
                .map(|p| crate::i18n::fill("Saved {}", &[&p.display()])),
            TeamAct::Open(p) => st
                .open_team(&p)
                .map(|n| crate::i18n::fill("{} names of the team are in the list.", &[&n])),
            TeamAct::Delete(p) => {
                st.team_window.teams = None;
                emb_geom::fs::remove_file(&p)
                    .map(|()| crate::i18n::fill("Deleted {}", &[&p.display()]))
                    .map_err(|e| format!("{}: {e}", p.display()))
            }
        };
        st.message = said.unwrap_or_else(|e| e);
    }
    if add_col && let Some(id) = selected_lettering {
        st.team_add_column(id);
    }
    if import_file {
        let dialog = crate::dialog::FileDialog::new()
            .set_title(tr("Import names"))
            .add_filter(tr("Name lists"), &["csv", "txt", "tsv"])
            .set_directory(st.dialog_dir());
        crate::dialog::open_then(dialog, st, |st, p| match emb_geom::fs::read(&p).map(|b| text_of(&b)) {
            Ok(text) => {
                let mut tn = st.doc.design().team_names.clone().unwrap_or_default();
                let n = tn.import_text(&text, st.team_window.header);
                st.set_team_names(tn, None);
                st.message = crate::i18n::fill("{} names added from {}", &[&n, &(p.display())]);
            }
            Err(e) => st.message = format!("{}: {e}", p.display()),
        });
    }
    if let Some(i) = show
        && let Err(e) = st.team_show_row(i)
    {
        st.message = e;
    }
    if save_each
        && let Some(folder) = crate::dialog::folder_to_write(
            crate::dialog::FileDialog::new()
                .set_title(tr("Save each name: folder"))
                .set_directory(st.dialog_dir()),
        )
    {
        st.message = match st.team_save_each(&folder) {
            Ok(files) => {
                let said = crate::i18n::fill("Saved {} files in {}", &[&files.len(), &folder.display()]);
                match st.team_letters_note() {
                    Some(note) => format!("{said}\n{note}"),
                    None => said,
                }
            }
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

    /// The window says which letters of a list do not sew (P32).
    #[test]
    fn the_letters_that_do_not_sew_are_said() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        team(&mut st);
        assert_eq!(st.team_letters_note(), None);
        let mut tn = st.doc.design().team_names.clone().unwrap();
        tn.rows[3].values[0] = "נועה".into();
        st.set_team_names(tn, None);
        assert!(
            st.team_letters_note()
                .is_some_and(|n| n.contains('נ') && n.contains('ה'))
        );
        // A column of a monogram takes up to three letters.
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        let spec = emb_model::MonogramSpec::new(FontRef::embroidery("Block Sans", ""));
        let font = st.fonts.get(&spec.font).unwrap();
        let m = emb_letter::monogram::build("ABC", &spec, font.source(), Point::ZERO).unwrap();
        st.doc.edit("Monogram", |d| {
            crate::monogram::add_monogram(d, "ABC", &spec, m, Point::ZERO, None, font.source());
        });
        let letters = (st.doc.design().objects().iter())
            .find(|o| matches!(o.kind, ObjectKind::Lettering(_)))
            .unwrap()
            .id;
        st.selection.set(letters);
        st.open_team_names();
        let mut tn = st.doc.design().team_names.clone().unwrap();
        tn.import_text("AMK\nAnna", false);
        st.set_team_names(tn, None);
        let note = st.team_letters_note().unwrap();
        assert!(note.contains("Anna") && !note.contains("AMK"), "{note}");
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

    /// The names of files are safe on each system, and Save each name writes
    /// over no file of another design (P32, ADR 0345).
    #[test]
    fn the_files_of_names_are_safe() {
        assert_eq!(file_part("a/b\\c:d*e?\u{7}.."), "a_b_c_d_e__");
        for n in ["CON", "com1", "Lpt9.txt", "nul"] {
            assert_eq!(file_part(n), format!("_{n}"));
        }
        assert_eq!(file_part("..."), "name");
        assert_eq!(file_part(&"ä".repeat(300)).chars().count(), 60);
        // Some systems count bytes, and Windows keeps "COM¹" too.
        assert_eq!(file_part(&"山".repeat(300)).len(), 120);
        for n in ["COM¹", "com²", "LPT³.x"] {
            assert_eq!(file_part(n), format!("_{n}"));
        }
        assert_eq!(file_part("Ann O'Neil"), "Ann O_Neil");
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        team(&mut st);
        let mut tn = st.doc.design().team_names.clone().unwrap();
        tn.rows.truncate(3);
        tn.columns.push(TeamColumn::for_file("Order"));
        for (r, v) in tn.rows.iter_mut().zip([["Ann", "../7"], ["ann", "../7"], ["Bo", ""]]) {
            r.values = v.map(String::from).to_vec();
        }
        st.set_team_names(tn, None);
        let dir = std::env::temp_dir().join(format!("emb-team-safe-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let files = st.team_save_each(&dir).unwrap();
        let name = |i: usize| files[i].file_stem().unwrap().to_string_lossy().into_owned();
        assert!(name(0).ends_with(" - Ann - .._7"), "{}", name(0));
        assert!(name(1).ends_with(" - ann - .._7 (2)"), "{}", name(1));
        assert!(name(2).ends_with(" - Bo"), "{}", name(2));
        assert!(files.iter().all(|f| f.parent() == Some(dir.as_path())));
        // Again: the same files. After another program changed one: none.
        assert_eq!(st.team_save_each(&dir).unwrap(), files);
        std::fs::write(&files[2], b"a file of the user").unwrap();
        let before = std::fs::metadata(&files[0]).unwrap().modified().unwrap();
        assert!(st.team_save_each(&dir).is_err());
        assert_eq!(std::fs::read(&files[2]).unwrap(), b"a file of the user");
        assert_eq!(std::fs::metadata(&files[0]).unwrap().modified().unwrap(), before);
        std::fs::remove_dir_all(dir).ok();
    }

    /// Forty names go in as many hoopings as they need, and each hooping has
    /// whole names (P32, ADR 0345).
    #[test]
    fn forty_names_fill_the_hoopings() {
        for turned in [false, true] {
            let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
            st.start_on_machine("husqvarna_topaz20", None);
            team(&mut st);
            let mut tn = st.doc.design().team_names.clone().unwrap();
            let more: Vec<String> = (21..=40).map(|i| format!("Player {i}")).collect();
            tn.import_text(&more.join("\n"), false);
            st.set_team_names(tn, None);
            if turned {
                st.doc.edit("turn", |d| d.hoop.angle_deg = 90.0);
            }
            st.team_layout().unwrap();
            let d = st.doc.design();
            assert_eq!(d.objects().len(), 40);
            let n = d.hooping.as_ref().map_or(1, |l| l.hoopings.len());
            assert!(n > 1, "{}", st.message);
            let outs = d.hoopings_of(&st.hoops).unwrap();
            assert_eq!(outs.len(), n);
            let names: Vec<usize> = outs.iter().map(|o| o.design.objects().len()).collect();
            assert_eq!(names.iter().sum::<usize>(), 40, "{names:?}");
            assert!(names.iter().all(|x| *x > 0));
            assert!(outs.iter().all(|o| o.warnings.is_empty()), "{:?}", outs[0].warnings);
            assert!(st.message.contains(&n.to_string()), "{}", st.message);
            // Output, a batch, a USB stick and an email have a file for each
            // hooping (the review of P32).
            let dir = std::env::temp_dir().join(format!("emb-team-out-{}-{turned}", std::process::id()));
            std::fs::remove_dir_all(&dir).ok();
            let machine = |names: Vec<String>| {
                let ends = |f: &String| f.ends_with(".vp3") && (1..=n).any(|k| f.ends_with(&format!("_{k}.vp3")));
                names.iter().filter(|f| ends(f)).count()
            };
            let in_dir = |d: &Path| {
                (std::fs::read_dir(d).unwrap().flatten())
                    .map(|f| f.file_name().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
            };
            let mut s = st.settings.clone();
            s.output.worksheet = true;
            st.settings = s;
            let sent = st.design_send_files().unwrap();
            assert_eq!(sent.len(), n);
            assert_eq!(machine(st.email_files().unwrap().into_iter().map(|f| f.0).collect()), n);
            let project = dir.join("in/names.embproj");
            std::fs::create_dir_all(dir.join("in")).unwrap();
            assert!(st.save_to(&project));
            let (lines, _) = crate::output::batch_files(
                &[project],
                &dir.join("batch"),
                &st.settings.output,
                st.catalogs(),
                None,
                &Default::default(),
            );
            assert!(lines[0].is_ok(), "{lines:?}");
            let files = in_dir(&dir.join("batch"));
            assert_eq!(machine(files.clone()), n, "{files:?}");
            assert!(files.iter().any(|f| f.ends_with("worksheet.pdf")), "{files:?}");
            std::fs::remove_dir_all(dir).ok();
        }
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
        // margin, in each hooping.
        let d = st.doc.design();
        let hoop = match &d.hoop.selection {
            HoopSelection::Preset { id } => st.hoops.get(id).map(|h| h.width_mm),
            HoopSelection::OpenField => None,
        }
        .unwrap_or(200.0);
        let outs = d.hoopings_of(&st.hoops).unwrap();
        let designs: Vec<_> = if outs.is_empty() {
            vec![d.clone()]
        } else {
            outs.into_iter().map(|o| o.design).collect()
        };
        for d in designs {
            let width = d.extents().unwrap().width();
            assert!(width <= hoop - 2.0 * st.margin_mm + 1e-6, "{width} mm in {hoop} mm");
        }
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
