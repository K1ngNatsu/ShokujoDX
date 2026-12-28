//! Machine functions at a stitch of an object (P26, ADR 0280): the commands
//! that add them at the stitch cursor, their list in Object Properties and
//! their marks on the canvas.

use std::collections::{HashMap, HashSet};

use eframe::egui::{self, Color32};
use emb_model::{Design, FunctionKind, ObjectId, ObjectKind, StitchFunction, StitchKind, ThreadId};
use emb_stitch::StitchPlan;

use crate::app::AppState;
use crate::i18n::tr;
use crate::kit::field;

/// A command of the panel **At the Stitch Cursor**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtStitch {
    Stop,
    Trim,
    Color,
    EmptyStitches,
    EmptyJumps,
    NeedleOut,
    NeedleIn,
    /// The selected objects sew inside the object at the stitch cursor.
    Object,
    /// Takes the functions at the stitch cursor away.
    Clear,
}

/// The name of a function, as the lists show it.
pub fn name(k: &FunctionKind) -> &'static str {
    match k {
        FunctionKind::Stop { .. } => tr("Stop"),
        FunctionKind::Trim => tr("Trim"),
        FunctionKind::Color { .. } => tr("Color change"),
        FunctionKind::EmptyStitches { .. } => tr("Empty stitches"),
        FunctionKind::EmptyJumps { .. } => tr("Empty jumps"),
        FunctionKind::NeedleOut => tr("Needle out"),
        FunctionKind::NeedleIn => tr("Needle in"),
        FunctionKind::Object { .. } => tr("Object inside"),
    }
}

/// A short text for the functions at the stitches of an object, for the
/// Sequence panel.
pub fn summary(list: &[StitchFunction]) -> String {
    let count = |f: fn(&FunctionKind) -> bool| list.iter().filter(|x| f(&x.kind)).count();
    let mut parts = Vec::new();
    let colors = count(|k| matches!(k, FunctionKind::Color { .. }));
    if colors > 0 {
        parts.push(crate::kit::count(
            colors,
            "1 color change inside",
            "{} color changes inside",
        ));
    }
    let stops = count(|k| matches!(k, FunctionKind::Stop { .. }));
    if stops > 0 {
        parts.push(crate::kit::count(stops, "1 stop inside", "{} stops inside"));
    }
    let trims = count(|k| matches!(k, FunctionKind::Trim));
    if trims > 0 {
        parts.push(crate::kit::count(trims, "1 trim inside", "{} trims inside"));
    }
    let empty = count(|k| k.count().is_some());
    if empty > 0 {
        parts.push(tr("empty stitches or jumps").to_string());
    }
    if count(|k| matches!(k, FunctionKind::NeedleOut)) > 0 {
        parts.push(tr("needle out").to_string());
    }
    let objects = count(|k| matches!(k, FunctionKind::Object { .. }));
    if objects > 0 {
        parts.push(crate::kit::count(objects, "1 object inside", "{} objects inside"));
    }
    parts.join(", ")
}

/// For the records of `plan` that a function at a stitch or a stop made, a
/// text that says more than the kind of the record.
pub fn record_texts(plan: &StitchPlan, d: &Design) -> HashMap<usize, String> {
    let mut out: HashMap<usize, String> = HashMap::new();
    // (Some functions can be at one record: a stop with two notes.)
    let mut add = |record: usize, text: String| {
        let all = out.entry(record).or_default();
        if !all.is_empty() {
            all.push_str("; ");
        }
        all.push_str(&text);
    };
    let noted: HashSet<(ObjectId, Option<usize>)> = (plan.stops.iter())
        .filter(|s| s.text(d) != tr("Stop"))
        .map(|s| (s.object, s.function))
        .collect();
    for f in plan
        .functions
        .iter()
        .filter(|f| !noted.contains(&(f.object, Some(f.index))))
    {
        let made = d.object(f.object).and_then(|o| o.stitch_functions.get(f.index));
        if let Some(k) = made {
            let mut text = crate::i18n::fill("{} at a stitch", &[&name(&k.kind)]);
            if let Some(n) = k.kind.count() {
                text = format!("{text} ×{n}");
            }
            add(f.record, text);
        }
    }
    for s in &plan.stops {
        let text = s.text(d);
        if text != tr("Stop") {
            add(s.record, format!("{}: {text}", tr("Stop")));
        }
    }
    out
}

impl AppState {
    /// The object under the stitch cursor and the place of a function there.
    fn place_at_cursor(&mut self) -> Option<(ObjectId, emb_model::StitchPlace)> {
        let i = self.cursor?;
        let plan = self.plan_view().plan.clone();
        let mut cache = std::mem::take(&mut self.stitch_cache);
        let place = emb_stitch::function_place(self.doc.design(), &mut cache, &plan, i);
        self.stitch_cache = cache;
        place
    }

