//! The output files of the program: which design wrote each of them, and a
//! write that does not replace the file of another design (the audit of
//! P28, ADR 0275).
//!
//! A machine file does not say which design it is from, and a design can
//! close and open again. So the program keeps a list, `output-files.json`
//! in its settings folder: the file, its size and time, and the design. A
//! file that changed since is not a file of ours.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use emb_model::Design;
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::i18n::{fill, tr};
use crate::output::OutputProfile;
use crate::output_names::{NameNumber, next_free_number, output_name};

/// The most files of the list. The oldest go first.
const MAX_FILES: usize = 20_000;

/// The design that a file is from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Owner {
    /// The names of the design: its project file, and the tab in this run
    /// of the program (a design with no file has only the tab).
    pub names: Vec<String>,
    /// The part of the design in the file. Empty: the whole design.
    pub part: String,
}

/// A file of the list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    owners: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    part: String,
    bytes: u64,
    /// The time of the file, and the time of the entry, in ms.
    modified: u64,
    at: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Entries {
    files: BTreeMap<String, Entry>,
}

#[derive(Debug, Default)]
struct Inner {
    /// The file of the list. `None`: only in memory (the tests).
    file: Option<PathBuf>,
    /// The size and the time of the file at the last read.
    seen: Option<(u64, u64)>,
    list: Entries,
}

/// The list of the output files. The jobs have a copy of the handle.
#[derive(Debug, Clone, Default)]
pub struct Ledger(Arc<Mutex<Inner>>);

fn ms(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The time now in ms (from the clock of the browser in the browser trial).
fn now_ms() -> u64 {
    crate::clock::SystemTime::now()
        .duration_since(crate::clock::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The size and the time of a file.
fn stamp(p: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(p).ok()?;
    Some((m.len(), m.modified().map_or(0, ms)))
}

/// A path as a name in the list. Windows and Macs see no difference
/// between capital and small letters.
pub fn key(p: &Path) -> String {
    let p = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let s = p.to_string_lossy().into_owned();
    if cfg!(any(windows, target_os = "macos")) {
        s.to_lowercase()
    } else {
        s
    }
}

impl Inner {
    /// Takes the entries that another program wrote.
    fn refresh(&mut self) {
        let Some(f) = &self.file else { return };
        let now = stamp(f);
        if now.is_none() || now == self.seen {
            return;
        }
        self.seen = now;
        let disk: Option<Entries> = std::fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok());
        for (k, e) in disk.unwrap_or_default().files {
            if self.list.files.get(&k).is_none_or(|x| x.at < e.at) {
                self.list.files.insert(k, e);
            }
        }
    }
}

impl Ledger {
    pub fn new(file: Option<PathBuf>) -> Ledger {
        Ledger(Arc::new(Mutex::new(Inner {
            file,
            ..Inner::default()
        })))
    }

    /// `Some(true)`: `path` is a file of `owner`, as the program wrote it.
    /// `None`: the list does not have the file.
    pub fn is_of(&self, path: &Path, owner: &Owner) -> Option<bool> {
        let mut l = self.0.lock().unwrap_or_else(|e| e.into_inner());
        l.refresh();
        let e = l.list.files.get(&key(path))?;
        Some(
            stamp(path) == Some((e.bytes, e.modified))
                && e.part == owner.part
                && e.owners.iter().any(|o| owner.names.contains(o)),
        )
    }

    /// Puts the files `paths` in the list. A list that cannot be written
    /// only gives a question more after the next start.
    pub fn record<'a>(&self, paths: impl IntoIterator<Item = &'a Path>, owner: &Owner) {
        let mut l = self.0.lock().unwrap_or_else(|e| e.into_inner());
        l.refresh();
        let at = now_ms();
        for p in paths {
            if let Some((bytes, modified)) = stamp(p) {
                let e = Entry {
                    owners: owner.names.clone(),
                    part: owner.part.clone(),
                    bytes,
                    modified,
                    at,
                };
                l.list.files.insert(key(p), e);
            }
        }
        let more = l.list.files.len().saturating_sub(MAX_FILES);
        if more > 0 {
            let mut old: Vec<(u64, String)> = l.list.files.iter().map(|(k, e)| (e.at, k.clone())).collect();
            old.sort();
            for (_, k) in old.into_iter().take(more) {
                l.list.files.remove(&k);
            }
        }
        if let Some(f) = l.file.clone()
            && let Ok(text) = serde_json::to_string(&l.list)
        {
            if let Some(dir) = f.parent() {
                std::fs::create_dir_all(dir).ok();
            }
            emb_geom::file::write(&f, text).ok();
            l.seen = stamp(&f);
        }
    }
}

/// The right of one output to write its files.
#[derive(Debug, Clone, Default)]
pub struct Claim {
    pub ledger: Ledger,
    pub owner: Owner,
    /// The files that the user permits to replace.
    pub replace: Vec<PathBuf>,
    /// The project file in the folder is the one of this design: files of
    /// an older version of the program (they are not in the list) that have
    /// its name go with it.
    pub project: Option<PathBuf>,
}

impl Claim {
    /// `true` if the output can write `path`: it is not there, it is from
    /// this design, or the user permits it.
    pub fn may_write(&self, path: &Path) -> bool {
        if !path.exists() || self.replace.iter().any(|p| p == path) || self.project.as_deref() == Some(path) {
            return true;
        }
        self.ledger.is_of(path, &self.owner).unwrap_or_else(|| {
            let stem = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().to_lowercase());
            self.owner.part.is_empty()
                && self.project.as_deref().is_some_and(|p| {
                    p.parent() == path.parent() && stem(p).zip(stem(path)).is_some_and(|(p, f)| f.contains(&p))
                })
        })
    }
}

