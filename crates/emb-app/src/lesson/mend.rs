//! What a lesson does when something is not as a step needs it (ADR 0256):
//! it keeps the design, the selection and the tool of the start of each
//! step, sees when one of them is lost, says so, and puts it back.

use emb_model::Design;

use super::*;
use crate::draw::DrawState;
use crate::selection::Selection;

/// Something is not right for this time (s) before the lesson says so: a
/// step can change it for a moment.
const TROUBLE_AFTER: f64 = 0.7;
/// The same for a button that does not show: a window can need some frames.
const MISSING_AFTER: f64 = 1.5;

/// The windows that come back show in this number of frames.
const SETTLE_FRAMES: u32 = 4;

/// A step: its stage and its number in the stage.
pub(super) type At = (usize, usize);

/// Keeps some fields of the program and puts them back.
macro_rules! windows {
    ($($field:ident: $type:ty),* $(,)?) => {
        /// The command windows of the lessons, with their values: a value
        /// that a later step set (a box that is on) would change what the
        /// step makes.
        #[derive(Debug, Clone)]
        struct Windows {
            $($field: $type),*
        }

        impl Windows {
            fn of(st: &AppState) -> Windows {
                Windows { $($field: st.$field.clone()),* }
            }

            fn put_back(&self, st: &mut AppState) {
                $(st.$field = self.$field.clone();)*
            }

            /// All of them closed, with their first values.
            fn close(st: &mut AppState) {
                $(st.$field = Default::default();)*
            }
        }
    };
}

windows! {
    decor: crate::decor::DecorWindows,
    quilting: crate::quilting::QuiltingWindow,
    alphabets_window: crate::alphabets::AlphabetsWindow,
    kerning_window: crate::kerning::KerningWindow,
    characters_window: crate::characters::CharactersWindow,
    font_sheet_window: crate::font_sheet::FontSheetWindow,
    cutwork: crate::cutwork::CutworkWindow,
    monogram_window: crate::monogram::MonogramWindow,
    motifs_window: crate::motifs::MotifsWindow,
    my_patterns: crate::my_patterns::MyPatternsWindow,
    blends: crate::blends_ui::BlendsWindow,
    families_window: crate::families::FamiliesWindow,
    team_window: crate::teamnames::TeamNamesWindow,
    fabric_dialog: Option<crate::styles::FabricDialog>,
    preview: Option<crate::output::Preview>,
    output: Option<crate::output::OutputDialog>,
    stock_window: crate::stock::StockWindow,
    show_needles: bool,
    show_quote: bool,
    show_order: bool,
    show_report: bool,
    show_compare: bool,
    show_fabric_pictures: bool,
    product_window: bool,
    doctor: crate::doctor::Doctor,
}

/// The program at the start of a step.
#[derive(Debug, Clone)]
pub(super) struct Place {
    /// The tab of the design (`AppState::doc_id`).
    doc_id: u64,
    state_id: u64,
    design: Design,
    selection: Selection,
    pub tool: Tool,
    draw: DrawState,
    thread: Option<emb_model::ThreadId>,
    sketch: Option<crate::sketch::SketchEdit>,
    windows: Windows,
    /// The Fonts window is open.
    fonts: bool,
    /// The Arrangements window and its values.
    arrange: crate::arrangements::ArrangeWindow,
    /// Hooping mode and its preview.
    hooping: (bool, bool),
}

impl Place {
    pub fn of(st: &AppState) -> Place {
        Place {
            doc_id: st.doc_id,
            state_id: st.doc.state_id(),
            design: st.doc.design().clone(),
            selection: st.selection.clone(),
            tool: st.tool,
            draw: st.draw.clone(),
            thread: st.current_thread,
            sketch: st.sketch.clone(),
            windows: Windows::of(st),
            fonts: st.fonts_window.open,
            arrange: st.artwork.arrange.clone(),
            hooping: (st.hoopings_ui.mode, st.hoopings_ui.preview),
        }
    }

    /// The parts and the points of the shape in work.
    fn drawn(&self) -> (usize, usize) {
        (self.draw.stages.len(), self.draw.points.len())
    }

    /// The points of the shape in work.
    pub fn points(&self) -> usize {
        self.sketch.as_ref().map_or(self.draw.points.len(), |s| s.clicks.len())
    }