    /// The number of colors that the design sews one after the other. An
    /// object can change its thread inside, so with such an object it is the
    /// number of the stitch plan that shows.
    pub fn sewn_colors(&self) -> usize {
        let d = self.doc.design();
        let inside = d.objects().iter().any(|o| o.threads().len() > 1);
        match self.plan_view.as_ref().filter(|_| inside) {
            Some(pv) => pv.plan.stitches.threads.len(),
            None => d.sewn_color_blocks().len(),
        }
    }

    /// The thread for a new color change of object `id`: the current thread,
    /// if it is not the one of the object; else another thread of the
    /// design; else a new one.
    fn thread_to_change_to(&self, id: ObjectId) -> Option<ThreadId> {
        let d = self.doc.design();
        let last = d.object(id)?.last_thread();
        let other = |t: &ThreadId| *t != last && d.thread(*t).is_some();
        self.current_thread
            .filter(other)
            .or_else(|| d.used_threads().into_iter().find(|t| other(t)))
            .or_else(|| d.threads.iter().map(|t| t.id).find(other))
    }

    /// Does a command of the panel **At the Stitch Cursor**.
    pub fn at_stitch(&mut self, cmd: AtStitch) {
        let Some((id, place)) = self.place_at_cursor() else {
            self.message = tr("Move the stitch cursor into an object first (View > Stitch Cursor).").into();
            return;
        };
        // A locked object does not change, and neither does one that the user
        // does not see.
        let free = |o: &emb_model::DesignObject| !o.locked && self.view_filter.shows(o);
        if !self.doc.design().object(id).is_some_and(free) {
            self.message =
                tr("The object at the stitch cursor is locked or hidden. Unlock it or show it first.").into();
            return;
        }
        if cmd == AtStitch::Object {
            self.insert_at_stitch(id, place);
            return;
        }
        self.selection.set(id);
        if cmd == AtStitch::Clear {
            self.clear_at(id, place);
            return;
        }
        let full = self
            .doc
            .design()
            .object(id)
            .is_none_or(|o| o.stitch_functions.len() >= StitchFunction::MAX);
        if full {
            self.message = tr("The object has too many functions.").into();
            return;
        }
        let thread = self.thread_to_change_to(id);
        self.doc.edit(tr("Add a function at a stitch"), |d| {
            let kind = match cmd {
                AtStitch::Stop => FunctionKind::Stop { note: String::new() },
                AtStitch::Trim | AtStitch::Clear | AtStitch::Object => FunctionKind::Trim,
                AtStitch::EmptyStitches => FunctionKind::EmptyStitches { count: 3 },
                AtStitch::EmptyJumps => FunctionKind::EmptyJumps { count: 1 },
                AtStitch::NeedleOut => FunctionKind::NeedleOut,
                AtStitch::NeedleIn => FunctionKind::NeedleIn,
                AtStitch::Color => FunctionKind::Color {
                    thread: thread.unwrap_or_else(|| {
                        // A design with one thread: a color that shows on it.
                        let dark = d.threads.first().is_some_and(|t| emb_model::Lab::of(t.color).l < 50.0);
                        let c = if dark { 235 } else { 20 };
                        d.thread_for_color(emb_model::Rgb(c, c, c))
                    }),
                },
            };
            if let Some(o) = d.object_mut(id) {
                o.stitch_functions.push(StitchFunction::new(place, kind));
            }
        });
        let index = self.doc.design().object(id).map_or(0, |o| o.stitch_functions.len() - 1);
        let plan = self.plan_view().plan.clone();
        self.message = match plan.functions.iter().find(|f| f.object == id && f.index == index) {
            Some(f) => {
                // The cursor goes with the function.
                self.cursor = Some(f.record);
                match cmd {
                    AtStitch::Stop => tr("The machine stops here. Object Properties has a note for the operator."),
                    AtStitch::Color => tr("The object changes its color here. Object Properties has the thread."),
                    AtStitch::EmptyStitches | AtStitch::EmptyJumps => {
                        tr("Object Properties has the number of empty stitches or jumps.")
                    }
                    AtStitch::NeedleOut => {
                        tr("The needle stays out from here, up to Needle In or to the end of the object.")
                    }
                    AtStitch::NeedleIn => tr("The needle goes in again from here."),
                    AtStitch::Trim | AtStitch::Clear | AtStitch::Object => {
                        tr("The machine trims here, and the object goes on.")
                    }
                }
            }
            None if cmd == AtStitch::NeedleIn => tr("The needle is in the fabric here already."),
            None => tr("The function has no effect at this stitch (the start or the end of the object)."),
        }
        .into();
    }