/// The output files before the write. No bytes: the file is there already.
pub type Made = Vec<(PathBuf, Option<Vec<u8>>)>;

/// Why the files were not written.
#[derive(Debug, Clone, PartialEq)]
pub enum NotPut {
    /// The file of another design is there.
    Taken(PathBuf),
    Error(String),
}

impl NotPut {
    pub fn text(self) -> String {
        match self {
            NotPut::Taken(p) => taken_text(&p),
            NotPut::Error(e) => e,
        }
    }
}

/// The message for a file of another design.
pub fn taken_text(p: &Path) -> String {
    fill(
        "The file {} is not from this design. Give the output another name or folder.",
        &[&p.display()],
    )
}

/// Writes the files `made`, all or none of them: a file of another design
/// stays, also one that came since the output started. Each new file is
/// first made empty, so two programs cannot take one name.
pub fn put_files(made: Made, claim: &Claim) -> Result<Vec<PathBuf>, NotPut> {
    // A browser has no files: they go out as downloads, and none is in the way.
    if cfg!(target_arch = "wasm32") {
        let files: Vec<(&Path, &[u8])> = (made.iter())
            .filter_map(|(p, b)| Some((p.as_path(), b.as_deref()?)))
            .collect();
        crate::dialog::write_all(&files).map_err(|(p, e)| NotPut::Error(format!("{}: {e}", p.display())))?;
        return Ok(made.into_iter().map(|(p, _)| p).collect());
    }
    let mut new: Vec<&Path> = Vec::new();
    let mut taken = None;
    for (p, _) in made.iter().filter(|(_, b)| b.is_some()) {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(p) {
            Ok(_) => new.push(p),
            Err(e) if e.kind() == ErrorKind::AlreadyExists && !claim.may_write(p) => {
                taken = Some(NotPut::Taken(p.clone()));
                break;
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => {
                taken = Some(NotPut::Error(format!("{}: {e}", p.display())));
                break;
            }
        }
    }
    let clear = |new: &[&Path]| {
        for p in new {
            if stamp(p).is_some_and(|(n, _)| n == 0) {
                std::fs::remove_file(p).ok();
            }
        }
    };
    if let Some(e) = taken {
        clear(&new);
        return Err(e);
    }
    let files: Vec<(&Path, &[u8])> = (made.iter())
        .filter_map(|(p, b)| Some((p.as_path(), b.as_deref()?)))
        .collect();
    if let Err((p, e)) = emb_geom::file::write_all(&files) {
        clear(&new);
        return Err(NotPut::Error(format!("{}: {e}", p.display())));
    }
    let written = made.iter().filter(|(_, b)| b.is_some()).map(|(p, _)| p.as_path());
    claim.ledger.record(written, &claim.owner);
    Ok(made.into_iter().map(|(p, _)| p).collect())
}

/// What the output does if a file of another design has its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Naming {
    /// It writes nothing: the user gives another name.
    Ask,
    /// `rose part 2`.
    Number,
    /// `rose (2)`, as a batch names two files with one name.
    Batch,
}

