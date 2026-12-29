//! The Thread Charts window (P28 Milestone 6, ADR 0277): the user makes
//! and changes own thread charts and writes them to files. The charts of
//! the program do not change: a copy of one is a chart of the user.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use eframe::egui;
use emb_model::chart::{ChartThread, MAX_CHART_THREADS, ThreadChart};
use emb_model::thread::{COMMON_WEIGHTS, DEFAULT_WEIGHT};
use emb_model::{Rgb, ThreadKind};

use crate::app::AppState;
use crate::assets::AssetKind;
use crate::i18n::{fill, tr};
use crate::incoming::{Outcome, Shelf, Taken};

/// The most characters of a name or a code.
const MAX_TEXT: usize = 80;

/// The state of the window.
#[derive(Default)]
pub struct ChartsWindow {
    pub open: bool,
    /// The charts of the user (by name) and their files (`None`: no file
    /// yet, or the settings are not saved, as in the tests).
    pub mine: BTreeMap<String, Option<PathBuf>>,
    /// The name of the chart as the user types it.
    name: Option<String>,
    /// The chart (its name) with changes that are not in its file.
    dirty: Option<String>,
    /// The folder of the charts in a test.
    #[cfg(test)]
    pub test_dir: Option<PathBuf>,
    /// The list goes to its end (a new thread).
    to_end: bool,
}

/// The charts in the files of `dir`, by name.
pub fn files_in(dir: &Path) -> BTreeMap<String, Option<PathBuf>> {
    let mut files: Vec<PathBuf> = emb_geom::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.path())
        .filter(|p| {
            let ext = p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
            matches!(ext.as_deref(), Some("gpl" | "csv"))
        })
        .collect();
    files.sort();
    let mut out = BTreeMap::new();
    for p in files {
        if let Ok(c) = ThreadChart::load(&p) {
            // The first file of a name is the chart (`threads::load_charts`).
            out.entry(c.name).or_insert(Some(p));
        }
    }
    out
}

/// A name for a new chart: `name`, else `name 2` and so on. `true`: this is
/// the name of a chart of `charts` with the threads of `same`.
fn free_name(charts: &[ThreadChart], name: &str, same: Option<&[ChartThread]>) -> (String, bool) {
    crate::incoming::free_name(name, charts.len() + 1, |n| {
        let n = n.to_lowercase();
        let mut all = charts.iter().filter(|c| c.name.to_lowercase() == n).peekable();
        if all.peek().is_none() {
            return (n == emb_model::stock::STOCK_CHART.to_lowercase()).then_some(Taken::Other);
        }
        let found = same.is_some_and(|t| all.any(|c| c.threads == t));
        Some(if found { Taken::Same } else { Taken::Other })
    })
}

/// Writes `chart` to a CSV file in `dir`; `old` is its file of before,
/// which goes if the new one has another name.
fn write_chart(dir: &Path, chart: &ThreadChart, old: Option<&Path>) -> Result<PathBuf, String> {
    emb_geom::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let stem = emb_model::order::file_text(&chart.name);
    let first = dir.join(format!("{stem}.csv"));
    let bytes = chart.to_csv().into_bytes();
    // The file of another chart stays.
    let mine = old.filter(|o| crate::incoming::numbered(&first).take(1000).any(|p| p == **o));
    let p = match mine {
        Some(p) => {
            emb_geom::file::write(p, bytes).map_err(|e| format!("{}: {e}", p.display()))?;
            p.to_path_buf()
        }
        None => crate::incoming::add_file(&first, &bytes)?.0,
    };
    if let Some(old) = old.filter(|o| *o != p) {
        // Left behind, it would come back as a second chart.
        emb_geom::fs::remove_file(old).map_err(|e| format!("{}: {e}", old.display()))?;
    }
    Ok(p)
}

impl AppState {
    /// The folder of the charts of the user, if the program saves them.
    fn chart_dir(&self) -> Option<PathBuf> {
        #[cfg(test)]
        if self.charts_window.test_dir.is_some() {
            return self.charts_window.test_dir.clone();
        }
        crate::threads::user_chart_dir().filter(|_| self.save_settings)
    }

