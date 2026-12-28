//! What a lesson keeps for later (ADR 0256): the design of a lesson that
//! stopped, so it can go on, and the settings of the user that the lesson
//! changes, so they come back.

use emb_model::{Design, ObjectId, ThreadId};
use serde::{Deserialize, Serialize};

use super::*;

/// The settings of the user that a lesson changes. They are in the settings
/// file while a lesson shows, so they come back also after a crash.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BeforeLesson {
    pub simple_mode: bool,
    pub thread_look: bool,
    pub density: bool,
    pub draw_vectors: bool,
    /// For a lesson that chooses a machine as an example.
    pub machine: Option<MachineBefore>,
}

/// The machine of the user, with its hoop and what the user set for it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MachineBefore {
    machine: Option<String>,
    hoop: Option<String>,
    recent: Vec<String>,
    needles: std::collections::BTreeMap<String, emb_model::NeedleSetup>,
    sew_times: std::collections::BTreeMap<String, emb_model::SewTimes>,
}

/// What a lesson that stopped needs with its design: the selection and the
/// thread of the next object.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LessonState {
    selected: Vec<ObjectId>,
    thread: Option<ThreadId>,
}

/// The design at the start of the stage where a lesson can go on.
#[derive(Debug, Clone)]
pub struct Kept {
    id: String,
    at: usize,
    doc_id: u64,
    state_id: u64,
    design: Design,
    state: LessonState,
}

/// The project file with the design of the lesson `id` (next to the
/// settings file).
fn kept_file(st: &AppState, id: &str) -> Option<std::path::PathBuf> {
    if !st.save_settings {
        return None;
    }
    let dir = crate::workspace::settings_path()?.parent()?.join("lessons");
    Some(dir.join(format!("{id}.{}", emb_model::project::FILE_EXTENSION)))
}

impl Lesson {
    /// The design that is in front came while the lesson shows, and it is
    /// not a file of the user: it is a design of the lesson. The lesson puts
    /// only its own designs back.
    pub(super) fn see_design(&mut self, st: &AppState) {
        if self.known.insert(st.doc_id) && st.file_path.is_none() {
            self.own.insert(st.doc_id);
        }
    }

    /// The stage `at` can start with only the design, the selection and the
    /// thread: it starts with a command, or with a click of the Select tool.
    /// (A stage to read can start when the stage after it can.)
    fn can_start(&self, at: usize, select_tool: bool) -> bool {
        let steps = self.stages[at..].iter().flat_map(|s| &s.steps);
        for s in steps.filter(|s| !s.test_only && s.acts()) {
            if s.command.is_some() || s.open.is_some() {
                return true;
            }
            if s.click.is_some() || s.drag.is_some() {
                return select_tool;
            }
            if s.tab.is_none() && s.thread.is_none() {
                return s.panel.is_some();
            }
        }
        true
    }

    /// Keeps the design at the start of a stage, if the lesson can go on
    /// from there: no shape is in work and no window has a part of it.
    /// `windows`: a window of the program is open (the next steps can need it,
    /// and only a command opens it again).
    pub(super) fn keep(&mut self, st: &mut AppState, windows: bool) {
        let clean = self.own.contains(&st.doc_id)
            && st.sketch.is_none()
            && st.lettering_dialog.is_none()
            && st.wizard.is_none()
            && st.draw.points.is_empty()
            && st.draw.stages.is_empty()
            && !st.asks()
            && !mend::busy(st);
        if !clean || !self.can_start(self.at, st.tool == Tool::Select && !windows) {
            return;
        }
        self.resume = self.at;
        let state = LessonState {
            selected: st.selection.ids().to_vec(),
            thread: st.current_thread,
        };
        st.lesson_doc = Some((self.id.clone(), st.doc_id));
        st.lesson_kept = Some(Kept {
            id: self.id.clone(),
            at: self.at,
            doc_id: st.doc_id,
            state_id: st.doc.state_id(),
            design: st.doc.design().clone(),
            state: state.clone(),
        });
        if let Some(path) = kept_file(st, &self.id) {
            let made = path.parent().is_none_or(|d| emb_geom::fs::create_dir_all(d).is_ok());
            if made && let Err(e) = emb_model::project::save(st.doc.design(), &path) {
                eprintln!("the design of the lesson is not kept: {e}");
            }
        }
        let mut s = st.settings.clone();
        s.lesson_states.insert(self.id.clone(), state);
        st.set_settings(s);
    }
}

impl AppState {
    /// The lesson `id` can go on at its stage `at`: its design is open, or
    /// it is kept (a web page keeps it until it is loaded again).
    pub fn lesson_goes_on(&self, id: &str, at: usize) -> bool {
        at > 0
            && (self.lesson_tab(id).is_some()
                || self.lesson_kept.as_ref().is_some_and(|k| k.id == id && k.at == at)
                || kept_file(self, id).is_some_and(|p| emb_geom::fs::is_file(&p))
                || Lesson::new(id, at).is_ok_and(|l| !l.opens_before(at)))
    }