impl Naming {
    fn name(self, name: &str, k: usize) -> String {
        match self {
            _ if k < 2 => name.to_string(),
            Naming::Batch => format!("{name} ({k})"),
            _ => format!("{name} {k}"),
        }
    }
}

/// The names that an output tries, one after the other.
pub struct Names<'a> {
    pub design: &'a Design,
    pub profile: OutputProfile,
    pub folder: &'a Path,
    /// The name with no prefix, order and number.
    pub name: &'a str,
    pub naming: Naming,
    k: usize,
}

impl<'a> Names<'a> {
    pub fn new(design: &'a Design, profile: &OutputProfile, folder: &'a Path, name: &'a str, naming: Naming) -> Self {
        Names {
            design,
            profile: profile.clone(),
            folder,
            name,
            naming,
            k: 1,
        }
    }

    /// The name of the files, with the prefix, the order and the number.
    pub fn now(&self) -> String {
        output_name(self.design, &self.profile, &self.naming.name(self.name, self.k))
    }

    /// Goes to the next name. `false`: there is none, so the user must
    /// choose.
    pub fn next(&mut self) -> bool {
        if self.profile.name_number != NameNumber::Off {
            return next_free_number(self.folder, &mut self.profile);
        }
        self.k += 1;
        self.naming != Naming::Ask && self.k < 10_000
    }

    /// The first name whose files `planned` can all be written, or the file
    /// that is in the way.
    pub fn free(&mut self, claim: &Claim, planned: impl Fn(&str) -> Vec<String>) -> Result<String, PathBuf> {
        loop {
            let name = self.now();
            let files = planned(&name).into_iter().map(|f| self.folder.join(f));
            let Some(bad) = files.into_iter().find(|p| !claim.may_write(p)) else {
                return Ok(name);
            };
            if !self.next() {
                return Err(bad);
            }
        }
    }

    /// Makes the files with `make` and writes them. If a file came in the
    /// way since, it tries the next name.
    pub fn write(
        &mut self,
        claim: &Claim,
        planned: impl Fn(&str) -> Vec<String>,
        make: impl Fn(&str) -> Result<Made, String>,
    ) -> Result<Vec<PathBuf>, NotPut> {
        loop {
            let name = self.free(claim, &planned).map_err(NotPut::Taken)?;
            match put_files(make(&name).map_err(NotPut::Error)?, claim) {
                Err(NotPut::Taken(p)) if !self.next() => return Err(NotPut::Taken(p)),
                Err(NotPut::Taken(_)) => {}
                r => return r,
            }
        }
    }
}

impl AppState {
    /// The names of the open design in the list of the output files.
    pub fn output_owner(&self, part: String) -> Owner {
        static RUN: OnceLock<String> = OnceLock::new();
        let run = RUN.get_or_init(|| format!("{}-{}", crate::backup::process_id(), now_ms()));
        let tab = format!("tab:{run}:{}", self.doc_id);
        Owner {
            names: self.file_path.iter().map(|p| key(p)).chain([tab]).collect(),
            part,
        }
    }

    /// The right of the open design to write its output in `folder`; `name`
    /// is the name in the Output Design window.
    pub fn output_claim(&self, folder: &Path, name: &str, part: String) -> Claim {
        let proj = folder.join(format!("{name}.{}", emb_model::project::FILE_EXTENSION));
        Claim {
            ledger: self.output_files.clone(),
            owner: self.output_owner(part),
            replace: Vec::new(),
            project: (proj.exists() && !self.is_other_project(&proj)).then_some(proj),
        }
    }

    /// The first file in `folder` that an output of the open design with
    /// the name `name` would write over, and that is not from this design:
    /// its project file, or a file of the profile. `files`: the names of
    /// the files for a full name.
    pub fn file_in_the_way(
        &self,
        folder: &Path,
        name: &str,
        project: bool,
        files: impl Fn(&str) -> Vec<String>,
    ) -> Option<PathBuf> {
        let proj = folder.join(format!("{name}.{}", emb_model::project::FILE_EXTENSION));
        if project && self.is_other_project(&proj) {
            return Some(proj);
        }
        let claim = self.output_claim(folder, name, String::new());
        let d = self.doc.design();
        Names::new(d, &self.settings.output, folder, name, Naming::Ask)
            .free(&claim, files)
            .err()
    }
}