    /// Opens the Thread Charts window.
    pub fn open_thread_charts(&mut self) {
        self.find_my_charts();
        self.charts_window.open = true;
        self.charts_window.name = None;
    }

    /// Reads which charts are files of the user.
    fn find_my_charts(&mut self) {
        if let Some(dir) = self.chart_dir() {
            let builtin: Vec<String> = ThreadChart::builtin().into_iter().map(|c| c.name).collect();
            let old = std::mem::replace(&mut self.charts_window.mine, files_in(&dir));
            // A chart with no file yet stays a chart of the user.
            for (n, _) in old.into_iter().filter(|(_, f)| f.is_none()) {
                self.charts_window.mine.entry(n).or_insert(None);
            }
            // The chart of the program wins over a file with its name.
            self.charts_window.mine.retain(|n, _| !builtin.contains(n));
        }
    }

    /// `true` if the chart that shows is a chart of the user.
    pub fn chart_is_mine(&self) -> bool {
        self.chart()
            .is_some_and(|c| self.charts_window.mine.contains_key(&c.name))
    }

    /// Imports `chart` from the file `p` and shows it. Returns its name if it
    /// was there already.
    pub fn take_chart(&mut self, p: &Path, chart: ThreadChart) -> Option<String> {
        self.save_my_chart();
        self.message.clear();
        if let Some(dir) = self.chart_dir() {
            let file = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let done = emb_geom::fs::read(p).map_err(|e| e.to_string()).and_then(|bytes| {
                let mut shelf = Shelf::open(AssetKind::Charts, &dir, &self.charts)?;
                let a = shelf.add(&file, &bytes, false)?;
                Ok((a.path.as_deref().and_then(|p| ThreadChart::load(p).ok()), a))
            });
            if let Ok((read, a)) = done {
                let named = |c: &ThreadChart| c.name.to_lowercase() == a.name.to_lowercase();
                if !self.charts.iter().any(named)
                    && let Some(c) = read
                {
                    // Also a chart that another program put there.
                    self.charts.push(c);
                }
                self.chart_index = self.charts.iter().position(named).unwrap_or(0);
                self.find_my_charts();
                self.charts_window.name = None;
                return (a.outcome == Outcome::There).then_some(a.name);
            }
        }
        // There is no folder, or it takes no file: the chart is there until
        // the program ends, and the message of `add_my_chart` says it.
        let (name, there) = free_name(&self.charts, &chart.name, Some(&chart.threads));
        if there {
            self.chart_index = self.charts.iter().position(|c| c.name == name).unwrap_or(0);
            return Some(name);
        }
        self.add_my_chart(chart);
        None
    }

    /// Adds `chart` as a chart of the user, with a free name, and shows it.
    pub fn add_my_chart(&mut self, mut chart: ThreadChart) {
        self.save_my_chart();
        self.find_my_charts();
        chart.name = free_name(&self.charts, &chart.name, None).0;
        self.charts_window.mine.insert(chart.name.clone(), None);
        self.charts_window.dirty = Some(chart.name.clone());
        self.charts.push(chart);
        self.chart_index = self.charts.len() - 1;
        self.charts_window.name = None;
        self.save_my_chart();
    }

    /// Changes the chart that shows, if it is a chart of the user.
    pub fn edit_my_chart(&mut self, change: impl FnOnce(&mut ThreadChart)) {
        if self.chart_is_mine() {
            let i = self.chart_index;
            change(&mut self.charts[i]);
            self.charts_window.dirty = Some(self.charts[i].name.clone());
        }
    }