    /// The points of the part in work are in the shape now: a new part or a
    /// new object.
    pub fn drawn_on(&self, st: &AppState) -> bool {
        st.draw.points.is_empty()
            && (st.draw.stages.len() > self.draw.stages.len()
                || st.doc.design().objects().len() > self.design.objects().len())
    }

    /// Puts the program back to this place. The change of the design is one
    /// undo step. `own`: the design is of the lesson. A design of the user
    /// stays as it is (the audit of 2026-12-23: Back to the first step
    /// put an old copy in it).
    fn put_back(&self, st: &mut AppState, close_windows: bool, own: bool) {
        if st.doc_id != self.doc_id {
            match tab_of(st, self.doc_id) {
                Some(i) => st.switch_tab(i),
                // The tab is closed: the design comes back in a new one.
                None if own => st.start_design(self.design.clone()),
                None => {}
            }
        }
        if !own {
            if st.sketch.is_none() {
                st.set_tool(self.tool);
            }
            self.put_windows_back(st);
            return;
        }
        if close_windows && let Some(d) = st.lettering_dialog.take() {
            st.finish_lettering(d, false);
        }
        // The Lettering window that is open shows its text in the design.
        if st.lettering_dialog.is_none() && st.doc.state_id() != self.state_id {
            let to = self.design.clone();
            st.doc.edit(tr("Back to the start of the step"), |d| *d = to);
        }
        st.sketch = self.sketch.clone();
        if st.tool != self.tool || st.draw.points.len() != self.draw.points.len() {
            st.set_tool(self.tool);
        }
        st.draw = self.draw.clone();
        st.selection = self.selection.clone();
        st.current_thread = self.thread;
        self.put_windows_back(st);
    }

    fn put_windows_back(&self, st: &mut AppState) {
        self.windows.put_back(st);
        st.fonts_window.open = self.fonts;
        st.artwork.arrange = self.arrange.clone();
        (st.hoopings_ui.mode, st.hoopings_ui.preview) = self.hooping;
    }

    /// An object or the picture of the design is gone.
    fn lost(&self, st: &AppState) -> bool {
        let now = st.doc.design();
        self.design.backdrop.is_some() && now.backdrop.is_none()
            || self.design.objects().iter().any(|o| now.object(o.id).is_none())
    }
}

/// A lesson goes on: the windows and the shape in work of the lesson that
/// stopped go (the steps open their windows again).
pub(super) fn start_clean(st: &mut AppState) {
    if let Some(d) = st.lettering_dialog.take() {
        st.finish_lettering(d, false);
    }
    st.wizard = None;
    st.sketch = None;
    st.draw = DrawState::default();
    st.fonts_window.open = false;
    st.show_scripts = false;
    (st.hoopings_ui.mode, st.hoopings_ui.preview) = (false, false);
    st.artwork.arrange = Default::default();
    Windows::close(st);
}

/// The tab of the open design `doc_id`.
pub(super) fn tab_of(st: &AppState, doc_id: u64) -> Option<usize> {
    st.tabs
        .iter()
        .position(|t| t.as_ref().is_some_and(|t| t.doc_id == doc_id))
}

/// Why the user cannot do the step now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trouble {
    /// Another design is in front.
    OtherTab,
    /// Another panel is in front of the canvas (the Library, the start page).
    NoCanvas,
    /// A window waits for an answer: no other button works.
    Asks,
    /// Objects or the picture of the design are gone.
    Lost,
    /// The tool of the step is off.
    Tool,
    /// Points of the shape are gone (Esc, Backspace).
    Points,
    /// Nothing is selected, and the step works on the selection.
    Selection,
    /// The button or the field of the step does not show.
    Missing,
    /// The button of the step is off.
    Off,
    /// A window is over what the step clicks.
    Covered,
    /// The user did the step, and the design is not as the step makes it.
    NotRight,
}

impl Trouble {
    /// The lesson can put it right (else only the user can).
    pub fn mends(self) -> bool {
        !matches!(self, Trouble::Asks | Trouble::Covered)
    }