/// The text of a window for the file `p` of another design.
pub fn way_text(p: &Path) -> String {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned());
    fill(
        "The folder has a file that is not from this design: {}.",
        &[&name.unwrap_or_default()],
    )
}

/// The check box that permits to replace the files.
pub fn replace_box(ui: &mut eframe::egui::Ui, on: &mut bool) {
    ui.checkbox(on, tr("Replace the files of that name"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::JobState;
    use crate::parts::Part;
    use crate::test_util::Harness;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("emb-output-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|f| f.file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    /// The state of the last job.
    fn run(st: &mut AppState) -> JobState {
        st.wait_jobs();
        st.jobs.jobs.last().unwrap().state.clone()
    }

    /// A write that fails in the middle leaves the files as they were (the
    /// review of P32).
    #[test]
    fn all_files_or_none_also_when_a_write_fails() {
        let dir = dir("all-or-none");
        let ledger = Ledger::default();
        let path = |i: usize| dir.join(format!("{i}.dst"));
        for i in 0..3 {
            std::fs::write(path(i), format!("old {i}")).unwrap();
        }
        // The last file cannot be written.
        std::fs::write(path(3), "old 3").unwrap();
        let locked = |on: bool| {
            let mut p = std::fs::metadata(path(3)).unwrap().permissions();
            p.set_readonly(on);
            std::fs::set_permissions(path(3), p).unwrap();
        };
        locked(true);
        let made: Made = (0..4).map(|i| (path(i), Some(b"new".to_vec()))).collect();
        let claim = Claim {
            replace: (0..4).map(path).collect(),
            ledger,
            ..Default::default()
        };
        assert!(put_files(made, &claim).is_err());
        for i in 0..4 {
            assert_eq!(std::fs::read(path(i)).unwrap(), format!("old {i}").as_bytes());
        }
        assert_eq!(names(&dir), ["0.dst", "1.dst", "2.dst", "3.dst"], "no other file stays");
        locked(false);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Finding 5: Output Now needs no window after a new start.
    #[test]
    fn output_now_knows_its_files_after_a_new_start() {
        let root = dir("restart");
        let (home, out) = (root.join("rose.embproj"), root.join("out"));
        std::fs::create_dir_all(&out).unwrap();
        let start = |open: bool| {
            let mut h = Harness::new();
            h.st.output_files = Ledger::new(Some(root.join("list/output-files.json")));
            let mut s = h.st.settings.clone();
            s.output.order_in_names = true;
            h.st.settings = s;
            h.st.save_profile("Topaz", Some(out.clone()));
            if open {
                h.st.open_path(&home);
                assert_eq!(h.st.file_path.as_ref(), Some(&home));
            } else {
                let mut o = h.st.order();
                o.number = "A-7".into();
                h.st.set_order(o);
                assert!(h.st.save_to(&home));
            }
            h
        };
        for open in [false, true, true] {
            let mut h = start(open);
            h.st.doc.edit("Notes", |d| d.notes.push('x'));
            h.st.output_now();
            assert!(h.st.output.is_none(), "no window, open: {open}");
            assert_eq!(run(&mut h.st), JobState::Done);
            let copy = emb_model::project::load(&out.join("rose.embproj")).unwrap();
            assert_eq!(&copy.notes, &h.st.doc.design().notes);
        }
        assert!(names(&out).contains(&"A-7 rose.vp3".into()), "{:?}", names(&out));
        // Another program changed the copy: the window asks.
        let mut other = Design::new("rose");
        other.notes = "of another person".into();
        emb_model::project::save(&other, &out.join("rose.embproj")).unwrap();
        let mut h = start(true);
        h.st.output_now();
        assert!(h.st.output.is_some());
        std::fs::remove_dir_all(&root).ok();
    }

    /// Finding 4: the names with the prefix, and machine files with no
    /// project beside them.
    #[test]
    fn a_machine_file_of_another_design_stays() {
        let out = dir("machine");
        std::fs::write(out.join("RF rose.vp3"), "other").unwrap();
        let mut h = Harness::new();
        h.st.settings.output.name_prefix = "RF ".into();
        assert_eq!(h.st.output_in_the_way(&out, "rose"), Some(out.join("RF rose.vp3")));
        let e = h.st.queue_output_design(&out, "rose", false).unwrap_err();
        assert!(e.contains("RF rose.vp3"), "{e}");
        assert_eq!(names(&out), ["RF rose.vp3"], "no project file");
        assert!(h.st.file_path.is_none());
        h.st.settings.output_folder = Some(out.clone());
        h.st.output = None;
        h.st.doc.edit("Name", |d| d.name = "rose".into());
        h.st.output_now();
        assert!(h.st.output.is_some(), "the window asks");
        assert_eq!(std::fs::read(out.join("RF rose.vp3")).unwrap(), b"other");
        // The user permits it, and then it is a file of the design.
        h.st.queue_output_design(&out, "rose", true).unwrap();
        assert_eq!(run(&mut h.st), JobState::Done);
        assert_ne!(std::fs::read(out.join("RF rose.vp3")).unwrap(), b"other");
        assert_eq!(h.st.output_in_the_way(&out, "rose"), None);
        std::fs::remove_dir_all(&out).ok();
    }

    /// Finding 3: two selections, and the parts of two designs.
    #[test]
    fn two_parts_have_two_names() {
        let out = dir("parts");
        let mut h = Harness::new();
        let ids: Vec<_> = h.st.doc.design().objects().iter().map(|o| o.id).collect();
        // The second one starts before the first one is written.
        for id in [ids[0], ids[1], ids[0]] {
            h.st.selection.set(id);
            h.st.queue_output_part(&out, "rose", Part::Selection).unwrap();
        }
        assert_eq!(run(&mut h.st), JobState::Done);
        let vp3 = |out: &Path| {
            names(out)
                .into_iter()
                .filter(|n| n.ends_with(".vp3"))
                .collect::<Vec<_>>()
        };
        assert_eq!(vp3(&out), ["rose part 2.vp3", "rose part.vp3"]);
        let first = std::fs::read(out.join("rose part.vp3")).unwrap();
        let mut other = Harness::new();
        other.st.selection.set(ids[0]);
        other.st.queue_output_part(&out, "rose", Part::Selection).unwrap();
        assert_eq!(run(&mut other.st), JobState::Done);
        assert_eq!(vp3(&out).len(), 3);
        assert_eq!(std::fs::read(out.join("rose part.vp3")).unwrap(), first);
        std::fs::remove_dir_all(&out).ok();
    }

    /// Finding 7: two programs with one next number, and a file that comes
    /// while the job waits.
    #[test]
    fn a_number_that_another_program_took_is_passed() {
        let out = dir("number");
        let mut h = Harness::new();
        h.st.settings.output.name_number = NameNumber::Only;
        h.st.settings.output.next_number = 7;
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let work: crate::jobs::Work = Box::new(move || {
            wait.recv().ok();
            Ok(Default::default())
        });
        h.st.queue_job("Wait", "", None, None, work);
        h.st.queue_output_design(&out, "rose", false).unwrap();
        let taken = output_name(h.st.doc.design(), &h.st.settings.output, "rose");
        assert_eq!(taken, "0008", "the next number of the settings");
        std::fs::write(out.join("0007.vp3"), "other program").unwrap();
        go.send(()).unwrap();
        assert_eq!(run(&mut h.st), JobState::Done);
        assert_eq!(std::fs::read(out.join("0007.vp3")).unwrap(), b"other program");
        assert!(out.join("0008.vp3").exists(), "{:?}", names(&out));
        // With no number there is no other name: nothing is written.
        h.st.settings.output.name_number = NameNumber::Off;
        let claim = h.st.output_claim(&out, "tulip", String::new());
        std::fs::write(out.join("tulip.vp3"), "came since").unwrap();
        let made: Made = vec![
            (out.join("tulip.csv"), Some(b"a".to_vec())),
            (out.join("tulip.vp3"), Some(b"b".to_vec())),
        ];
        assert_eq!(put_files(made, &claim), Err(NotPut::Taken(out.join("tulip.vp3"))));
        assert!(!out.join("tulip.csv").exists(), "all or none");
        assert_eq!(std::fs::read(out.join("tulip.vp3")).unwrap(), b"came since");
        std::fs::remove_dir_all(&out).ok();
    }

    /// The names for the question are the names of the files.
    #[test]
    fn the_planned_names_have_all_the_files() {
        let mut h = Harness::new();
        let plan = h.st.plan_view().plan.clone();
        let p = OutputProfile {
            formats: vec!["dst".into(), "vp3".into()],
            worksheet: true,
            approval: true,
            colorway_sheet: true,
            films: true,
            picture: true,
            picture_dpi: 72,
            picture_svg: true,
            sewout_gif: true,
            csv: true,
            color_files: true,
            ..OutputProfile::default()
        };
        let d = h.st.doc.design();
        let folder = Path::new("x");
        let made = crate::output::make_files(
            d,
            &plan,
            h.st.catalogs(),
            &p,
            folder,
            "a",
            crate::output::Project::Write,
        )
        .unwrap();
        let mut a: Vec<_> = made.into_iter().map(|(p, _)| p).collect();
        let mut b: Vec<_> = crate::output::planned_files(d, &h.st.machines, &p, "a", true)
            .into_iter()
            .map(|n| folder.join(n))
            .collect();
        a.sort();
        b.sort();
        assert_eq!(a, b);
    }

    /// P29: the pattern sheet is in the names, and the worksheet has its
    /// numbers only with it.
    #[test]
    fn the_pattern_sheet_goes_with_the_worksheet() {
        use emb_render::page::Op;
        let mut h = Harness::empty();
        h.st.doc
            .edit("Add", |d| *d = emb_cli::corpus::build("applique-steps").unwrap());
        let plan = h.st.plan_view().plan.clone();
        let mut p = OutputProfile {
            formats: vec!["dst".into()],
            picture: false,
            ..OutputProfile::default()
        };
        for on in [false, true] {
            p.pattern_sheet = on;
            h.st.settings.output = p.clone();
            let d = h.st.doc.design().clone();
            let folder = Path::new("x");
            let made = crate::output::make_files(
                &d,
                &plan,
                h.st.catalogs(),
                &p,
                folder,
                "a",
                crate::output::Project::Write,
            )
            .unwrap();
            let names = crate::output::planned_files(&d, &h.st.machines, &p, "a", true);
            assert_eq!(made.len(), names.len());
            assert_eq!(names.contains(&"a pattern.pdf".to_string()), on);
            let pages = h.st.preview_pages_for_test(crate::output::SheetKind::Worksheet);
            let has = |t: &str| {
                let is = |o: &Op| matches!(o, Op::Text { text, .. } if text.starts_with(t));
                pages.iter().any(|p| p.ops.iter().any(is))
            };
            assert_eq!(has("Fabric pieces"), on);
            assert_eq!(has("6. 6 color"), on);
        }
        // A design with no appliqué has no such file.
        let empty = emb_model::Design::new("e");
        assert!(!crate::output::planned_files(&empty, &h.st.machines, &p, "a", true).contains(&"a pattern.pdf".into()));
    }

    #[test]
    fn two_programs_share_the_list() {
        let root = dir("list");
        let f = root.join("list.json");
        let (a, b) = (Ledger::new(Some(f.clone())), Ledger::new(Some(f.clone())));
        let owner = |n: &str| Owner {
            names: vec![n.into()],
            part: String::new(),
        };
        let (p, q) = (root.join("p.dst"), root.join("q.dst"));
        std::fs::write(&p, "p").unwrap();
        std::fs::write(&q, "q").unwrap();
        a.record([p.as_path()], &owner("rose"));
        b.record([q.as_path()], &owner("tulip"));
        assert_eq!(a.is_of(&q, &owner("tulip")), Some(true));
        assert_eq!(b.is_of(&p, &owner("tulip")), Some(false));
        let c = Ledger::new(Some(f.clone()));
        assert_eq!(c.is_of(&p, &owner("rose")), Some(true));
        // A damaged list is an empty one.
        std::fs::write(&f, "{ bad").unwrap();
        assert_eq!(Ledger::new(Some(f)).is_of(&p, &owner("rose")), None);
        std::fs::remove_dir_all(&root).ok();
    }
}