    /// Gives the chart of the user that shows the name `name`, if it is
    /// free.
    pub fn rename_my_chart(&mut self, name: &str) -> bool {
        let name = name.trim().to_string();
        let old = self.chart().map(|c| c.name.clone()).unwrap_or_default();
        let taken = name == emb_model::stock::STOCK_CHART
            || self
                .charts
                .iter()
                .any(|c| c.name != old && c.name.to_lowercase() == name.to_lowercase());
        if name.is_empty() || taken || !self.chart_is_mine() {
            return false;
        }
        if name != old {
            self.edit_my_chart(|c| c.name.clone_from(&name));
            let file = self.charts_window.mine.remove(&old).flatten();
            self.charts_window.mine.insert(name, file);
            self.save_my_chart();
        }
        true
    }

    /// Writes the chart with changes to its file.
    pub fn save_my_chart(&mut self) {
        let Some(name) = self.charts_window.dirty.take() else {
            return;
        };
        let chart = self.charts.iter().find(|c| c.name == name).cloned();
        let Some((mut chart, dir)) = chart.zip(self.chart_dir()) else {
            return;
        };
        let old = self.charts_window.mine.get(&chart.name).cloned().flatten();
        // A chart with no threads cannot be read again: its file keeps the
        // threads of before (the window says it), with the name of now.
        if chart.threads.is_empty() {
            let Some(last) = old.as_deref().and_then(|p| ThreadChart::load(p).ok()) else {
                return;
            };
            chart.threads = last.threads;
        }
        match write_chart(&dir, &chart, old.as_deref()) {
            Ok(p) => {
                self.charts_window.mine.insert(chart.name, Some(p));
            }
            Err(e) => self.message = fill("Chart is open, but not saved for the next start: {}", &[&e]),
        }
    }

    /// Deletes the chart of the user that shows, and its file.
    pub fn delete_my_chart(&mut self) {
        let Some(name) = self.chart().map(|c| c.name.clone()) else {
            return;
        };
        let Some(file) = self.charts_window.mine.remove(&name) else {
            return;
        };
        self.charts_window.dirty = None;
        if let Some(Err(e)) = file.as_deref().map(emb_geom::fs::remove_file) {
            self.message = format!("{name}: {e}");
        }
        self.charts.retain(|c| c.name != name);
        self.chart_index = 0;
        self.charts_window.name = None;
    }

    /// Writes the chart that shows to `path`: a GIMP palette (`.gpl`) or a
    /// CSV file.
    pub fn export_chart(&mut self, path: &Path) {
        let Some(chart) = self.chart() else { return };
        let gpl = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("gpl"));
        let text = if gpl { chart.to_gpl() } else { chart.to_csv() };
        self.message = match emb_geom::file::write(path, text.into_bytes()) {
            Ok(()) => fill("Saved {}", &[&path.display()]),
            Err(e) => format!("{}: {e}", path.display()),
        };
    }
}

/// The Thread Charts window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.charts_window.open {
        return;
    }
    let mut open = true;
    let window = crate::kit::Window::new(tr("Thread Charts")).id(egui::Id::new("Thread Charts"));
    crate::dock::docked(window, ctx, egui::Id::new("Thread Charts"), st.canvas_rect)
        .open(&mut open)
        .default_width(430.0)
        .show(ctx, |ui| {
            top(ui, st);
            ui.separator();
            if st.chart_is_mine() {
                chart_ui(ui, st);
            } else {
                let n = st.chart().map_or(0, |c| c.threads.len());
                ui.label(crate::kit::count(n, "1 thread", "{} threads"));
                ui.label(tr(
                    "This chart does not change. Copy it to make a chart of your own from it.",
                ));
            }
        });
    // The file gets the changes when the user is done with a field.
    let busy = ctx.egui_wants_keyboard_input() || ctx.input(|i| i.pointer.any_down());
    if !open || !busy {
        st.save_my_chart();
    }
    st.charts_window.open = open;
}

