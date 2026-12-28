//! A project file that another program saves while it is open in a tab
//! (P22 Milestone 9, ADR 0176): for example an agent that changes the
//! design through `emb-cli mcp` and saves it. The program asks to open the
//! file again, or to keep the design of the tab.
//!
//! The program knows the modification time and the contents of each file
//! that it opens or saves (`file_known`). Each second it compares the time
//! on the disk of the file of the tab in front with it
//! (`poll_file_changes`). When the time is not the same, it compares the
//! size and then the contents: a network drive, a folder that a cloud
//! service keeps in step or a USB stick can give a file a time a little
//! after the save, and each save got the question on such a computer (a
//! tester, 2026-12-09). A file that it cannot read (another program writes
//! it now) gets no question until it can read it.

use crate::clock::{Duration, Instant};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use eframe::egui;

use crate::app::AppState;
use crate::i18n::{fill, tr};

/// How often the program looks at the file of the tab in front.
pub const CHECK_EVERY: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
pub struct FileWatch {
    /// Each file that the program opened or saved.
    known: HashMap<PathBuf, Known>,
    last: Option<Instant>,
    /// The file that another program saved, while the question shows.
    pub changed: Option<PathBuf>,
}

/// What the program knows of a file: its modification time, its size and
/// a hash of its contents.
#[derive(Debug, Clone, Copy)]
struct Known {
    time: SystemTime,
    len: u64,
    hash: Option<u64>,
}

/// The modification time and the size of a file.
fn modified(path: &Path) -> Option<(SystemTime, u64)> {
    let m = emb_geom::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// A hash of the contents of a file (in this process only).
fn contents(path: &Path) -> Option<u64> {
    let bytes = emb_geom::fs::read(path).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    Some(h.finish())
}

impl AppState {
    /// The program opened or saved `path`: the time on the disk is its own.
    pub fn file_known(&mut self, path: &Path) {
        if let Some((time, len)) = modified(path) {
            let hash = contents(path);
            self.file_watch
                .known
                .insert(path.to_path_buf(), Known { time, len, hash });
        }
    }

    /// A job of the program (Output, for example) wrote `files`: the times
    /// on the disk of the files that the program knows are its own (the
    /// audit of 2026-11-26: Output saved the project of the tab two times,
    /// and the second save got the question).
    pub fn files_written(&mut self, files: &[PathBuf]) {
        for f in files {
            if self.file_watch.known.contains_key(f) {
                self.file_known(f);
            }
        }
    }

    /// Looks at the file of the tab in front, at most each [`CHECK_EVERY`]:
    /// a file that another program saved gets the question. Not while a
    /// job of the program runs: it can write the file.
    pub fn poll_file_changes(&mut self, now: Instant) {
        let busy = self.jobs.busy();
        let w = &mut self.file_watch;
        if busy || w.changed.is_some() || w.last.is_some_and(|t| now.duration_since(t) < CHECK_EVERY) {
            return;
        }
        w.last = Some(now);
        self.look_at_file();
    }

    /// Looks at the file of the tab in front now: `true` if another program
    /// saved it, and the user gets the question.
    pub fn look_at_file(&mut self) -> bool {
        self.compare_file();
        self.file_watch.changed.is_some()
    }

    fn compare_file(&mut self) {
        let Some(path) = self.file_path.clone() else { return };
        let Some((time, len)) = modified(&path) else { return };
        match self.file_watch.known.get_mut(&path) {
            Some(k) if k.time != time => {
                if k.len != len {
                    // Another size: another file (no read).
                    self.file_watch.changed = Some(path);
                    return;
                }
                match contents(&path) {
                    // Only the time changed: the file is still the file of
                    // the program, and its new time is the known one.
                    Some(h) if Some(h) == k.hash => k.time = time,
                    Some(_) => self.file_watch.changed = Some(path),
                    // It cannot be read now (another program writes it):
                    // the next look tells (the audit of P24: a question
                    // for a file that did not change).
                    None => {}
                }
            }
            Some(_) => {}
            // A file that the program did not open itself (a tab that came
            // back): it is known as it is now.
            None => {
                let hash = contents(&path);
                self.file_watch.known.insert(path, Known { time, len, hash });
            }
        }
    }

    /// Open Again: the design of the file in place of the design of the
    /// tab (a new history; the view stays).
    pub fn open_changed_file(&mut self) {
        let Some(path) = self.file_watch.changed.take() else {
            return;
        };
        match emb_model::project::load(&path) {
            Ok(d) => {
                self.replace_tab_design(d);
                self.file_known(&path);
                self.message = fill("Opened {} again", &[&path.display()]);
            }
            Err(e) => {
                self.file_known(&path);
                self.notice = Some(crate::file::Notice {
                    title: "Cannot open design".into(),
                    lines: vec![path.display().to_string(), e.to_string()],
                });
            }
        }
    }

    /// Keep This Version: the design of the tab stays, and the file on the
    /// disk gets no second question until it changes again. The design is
    /// not the file now, so it is not saved (a close asks).
    pub fn keep_changed_file(&mut self) {
        if let Some(p) = self.file_watch.changed.take() {
            self.file_known(&p);
            self.doc.mark_unsaved();
        }
    }
}

/// The question about a file that another program saved.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    let Some(path) = st.file_watch.changed.clone() else {
        return;
    };
    // The question is for the tab of the file.
    if st.file_path.as_deref() != Some(path.as_path()) {
        st.file_watch.changed = None;
        return;
    }
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let (mut again, mut keep) = (false, false);
    let modal = egui::Modal::new(egui::Id::new("File Changed")).show(ctx, |ui| {
        ui.set_max_width(460.0_f32.min(ctx.content_rect().width() - 40.0));
        keep = crate::kit::modal_title(ui, tr("File Changed"));
        ui.label(fill(
            "Another program (an agent, for example) saved {} while it is open here.",
            &[&name],
        ));
        if st.doc.is_modified() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                tr("The changes of this tab that are not saved go if you open the file again."),
            );
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            again = crate::kit::main_button(ui, true, tr("Open Again")).clicked();
            keep |= crate::kit::button(ui, tr("Keep This Version")).clicked();
        });
    });
    // Esc keeps the version of the tab: nothing here goes.
    keep |= modal.is_top_modal && ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if again {
        st.open_changed_file();
    } else if keep {
        st.keep_changed_file();
    }
}