    /// The selected objects sew inside object `host`, at the stitch cursor.
    fn insert_at_stitch(&mut self, host: ObjectId, place: emb_model::StitchPlace) {
        let guests: Vec<ObjectId> = self.selected().into_iter().filter(|id| *id != host).collect();
        if guests.is_empty() {
            self.message =
                tr("Select the objects to sew here: not the object at the stitch cursor, but the ones to put in it.")
                    .into();
            return;
        }
        // (With an error the design and its history stay as they are.)
        let n = self.doc.try_edit(tr("Sew Objects Here"), |d| {
            let n = d.insert_into(host, place, &guests);
            if n == 0 {
                return Err(());
            }
            let inside = d.inserted();
            for id in &guests {
                if inside.get(id).is_some_and(|i| i.host == host)
                    && let Some(o) = d.object_mut(*id)
                    && matches!(o.kind, ObjectKind::Fill { .. } | ObjectKind::Satin { .. })
                {
                    // Its end near the place where the other object goes on.
                    o.end = o.end.or(Some(place.at));
                }
            }
            Ok(n)
        });
        let Ok(n) = n else {
            self.message =
                tr("These objects cannot sew here: they do not sew, or the object at the cursor sews inside them.")
                    .into();
            return;
        };
        let plan = self.plan_view().plan.clone();
        let spans: Vec<_> = plan.spans.iter().filter(|s| guests.contains(&s.object)).collect();
        // A trim on the way there or back, with no change of the thread.
        let recs = &plan.stitches.records;
        let trims = |mut r: std::ops::Range<usize>| {
            let mut trim = false;
            let ok = r.all(|i| {
                trim |= recs[i].kind == StitchKind::Trim;
                recs[i].kind != StitchKind::ColorChange
            });
            ok && trim
        };
        let cut = spans.iter().any(|s| {
            let k = plan.spans.iter().position(|x| x == *s).unwrap_or(0);
            let before = k.checked_sub(1).map(|j| plan.spans[j].records.end..s.records.start);
            let after = plan.spans.get(k + 1).map(|x| s.records.end..x.records.start);
            before.into_iter().chain(after).any(trims)
        });
        if let Some(s) = spans.first() {
            self.cursor = Some(s.records.start);
        }
        let d = self.doc.design();
        let number = d.index_of(host).map_or(0, |i| i + 1);
        let mut text = match n {
            1 => crate::i18n::fill("The object sews inside object #{} now.", &[&number]),
            n => crate::i18n::fill("{} objects sew inside object #{} now.", &[&n, &number]),
        };
        if cut {
            text = format!(
                "{text} {}",
                tr("The way there or back is long, so the machine trims. The trim mode Travel stitches sews it.")
            );
        }
        self.message = text;
    }

    /// Adds to the message of a command that joined objects that `n` color
    /// changes at stitches went.
    pub fn tell_lost_functions(&mut self, n: usize) {
        if n == 0 {
            return;
        }
        let text = crate::i18n::fill(
            "Color changes at stitches that went: {}. The joined object has another sew order.",
            &[&n],
        );
        self.message = format!("{} {text}", self.message).trim().to_string();
    }

    /// Takes away the functions of object `id` at `place`; with none there,
    /// all of its functions at stitches.
    fn clear_at(&mut self, id: ObjectId, place: emb_model::StitchPlace) {
        let Some(o) = self.doc.design().object(id) else { return };
        let here = |f: &StitchFunction| f.place.at.distance(place.at) < 0.1 && f.place.under == place.under;
        let any_here = o.stitch_functions.iter().any(here);
        let n = o.stitch_functions.iter().filter(|f| !any_here || here(f)).count();
        if n == 0 {
            self.message = tr("The object has no functions at stitches.").into();
            return;
        }
        self.doc.edit(tr("Remove functions at stitches"), |d| {
            if let Some(o) = d.object_mut(id) {
                o.stitch_functions.retain(|f| any_here && !here(f));
            }
        });
        self.message = crate::i18n::fill("Removed functions at stitches: {}", &[&n]);
    }

    /// Changes the functions at the stitches of object `id`; the changes of
    /// one `key` are one undo step until the merge ends.
    fn edit_stitch_functions(&mut self, id: ObjectId, key: Option<&str>, f: impl FnOnce(&mut Design)) {
        let label = tr("Change functions at stitches");
        match key {
            Some(k) => {
                let key = emb_model::MergeKey::new(format!("{}:{k}", id.0));
                self.doc.edit_merged(label, key, f);
            }
            None => self.doc.edit(label, f),
        }
    }
}