/// The choice of the chart and the commands for whole charts.
fn top(ui: &mut egui::Ui, st: &mut AppState) {
    let mut index = st.chart_index.min(st.charts.len().saturating_sub(1));
    let before = index;
    egui::ComboBox::from_id_salt("my_chart")
        .selected_text(st.chart().map(|c| c.name.clone()).unwrap_or_default())
        .width(280.0)
        .show_ui(ui, |ui| {
            // The charts of the user first.
            for mine in [true, false] {
                let mut head = true;
                for (i, c) in st.charts.iter().enumerate() {
                    if st.charts_window.mine.contains_key(&c.name) != mine {
                        continue;
                    }
                    if std::mem::take(&mut head) {
                        ui.weak(if mine { tr("Your charts") } else { tr("Other charts") });
                    }
                    ui.selectable_value(&mut index, i, &c.name);
                }
            }
        });
    if index != before {
        st.save_my_chart();
        st.chart_index = index;
        st.charts_window.name = None;
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(tr("New"))
            .on_hover_text(tr("A new chart with the threads of the design."))
            .clicked()
        {
            let threads = st.doc.design().threads.iter().map(chart_thread).collect();
            st.add_my_chart(ThreadChart {
                name: tr("My Threads").into(),
                threads,
                ..Default::default()
            });
        }
        if ui.button(tr("Copy")).clicked()
            && let Some(mut c) = st.chart().cloned()
        {
            // A copy keeps the brand of its threads: the name of the chart
            // is the brand of a thread with none.
            for t in &mut c.threads {
                t.brand.get_or_insert_with(|| c.name.clone());
            }
            st.add_my_chart(c);
        }
        if ui.button(tr("Import…")).clicked() {
            st.import_chart_dialog();
            st.find_my_charts();
            st.charts_window.name = None;
        }
        if ui
            .button(tr("Export…"))
            .on_hover_text(tr(
                "A CSV file has all the values. A GIMP palette (.gpl) has the names, the codes and the colors.",
            ))
            .clicked()
        {
            let name = st
                .chart()
                .map(|c| emb_model::order::file_text(&c.name))
                .unwrap_or_default();
            let dialog = crate::dialog::FileDialog::new()
                .set_title(tr("Thread Charts"))
                .add_filter("CSV", &["csv"])
                .add_filter("GIMP", &["gpl"])
                .set_directory(st.dialog_dir())
                .set_file_name(format!("{name}.csv"));
            crate::dialog::save_then(dialog, st, |st, p| {
                let p = if p.extension().is_none() {
                    p.with_extension("csv")
                } else {
                    p
                };
                st.export_chart(&p);
            });
        }
        if st.chart_is_mine() {
            ui.menu_button(tr("Delete"), |ui| {
                ui.label(tr("The chart and its file go away. Undo does not bring them back."));
                if ui.button(tr("Delete This Chart")).clicked() {
                    st.delete_my_chart();
                    ui.close();
                }
            });
        }
    });
}

/// The thread of a design as a thread of a chart.
fn chart_thread(t: &emb_model::Thread) -> ChartThread {
    ChartThread {
        code: t.code.clone(),
        name: t.name.clone(),
        color: t.color,
        brand: t.brand.clone(),
    }
}