    pub fn text(self) -> &'static str {
        match self {
            Trouble::OtherTab => tr("The design of the lesson is in another tab."),
            Trouble::NoCanvas => tr("The canvas is behind another tab."),
            Trouble::Asks => tr("A window waits for your answer. Answer it or close it first."),
            Trouble::Lost => tr("Something of the design is gone, and the lesson needs it."),
            Trouble::Tool => tr("The tool of this step is off now."),
            Trouble::Points => tr("Some points of the shape are gone."),
            Trouble::Selection => tr("Nothing is selected now, and this step needs the selection."),
            Trouble::Missing => tr("The lesson does not find what to click: its window or its panel is closed."),
            Trouble::Off => tr("The marked button is off now: something before this step is not as it was."),
            Trouble::Covered => tr("A window is over the marked place. Move it by its title, or close it."),
            Trouble::NotRight => tr("The design is not as this step makes it."),
        }
    }
}

/// The background work that a step can wait for.
pub(super) fn busy(st: &AppState) -> bool {
    st.wizard.as_ref().is_some_and(|w| w.working() || w.editing()) || st.fonts.scanning() || st.convert_job.is_some()
}

impl Lesson {
    pub(super) fn here(&self) -> At {
        (self.at, self.step)
    }

    /// Keeps the program as it is when the marked step starts.
    pub(super) fn arrive(&mut self, st: &AppState) {
        let at = self.here();
        if self.arrived != Some(at) {
            self.arrived = Some(at);
            let mut place = Place::of(st);
            // The points of a quick user: the step started before them.
            let early = self.early_points(st);
            if early > 0 {
                let points = &mut place.draw.points;
                points.truncate(points.len().saturating_sub(early));
                if let Some(s) = &mut place.sketch {
                    s.clicks.truncate(s.clicks.len().saturating_sub(early));
                }
                self.seen.on_marks = early;
            }
            self.places.insert(at, place);
            if std::mem::take(&mut self.checked) {
                self.right_at.insert(at);
            }
            self.trouble = None;
            self.trouble_from = None;
            self.step_window = None;
        }
    }

    /// The place at the start of the marked step.
    pub(super) fn place(&self) -> Option<&Place> {
        self.places.get(&self.here())
    }

    /// What is not right for the marked step now.
    fn wrong(&self, s: &Step, st: &AppState) -> Option<Trouble> {
        let place = self.place()?;
        if st.doc_id != place.doc_id && tab_of(st, place.doc_id).is_some() {
            return Some(Trouble::OtherTab);
        }
        if st.asks() && (s.command.is_some() || s.tab.is_some()) && self.misses.is_empty() {
            return Some(Trouble::Asks);
        }
        // (A command of the step can take objects away.)
        let began = self.hits.contains(&self.here()) || !self.seen.ran.is_empty() || s.key.as_deref() == Some("Delete");
        if !began && self.own.contains(&place.doc_id) && place.lost(st) {
            return Some(Trouble::Lost);
        }
        if !began && place.sketch.is_some() && st.sketch.is_none() {
            return Some(Trouble::Tool);
        }
        let points = s.click.is_some() || !s.clicks.is_empty();
        let draws = points || s.drag.is_some() || s.key.as_deref() == Some("Enter");
        if draws && !self.canvas_here {
            return Some(Trouble::NoCanvas);
        }
        if draws && place.sketch.is_none() {
            if st.tool != place.tool {
                return Some(Trouble::Tool);
            }
            if (st.draw.stages.len(), st.draw.points.len()) < place.drawn() {
                return Some(Trouble::Points);
            }
        }
        if draws
            && let Some(was) = &place.sketch
            && st.sketch.as_ref().is_none_or(|now| now.tool != was.tool)
        {
            return Some(Trouble::Tool);
        }
        let on_selection = s.command.is_some() || s.button.is_some() || s.set.is_some() || s.choose.is_some();
        if on_selection
            && st.sketch.is_none()
            && place.sketch.is_none()
            && !place.selection.is_empty()
            && st.selection.is_empty()
        {
            return Some(Trouble::Selection);
        }
        // (Finish of Picture to Design waits for the preview: on a slow
        // computer the design comes some seconds after the click.)
        if !self.misses.is_empty() && !busy(st) {
            return Some(Trouble::NotRight);
        }
        if self.mark_covered {
            return Some(Trouble::Covered);
        }
        if self.mark_off && !busy(st) {
            return Some(Trouble::Off);
        }
        // The window of the step is closed (a field of the same name can be
        // in another place).
        if self.window_closed && !self.hits.contains(&self.here()) {
            return Some(Trouble::Missing);
        }
        let widget = s.command.is_some()
            || s.thread.is_some()
            || s.button.is_some()
            || s.field.is_some()
            || s.set.is_some()
            || s.choose.is_some()
            || s.unfold.is_some();
        (widget && self.mark.is_none() && !busy(st)).then_some(Trouble::Missing)
    }