#[cfg(test)]
mod tests {
    use emb_model::project;

    use super::*;
    use crate::test_util::Harness;

    fn file(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("emb-file-watch-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }

    fn design(objects: usize) -> emb_model::Design {
        let mut d = emb_model::Design::new("Agent");
        let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
        for i in 0..objects {
            d.add_object(
                t,
                emb_model::ObjectKind::Running {
                    path: emb_geom::Path::new()
                        .move_to(emb_geom::Point::new(0.0, i as f64))
                        .line_to(emb_geom::Point::new(20.0, i as f64)),
                    params: Default::default(),
                },
            );
        }
        d
    }

    /// An agent saves the file of the tab: the question comes; Open Again
    /// gives the new design in the same tab; a save of the program itself
    /// asks nothing; Keep This Version keeps the design.
    #[test]
    fn a_file_that_another_program_saves_gets_the_question() {
        let path = file("agent.embproj");
        project::save(&design(1), &path).unwrap();
        let mut h = Harness::empty();
        h.st.open_path(&path);
        let tabs = h.st.tab_count();
        let t0 = Instant::now();
        h.st.poll_file_changes(t0);
        assert!(h.st.file_watch.changed.is_none(), "the program opened it");
        // The program saves it: no question.
        assert!(h.st.save_to(&path));
        h.st.poll_file_changes(t0 + Duration::from_secs(2));
        assert!(h.st.file_watch.changed.is_none(), "the program saved it");
        // Another program saves it (a later time on the disk).
        std::thread::sleep(std::time::Duration::from_millis(20));
        project::save(&design(3), &path).unwrap();
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(later)
            .unwrap();
        h.st.poll_file_changes(t0 + Duration::from_millis(2500));
        assert!(h.st.file_watch.changed.is_none(), "at most one look each second");
        h.st.poll_file_changes(t0 + Duration::from_secs(4));
        assert_eq!(h.st.file_watch.changed.as_deref(), Some(path.as_path()));
        h.frame(vec![]);
        h.st.open_changed_file();
        assert_eq!(h.st.doc.design().objects().len(), 3, "the design of the file");
        assert_eq!(h.st.tab_count(), tabs, "in the same tab");
        assert_eq!(h.st.file_path.as_deref(), Some(path.as_path()));
        assert!(!h.st.doc.can_undo());
        // Again, and this time Keep This Version.
        project::save(&design(5), &path).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(later + std::time::Duration::from_secs(5))
            .unwrap();
        h.st.poll_file_changes(t0 + Duration::from_secs(6));
        assert!(h.st.file_watch.changed.is_some());
        h.st.keep_changed_file();
        assert_eq!(h.st.doc.design().objects().len(), 3);
        assert!(h.st.doc.is_modified(), "the kept design is not the file");
        h.st.poll_file_changes(t0 + Duration::from_secs(8));
        assert!(h.st.file_watch.changed.is_none(), "no second question");
        std::fs::remove_file(&path).ok();
    }

    /// A save of the program on a disk that gives the file a later time
    /// (a network drive, a folder of a cloud service): the contents are the
    /// same, so no question (a tester, 2026-12-09). A change of the
    /// contents still gets the question.
    #[test]
    fn a_new_time_with_the_same_contents_gets_no_question() {
        let path = file("later time.embproj");
        project::save(&design(2), &path).unwrap();
        let mut h = Harness::empty();
        h.st.open_path(&path);
        let t0 = Instant::now();
        assert!(h.st.save_to(&path));
        let set_time = |s: u64| {
            std::fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(SystemTime::now() + std::time::Duration::from_secs(s))
                .unwrap();
        };
        set_time(3);
        for k in 1..4 {
            h.st.poll_file_changes(t0 + Duration::from_secs(2 * k));
            assert!(h.st.file_watch.changed.is_none(), "the same contents");
        }
        // Another program changes the contents: the question.
        project::save(&design(4), &path).unwrap();
        set_time(9);
        h.st.poll_file_changes(t0 + Duration::from_secs(10));
        assert_eq!(h.st.file_watch.changed.as_deref(), Some(path.as_path()));
        std::fs::remove_file(&path).ok();
    }

    /// The audit of P24: a file with a new time that the program cannot
    /// read (here a folder in its place) gets no question; when it can
    /// read it, it compares.
    #[test]
    fn a_file_that_cannot_be_read_gets_no_question() {
        let path = file("cannot read.embproj");
        project::save(&design(2), &path).unwrap();
        let mut h = Harness::empty();
        h.st.open_path(&path);
        let t0 = Instant::now();
        // The same size, so that the program reads it.
        let len = std::fs::metadata(&path).unwrap().len();
        let mut k = *h.st.file_watch.known.get(&path).unwrap();
        k.time = SystemTime::UNIX_EPOCH;
        h.st.file_watch.known.insert(path.clone(), k);
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        h.st.file_watch.known.get_mut(&path).unwrap().len = std::fs::metadata(&path).unwrap().len();
        h.st.poll_file_changes(t0);
        assert!(h.st.file_watch.changed.is_none(), "it cannot be read");
        // The file again, as the program saved it: the same contents.
        std::fs::remove_dir(&path).unwrap();
        project::save(&design(2), &path).unwrap();
        h.st.file_watch.known.get_mut(&path).unwrap().len = len;
        h.st.poll_file_changes(t0 + Duration::from_secs(2));
        assert!(h.st.file_watch.changed.is_none(), "the same contents");
        std::fs::remove_file(&path).ok();
    }

    /// The audit of P24: Save As onto the file of another tab does not
    /// write over it (that tab asked about it, and its design was lost on
    /// the disk).
    #[test]
    fn a_save_does_not_write_over_the_file_of_another_tab() {
        let path = file("two tabs.embproj");
        project::save(&design(2), &path).unwrap();
        let mut h = Harness::empty();
        h.st.open_path(&path);
        h.st.open_tab();
        h.st.add_sample_objects();
        assert!(!h.st.save_to(&path));
        assert!(h.st.notice.is_some());
        assert_eq!(project::load(&path).unwrap().objects().len(), 2, "the file stays");
        let tab = h.st.tab_of_file(&path).unwrap();
        assert_ne!(tab, h.st.active_tab);
        h.st.switch_tab(tab);
        assert!(h.st.save_to(&path), "the tab of the file saves it");
        std::fs::remove_file(&path).ok();
    }

    /// Output saves the project of the tab in its folder, and its job
    /// writes the project again: no question (the audit of 2026-11-26).
    #[test]
    fn the_output_of_the_program_gets_no_question() {
        let dir = file("output");
        std::fs::create_dir_all(&dir).unwrap();
        let mut h = Harness::empty();
        h.st.start_on_machine("husqvarna_topaz20", None);
        h.st.add_sample_objects();
        let t0 = Instant::now();
        h.st.queue_output_design(&dir, "badge", false).unwrap();
        let proj = dir.join(format!("badge.{}", project::FILE_EXTENSION));
        assert_eq!(h.st.file_path.as_deref(), Some(proj.as_path()));
        // A look while the job runs asks nothing.
        h.st.poll_file_changes(t0);
        assert!(h.st.file_watch.changed.is_none());
        h.st.wait_jobs();
        for k in 1..4 {
            h.st.poll_file_changes(t0 + Duration::from_secs(2 * k));
            assert!(h.st.file_watch.changed.is_none(), "the program wrote it");
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