/// The name, the values and the threads of a chart of the user.
fn chart_ui(ui: &mut egui::Ui, st: &mut AppState) {
    let Some(mut chart) = st.chart().cloned() else { return };
    let before = chart.clone();
    egui::Grid::new("chart_head").num_columns(2).show(ui, |ui| {
        ui.label(tr("Name"));
        let mut name = st.charts_window.name.clone().unwrap_or_else(|| chart.name.clone());
        let r = ui.add(egui::TextEdit::singleline(&mut name).char_limit(MAX_TEXT));
        if r.changed() {
            st.charts_window.name = Some(name.clone());
        }
        if r.lost_focus() && st.charts_window.name.take().is_some() {
            if st.rename_my_chart(&name) {
                chart.name = name.trim().to_string();
            } else {
                st.message = tr("A chart has this name already.").into();
            }
        }
        ui.end_row();
        ui.label(tr("Kind"));
        ui.horizontal(|ui| {
            let mut kind = chart.kind.as_ref().map_or(ThreadKind::default(), |k| k.0);
            egui::ComboBox::from_id_salt("chart_kind")
                .selected_text(tr(kind.name()))
                .show_ui(ui, |ui| {
                    for k in ThreadKind::ALL {
                        ui.selectable_value(&mut kind, k, tr(k.name()));
                    }
                });
            if kind != chart.kind.as_ref().map_or(ThreadKind::default(), |k| k.0) {
                chart.kind = Some((kind, String::new()));
            }
            ui.label(tr("Weight"));
            let mut weight = chart.weight.as_ref().map_or(DEFAULT_WEIGHT, |w| w.0);
            egui::ComboBox::from_id_salt("chart_weight")
                .selected_text(weight.to_string())
                .show_ui(ui, |ui| {
                    for w in COMMON_WEIGHTS {
                        ui.selectable_value(&mut weight, w, w.to_string());
                    }
                });
            if weight != chart.weight.as_ref().map_or(DEFAULT_WEIGHT, |w| w.0) {
                chart.weight = Some((weight, String::new()));
            }
        });
        ui.end_row();
    });
    let mut gone = None;
    let row = ui.spacing().interact_size.y;
    let to_end = std::mem::take(&mut st.charts_window.to_end);
    let mut list = egui::ScrollArea::vertical()
        .id_salt("my_chart_threads")
        .max_height(crate::dock::list_height(st.canvas_rect, 320.0))
        .auto_shrink([false, true]);
    if to_end {
        list = list.vertical_scroll_offset(chart.threads.len() as f32 * (row + ui.spacing().item_spacing.y));
    }
    list.show_rows(ui, row, chart.threads.len(), |ui, range| {
        for i in range {
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    let t = &mut chart.threads[i];
                    crate::color_pick::button(ui, &mut t.color);
                    let mut code = t.code.clone().unwrap_or_default();
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut code)
                            .hint_text(tr("Code"))
                            .char_limit(MAX_TEXT)
                            .desired_width(70.0),
                    );
                    if r.changed() {
                        t.code = Some(code).filter(|c| !c.trim().is_empty());
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut t.name)
                            .hint_text(tr("Name"))
                            .char_limit(MAX_TEXT)
                            .desired_width(180.0),
                    );
                    if ui
                        .button(egui_phosphor::regular::X)
                        .on_hover_text(tr("Delete this thread"))
                        .clicked()
                    {
                        gone = Some(i);
                    }
                });
            });
        }
    });
    if let Some(i) = gone {
        chart.threads.remove(i);
    }
    if chart.threads.is_empty() {
        ui.label(tr(
            "A chart with no threads is not saved. Its file keeps the threads of before until you add a thread. To remove the chart, use Delete.",
        ));
    }
    ui.horizontal_wrapped(|ui| {
        let room = chart.threads.len() < MAX_CHART_THREADS;
        if ui.add_enabled(room, egui::Button::new(tr("Add Thread"))).clicked() {
            chart.threads.push(ChartThread {
                code: None,
                name: tr("New thread").into(),
                color: chart.threads.last().map_or(Rgb(128, 128, 128), |t| t.color),
                brand: None,
            });
            st.charts_window.to_end = true;
        }
        if ui
            .add_enabled(room, egui::Button::new(tr("Add the Threads of the Design")))
            .clicked()
        {
            for t in st.doc.design().threads.iter().map(chart_thread) {
                if !chart.threads.contains(&t) && chart.threads.len() < MAX_CHART_THREADS {
                    chart.threads.push(t);
                }
            }
            st.charts_window.to_end = true;
        }
        ui.weak(crate::kit::count(chart.threads.len(), "1 thread", "{} threads"));
    });
    if chart != before {
        st.edit_my_chart(|c| *c = chart);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("emb-charts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_copy_of_a_chart_can_change_and_the_charts_of_the_program_cannot() {
        let mut h = Harness::new();
        let st = &mut h.st;
        st.chart_index = st.charts.iter().position(|c| c.name == "Madeira Rayon").unwrap();
        st.edit_my_chart(|c| c.threads.clear());
        assert!(!st.chart().unwrap().threads.is_empty());
        let c = st.chart().unwrap().clone();
        st.add_my_chart(c);
        assert_eq!(st.chart().unwrap().name, "Madeira Rayon 2");
        assert!(st.chart_is_mine());
        st.edit_my_chart(|c| c.threads.truncate(3));
        assert_eq!(st.chart().unwrap().threads.len(), 3);
        // Names: not empty, not of another chart (also with other case).
        assert!(!st.rename_my_chart("  ") && !st.rename_my_chart("madeira rayon"));
        assert!(!st.rename_my_chart(emb_model::stock::STOCK_CHART));
        assert!(st.rename_my_chart(" Shop "));
        assert!(st.chart_is_mine() && st.chart().unwrap().name == "Shop");
        let n = st.charts.len();
        st.delete_my_chart();
        assert_eq!(st.charts.len(), n - 1);
        st.delete_my_chart();
        assert_eq!(st.charts.len(), n - 1, "a chart of the program stays");
    }

    #[test]
    fn the_file_of_a_chart_follows_its_name() {
        let d = dir("name");
        let mut c = ThreadChart {
            name: "A/B".into(),
            threads: vec![ChartThread {
                code: None,
                name: "Red".into(),
                color: Rgb(200, 0, 0),
                brand: None,
            }],
            ..Default::default()
        };
        let p = write_chart(&d, &c, None).unwrap();
        assert_eq!(
            files_in(&d).keys().collect::<Vec<_>>(),
            ["A/B"],
            "the name is in the file"
        );
        // The same file again; another chart with the same file name.
        assert_eq!(write_chart(&d, &c, Some(&p)).unwrap(), p);
        let mut other = c.clone();
        other.name = "A:B".into();
        assert_ne!(write_chart(&d, &other, None).unwrap(), p);
        c.name = "New".into();
        write_chart(&d, &c, Some(&p)).unwrap();
        assert_eq!(files_in(&d).keys().collect::<Vec<_>>(), ["A:B", "New"]);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn the_window_draws_and_changes_nothing() {
        let mut h = Harness::new();
        let st = &mut h.st;
        st.open_thread_charts();
        let ctx = egui::Context::default();
        for mine in [false, true] {
            if mine {
                let c = st.chart().unwrap().clone();
                st.add_my_chart(c);
            }
            let before = st.charts.clone();
            for _ in 0..3 {
                let mut out = ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), st));
                out.textures_delta.clear();
            }
            assert!(st.charts == before && st.charts_window.dirty.is_none());
        }
        // An empty chart draws too.
        st.edit_my_chart(|c| c.threads.clear());
        let mut out = ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), st));
        out.textures_delta.clear();
    }

    /// Finding 8 of the audit of P28.
    #[test]
    fn an_empty_chart_keeps_its_new_name() {
        let d = dir("empty");
        let mut h = Harness::new();
        let st = &mut h.st;
        st.charts_window.test_dir = Some(d.clone());
        st.add_my_chart(ThreadChart {
            name: "Old".into(),
            threads: vec![chart_thread(&st.doc.design().threads[0])],
            ..Default::default()
        });
        st.edit_my_chart(|c| c.threads.clear());
        assert!(st.rename_my_chart("New"));
        let files = files_in(&d);
        assert_eq!(files.keys().collect::<Vec<_>>(), ["New"]);
        let back = ThreadChart::load(files["New"].as_deref().unwrap()).unwrap();
        assert_eq!(back.threads.len(), 1);
        assert!(st.chart().unwrap().threads.is_empty());
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn export_both_formats() {
        let mut h = Harness::new();
        let d = dir("export");
        std::fs::create_dir_all(&d).unwrap();
        for f in ["a.csv", "a.GPL"] {
            h.st.export_chart(&d.join(f));
            let back = ThreadChart::load(&d.join(f)).unwrap();
            assert_eq!(back.threads, h.st.chart().unwrap().threads, "{f}");
            assert_eq!(back.name, "Brother PEC");
        }
        std::fs::remove_dir_all(&d).ok();
    }
}
