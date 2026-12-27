//! The Design Details window of the library (P28 Milestone 4, ADR 0273):
//! the customer, the order, the dates, the status and the tags of the
//! selected designs. A project file is read, changed and saved again; for
//! a machine file the details are in `details.json` of the library.

use std::path::PathBuf;

use eframe::egui;
use emb_library::{Details, DetailsStore};

use crate::app::AppState;
use crate::i18n::{fill, tr};

/// The text values of [`Details`], in the order of the window.
const FIELDS: usize = 8;

fn fields(d: &mut Details) -> [&mut String; FIELDS] {
    [
        &mut d.number,
        &mut d.customer,
        &mut d.garment,
        &mut d.due,
        &mut d.ordered,
        &mut d.contact,
        &mut d.sales_person,
        &mut d.reference,
    ]
}

/// The open window: the values that all the selected designs have, and the
/// values now. Only a value that the user changes goes to the designs.
#[derive(Debug, Clone)]
pub struct DetailsDialog {
    pub paths: Vec<PathBuf>,
    before: Details,
    pub now: Details,
    /// The designs have different values (the text fields, the status and
    /// the tags).
    mixed: [bool; FIELDS + 2],
    tags_before: String,
    pub tags: String,
}

impl DetailsDialog {
    fn new(items: &[(PathBuf, Details)]) -> DetailsDialog {
        let mut before = items.first().map(|(_, d)| d.clone()).unwrap_or_default();
        let mut mixed = [false; FIELDS + 2];
        for (_, d) in items.iter().skip(1) {
            let mut d = d.clone();
            for (k, (a, b)) in fields(&mut before).into_iter().zip(fields(&mut d)).enumerate() {
                if a != b {
                    mixed[k] = true;
                }
            }
            mixed[FIELDS] |= before.status != d.status;
            mixed[FIELDS + 1] |= before.tags != d.tags;
        }
        for (k, v) in fields(&mut before).into_iter().enumerate() {
            if mixed[k] {
                v.clear();
            }
        }
        if mixed[FIELDS] {
            before.status = None;
        }
        if mixed[FIELDS + 1] {
            before.tags.clear();
        }
        let tags = before.tags.join(", ");
        DetailsDialog {
            paths: items.iter().map(|(p, _)| p.clone()).collect(),
            now: before.clone(),
            before,
            mixed,
            tags_before: tags.clone(),
            tags,
        }
    }

    /// Puts the values that the user changed into `d`.
    fn apply(&self, d: &mut Details) {
        let (mut before, mut now) = (self.before.clone(), self.now.clone());
        for ((a, b), v) in fields(&mut before).into_iter().zip(fields(&mut now)).zip(fields(d)) {
            if a != b {
                *v = b.trim().to_string();
            }
        }
        if self.before.status != self.now.status {
            d.status = self.now.status;
        }
        if self.tags_before != self.tags {
            d.tags = emb_model::order::tags_from(&self.tags);
        }
    }

    fn changed(&self) -> bool {
        self.before != self.now || self.tags_before != self.tags
    }
}

impl AppState {
    fn details_file(&self) -> Option<PathBuf> {
        self.library.dir.as_ref().map(|d| d.join("details.json"))
    }

    /// Reads the details of the machine files (at the start). A damaged
    /// file is kept, and the library starts with no details.
    pub(crate) fn load_library_details(&mut self) {
        let Some(f) = self.details_file() else { return };
        match DetailsStore::load(&f) {
            Ok(s) => self.library.details = s,
            Err(e) => {
                let kept = crate::workspace::keep_bad_file(&f);
                let mut lines = vec![e];
                if let Some(k) = kept {
                    lines.push(fill("The file of before is kept as {}.", &[&k.display()]));
                }
                self.notice = Some(crate::file::Notice {
                    title: "Cannot read the design".into(),
                    lines,
                });
            }
        }
    }

    /// Opens the Design Details window for the selected designs.
    pub fn open_library_details(&mut self) {
        let items: Vec<(PathBuf, Details)> = self
            .library
            .index
            .entries
            .iter()
            .filter(|e| e.error.is_none() && self.library.is_selected(&e.path))
            .map(|e| (e.path.clone(), e.details.clone()))
            .collect();
        self.library.edit = (!items.is_empty()).then(|| DetailsDialog::new(&items));
    }