    /// Looks if something is not right for some time.
    pub(super) fn look_for_trouble(&mut self, st: &AppState, now: f64) {
        let wrong = self
            .current()
            .filter(|s| !self.finished && !s.test_only)
            .and_then(|s| self.wrong(s, st))
            .or(self.away.then_some(Trouble::OtherTab));
        let Some(w) = wrong else {
            (self.trouble, self.trouble_from) = (None, None);
            return;
        };
        let from = match self.trouble_from {
            Some((k, t)) if k == w => t,
            _ => {
                self.trouble_from = Some((w, now));
                now
            }
        };
        let wait = if matches!(w, Trouble::Missing | Trouble::Off) {
            MISSING_AFTER
        } else {
            TROUBLE_AFTER
        };
        self.trouble = (now - from >= wait).then_some(w);
    }

    /// The step that opened the window of the marked step.
    fn opener(&self) -> Option<At> {
        let before = |at: &At| *at < self.here();
        (0..=self.at)
            .flat_map(|k| (0..self.stages[k].steps.len()).map(move |j| (k, j)))
            .filter(before)
            .rfind(|(k, j)| {
                let s = &self.stages[*k].steps[*j];
                s.command.is_some() && !s.check_only || s.expect.as_ref().is_some_and(|e| e.window.is_some())
            })
    }

    /// Goes back to the step `to` with the program as it was there.
    pub(super) fn go_back_to(&mut self, st: &mut AppState, to: At) {
        let other_step = to != self.here();
        // The place of the step, or of the nearest step before it in its
        // stage (a step that was done already has none).
        let place = self.places.range((to.0, 0)..=to).next_back().map(|(_, p)| p.clone());
        self.go(to.0);
        self.step = to.1;
        self.doc = None;
        self.places.retain(|at, _| *at <= to);
        if let Some(p) = place {
            p.put_back(st, other_step, self.own.contains(&p.doc_id));
            // The design came back in a new tab: it is the design of the
            // steps before too.
            if st.doc_id != p.doc_id && self.own.remove(&p.doc_id) {
                self.known.insert(st.doc_id);
                self.own.insert(st.doc_id);
                for q in self.places.values_mut().filter(|q| q.doc_id == p.doc_id) {
                    q.doc_id = st.doc_id;
                }
            }
        }
        self.settle = SETTLE_FRAMES;
    }

    /// Puts right what is not right for the marked step.
    pub(super) fn mend(&mut self, st: &mut AppState) {
        let Some(trouble) = self.trouble.take() else { return };
        if self.away {
            if let Some(i) = self.doc.and_then(|d| tab_of(st, d)) {
                st.switch_tab(i);
            }
            // The other tab came before the marked step began, and a window
            // ends at a change of the design (ADR 0318): its command again.
            let in_window = self.current().is_some_and(|s| {
                s.choose.is_some() || s.set.is_some() || s.field.is_some() || s.button.is_some() || s.unfold.is_some()
            });
            if in_window
                && self.place().is_none()
                && let Some(to) = self.opener()
            {
                self.go_back_to(st, to);
            }
            return;
        }
        if trouble == Trouble::NoCanvas {
            st.focus_canvas = true;
            return;
        }
        // Object Properties is behind another panel (all the panels are in
        // one group on a phone): it comes in front, and the step goes on.
        if trouble == Trouble::Missing
            && !self.window_closed
            && !st.selection.is_empty()
            && !st.open_tabs.contains(&crate::app::Tab::Properties)
            && self
                .current()
                .is_some_and(|s| s.set.is_some() || s.choose.is_some() || s.button.is_some() || s.unfold.is_some())
        {
            st.focus_properties = true;
            return;
        }
        // The same step again: what is wrong came before it (the design was
        // changed at a step with no check). Back to a step that started with
        // a checked design, and one more each time.
        let here = self.here();
        let times = self.mended.entry(here).or_insert(0);
        let back = *times;
        *times += 1;
        let to = match trouble {
            _ if back > 0 => *self.right_at.range(..here).rev().nth(back - 1).unwrap_or(&(0, 0)),
            // The window opens again with its command.
            Trouble::Missing => self.opener().unwrap_or((self.at, 0)),
            _ => here,
        };
        self.go_back_to(st, to);
        self.note = None;
    }
}