    /// The tab with the design of the lesson `id` that stopped.
    fn lesson_tab(&self, id: &str) -> Option<usize> {
        let (_, doc) = self.lesson_doc.as_ref().filter(|(i, _)| i == id)?;
        if self.doc_id == *doc {
            return Some(self.active_tab);
        }
        mend::tab_of(self, *doc)
    }

    /// Opens the design of the lesson `id` as it was at the start of the
    /// stage `at`. `false`: there is none.
    pub(super) fn open_kept_lesson(&mut self, id: &str, at: usize) -> bool {
        let kept = self.lesson_kept.clone().filter(|k| k.id == id && k.at == at);
        if let Some(i) = self.lesson_tab(id) {
            if i != self.active_tab {
                self.switch_tab(i);
            }
            mend::start_clean(self);
            if let Some(k) = kept.filter(|k| k.doc_id == self.doc_id) {
                // A step was begun already: back to the start of the stage
                // (one undo step, so nothing is lost).
                if self.doc.state_id() != k.state_id {
                    let to = k.design;
                    self.doc.edit(tr("Back to the start of the step"), |d| *d = to);
                }
                self.take_lesson_state(&k.state);
            }
            return true;
        }
        let (design, state) = match kept {
            Some(k) => (k.design, k.state),
            None => {
                let Some(d) = kept_file(self, id).and_then(|p| emb_model::project::load(&p).ok()) else {
                    return false;
                };
                (d, self.settings.lesson_states.get(id).cloned().unwrap_or_default())
            }
        };
        mend::start_clean(self);
        self.start_design(design.clone());
        self.take_lesson_state(&state);
        // The next stop is in this tab.
        self.lesson_kept = Some(Kept {
            id: id.to_string(),
            at,
            doc_id: self.doc_id,
            state_id: self.doc.state_id(),
            design,
            state,
        });
        true
    }

    fn take_lesson_state(&mut self, s: &LessonState) {
        let d = self.doc.design();
        let ids: Vec<ObjectId> = s.selected.iter().copied().filter(|i| d.object(*i).is_some()).collect();
        let thread = s.thread.filter(|t| d.thread(*t).is_some());
        self.selection.set_all(ids);
        self.current_thread = thread;
    }

    /// Forgets the design of a lesson that is finished.
    pub(super) fn forget_lesson(&mut self, id: &str) {
        if let Some(path) = kept_file(self, id) {
            let _ = emb_geom::fs::remove_file(path);
        }
        self.lesson_kept = None;
        self.lesson_doc = None;
        let mut s = self.settings.clone();
        if s.lesson_states.remove(id).is_some() {
            self.set_settings(s);
        }
    }

    /// Keeps the settings of the user that the lesson changes, and sets what
    /// the lesson needs: the full ribbon, and the views off that its steps
    /// turn on. A lesson in place of another one keeps those of the first.
    pub(super) fn before_lesson(&mut self, machine: bool) {
        let mut s = self.settings.clone();
        let mut b = s.before_lesson.take().unwrap_or_default();
        b.simple_mode |= s.simple_mode;
        b.thread_look |= self.show_thread_look;
        b.density |= self.show_density;
        b.draw_vectors |= self.draw_vectors;
        if machine && b.machine.is_none() {
            b.machine = Some(MachineBefore {
                machine: s.machine.clone(),
                hoop: s.hoop.clone(),
                recent: s.recent_machines.clone(),
                needles: s.needles.clone(),
                sew_times: s.sew_times.clone(),
            });
        }
        s.before_lesson = Some(b);
        s.simple_mode = false;
        self.show_thread_look = false;
        self.show_density = false;
        self.draw_vectors = false;
        self.set_settings(s);
    }

    /// The settings of the user come back after a lesson (also when the
    /// program was closed during the lesson).
    pub fn after_lesson(&mut self) {
        let mut s = self.settings.clone();
        let Some(b) = s.before_lesson.take() else { return };
        s.simple_mode |= b.simple_mode;
        s.view.thread_look |= b.thread_look;
        s.view.density |= b.density;
        s.view.draw_vectors |= b.draw_vectors;
        self.show_thread_look |= b.thread_look;
        self.show_density |= b.density;
        self.draw_vectors |= b.draw_vectors;
        if let Some(m) = b.machine {
            s.machine = m.machine;
            s.hoop = m.hoop;
            s.recent_machines = m.recent;
            s.needles = m.needles;
            s.sew_times = m.sew_times;
        }
        self.set_settings(s);
    }
}