    /// Writes the changed details of `dlg`. Returns the files that could
    /// not be changed, each with the reason.
    pub fn save_library_details(&mut self, dlg: &DetailsDialog) -> Vec<String> {
        use emb_library::{details::in_the_file, zip};
        let mut problems = Vec::new();
        let mut store = self.library.details.clone();
        let mut done: Vec<(PathBuf, Details, Option<std::fs::Metadata>)> = Vec::new();
        for p in &dlg.paths {
            let problem = |why: &str| format!("{}: {why}", p.display());
            if !in_the_file(p) {
                let mut d = store.get(p).cloned().unwrap_or_default();
                dlg.apply(&mut d);
                store.set(p, d.clone());
                done.push((p.clone(), d, None));
                continue;
            }
            if zip::split(p).is_some() {
                problems.push(problem(tr("a project in a zip file cannot change")));
                continue;
            }
            if self.tab_of_file(p).is_some() {
                problems.push(problem(tr("the design is open; change it with Output > Order Details")));
                continue;
            }
            // The file as it is now, and not the values of the index.
            let result = emb_model::project::load(p).and_then(|mut design| {
                let mut d = Details::of(&design);
                let old = d.clone();
                dlg.apply(&mut d);
                if d != old {
                    d.apply(&mut design);
                    emb_model::project::save(&design, p)?;
                }
                Ok(d)
            });
            match result {
                Ok(d) => done.push((p.clone(), d, std::fs::metadata(p).ok())),
                Err(e) => problems.push(problem(&e.to_string())),
            }
        }
        if store != self.library.details
            && let Some(f) = self.details_file()
            && let Err(e) = store.save(&f)
        {
            problems.push(e);
            done.retain(|(p, ..)| in_the_file(p));
        } else {
            self.library.details = store;
        }
        let mut index = std::mem::take(&mut self.library.index);
        let mut places: std::collections::HashMap<PathBuf, usize> = std::collections::HashMap::new();
        for (k, e) in index.entries.iter().enumerate() {
            places.insert(e.path.clone(), k);
        }
        for (p, d, meta) in done {
            let Some(e) = places.get(&p).map(|&k| &mut index.entries[k]) else {
                continue;
            };
            e.details = d;
            if let Some(m) = meta {
                // The picture and the numbers stay: only the details are
                // new, so the next scan does not read the file again.
                e.bytes = m.len();
                e.modified = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(e.modified, |t| t.as_secs());
            }
        }
        self.set_library_index(index);
        if self.library.scan.is_some() {
            // The scan that runs has the files of before.
            self.scan_library();
        }
        problems
    }
}