/// What a click in the list does.
enum Click {
    Go(usize),
    Remove(usize),
}

/// The functions at the stitches of the selected object, in the part
/// **Machine Functions** of Object Properties.
pub fn section(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId) {
    let d = st.doc.design();
    let Some(o) = d.object(id) else { return };
    let list = o.stitch_functions.clone();
    if let Some(host) = d.inserted().get(&id).map(|i| i.host) {
        let text = inside_text(d, host);
        ui.horizontal(|ui| {
            ui.label(text);
            if ui
                .button(tr("On Its Own"))
                .on_hover_text(tr("The object sews at its own place in the sew order again."))
                .clicked()
            {
                st.doc.edit(tr("On Its Own"), |d| d.free_inserted(id));
            }
        });
    }
    ui.horizontal(|ui| {
        field(ui, tr("At a stitch"));
        ui.menu_button(tr("Add"), |ui| {
            for c in [
                AtStitch::Stop,
                AtStitch::Trim,
                AtStitch::Color,
                AtStitch::EmptyStitches,
                AtStitch::EmptyJumps,
                AtStitch::NeedleOut,
                AtStitch::NeedleIn,
                AtStitch::Object,
            ] {
                let (name, tip) = (menu_name(c), menu_tip(c));
                if ui
                    .add_enabled(st.cursor.is_some(), egui::Button::new(name))
                    .on_hover_text(tip)
                    .on_disabled_hover_text(tr("Turn the stitch cursor on first."))
                    .clicked()
                {
                    st.at_stitch(c);
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text(tr(
            "A machine function at one stitch of the object, with no split: at the place of the stitch cursor. It stays at the nearest stitch when the object changes.",
        ));
    });
    if list.is_empty() {
        return;
    }
    let plan = st.shown_plan().plan.clone();
    let record = |k: usize| {
        plan.functions
            .iter()
            .find(|f| f.object == id && f.index == k)
            .map(|f| f.record)
    };
    // In sew order.
    let mut order: Vec<usize> = (0..list.len()).collect();
    order.sort_by_key(|&k| record(k).unwrap_or(usize::MAX));
    let mut click = None;
    let row = |ui: &mut egui::Ui| {
        for &k in &order {
            row(ui, st, id, &list, k, record(k), &mut click);
        }
    };
    if list.len() > 8 {
        egui::ScrollArea::vertical()
            .id_salt("stitch_functions")
            .max_height(220.0)
            .show(ui, row);
    } else {
        ui.scope(row);
    }
    match click {
        Some(Click::Go(i)) => {
            st.cursor = Some(i);
            st.show_plan = true;
        }
        Some(Click::Remove(k)) => st.edit_stitch_functions(id, None, |d| {
            if let Some(o) = d.object_mut(id)
                && k < o.stitch_functions.len()
            {
                o.stitch_functions.remove(k);
            }
        }),
        None => {}
    }
}

/// "sews inside #3 Name", for an object that sews inside `host`.
pub fn inside_text(d: &Design, host: ObjectId) -> String {
    let n = d.index_of(host).map_or(0, |i| i + 1);
    let name = d.object(host).map(object_name).unwrap_or_default();
    crate::i18n::fill("sews inside #{} {}", &[&n, &name])
}

fn object_name(o: &emb_model::DesignObject) -> String {
    o.name.clone().unwrap_or_else(|| tr(o.type_name()).to_string())
}

/// One function: its name (a click goes to its stitch), its setting, and
/// the button that takes it away.
fn row(
    ui: &mut egui::Ui,
    st: &mut AppState,
    id: ObjectId,
    list: &[StitchFunction],
    k: usize,
    record: Option<usize>,
    click: &mut Option<Click>,
) {
    ui.horizontal(|ui| {
        let kind = &list[k].kind;
        let text = match record {
            Some(i) => format!("{} {}", name(kind), i + 1),
            None => name(kind).to_string(),
        };
        let go = ui
            .add_enabled(record.is_some(), egui::Button::new(text).small())
            .on_hover_text(tr(
                "Move the stitch cursor to this function (the number of its record).",
            ))
            .on_disabled_hover_text(tr(
                "No effect: the function is at the start or the end of the object, or the thread is there already.",
            ));
        if let Some(i) = record.filter(|_| go.clicked()) {
            *click = Some(Click::Go(i));
        }
        match kind {
            FunctionKind::Stop { note } => {
                let mut text = note.clone();
                let w = (ui.available_width() - 30.0).max(60.0);
                let r = ui
                    .add(
                        egui::TextEdit::singleline(&mut text)
                            .desired_width(w)
                            .char_limit(StitchFunction::MAX_NOTE)
                            .hint_text(tr("Note for the operator")),
                    )
                    .on_hover_text(tr("What the operator does at the stop. The worksheet shows it."));
                if r.changed() {
                    st.edit_stitch_functions(id, Some(&format!("note{k}")), |d| {
                        if let Some(FunctionKind::Stop { note }) = d
                            .object_mut(id)
                            .and_then(|o| o.stitch_functions.get_mut(k))
                            .map(|f| &mut f.kind)
                        {
                            *note = text;
                        }
                    });
                }
                if r.lost_focus() {
                    st.doc.end_merge();
                }
            }
            FunctionKind::Color { thread } => {
                let t = st.doc.design().thread(*thread);
                let now = t.map_or(emb_model::Rgb(0, 0, 0), |t| t.color);
                let name = t.map(|t| t.name.clone()).unwrap_or_default();
                let size = ui.spacing().interact_size.y;
                let resp = crate::color_pick::swatch(ui, now, size, false, tr("Change the color"));
                if let Some(pick) = crate::color_pick::color_box(&resp, now, true, false) {
                    st.give_function_thread(id, k, pick);
                }
                ui.add(egui::Label::new(name).truncate());
            }
            FunctionKind::EmptyStitches { count } | FunctionKind::EmptyJumps { count } => {
                let mut n = *count;
                let r = ui
                    .add(
                        crate::workspace::drag(&mut n)
                            .range(1..=FunctionKind::MAX_EMPTY)
                            .speed(0.1),
                    )
                    .on_hover_text(tr("How many. Many machines trim at a row of empty jumps, often at 3."));
                if r.changed() {
                    st.edit_stitch_functions(id, Some(&format!("count{k}")), |d| {
                        if let Some(FunctionKind::EmptyStitches { count } | FunctionKind::EmptyJumps { count }) = d
                            .object_mut(id)
                            .and_then(|o| o.stitch_functions.get_mut(k))
                            .map(|f| &mut f.kind)
                        {
                            *count = n;
                        }
                    });
                }
                if r.drag_stopped() || r.lost_focus() {
                    st.doc.end_merge();
                }
            }
            FunctionKind::Object { id } => {
                let d = st.doc.design();
                let n = d.index_of(*id).map_or(0, |i| i + 1);
                let name = d.object(*id).map(object_name).unwrap_or_default();
                let r = ui
                    .add(egui::Button::new(format!("#{n} {name}")).small().truncate())
                    .on_hover_text(tr("Select the object that sews here."));
                if r.clicked() {
                    st.selection.set(*id);
                }
            }
            FunctionKind::Trim | FunctionKind::NeedleOut | FunctionKind::NeedleIn => {}
        }
        let r = ui
            .add(egui::Button::new(egui_phosphor::regular::X).small().frame(false))
            .on_hover_text(tr("Remove the function"));
        if crate::a11y::named(r, tr("Remove the function")).clicked() {
            *click = Some(Click::Remove(k));
        }
    });
}

impl AppState {
    /// Gives the color change `k` of object `id` the picked thread.
    fn give_function_thread(&mut self, id: ObjectId, k: usize, pick: crate::color_pick::Pick) {
        // The thread of the next objects does not change.
        let current = self.current_thread;
        let chart = self.chart().cloned();
        self.edit_stitch_functions(id, None, |d| {
            let t = crate::color_pick::thread_of_pick(d, pick, chart.as_ref());
            if let Some(x) = d
                .object_mut(id)
                .and_then(|o| o.stitch_functions.get_mut(k))
                .and_then(StitchFunction::thread_mut)
            {
                *x = t;
            }
        });
        self.current_thread = current;
    }
}

/// The name of a command in the menu of the panel.
pub fn menu_name(c: AtStitch) -> &'static str {
    match c {
        AtStitch::Stop => tr("Stop Here"),
        AtStitch::Trim => tr("Trim Here"),
        AtStitch::Color => tr("Change Color Here"),
        AtStitch::EmptyStitches => tr("Empty Stitches"),
        AtStitch::EmptyJumps => tr("Empty Jumps"),
        AtStitch::NeedleOut => tr("Needle Out"),
        AtStitch::NeedleIn => tr("Needle In"),
        AtStitch::Object => tr("Sew Objects Here"),
        AtStitch::Clear => tr("Remove Functions Here"),
    }
}

/// The tooltip of a command.
pub fn menu_tip(c: AtStitch) -> &'static str {
    match c {
        AtStitch::Stop => tr(
            "The machine stops at the stitch cursor, in the middle of the object. A note tells the operator what to do.",
        ),
        AtStitch::Trim => tr("Lock stitches and a trim at the stitch cursor. The object goes on at the same place."),
        AtStitch::Color => tr(
            "The object goes on with another thread from the stitch cursor. The next object has its own thread again.",
        ),
        AtStitch::EmptyStitches => tr(
            "The needle goes more times in the same hole at the stitch cursor, for example to hold the thread. Object Properties has the number.",
        ),
        AtStitch::EmptyJumps => tr(
            "Jumps with no move at the stitch cursor: a command for some industrial machines. DST, TAP, EXP, XXX and U01 files keep them.",
        ),
        AtStitch::NeedleOut => tr(
            "From the stitch cursor the frame moves along the object with no stitches, up to Needle In or to the end of the object. The thread is not cut: add a trim for that.",
        ),
        AtStitch::NeedleIn => tr("The object sews again from the stitch cursor, after Needle Out."),
        AtStitch::Object => tr(
            "The selected objects sew inside the object at the stitch cursor, which then goes on: with the same thread there is no extra trim. First set the stitch cursor, then select the objects.",
        ),
        AtStitch::Clear => {
            tr("Remove the functions at the stitch cursor. With none there: all functions at stitches of the object.")
        }
    }
}

/// The mark of a function at a stitch on the canvas.
pub fn mark_of(k: &FunctionKind) -> (&'static str, Color32) {
    match k {
        FunctionKind::Stop { .. } => ("S", Color32::from_rgb(200, 140, 20)),
        FunctionKind::Trim => ("✂", Color32::from_rgb(200, 60, 60)),
        FunctionKind::Color { .. } => ("C", Color32::from_rgb(40, 120, 200)),
        FunctionKind::EmptyStitches { .. } => ("E", Color32::from_rgb(110, 90, 170)),
        FunctionKind::EmptyJumps { .. } => ("J", Color32::from_rgb(110, 90, 170)),
        FunctionKind::NeedleOut => (egui_phosphor::regular::ARROW_UP, Color32::from_rgb(30, 130, 90)),
        FunctionKind::NeedleIn => (egui_phosphor::regular::ARROW_DOWN, Color32::from_rgb(30, 130, 90)),
        FunctionKind::Object { .. } => (egui_phosphor::regular::SIGN_IN, Color32::from_rgb(150, 80, 40)),
    }
}

/// The mark of a function record on the canvas: its letter and color.
pub fn mark(k: StitchKind) -> Option<(&'static str, Color32)> {
    match k {
        StitchKind::Trim => Some(("✂", Color32::from_rgb(200, 60, 60))),
        StitchKind::ColorChange => Some(("C", Color32::from_rgb(40, 120, 200))),
        StitchKind::Stop => Some(("S", Color32::from_rgb(200, 140, 20))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use emb_model::StitchDesign;

    use super::*;
    use crate::test_util::Harness;

    /// The harness with the stitch cursor in the middle of its first object.
    fn at_middle() -> (Harness, ObjectId) {
        let mut h = Harness::new();
        let id = h.id(0);
        let span =
            h.st.plan_view()
                .plan
                .spans
                .iter()
                .find(|s| s.object == id)
                .unwrap()
                .records
                .clone();
        h.st.cursor = Some((span.start + span.end) / 2);
        (h, id)
    }

    fn count(s: &StitchDesign, k: StitchKind) -> usize {
        s.records.iter().filter(|r| r.kind == k).count()
    }

    #[test]
    fn selected_objects_sew_at_the_cursor() {
        let (mut h, host) = at_middle();
        let trims = |h: &mut Harness| count(&h.st.plan_view().plan.stitches, StitchKind::Trim);
        // No other object is selected.
        h.st.selection.set(host);
        h.st.at_stitch(AtStitch::Object);
        assert!(h.st.message.contains("Select"), "{}", h.st.message);
        // A small fill of the same thread at the cursor.
        let c = h.st.cursor_design_point().unwrap();
        let guest = h.st.doc.edit("test", |d| {
            let t = d.object(host).unwrap().thread;
            let p = |x: f64, y: f64| c + emb_geom::Point::new(x, y);
            let outer = emb_geom::Path::polygon(&[p(1.0, 1.0), p(9.0, 1.0), p(9.0, 9.0), p(1.0, 9.0)]);
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer,
                    holes: vec![],
                    params: Default::default(),
                },
            )
        });
        h.frame(vec![]);
        let before = trims(&mut h);
        h.st.selection.set(guest);
        let steps = h.st.doc.undo_len();
        h.st.at_stitch(AtStitch::Object);
        assert_eq!(h.st.doc.undo_len(), steps + 1, "{}", h.st.message);
        assert!(h.st.message.contains("inside object #1"), "{}", h.st.message);
        assert_eq!(trims(&mut h), before - 1, "no trim for it, and none at its old place");
        let plan = h.st.plan_view().plan.clone();
        let own = plan.spans.iter().filter(|s| s.object == host).count();
        assert_eq!(own, 2);
        assert_eq!(h.st.doc.design().index_of(guest), Some(1));
        // The lists and the panels show it.
        h.frame(vec![]);
        assert!(inside_text(h.st.doc.design(), host).contains("#1"));
        assert_eq!(h.st.selected(), [guest]);
        // The host cannot sew in it.
        h.st.cursor = Some(plan.spans.iter().find(|s| s.object == guest).unwrap().records.start + 5);
        h.st.selection.set(host);
        let steps = h.st.doc.undo_len();
        h.st.at_stitch(AtStitch::Object);
        assert!(h.st.message.contains("cannot"), "{}", h.st.message);
        assert_eq!(h.st.doc.undo_len(), steps, "no empty undo step");
        // Delete it: the function goes; undo brings both back.
        h.st.selection.set(guest);
        h.st.delete_selected();
        let fs = |h: &Harness| h.st.doc.design().object(host).unwrap().stitch_functions.len();
        assert_eq!(fs(&h), 0);
        h.st.undo();
        assert_eq!(fs(&h), 1);
        h.st.doc.edit("test", |d| d.free_inserted(guest));
        assert_eq!(trims(&mut h), before);
    }

    #[test]
    fn functions_at_the_cursor() {
        let (mut h, id) = at_middle();
        let before = h.st.plan_view().plan.stitches.clone();
        let undo = h.st.doc.undo_len();
        for (c, k) in [
            (AtStitch::Stop, StitchKind::Stop),
            (AtStitch::Trim, StitchKind::Trim),
            (AtStitch::Color, StitchKind::ColorChange),
        ] {
            h.st.at_stitch(c);
            let now = h.st.plan_view().plan.stitches.clone();
            assert!(count(&now, k) >= count(&before, k), "{c:?}: {}", h.st.message);
            // The cursor is at the function, in the object.
            let i = h.st.cursor.unwrap();
            assert_eq!(now.records[i].kind, k, "{c:?}");
            assert_eq!(h.st.owner_of(i), Some(id));
            assert!(h.st.cursor_text().is_some_and(|t| {
                t.contains(name(
                    &h.st
                        .doc
                        .design()
                        .object(id)
                        .unwrap()
                        .stitch_functions
                        .last()
                        .unwrap()
                        .kind,
                ))
            }));
            assert_eq!(h.st.selection.single(), Some(id));
        }
        // One undo step for each.
        assert_eq!(h.st.doc.undo_len(), undo + 3);
        let o = h.st.doc.design().object(id).unwrap();
        assert_eq!(o.threads().len(), 2);
        assert_eq!(
            summary(&o.stitch_functions),
            "1 color change inside, 1 stop inside, 1 trim inside"
        );
        // The color of the design counts, and the two threads find the object.
        assert_eq!(h.st.sewn_colors(), h.st.plan_view().plan.stitches.threads.len());
        // The marks, the list and the Stitch List draw.
        for _ in 0..2 {
            h.frame(vec![]);
        }
        h.st.at_stitch(AtStitch::Clear);
        h.st.at_stitch(AtStitch::Clear);
        assert!(h.st.doc.design().object(id).unwrap().stitch_functions.is_empty());
        assert_eq!(h.st.plan_view().plan.stitches, before);
    }

    #[test]
    fn empty_stitches_and_the_needle_out() {
        let (mut h, id) = at_middle();
        let start = h.st.cursor.unwrap();
        let before = h.st.plan_view().plan.stitches.stitch_count();
        h.st.at_stitch(AtStitch::EmptyStitches);
        assert_eq!(h.st.plan_view().plan.stitches.stitch_count(), before + 3);
        // Needle In with the needle in the fabric does nothing, and the
        // program says so.
        h.st.at_stitch(AtStitch::NeedleIn);
        assert!(h.st.message.contains("already"), "{}", h.st.message);
        h.st.doc.undo();
        h.st.cursor = Some(start - 200);
        h.st.at_stitch(AtStitch::NeedleOut);
        assert!(h.st.plan_view().plan.stitches.stitch_count() < before);
        h.st.at_stitch(AtStitch::EmptyJumps);
        // The export says what a file does not have.
        let d = h.st.doc.design();
        assert_eq!(
            crate::export::format_notes(d, &h.st.machines, ["vp3"], &Default::default()).len(),
            2
        );
        assert_eq!(
            crate::export::format_notes(d, &h.st.machines, ["jef"], &Default::default()).len(),
            1
        );
        assert!(crate::export::format_notes(d, &h.st.machines, ["dst"], &Default::default()).is_empty());
        assert!(d.object(id).unwrap().stitch_functions.len() == 3);
        for _ in 0..2 {
            h.frame(vec![]);
        }
    }

    #[test]
    fn a_note_shows_with_the_stop() {
        let (mut h, id) = at_middle();
        h.st.at_stitch(AtStitch::Stop);
        h.st.edit_stitch_functions(id, None, |d| {
            if let Some(FunctionKind::Stop { note }) = d
                .object_mut(id)
                .and_then(|o| o.stitch_functions.first_mut())
                .map(|f| &mut f.kind)
            {
                *note = "Put on the foam".into();
            }
        });
        let i = h.st.cursor.unwrap();
        let plan = h.st.plan_view().plan.clone();
        let texts = record_texts(&plan, h.st.doc.design());
        assert_eq!(texts[&i], "Stop: Put on the foam");
    }

    #[test]
    fn joined_lines_keep_stops_and_tell_of_colors() {
        let mut h = Harness::empty();
        let line = |y: f64| emb_model::ObjectKind::Running {
            path: emb_geom::Path::new()
                .move_to(emb_geom::Point::new(0.0, y))
                .line_to(emb_geom::Point::new(30.0, y)),
            params: Default::default(),
        };
        let ids = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let u = d.add_thread("Blue", emb_model::Rgb(0, 0, 200));
            let ids = [d.add_object(t, line(0.0)), d.add_object(t, line(1.0))];
            let at = |x: f64, y: f64| emb_model::StitchPlace::at(emb_geom::Point::new(x, y));
            d.object_mut(ids[1]).unwrap().stitch_functions = vec![
                StitchFunction::new(at(10.0, 1.0), FunctionKind::Stop { note: "A".into() }),
                StitchFunction::new(at(20.0, 1.0), FunctionKind::Color { thread: u }),
            ];
            ids
        });
        h.st.selection.set_all(ids);
        h.st.join_selection();
        let objs = h.st.doc.design().objects();
        assert_eq!(objs.len(), 1, "{}", h.st.message);
        assert_eq!(objs[0].stitch_functions.len(), 1);
        assert!(
            h.st.message.contains("Color changes at stitches that went: 1"),
            "{}",
            h.st.message
        );
    }

    #[test]
    fn locked_and_hidden_objects_do_not_change() {
        let all = [
            AtStitch::Stop,
            AtStitch::Trim,
            AtStitch::Color,
            AtStitch::EmptyStitches,
            AtStitch::EmptyJumps,
            AtStitch::NeedleOut,
            AtStitch::Object,
            AtStitch::Clear,
        ];
        for locked in [true, false] {
            let (mut h, id) = at_middle();
            h.st.at_stitch(AtStitch::Stop);
            let other = h.id(1);
            if locked {
                h.st.doc.edit("Lock", |d| d.object_mut(id).unwrap().locked = true);
            } else {
                h.st.selection.set(id);
                h.st.hide_selection();
            }
            let steps = h.st.doc.undo_len();
            for c in all {
                h.st.selection.set(other);
                h.st.at_stitch(c);
                assert!(h.st.message.contains("locked or hidden"), "{c:?}: {}", h.st.message);
            }
            assert_eq!(h.st.doc.undo_len(), steps);
        }
    }

    /// Weld and Lettering from Shapes say how many color changes went.
    #[test]
    fn a_weld_tells_of_lost_colors() {
        let mut h = Harness::empty();
        let square = |x: f64| ObjectKind::Fill {
            outer: emb_geom::Path::rect(emb_geom::BBox::new(
                emb_geom::Point::new(x, 0.0),
                emb_geom::Point::new(x + 10.0, 10.0),
            )),
            holes: Vec::new(),
            params: Default::default(),
        };
        let ids = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let u = d.add_thread("Blue", emb_model::Rgb(0, 0, 200));
            let ids = [d.add_object(t, square(0.0)), d.add_object(t, square(8.0))];
            let at = |x: f64| emb_model::StitchPlace::at(emb_geom::Point::new(x, 5.0));
            d.object_mut(ids[1]).unwrap().stitch_functions = vec![
                StitchFunction::new(at(12.0), FunctionKind::Trim),
                StitchFunction::new(at(14.0), FunctionKind::Color { thread: u }),
            ];
            ids
        });
        h.st.selection.set_all(ids);
        h.st.shape_selection(emb_model::ShapeOp::Weld);
        assert!(h.st.message.contains("that went: 1"), "{}", h.st.message);
        assert_eq!(h.st.doc.design().objects()[0].stitch_functions.len(), 1);
    }
}