/// The Design Details window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    let Some(mut dlg) = st.library.edit.clone() else {
        return;
    };
    let mut open = true;
    let (mut save, mut cancel) = (false, false);
    crate::kit::Window::new(tr("Design Details"))
        .id(egui::Id::new("Design Details"))
        .open(&mut open)
        .resizable(false)
        .show(ctx, |ui| {
            match dlg.paths.as_slice() {
                [one] => {
                    let name = one.file_name().map(|n| n.to_string_lossy().into_owned());
                    ui.weak(name.unwrap_or_default());
                }
                all => {
                    ui.weak(fill(
                        "{} designs. Only the values that you change go to them.",
                        &[&all.len()],
                    ));
                }
            }
            let mixed = dlg.mixed;
            let hint = |k: usize| if mixed[k] { tr("Different values") } else { "" };
            egui::Grid::new("library_details")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    use crate::order::{date_row, text_row};
                    let d = &mut dlg.now;
                    text_row(ui, tr("Order number"), &mut d.number, hint(0));
                    text_row(ui, tr("Customer"), &mut d.customer, hint(1));
                    text_row(ui, tr("Garment"), &mut d.garment, hint(2));
                    date_row(ui, tr("Due date"), &mut d.due);
                    date_row(ui, tr("Order date"), &mut d.ordered);
                    ui.label(tr("Status"));
                    ui.horizontal(|ui| {
                        crate::order::status_list(ui, "library_status", &mut d.status);
                        if mixed[FIELDS] {
                            ui.weak(tr("Different values"));
                        }
                    });
                    ui.end_row();
                    text_row(ui, tr("Contact"), &mut d.contact, hint(5));
                    text_row(ui, tr("Sales person"), &mut d.sales_person, hint(6));
                    text_row(ui, tr("Customer reference"), &mut d.reference, hint(7));
                    let tip = if mixed[FIELDS + 1] {
                        tr("Different values")
                    } else {
                        tr("For example club, sport")
                    };
                    text_row(ui, tr("Tags"), &mut dlg.tags, tip);
                });
            ui.weak(tr(
                "A project file keeps them in itself. For a machine file the library keeps them.",
            ));
            ui.horizontal(|ui| {
                save = crate::kit::main_button(ui, dlg.changed(), tr("Save")).clicked();
                cancel = crate::kit::button(ui, tr("Cancel")).clicked();
            });
        });
    if save {
        let problems = st.save_library_details(&dlg);
        if problems.is_empty() {
            st.message = fill("The details of {} designs are saved.", &[&dlg.paths.len()]);
        } else {
            st.notice = Some(crate::file::Notice {
                title: "Some details are not saved".into(),
                lines: problems,
            });
        }
    }
    st.library.edit = (open && !save && !cancel).then_some(dlg);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(name: &str) -> (crate::test_util::Harness, PathBuf) {
        let root = std::env::temp_dir().join(format!("emb-app-details-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut h = crate::test_util::Harness::new();
        let plan = h.st.plan_view().plan.stitches.clone();
        std::fs::write(root.join("b.dst"), emb_formats::dst::write(&plan, "b")).unwrap();
        let mut d = h.st.doc.design().clone();
        d.name = "Rose".into();
        d.order = Some(emb_model::order::OrderInfo {
            customer: "Riverside".into(),
            quantity: 24,
            ..Default::default()
        });
        emb_model::project::save(&d, &root.join("a.embproj")).unwrap();
        h.st.start_library(Some(root.join(".lib")));
        h.st.settings.library_folders = vec![root.clone()];
        scan(&mut h.st);
        (h, root)
    }

    fn scan(st: &mut AppState) {
        st.scan_library();
        while st.poll_library() {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        st.refresh_library();
    }

    #[test]
    fn details_of_a_project_and_a_machine_file() {
        let (mut h, root) = library("two");
        let (a, b) = (root.join("a.embproj"), root.join("b.dst"));
        h.st.library.selected = vec![a.clone(), b.clone()];
        h.st.open_library_details();
        let mut dlg = h.st.library.edit.clone().unwrap();
        assert!(dlg.mixed[1] && dlg.now.customer.is_empty() && !dlg.changed());
        dlg.now.number = " A-7 ".into();
        dlg.now.status = Some(emb_model::order::DesignStatus::Approved);
        dlg.tags = "club, sport".into();
        assert!(h.st.save_library_details(&dlg).is_empty());
        let d = emb_model::project::load(&a).unwrap();
        let o = d.order.as_ref().unwrap();
        assert_eq!(
            (o.number.as_str(), o.customer.as_str(), o.quantity),
            ("A-7", "Riverside", 24),
            "the other values stay"
        );
        assert_eq!(d.tags, ["club", "sport"]);
        h.st.set_library_search("order:a-7 tag:club status:approved");
        assert_eq!(h.st.library.found.len(), 2);
        // A scan reads nothing again and keeps the details; so does a start.
        scan(&mut h.st);
        assert!(h.st.message.contains("0"), "{}", h.st.message);
        assert_eq!(h.st.library.found.len(), 2);
        let mut h2 = crate::test_util::Harness::empty();
        h2.st.start_library(Some(root.join(".lib")));
        assert_eq!(h2.st.library.index.entry(&b).unwrap().details.number, "A-7");
        // An open design: its tab has the values, so the file stays.
        h.st.request(crate::file::Pending::Open(Some(a.clone())));
        h.st.library.selected = vec![a.clone()];
        h.st.open_library_details();
        let mut dlg = h.st.library.edit.clone().unwrap();
        dlg.now.customer = "Lakeside".into();
        assert_eq!(h.st.save_library_details(&dlg).len(), 1);
        let d = emb_model::project::load(&a).unwrap();
        assert_eq!(d.order.unwrap().customer, "Riverside");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn the_window_draws_and_a_damaged_store_is_kept() {
        let (mut h, root) = library("draw");
        h.st.library.selected = vec![root.join("b.dst")];
        h.st.open_library_details();
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), &mut h.st));
        out.textures_delta.clear();
        assert!(h.st.library.edit.is_some());
        std::fs::write(root.join(".lib/details.json"), "{ bad").unwrap();
        let mut h2 = crate::test_util::Harness::empty();
        h2.st.start_library(Some(root.join(".lib")));
        assert!(h2.st.notice.is_some());
        let kept = std::fs::read_dir(root.join(".lib"))
            .unwrap()
            .flatten()
            .filter(|f| std::fs::read(f.path()).is_ok_and(|b| b == b"{ bad"))
            .count();
        assert!(kept >= 1);
        std::fs::remove_dir_all(&root).ok();
    }

    /// A design in a zip file opens as a new design with no file.
    #[test]
    fn a_design_in_a_zip_file_opens_as_a_new_design() {
        let (mut h, root) = library("zip");
        let project = std::fs::read(root.join("a.embproj")).unwrap();
        let zip = crate::share::zip(&[("pack/inner.embproj".to_string(), project)]);
        std::fs::write(root.join("p.zip"), zip).unwrap();
        scan(&mut h.st);
        let inner = root.join("p.zip").join("pack").join("inner.embproj");
        assert!(h.st.library.index.entry(&inner).is_some(), "{:?}", h.st.library.index);
        h.st.library.selected = vec![inner.clone()];
        h.st.open_library_selection();
        assert!(h.st.file_path.is_none());
        assert_eq!(h.st.doc.design().name, "Rose");
        assert!(!h.st.settings.recent.contains(&inner));
        // Its details cannot change.
        h.st.open_library_details();
        let mut dlg = h.st.library.edit.clone().unwrap();
        dlg.now.customer = "X".into();
        assert_eq!(h.st.save_library_details(&dlg).len(), 1);
        // The setting takes them out.
        h.st.settings.library_no_zips = true;
        scan(&mut h.st);
        assert!(h.st.library.index.entry(&inner).is_none());
        std::fs::remove_dir_all(&root).ok();
    }
}
