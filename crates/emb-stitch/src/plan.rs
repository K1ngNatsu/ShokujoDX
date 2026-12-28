//! The stitch plan: all objects in sew order as one stitch list.
//!
//! See `docs/design/export-plan.md` (Milestone 1 decisions) for the rules:
//! routing, travel stitch or trim, lock stitches, color changes and
//! stitch-length limits. The output follows the `StitchDesign` contract:
//! mm, Y down, origin at the hoop center, design rotation applied.

use emb_geom::{Point, Transform, text};
use emb_model::{
    Design, DesignObject, FileSettings, FunctionKind, MachineProfile, ObjectId, ObjectKind, RunPass, RunStyle,
    StitchDesign, StitchFunction, StitchKind, StitchPlace, StitchRecord, Thread, ThreadId, Ties, TrimMode,
};

use std::collections::HashMap;

use emb_model::function::Inserted;

use crate::hidden::{Cover, TRAVEL_STITCH_MM};
use crate::object::{Run, RunLink, StitchCache, StitchError, StopReason};
use crate::running;

/// Lock stitches shorter than this are left out, in mm (and shorter than
/// the shortest stitch of the machine).
const MIN_LOCK_MM: f64 = 0.1;
/// A tie-off looks back at most this many needle points for a point far
/// enough for its lock stitches (the plan and the fix of machine files).
pub const LOCK_LOOK_BACK: usize = 12;

/// The shortest lock stitch of `opts`, mm: [`MIN_LOCK_MM`] or the shortest
/// stitch of the machine.
pub fn min_lock_mm(opts: &PlanOptions) -> f64 {
    opts.min_stitch_mm.max(MIN_LOCK_MM)
}

/// The length that lock stitches should have at least, mm. With a longer
/// shortest stitch of the user, the lock stitches are as long as it (a design
/// must never lose its lock stitches, ADR 0333); where there is no room for
/// it, they are as short as with no setting.
pub fn wanted_lock_mm(opts: &PlanOptions) -> f64 {
    opts.shortest_mm.max(min_lock_mm(opts))
}

/// A lock at `at`: two short stitches forward toward `toward` and back,
/// ending where they started. `None` if the stitches would be shorter than
/// [`min_lock_mm`]: shorter lock stitches hold nothing, break the thread,
/// and a machine file (0.1 mm steps) puts them all on one point. The plan
/// and the fix of machine files make their locks with it.
pub fn lock_points(at: Point, toward: Point, opts: &PlanOptions) -> Option<[Point; 4]> {
    let u = (toward - at).normalized()?;
    // With a shortest stitch of the user, all of the way to `toward`.
    let len = if opts.shortest_mm > opts.lock_mm {
        opts.shortest_mm.min(at.distance(toward))
    } else {
        opts.lock_mm.min(at.distance(toward) / 2.0)
    };
    if len < min_lock_mm(opts) {
        return None;
    }
    let q = at + u * len;
    Some([q, at, q, at])
}

/// The lock stitches at `at` with the settings `ties` of an object: as
/// [`lock_points`] where they are the standard, else as many and as long as
/// they say, but not past `toward`.
fn ties_at(at: Point, toward: Point, ties: &Ties, opts: &PlanOptions) -> Option<Vec<Point>> {
    let own = ties.length_mm > 0.0;
    let q = if own {
        let long = ties.length_mm.min(Ties::MAX_LENGTH_MM);
        let long = if opts.shortest_mm > opts.min_stitch_mm {
            long.max(opts.shortest_mm)
        } else {
            long
        };
        let len = long.min(at.distance(toward));
        if len < min_lock_mm(opts) {
            return None;
        }
        at + (toward - at).normalized()? * len
    } else {
        lock_points(at, toward, opts)?[0]
    };
    let n = match ties.stitches {
        0 => Ties::STANDARD_STITCHES,
        n => n.min(Ties::MAX_STITCHES),
    };
    // Each stitch forward has its stitch back.
    Some(
        [q, at]
            .into_iter()
            .cycle()
            .take((usize::from(n).div_ceil(2) * 2).max(2))
            .collect(),
    )
}

/// A run that starts nearer than this to the needle starts where the
/// needle is, in mm: a travel stitch to it is not made. The unit of the
/// machine files is 0.1 mm, so such a stitch can have no length in a file,
/// and the machine then makes a stitch in place. A travel stitch shorter
/// than the shortest stitch of the machine is not made either.
const SAME_PLACE_MM: f64 = 0.1;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlanOptions {
    /// Longer stitches are split into equal parts.
    pub max_stitch_mm: f64,
    /// Shorter stitches are dropped (not lock stitches, not the first stitch after a jump).
    pub min_stitch_mm: f64,
    /// The shortest stitch that the user set, if it is longer than
    /// [`PlanOptions::min_stitch_mm`]: a shorter stitch goes only if it is on
    /// the way (`emb_model::file_settings::on_the_way`), so satin keeps its
    /// crossings, and never in a cut line. 0: none.
    pub shortest_mm: f64,
    /// Same-color gaps up to this length get a travel stitch; longer gaps get a trim.
    pub trim_mm: f64,
    /// Length of tie-in and tie-off stitches.
    pub lock_mm: f64,
    /// The length of the travel stitches between objects; `None`: the
    /// standard (`Design::travel_stitch_mm`).
    pub travel_mm: Option<f64>,
    /// What the machine files of the machine have at their start and end,
    /// and if they have trims and speed codes (ADR 0333).
    pub file: FileSettings,
    /// The machine has a borer (ADR 0334). It has no thread, so its cut lines
    /// have no trims. For a machine with no borer the plan leaves the cut lines
    /// out: a needle must not sew them.
    pub borer: bool,
    /// The hoop of the design, for the place where the frame goes out to
    /// (ADR 0304). `None`: the hoop of the built-in list, if it is there.
    pub hoop: Option<emb_model::HoopPreset>,
}

impl Default for PlanOptions {
    fn default() -> Self {
        Self {
            max_stitch_mm: 12.1,
            min_stitch_mm: 0.3,
            shortest_mm: 0.0,
            trim_mm: 2.0,
            lock_mm: 0.5,
            travel_mm: None,
            file: FileSettings::default(),
            borer: false,
            hoop: None,
        }
    }
}

impl PlanOptions {
    /// These options with the trim distance of `design`, if it has one: it
    /// wins over the one of the machine (P22 Milestone 2, ADR 0169). The
    /// plan, the check of stitch objects and `emb-cli check` use it.
    pub fn for_design(&self, design: &Design) -> PlanOptions {
        PlanOptions {
            trim_mm: design.trim_gap_mm.unwrap_or(self.trim_mm),
            travel_mm: design.travel_stitch_mm.or(self.travel_mm),
            ..self.clone()
        }
    }

    /// The shortest stitch that the check asks for, mm: the one of the user or
    /// of the machine.
    pub fn check_shortest_mm(&self) -> f64 {
        self.min_stitch_mm.max(self.shortest_mm)
    }

    /// These options with the hoop of `design` from `hoops`, which can have
    /// hoops of the user.
    pub fn with_hoop(self, design: &Design, hoops: &emb_model::HoopCatalog) -> PlanOptions {
        let hoop = match &design.hoop.selection {
            emb_model::HoopSelection::Preset { id } => hoops.get(id).cloned(),
            emb_model::HoopSelection::OpenField => None,
        };
        PlanOptions { hoop, ..self }
    }

    pub fn for_machine(m: &MachineProfile) -> Self {
        let d = Self::default();
        let shortest = m.shortest_stitch_mm();
        let longer = shortest > m.min_stitch_length_mm;
        Self {
            max_stitch_mm: m.max_stitch_length_mm,
            min_stitch_mm: shortest.min(m.min_stitch_length_mm),
            shortest_mm: if longer { shortest } else { 0.0 },
            trim_mm: m.trim_gap_mm.unwrap_or(d.trim_mm),
            file: m.file.for_plan(&m.default_format),
            borer: m.borer().is_some(),
            ..d
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlanWarning {
    pub object: Option<ObjectId>,
    pub message: String,
}

/// Where one object starts and ends in the plan (output coordinates).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ObjectSpan {
    pub object: ObjectId,
    pub start: Point,
    pub end: Point,
    /// The records of the object in `StitchPlan::stitches` (with its travel
    /// and lock stitches; without the trims and jumps before it).
    pub records: std::ops::Range<usize>,
}

/// A stop of the machine in the plan, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlanStop {
    /// The index of the stop record in `StitchPlan::stitches`.
    pub record: usize,
    /// The object that asks for the stop.
    pub object: ObjectId,
    pub reason: StopReason,
    /// The number of the function at a stitch that asks for the stop
    /// (`DesignObject::stitch_functions`): it has the note.
    pub function: Option<usize>,
}

impl PlanStop {
    /// What the operator does at the stop: the note of the function, else
    /// the text of the reason.
    pub fn text(&self, design: &Design) -> String {
        let f = self
            .function
            .and_then(|i| design.object(self.object)?.stitch_functions.get(i));
        match f.map(|f| &f.kind) {
            Some(FunctionKind::Stop { note }) if !note.trim().is_empty() => {
                note.trim().chars().take(StitchFunction::MAX_NOTE).collect()
            }
            _ => match (self.reason, design.cord_of(self.object)) {
                (StopReason::PlaceCord, Some(c)) => format!("{} ({})", self.reason.text(), cord_text(&c)),
                _ => self.reason.text().to_string(),
            },
        }
    }
}

/// The cord of a line for the operator: its name, its width and its length.
fn cord_text(c: &emb_model::PlacedCord) -> String {
    let size = text::fill(
        "{} wide, {} long",
        &[
            &emb_geom::units::current().fmt_trim(c.cord.width_mm, 1),
            &emb_geom::units::current().fmt_trim(c.length_mm(), 0),
        ],
    );
    if c.cord.name.is_empty() {
        size
    } else {
        format!("{}, {size}", c.cord.name)
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct StitchPlan {
    pub stitches: StitchDesign,
    pub warnings: Vec<PlanWarning>,
    /// Start and end of each stitched object, in sew order.
    pub spans: Vec<ObjectSpan>,
    /// The stops, in sew order (not the color changes).
    pub stops: Vec<PlanStop>,
    /// The records that end a travel stitch (P22 Milestone 1): ranges of
    /// indices in `stitches.records`, in order and apart. The travel inside
    /// objects (`Run::travel`), the stitch to the next run of the same color
    /// when the gap is short, and hidden travel (ADR 0082).
    pub travel: Vec<std::ops::Range<usize>>,
    /// The functions at stitches that the plan did, in sew order.
    pub functions: Vec<PlanFunction>,
}

/// A function at a stitch that the plan did (ADR 0280).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlanFunction {
    /// The record that the function made (its stop, trim or color change).
    /// Needle Out makes no record: it has the next one, which can be the trim
    /// before a stop. See [`StitchPlan::function_place`].
    pub record: usize,
    pub object: ObjectId,
    /// Its number in `DesignObject::stitch_functions`.
    pub index: usize,
}

/// One run of a color block, routed: its object, needle points (output
/// coordinates) and how it joins the run before it.
struct Routed {
    id: ObjectId,
    points: Vec<Point>,
    /// For each segment of `points`, if it is travel (empty: none).
    travel: Vec<bool>,
    link: RunLink,
    exact: bool,
    stop: Option<StopReason>,
    long_jumps: bool,
    /// The thread at the start of the run.
    thread: ThreadId,
    /// The first and the last run of the object.
    first: bool,
    last: bool,
    /// The run goes into an object that sews inside another one, or out of
    /// it (ADR 0284): with the same thread, a longer gap sews with no trim.
    crosses: bool,
    /// The run starts an object that sews inside another one: that one, and
    /// the number of its function.
    enters: Option<(ObjectId, usize)>,
    /// The object goes on after an object in it: if its needle is out.
    resume: Option<bool>,
    /// The functions after needle points of the run: the number of the point
    /// and of the function, in order.
    acts: Vec<(usize, usize)>,
}

/// What the plan does, in sew order.
enum Step {
    Run(Routed),
    /// The function `index` of `object`, between two runs.
    Act {
        object: ObjectId,
        index: usize,
        /// As in [`Routed`].
        resume: Option<bool>,
    },
}

/// With the same thread, the way to an object that sews inside another one
/// and back has travel stitches and no trim up to this distance, mm (the
/// trim mode Auto): the object before and after covers most of it.
pub const INSIDE_TRAVEL_MM: f64 = 12.0;

/// Builds the stitch plan for the design.
pub fn build_plan(design: &Design, opts: &PlanOptions, cache: &mut StitchCache) -> StitchPlan {
    build_plan_until(design, opts, cache, &|| false).unwrap_or_default()
}

/// As [`build_plan`], with a stop point before each object: when `stop`
/// gives `true`, the work stops and the result is `None`. A background job
/// whose result is not wanted any more stops with it (ADR 0081).
pub fn build_plan_until(
    design: &Design,
    opts: &PlanOptions,
    cache: &mut StitchCache,
    stop: &dyn Fn() -> bool,
) -> Option<StitchPlan> {
    let to_out = design.output_transform();
    // The trim distance of the design wins over the one of the machine.
    let opts = &opts.for_design(design);
    let mut b = Builder::new(design, opts);
    b.frame_out = frame_out_place(design, opts, &to_out);
    // Auto start (ADR 0032): the needle goes to the start point first, so
    // the first object starts from there.
    let anchor = |a: Option<emb_model::Anchor>| a.and_then(|a| design.anchor_point(a)).map(|p| to_out.apply(p));
    if let Some(p) = anchor(design.start_end.start) {
        b.jump(p);
    }
    let blocks = design.sewn_color_blocks();
    // Hidden travel (ADR 0082) needs the cover of the objects that sew later.
    let inside = design.inserted();
    let mut places: HashMap<ObjectId, u32> = blocks
        .iter()
        .flat_map(|(_, ids)| ids.iter().copied())
        .enumerate()
        .map(|(k, id)| (id, k as u32))
        .collect();
    // An object inside another one has the place of that one.
    for id in inside.keys() {
        let mut at = *id;
        while let Some(up) = inside.get(&at) {
            at = up.host;
        }
        if let Some(&k) = places.get(&at) {
            places.insert(*id, k);
        }
    }
    if design.objects().iter().any(|o| o.functions.trim == TrimMode::Hidden) {
        b.cover = Cover::new(design, &places, &to_out);
    }
    let mut router = Router {
        to_out,
        to_design: to_out.inverse().unwrap_or(Transform::IDENTITY),
        cache,
        warnings: Vec::new(),
        design,
        inside,
        borer: opts.borer,
    };
    // The object before sews over foam.
    let mut last_puff = false;
    // The thread of the last block that sewed.
    let mut last_block: Option<ThreadId> = None;
    let mut prev: Option<ObjectId> = None;
    // The object of the last function between two runs.
    let mut out_of: Option<ObjectId> = None;

    for (thread_id, ids) in blocks {
        // The runs of this block, routed in sew order.
        let mut block: Vec<Step> = Vec::new();
        let mut needle = b.needle;
        for id in ids {
            if stop() {
                return None;
            }
            if let Some(obj) = design.object(id) {
                router.object(obj, None, &mut needle, &mut block);
            }
        }
        if block.is_empty() {
            continue;
        }
        // A block of the same thread: a block between the two did not sew.
        // It is a color block of its own, as before.
        if last_block == Some(thread_id) {
            b.thread = None;
        }
        last_block = Some(thread_id);
        for step in &block {
            let r = match step {
                Step::Run(r) => r,
                Step::Act { object, index, resume } => {
                    b.now = *object;
                    if let Some(out) = *resume {
                        b.out = out;
                    } else if prev != Some(*object) && out_of != Some(*object) {
                        b.out = false;
                    }
                    out_of = Some(*object);
                    b.act(*index, false);
                    continue;
                }
            };
            b.change_thread(r.thread);
            // An object starts with the needle in, if it does not say so
            // before its first stitch.
            if let Some(out) = r.resume {
                b.out = out;
            } else if prev != Some(r.id) && out_of != Some(r.id) {
                b.out = false;
            }
            // Puff: a stop to put the foam on before the first of the puff
            // objects that sew one after the other (ADR 0050).
            if r.first {
                let puff = design.object(r.id).is_some_and(|o| crate::object::is_puff(&o.kind));
                if puff && !last_puff {
                    b.pending_stops.push(Pending::new(r.id, StopReason::PlaceFoam));
                }
                last_puff = puff;
            }
            let f = design.object(r.id).map(|o| o.functions).unwrap_or_default();
            // A run that says how it joins (stitches from a machine file)
            // decides; between objects, the trim mode of the object before;
            // between the runs of one object, the gap.
            let join = match (r.link, prev) {
                (RunLink::Jump, _) => Join::Jump,
                (RunLink::Trim, _) => Join::Trim(TrimMode::Always),
                (RunLink::Travel, _) if !r.crosses => Join::Travel,
                (RunLink::Auto | RunLink::Travel, Some(p)) if p != r.id => {
                    Join::Trim(design.object(p).map_or(TrimMode::Auto, |o| o.functions.trim))
                }
                (RunLink::Auto | RunLink::Travel, _) => Join::Trim(TrimMode::Auto),
            };
            // Into an object inside another one, or out of it: travel
            // stitches where the trim distance would give a trim.
            let gap = b.needle.distance(r.points[0]);
            let join = match join {
                Join::Trim(TrimMode::Auto) if r.crosses && gap > b.opts.trim_mm && gap <= INSIDE_TRAVEL_MM => {
                    Join::Trim(TrimMode::Run)
                }
                join => join,
            };
            // The records of the run start after the trim and jump before it, if any.
            if let Some(reason) = r.stop {
                b.pending_stops.push(Pending::new(r.id, reason));
                b.goes_out = design.object(r.id).is_some_and(|o| o.kind.frame_goes_out());
            }
            let before = b.recs.len();
            b.now = r.id;
            b.place = places.get(&r.id).copied().unwrap_or(0);
            b.long_jumps = r.long_jumps;
            b.want_slow = f.slow;
            b.next_ties = f.ties;
            b.next_tie_off = f.tie_off;
            b.between = prev.is_some_and(|p| p != r.id);
            b.sew_run(&r.points, &r.travel, join, f.tie_in, r.exact, &r.acts);
            b.long_jumps = false;
            let end = b.recs.len();
            // Not the jumps between the stitches of a wide satin.
            let run = b.run_at.clamp(before, end);
            // A run with the needle out is its moves.
            let moves = b.recs[run..end].iter().all(|r| r.kind != StitchKind::Stitch);
            let start = b.recs[run..end]
                .iter()
                .position(|r| !matches!(r.kind, StitchKind::Jump | StitchKind::Slow | StitchKind::Fast))
                .map_or(if moves && b.lifted { run } else { end }, |i| run + i);
            // (With no record at all there is no place for the function: a
            // first run with no stitches.)
            if let Some((object, index)) = r.enters.filter(|_| end > 0) {
                // Before the functions of the run itself.
                let at = b.functions.iter().rposition(|f| f.record < start).map_or(0, |k| k + 1);
                let record = start.min(end - 1);
                b.functions.insert(at, PlanFunction { record, object, index });
            }
            let (first, last) = (r.points[0], r.points[r.points.len() - 1]);
            match b.spans.last_mut() {
                Some(s) if s.object == r.id => {
                    s.end = last;
                    if s.records.is_empty() {
                        s.records = start..end;
                    } else {
                        s.records.end = end;
                    }
                }
                _ => b.spans.push(ObjectSpan {
                    object: r.id,
                    start: first,
                    end: last,
                    records: start..end,
                }),
            }
            // A stop after the last run of the object, written when the next
            // run starts (after the trim, if there is one). A color change or
            // the end of the design can come first: the machine stops there
            // anyway.
            if f.stop && r.last {
                b.pending_stops.push(Pending::new(r.id, StopReason::Function));
            }
            prev = Some(r.id);
        }
    }
    b.finish_design();
    b.out = false;
    // Auto end: after the last trim, the needle goes to the end point.
    if let Some(p) = anchor(design.start_end.end)
        && b.recs.iter().any(|r| r.kind == StitchKind::Stitch)
    {
        b.jump(p);
    }
    b.end_sequence();
    b.push(StitchKind::End, b.needle);

    Some(StitchPlan {
        stitches: StitchDesign {
            threads: b.threads,
            records: b.recs,
        },
        warnings: router.warnings,
        spans: b.spans,
        stops: b.stops,
        travel: b.travel,
        functions: b.functions,
    })
}

/// Where the frame goes out to in the plan (ADR 0304): in the field of the
/// hoop, or with no hoop in the box of the design. `None` if no object asks
/// for it.
fn frame_out_place(design: &Design, opts: &PlanOptions, to_out: &Transform) -> Option<Point> {
    if !design.frame_goes_out() {
        return None;
    }
    if let emb_model::HoopSelection::Preset { id } = &design.hoop.selection {
        let known = opts.hoop.clone().filter(|h| h.id == *id);
        if let Some(h) = known.or_else(|| emb_model::HoopCatalog::builtin().get(id).cloned()) {
            return Some(h.frame_out_place(design.frame_out));
        }
    }
    let corner = |x, y| {
        let p = design.anchor_point(emb_model::Anchor::DesignBox { x, y })?;
        Some(to_out.apply(p))
    };
    let (min, max) = (corner(0.0, 0.0)?, corner(1.0, 1.0)?);
    let at = design.frame_out.unwrap_or(Point::new((min.x + max.x) / 2.0, min.y));
    Some(Point::new(
        at.x.clamp(min.x, max.x.max(min.x)),
        at.y.clamp(min.y, max.y.max(min.y)),
    ))
}

/// The place for a function at the record `record` of `plan`, the plan of
/// `design`: its object and the needle point that is there (or
/// the one nearest to it, at a lock stitch or a jump). `None` outside of the
/// objects.
pub fn function_place(
    design: &Design,
    cache: &mut StitchCache,
    plan: &StitchPlan,
    record: usize,
) -> Option<(ObjectId, StitchPlace)> {
    let recs = &plan.stitches.records;
    let at = recs.get(record)?.pos;
    let span = plan.spans.iter().find(|s| s.records.contains(&record))?;
    // An object with another one in it has more than one span.
    let own = || plan.spans.iter().filter(|s| s.object == span.object);
    let first = own().next()?;
    let obj = design.object(span.object)?;
    let to_out = design.output_transform();
    let to_design = to_out.inverse()?;
    // The object of the plan starts at this needle position.
    let before = plan.stitches.records[..first.records.start]
        .iter()
        .rfind(|r| r.kind == StitchKind::Stitch)
        .map(|r| r.pos)
        .or_else(|| {
            let start = design.anchor_point(design.start_end.start?)?;
            Some(to_out.apply(start))
        });
    let stitches = cache.get(obj, to_design.apply(before.unwrap_or(Point::ZERO)));
    let needle = before.unwrap_or(Point::ZERO);
    let mut runs = route_object(obj, &stitches.as_ref().as_ref().ok()?.runs, &to_out, needle);
    if let Some(host) = design.inserted().get(&obj.id).and_then(|i| design.object(i.host)) {
        add_walk(cache, (host, obj), &mut runs, &to_out, needle, design.travel_stitch_mm);
    }
    let near = NeedlePoints::new(&runs);
    let total: usize = own().map(|s| s.records.len()).sum();
    let done: usize = own()
        .take_while(|s| s.records.start < span.records.start)
        .map(|s| s.records.len())
        .sum();
    let along = (done + record - span.records.start) as f64 / total.max(1) as f64;
    let (run, k) = near.nearest(at, along, None)?;
    Some((
        span.object,
        StitchPlace {
            at: to_design.apply(runs[run].points[k]),
            along: near.along(run, k),
            under: near.is_under(run, k),
        },
    ))
}

/// The points of one run of an object, routed ([`route`]).
struct RoutedRun<'a> {
    run: &'a Run,
    points: Vec<Point>,
    travel: Vec<bool>,
    /// The first points that are the walk of [`add_walk`].
    walk: usize,
}

/// A column or fill that sews inside another object and starts far from the
/// needle gets a walk to its first stitch, under its stitches, in place of a
/// trim (P26 Milestone 5, ADR 0285): a column that ends near the needle, for
/// the way back, starts at its far end. `needle` is where the host stops
/// (output coordinates).
fn add_walk(
    cache: &mut StitchCache,
    (host, obj): (&DesignObject, &DesignObject),
    runs: &mut [RoutedRun],
    to_out: &Transform,
    needle: Point,
    travel_mm: Option<f64>,
) {
    let same = obj.thread == host.thread && host.functions.trim == TrimMode::Auto;
    let Some(run) = runs.first_mut().filter(|_| same) else {
        return;
    };
    let (Some(&first), Some(back)) = (run.points.first(), to_out.inverse()) else {
        return;
    };
    if first.distance(needle) <= INSIDE_TRAVEL_MM / 4.0 {
        return;
    }
    let len = travel_mm.unwrap_or(TRAVEL_STITCH_MM).max(0.5);
    let walk = cache.walk(obj, back.apply(needle), back.apply(first), len);
    let mut walk: Vec<Point> = walk.iter().map(|p| to_out.apply(*p)).collect();
    // (A needle that is too far gets a trim, and needs no walk.)
    if walk.first().is_none_or(|p| p.distance(needle) > INSIDE_TRAVEL_MM) {
        return;
    }
    walk.pop_if(|p| p.distance(first) < SAME_PLACE_MM);
    run.walk = walk.len();
    run.points.splice(0..0, walk);
    if run.travel.is_empty() {
        run.travel = (0..run.points.len() - 1).map(|k| k < run.walk).collect();
    } else {
        run.travel.splice(0..0, std::iter::repeat_n(true, run.walk));
    }
}

/// Routes the runs of `obj` in order, from the needle position `needle`
/// (output coordinates).
fn route_object<'a>(obj: &DesignObject, runs: &'a [Run], to_out: &Transform, mut needle: Point) -> Vec<RoutedRun<'a>> {
    let mut out = Vec::with_capacity(runs.len());
    for (i, run) in runs.iter().enumerate() {
        // A start point set by the user wins over the needle position.
        let reference = match (i, obj.start) {
            (0, Some(s)) => to_out.apply(s),
            _ => needle,
        };
        // An end point set by the user sets the direction of the last run.
        let end = obj
            .end
            .filter(|_| i + 1 == runs.len() && (i > 0 || obj.start.is_none()))
            .map(|e| to_out.apply(e));
        let (points, travel) = route(run, to_out, reference, end);
        if let Some(&last) = points.last() {
            needle = last;
            out.push(RoutedRun {
                run,
                points,
                travel,
                walk: 0,
            });
        }
    }
    out
}

/// The needle points of an object, to find the one of a function.
struct NeedlePoints<'a> {
    runs: &'a [RoutedRun<'a>],
    /// The number of points before each run, and of all.
    before: Vec<usize>,
    total: usize,
}

/// Needle points that are not farther than this from the nearest one are at
/// the same place, mm: the hint of the function decides between them.
const SAME_POINT_MM: f64 = 0.05;

impl<'a> NeedlePoints<'a> {
    fn new(runs: &'a [RoutedRun<'a>]) -> Self {
        let mut total = 0;
        let before = runs
            .iter()
            .map(|r| {
                total += r.points.len();
                total - r.points.len()
            })
            .collect();
        NeedlePoints { runs, before, total }
    }

    /// The part of the object that sews before point `k` of run `run`.
    fn along(&self, run: usize, k: usize) -> f64 {
        (self.before[run] + k) as f64 / self.total.saturating_sub(1).max(1) as f64
    }

    fn is_under(&self, run: usize, k: usize) -> bool {
        let r = &self.runs[run];
        // The points of the engine are those of the plan only for these.
        k < r.walk
            || (r.points.len() == r.run.points.len() + r.walk && r.run.under.iter().any(|u| u.contains(&(k - r.walk))))
    }

    /// The run and the point nearest to `at` (output coordinates), in the
    /// underlay or in the top stitches (`under`; `None`: in both; both too
    /// where the object has no points of that kind). At the same place, the
    /// one nearest to `along`.
    fn nearest(&self, at: Point, along: f64, under: Option<bool>) -> Option<(usize, usize)> {
        let points = || {
            self.runs
                .iter()
                .enumerate()
                .flat_map(|(i, r)| r.points.iter().enumerate().map(move |(k, p)| (i, k, p.distance(at))))
                .filter(|&(i, k, d)| d.is_finite() && under.is_none_or(|u| self.is_under(i, k) == u))
        };
        let near = points().map(|p| p.2).fold(f64::INFINITY, f64::min);
        let best = points()
            .filter(|p| p.2 <= near + SAME_POINT_MM)
            .map(|(i, k, _)| ((self.along(i, k) - along).abs(), i, k))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i, k)| (i, k));
        match (best, under) {
            (None, Some(_)) => self.nearest(at, along, None),
            (best, _) => best,
        }
    }
}

/// Makes the steps of the objects: their stitches from the cache, routed,
/// with their functions.
struct Router<'a> {
    to_out: Transform,
    to_design: Transform,
    cache: &'a mut StitchCache,
    warnings: Vec<PlanWarning>,
    design: &'a Design,
    /// The objects that sew inside another object. Each goes when it sews.
    inside: HashMap<ObjectId, Inserted>,
    /// The machine has a borer.
    borer: bool,
}

impl Router<'_> {
    /// Adds the steps of `obj` to `out`. `needle` is where the needle is
    /// before it, and then after it. `host` is the object that it sews in.
    fn object(&mut self, obj: &DesignObject, host: Option<&DesignObject>, needle: &mut Point, out: &mut Vec<Step>) {
        self.own_steps(obj, host, needle, out);
        // The objects in it that did not find a place (the object has no
        // stitches, or a damaged place): they sew after it.
        while let Some(index) = (self.inside.values())
            .filter(|i| i.host == obj.id)
            .map(|i| i.index)
            .min()
        {
            self.guest(obj, index, false, needle, out);
        }
    }

    /// Adds the steps of the object that sews at the function `index` of
    /// `host`. `begun`: the host has sewn something before it. Returns
    /// `false` if the function has no object.
    fn guest(
        &mut self,
        host: &DesignObject,
        index: usize,
        begun: bool,
        needle: &mut Point,
        out: &mut Vec<Step>,
    ) -> bool {
        let Some(id) = host.stitch_functions.get(index).and_then(StitchFunction::inserted) else {
            return false;
        };
        let right = |i: &Inserted| i.host == host.id && i.index == index;
        if !self.inside.get(&id).is_some_and(right) {
            return false;
        }
        self.inside.remove(&id);
        let design = self.design;
        let from = out.len();
        if let Some(o) = design.object(id) {
            self.object(o, Some(host), needle, out);
        }
        let first = out[from..].iter_mut().find_map(|s| match s {
            Step::Run(r) => Some(r),
            Step::Act { .. } => None,
        });
        match first {
            Some(r) => {
                r.crosses = begun;
                r.enters = Some((host.id, index));
                true
            }
            None => false,
        }
    }

    fn own_steps(&mut self, obj: &DesignObject, host: Option<&DesignObject>, needle: &mut Point, out: &mut Vec<Step>) {
        // A needle must not sew what is for the knife (ADR 0334).
        if !self.borer && obj.kind.sews() && self.design.is_borer(obj.thread) {
            self.warnings.push(PlanWarning {
                object: Some(obj.id),
                message: text::tr("the machine of the design has no borer").into(),
            });
            return;
        }
        let stitches = self.cache.get(obj, self.to_design.apply(*needle));
        let runs = match stitches.as_ref() {
            Ok(s) => &s.runs,
            Err(e) => {
                if !matches!(e, StitchError::Empty) || self.warnings.len() < 1000 {
                    self.warnings.push(PlanWarning {
                        object: Some(obj.id),
                        message: e.to_string(),
                    });
                }
                return;
            }
        };
        let mut runs = route_object(obj, runs, &self.to_out, *needle);
        if let Some(host) = host {
            let travel = self.design.travel_stitch_mm;
            add_walk(self.cache, (host, obj), &mut runs, &self.to_out, *needle, travel);
        }
        let n = runs.len();
        let end = runs.last().and_then(|r| r.points.last()).copied();
        // Where the needle is while the object sews, for the objects in it.
        let mut at = *needle;
        let mut begun = false;
        let (between, mut acts) = place_functions(obj, &runs, &self.to_out);
        let mut between = between.into_iter().peekable();
        // The thread of the last color change of the object, and if its
        // needle is out.
        let mut color: Option<ThreadId> = None;
        // The thread of the run before, if it names one: letters in threads of
        // their own (ADR 0297). A color change ends where they change.
        let mut block: Option<Option<ThreadId>> = None;
        let mut lifted = false;
        // An object in this one sewed after the last step of this one.
        let mut crosses = false;
        let functions = &obj.stitch_functions;
        let state = |index: usize, color: &mut Option<ThreadId>, lifted: &mut bool| {
            *color = functions[index].thread().or(*color);
            match functions[index].kind {
                FunctionKind::NeedleOut => *lifted = true,
                FunctionKind::NeedleIn => *lifted = false,
                _ => {}
            }
        };
        for (i, r) in runs.into_iter().enumerate() {
            if block.replace(r.run.thread).is_some_and(|b| b != r.run.thread) {
                color = None;
            }
            while let Some((_, index)) = between.next_if(|(at, _)| *at == i) {
                if functions[index].inserted().is_some() {
                    crosses |= self.guest(obj, index, begun, &mut at, out);
                    continue;
                }
                let resume = crosses.then_some(lifted);
                state(index, &mut color, &mut lifted);
                out.push(Step::Act {
                    object: obj.id,
                    index,
                    resume,
                });
            }
            let acts = std::mem::take(&mut acts[i]);
            // The run in parts: an object sews between two of them.
            let last = r.points.len() - 1;
            let cuts: Vec<(usize, usize)> = acts
                .iter()
                .filter(|(_, index)| functions[*index].inserted().is_some())
                .copied()
                .collect();
            let mut from = 0;
            let mut cuts = cuts.into_iter().peekable();
            loop {
                let to = cuts.peek().map_or(last, |c| c.0);
                if to > from || (from == 0 && last == 0) {
                    let thread = color.or(r.run.thread).unwrap_or(obj.thread);
                    let resume = crosses.then_some(lifted);
                    // (The functions at the end of a part are in it.)
                    let own: Vec<(usize, usize)> = acts
                        .iter()
                        .filter(|(k, index)| {
                            functions[*index].inserted().is_none() && (*k > from || from == 0) && *k <= to
                        })
                        .map(|(k, index)| (k - from, *index))
                        .collect();
                    for (_, index) in &own {
                        state(*index, &mut color, &mut lifted);
                    }
                    let travel = match r.travel.is_empty() {
                        true => Vec::new(),
                        false => r.travel[from..to].to_vec(),
                    };
                    out.push(Step::Run(Routed {
                        id: obj.id,
                        points: r.points[from..=to].to_vec(),
                        travel,
                        link: if from == 0 { r.run.link } else { RunLink::Auto },
                        exact: r.run.exact,
                        stop: r.run.stop.filter(|_| from == 0),
                        long_jumps: r.run.long_jumps,
                        thread,
                        first: i == 0 && from == 0,
                        last: i + 1 == n && to == last,
                        crosses: std::mem::take(&mut crosses),
                        enters: None,
                        resume,
                        acts: own,
                    }));
                    at = r.points[to];
                    begun = true;
                    from = to;
                }
                match cuts.next() {
                    Some((_, index)) => crosses |= self.guest(obj, index, begun, &mut at, out),
                    None => break,
                }
            }
        }
        for (_, index) in between {
            if functions[index].inserted().is_some() {
                crosses |= self.guest(obj, index, begun, &mut at, out);
                continue;
            }
            let resume = crosses.then_some(lifted);
            state(index, &mut color, &mut lifted);
            out.push(Step::Act {
                object: obj.id,
                index,
                resume,
            });
        }
        // An object at the end of this one leaves the needle at its end.
        if n > 0 {
            *needle = if crosses { at } else { end.unwrap_or(*needle) };
        }
    }
}

/// Finds the needle point of each function of `obj`. Gives the functions
/// that act between two runs (the number of the run after them, and of the
/// function) and, for each run, those that act after one of its points.
#[allow(clippy::type_complexity)]
fn place_functions(
    obj: &DesignObject,
    runs: &[RoutedRun],
    to_out: &Transform,
) -> (Vec<(usize, usize)>, Vec<Vec<(usize, usize)>>) {
    let mut between: Vec<(usize, usize)> = Vec::new();
    let mut inside: Vec<Vec<(usize, usize)>> = vec![Vec::new(); runs.len()];
    if obj.stitch_functions.is_empty() || runs.is_empty() {
        return (between, inside);
    }
    let points = NeedlePoints::new(runs);
    for (index, f) in obj.stitch_functions.iter().enumerate().take(StitchFunction::MAX) {
        let at = to_out.apply(f.place.at);
        let Some((i, k)) = points.nearest(at, f.place.along, Some(f.place.under)) else {
            continue;
        };
        // An object that sews where the underlay does not go (a thin part of
        // a fill): the needle point nearest to it.
        let (i, k) = match f.inserted() {
            Some(_) if runs[i].points[k].distance(at) > INSIDE_TRAVEL_MM / 4.0 => {
                points.nearest(at, f.place.along, None).unwrap_or((i, k))
            }
            _ => (i, k),
        };
        // Empty stitches and jumps are at the needle point itself.
        if f.kind.count().is_some() {
            inside[i].push((k, index));
            continue;
        }
        // At the start of a run the function comes before the run, and at
        // its end before the next one: no needle point alone between two
        // trims.
        if k == 0 {
            between.push((i, index));
        } else if k + 1 == runs[i].points.len() {
            // No stitch of the object sews after a color change at its end,
            // or with the needle out. Nor after a color change before the
            // next letters, which have their own thread.
            let rest = matches!(f.kind, FunctionKind::NeedleOut | FunctionKind::NeedleIn);
            let next = runs.get(i + 1);
            let goes_on = match f.thread() {
                Some(_) => next.is_some_and(|r| r.run.thread == runs[i].run.thread),
                None => next.is_some() || !rest,
            };
            if goes_on {
                between.push((i + 1, index));
            }
        } else {
            inside[i].push((k, index));
        }
    }
    let last_color = |list: &mut Vec<(usize, usize)>| {
        // Stable: functions at one place stay in the order of the object.
        list.sort_by_key(|(at, _)| *at);
        // Of the color changes at one place, only the last one.
        let color = |index: usize| obj.stitch_functions[index].thread().is_some();
        let all = list.clone();
        let mut n = 0;
        list.retain(|(at, index)| {
            n += 1;
            !color(*index) || !all[n..].iter().any(|(a, i)| a == at && color(*i))
        });
    };
    last_color(&mut between);
    inside.iter_mut().for_each(last_color);
    (between, inside)
}

impl StitchPlan {
    /// The place of a function in the design. The record of a stop is where
    /// the needle is then: with the frame out, that is not over the design.
    pub fn function_place(&self, f: &PlanFunction) -> Option<Point> {
        let recs = &self.stitches.records;
        let is_out = |i: usize| recs.get(i).is_some_and(|r| r.kind == StitchKind::FrameOut);
        let mut i = f.record;
        if i > 0 && is_out(i - 1) {
            i -= 1;
        }
        while i > 0 && is_out(i) {
            i -= 1;
        }
        recs.get(i).map(|r| r.pos)
    }

    /// A line for each stop: the color, the object and what the operator
    /// does, for example "Color 1, object #2 Patch: Put the appliqué fabric on".
    pub fn stop_notes(&self, design: &Design) -> Vec<String> {
        self.stops
            .iter()
            .map(|s| {
                // A stop at a color change is in the new color.
                let color = 1 + self.stitches.records[..=s.record.min(self.stitches.records.len() - 1)]
                    .iter()
                    .filter(|r| r.kind == StitchKind::ColorChange)
                    .count();
                let n = design.index_of(s.object).map_or(0, |i| i + 1);
                let name = design
                    .object(s.object)
                    .map(|o| o.name.clone().unwrap_or_else(|| text::tr(o.type_name()).to_string()))
                    .unwrap_or_default();
                text::fill("Color {}, object #{} {}: {}", &[&color, &n, &name, &s.text(design)])
            })
            .collect()
    }
}

/// Puts the run in output coordinates, chooses where it starts, and applies
/// the style (backstitch, stem stitch), bean stitch and the pass (backtrack,
/// repeat). With `end`, the run ends as near to `end` as it can. Also gives,
/// for each segment of the points, if it is travel (empty: none is).
fn route(run: &Run, to_out: &Transform, reference: Point, end: Option<Point>) -> (Vec<Point>, Vec<bool>) {
    let mut pts: Vec<Point> = run.points.iter().map(|p| to_out.apply(*p)).collect();
    if pts.len() < 2 {
        return (pts, Vec::new());
    }
    let mut travel: Vec<bool> = Vec::new();
    if !run.travel.is_empty() {
        travel = vec![false; pts.len() - 1];
        for r in &run.travel {
            for t in travel.iter_mut().take(r.end).skip(r.start) {
                *t = true;
            }
        }
    }
    let mut times = run.times.clone();
    times.truncate(pts.len() - 1);
    if run.fixed {
        // Fill and satin: the object chose its start from the needle position.
    } else if run.closed {
        // Start at the needle point nearest to the reference (or to the end,
        // because a loop ends where it starts). The last point repeats the
        // first, so rotate the open list and close it again.
        pts.pop();
        let start = nearest(&pts, end.unwrap_or(reference));
        pts.rotate_left(start);
        pts.push(pts[0]);
        if !travel.is_empty() {
            let n = travel.len();
            travel.rotate_left(start % n);
        }
        if !times.is_empty() {
            let n = times.len();
            times.rotate_left(start % n);
        }
    } else if let Some(e) = end {
        if e.distance(pts[0]) < e.distance(pts[pts.len() - 1]) {
            pts.reverse();
            travel.reverse();
            times.reverse();
        }
    } else if reference.distance(pts[pts.len() - 1]) < reference.distance(pts[0]) {
        pts.reverse();
        travel.reverse();
        times.reverse();
    }
    let segments = pts.len() - 1;
    let pts = match run.style {
        RunStyle::Backstitch => running::backstitch(&pts),
        RunStyle::Stemstitch => running::stemstitch(&pts),
        // The pattern has its own number of times for each stitch.
        _ if !times.is_empty() => running::sew_times(&pts, &times),
        RunStyle::Sculpture => running::sculpture(&pts),
        RunStyle::Run | RunStyle::Manual => pts,
    };
    let repeats = if times.is_empty() { run.repeats } else { 1 };
    let mut pts = running::bean(&pts, repeats);
    match run.pass {
        RunPass::Repeat if run.closed => {
            let again: Vec<Point> = pts[1..].to_vec();
            pts.extend(again);
        }
        RunPass::Backtrack | RunPass::Repeat => {
            let back: Vec<Point> = pts.iter().rev().skip(1).copied().collect();
            pts.extend(back);
        }
        RunPass::Once | RunPass::Redwork | RunPass::Branch => {}
    }
    // The style, the bean stitch and the pass make other points: travel
    // stays only if all of the run was travel.
    if !travel.is_empty() && pts.len() != segments + 1 {
        travel = vec![travel.iter().all(|t| *t); pts.len().saturating_sub(1)];
    }
    (pts, travel)
}

/// Index of the point nearest to `p` (the first one on a tie).
fn nearest(pts: &[Point], p: Point) -> usize {
    let mut best = 0;
    let mut best_d = f64::INFINITY;
    for (i, q) in pts.iter().enumerate() {
        let d = q.distance(p);
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// How a run joins the run before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Join {
    /// By the trim mode: travel stitch, trim, or a jump with no trim.
    Trim(TrimMode),
    /// Always a jump with no trim (stitches from a machine file).
    Jump,
    /// Always a stitch to the next run (it is covered later).
    Travel,
}

/// A stop that waits for the start of the next run.
#[derive(Debug, Clone, Copy)]
struct Pending {
    object: ObjectId,
    reason: StopReason,
    /// The function at a stitch that asks for it.
    function: Option<usize>,
}

impl Pending {
    fn new(object: ObjectId, reason: StopReason) -> Pending {
        Pending {
            object,
            reason,
            function: None,
        }
    }
}

struct Builder<'a> {
    design: &'a Design,
    opts: &'a PlanOptions,
    /// The threads of the color blocks so far, and the thread that is in the
    /// needle (`None`: the next run starts a color block).
    threads: Vec<Thread>,
    thread: Option<ThreadId>,
    spans: Vec<ObjectSpan>,
    /// The object that sews now.
    now: ObjectId,
    functions: Vec<PlanFunction>,
    recs: Vec<StitchRecord>,
    needle: Point,
    /// The thread is in the fabric (not trimmed).
    sewing: bool,
    /// The needle position before the last stitch, for the tie-off direction.
    prev: Option<Point>,
    /// The object that sews now wants lock stitches before a trim.
    tie_off_enabled: bool,
    /// How the object that sews now makes its lock stitches, and how the
    /// object of the run that starts does.
    ties: Ties,
    next_ties: Ties,
    next_tie_off: bool,
    /// The run that starts is the first of another object.
    between: bool,
    /// Stops that wait for the start of the next run: one stop of the
    /// machine with all their texts.
    pending_stops: Vec<Pending>,
    /// Auto jump for the run being sewn: long stitches become jumps.
    long_jumps: bool,
    stops: Vec<PlanStop>,
    /// The machine sews slowly now (after a `Slow` record).
    slow: bool,
    /// The object that sews next wants the slow speed (the `slow`
    /// function); the speed changes before its first stitch.
    want_slow: bool,
    /// The cells that the objects cover, for hidden travel (only if an
    /// object has the trim mode `Hidden`).
    cover: Option<Cover>,
    /// The place in the sew order of the object of the run that sews now.
    place: u32,
    /// The records that end travel stitches (`StitchPlan::travel`).
    travel: Vec<std::ops::Range<usize>>,
    /// The first record of the run that sews now: after the lock stitches
    /// and the trim of the run before it.
    run_at: usize,
    /// The needle is out: the stitches are moves (`FunctionKind::NeedleOut`).
    out: bool,
    /// The needle moved with no penetration since the last one.
    lifted: bool,
    /// A function at a stitch made the last trim.
    own_trim: bool,
    /// The last needle point has lock stitches already.
    tied: bool,
    /// For the functions at a needle point: the needle point after it that
    /// lock stitches go to, if the object has lock stitches at its start.
    toward: Option<Point>,
    /// The first stitch of the design is made.
    begun: bool,
    /// Where the frame goes out to, and if the stop that waits asks for it.
    frame_out: Option<Point>,
    goes_out: bool,
}

impl<'a> Builder<'a> {
    fn new(design: &'a Design, opts: &'a PlanOptions) -> Self {
        Self {
            design,
            opts,
            threads: Vec::new(),
            thread: None,
            spans: Vec::new(),
            now: ObjectId(0),
            functions: Vec::new(),
            recs: Vec::new(),
            needle: Point::ZERO,
            sewing: false,
            prev: None,
            tie_off_enabled: true,
            ties: Ties::default(),
            next_ties: Ties::default(),
            next_tie_off: true,
            between: false,
            pending_stops: Vec::new(),
            stops: Vec::new(),
            long_jumps: false,
            run_at: 0,
            slow: false,
            want_slow: false,
            cover: None,
            place: 0,
            travel: Vec::new(),
            out: false,
            lifted: false,
            own_trim: false,
            tied: false,
            toward: None,
            begun: false,
            frame_out: None,
            goes_out: false,
        }
    }

    /// The records from `from` to the end are travel stitches.
    fn mark_travel(&mut self, from: usize) {
        let to = self.recs.len();
        if to <= from || self.lifted {
            return;
        }
        match self.travel.last_mut() {
            Some(r) if r.end >= from => r.end = r.end.max(to),
            _ => self.travel.push(from..to),
        }
    }

    fn push(&mut self, kind: StitchKind, p: Point) {
        self.recs.push(StitchRecord::new(p, kind));
    }

    fn jump(&mut self, p: Point) {
        if p != self.needle {
            self.push(StitchKind::Jump, p);
            self.needle = p;
            self.own_trim = false;
        }
    }

    /// Before the first stitch after a trim of a function at a stitch: if it
    /// is where the needle is, a jump with no move. Some files (PES,
    /// PEC) have a trim only in the jump after it. (A stop after the trim is
    /// a color change there, which cuts too.)
    fn start_at(&mut self, first: Point) {
        let trim = matches!(self.recs.last(), Some(r) if r.kind == StitchKind::Trim);
        if std::mem::take(&mut self.own_trim) && trim && first == self.needle {
            self.push(StitchKind::Jump, first);
        }
    }

    /// After a trim or a color change the object goes on at the same place,
    /// with new lock stitches.
    fn go_on(&mut self) {
        self.start_at(self.needle);
        self.stitch(self.needle, true);
        self.sewing = true;
        self.lock_in();
    }

    /// Lock stitches at the needle point of a function.
    fn lock_in(&mut self) {
        if let Some(next) = self.toward {
            let ties = self.ties;
            self.lock(next, &ties);
        }
    }

    /// A needle penetration at `p`. `force` keeps it even if it is shorter
    /// than the minimum (lock stitches, travel stitches, the first stitch).
    fn stitch(&mut self, p: Point, force: bool) {
        // The needle is out: the frame moves.
        if self.out {
            self.lifted = true;
            self.jump(p);
            return;
        }
        let d = self.needle.distance(p);
        let first_after_jump = !matches!(self.recs.last(), Some(r) if r.kind == StitchKind::Stitch);
        if d < 1e-9 && !first_after_jump {
            return;
        }
        if d < self.opts.min_stitch_mm && !force && !first_after_jump {
            return;
        }
        let first = !std::mem::replace(&mut self.begun, true);
        let late = first && self.start_sequence();
        if self.want_slow != self.slow && !self.opts.file.no_speeds {
            self.slow = self.want_slow;
            let kind = if self.slow { StitchKind::Slow } else { StitchKind::Fast };
            self.push(kind, self.needle);
        }
        let max = self.opts.max_stitch_mm.max(0.1);
        if d > max {
            let n = (d / max).ceil() as usize;
            let from = self.needle;
            // Auto jump: the frame moves with no needle point, so the
            // thread lies long; else needle points split the stitch.
            let kind = if self.long_jumps {
                StitchKind::Jump
            } else {
                StitchKind::Stitch
            };
            for k in 1..n {
                self.push(kind, from.lerp(p, k as f64 / n as f64));
            }
        }
        self.push(StitchKind::Stitch, p);
        self.prev = Some(self.needle);
        self.needle = p;
        self.lifted = false;
        self.tied = false;
        if first {
            let f = &self.opts.file;
            let more = [
                (StitchKind::Jump, if late { f.start_jumps } else { 0 }),
                (StitchKind::Stitch, f.start_stitches),
            ];
            for (kind, n) in more {
                (0..n).for_each(|_| self.push(kind, p));
            }
        }
    }

    /// The stop and the empty jumps of the machine before the first stitch,
    /// where the needle is now (ADR 0333). True if the jumps must come after
    /// that stitch: at the start of a file, nothing is before them, and a
    /// writer leaves out a jump with no move there.
    fn start_sequence(&mut self) -> bool {
        let f = &self.opts.file;
        let (stop, jumps) = (f.start_stop, f.start_jumps);
        if stop {
            self.push(StitchKind::Stop, self.needle);
        }
        let late = jumps > 0 && self.recs.last().is_none_or(|r| r.pos != self.needle);
        if !late {
            (0..jumps).for_each(|_| self.push(StitchKind::Jump, self.needle));
        }
        if stop || jumps > 0 {
            // They do not belong to the object.
            self.run_at = self.recs.len();
        }
        late
    }

    /// The empty jumps and the stop of the machine before the end code.
    fn end_sequence(&mut self) {
        let f = &self.opts.file;
        let (stop, jumps) = (f.end_stop, f.end_jumps);
        if !self.begun {
            return;
        }
        if let Some(before) = self.recs.last().map(|r| r.kind).filter(|_| jumps > 0) {
            let n = emb_model::file_settings::end_jumps(before, jumps);
            (0..n).for_each(|_| self.push(StitchKind::Jump, self.needle));
        }
        if stop {
            self.push(StitchKind::Stop, self.needle);
        }
    }

    /// The end of the last object: its lock stitches and its trim, which can
    /// stay in a file with no other trims.
    fn finish_design(&mut self) {
        let thread = !(self.opts.borer && self.at_borer());
        let end_trim = self.sewing && thread && !self.trims() && self.opts.file.end_trim;
        self.finish_block();
        if end_trim {
            self.push(StitchKind::Trim, self.needle);
        }
    }

    /// The file has trims. Cut lines always have them: the needle must lift
    /// between the parts in each format.
    fn trims(&self) -> bool {
        if self.opts.borer && self.at_borer() {
            return false;
        }
        !self.opts.file.no_trims || self.is_cut()
    }

    /// The borer has the block that sews now.
    fn at_borer(&self) -> bool {
        self.threads.last().is_some_and(|t| t.borer)
    }

    /// The shortest lock stitch: the shortest stitch of the machine (a
    /// shorter one breaks the thread, and Design Info warns of it), at
    /// least [`MIN_LOCK_MM`].
    fn min_lock(&self) -> f64 {
        min_lock_mm(self.opts)
    }

    /// The stitch to `p` is shorter than the shortest stitch of the user and
    /// on the way to `next`. Cut lines keep each cut.
    fn leaves_out(&self, p: Point, next: Option<&Point>) -> bool {
        let stitch = |r: Option<&StitchRecord>| r.is_some_and(|r| r.kind == StitchKind::Stitch);
        let (Some(prev), Some(next)) = (self.prev, next) else {
            return false;
        };
        self.needle.distance(p) < self.opts.shortest_mm
            && !self.out
            && stitch(self.recs.last())
            && !self.is_cut()
            && emb_model::file_settings::on_the_way(prev, self.needle, p, *next)
    }

    /// The object that sews now is a cut line.
    fn is_cut(&self) -> bool {
        let cut = |o: &DesignObject| matches!(&o.kind, ObjectKind::Running { params, .. } if params.cut);
        self.at_borer() || self.design.object(self.now).is_some_and(cut)
    }

    /// Two short stitches forward and back toward `toward`, ending where
    /// they started ([`ties_at`]).
    fn lock(&mut self, toward: Point, ties: &Ties) {
        // The borer has no thread: a lock stitch is one more cut.
        if self.at_borer() {
            return;
        }
        let Some(points) = ties_at(self.needle, toward, ties, self.opts) else {
            return;
        };
        for p in points {
            self.stitch(p, true);
        }
    }

    /// How far a needle point must be for the lock stitches to go to it.
    fn lock_reach(&self, ties: &Ties) -> f64 {
        let own = if ties.length_mm > 0.0 {
            ties.length_mm.min(Ties::MAX_LENGTH_MM)
        } else {
            0.0
        };
        if self.opts.shortest_mm > 0.0 {
            return own.max(wanted_lock_mm(self.opts)).max(2.0 * self.min_lock());
        }
        own.max(2.0 * self.min_lock())
    }

    fn tie_off(&mut self) {
        // Lock stitches hold where the needle was in the fabric last.
        if !self.tie_off_enabled || self.lifted || self.tied {
            return;
        }
        if let Some(prev) = self.prev {
            // Toward a needle point before it that is far enough for a lock
            // stitch (the end of a column in a point has very short
            // stitches), else the one just before it.
            let far = self.lock_reach(&self.ties);
            let toward = self
                .recs
                .iter()
                .rev()
                .take(LOCK_LOOK_BACK)
                .take_while(|r| r.kind == StitchKind::Stitch)
                .map(|r| r.pos)
                .find(|p| p.distance(self.needle) >= far)
                .unwrap_or(prev);
            // The lock stitches belong to the object that ends: its speed.
            let want = std::mem::replace(&mut self.want_slow, self.slow);
            let ties = self.ties;
            let out = std::mem::take(&mut self.out);
            self.lock(toward, &ties);
            self.out = out;
            self.want_slow = want;
        }
    }

    /// Travel stitches along `way` (from the needle), at most
    /// [`TRAVEL_STITCH_MM`] long, or as long as the design says.
    fn travel(&mut self, way: &[Point]) {
        let longest = self.opts.travel_mm.unwrap_or(TRAVEL_STITCH_MM).max(0.1);
        for w in way.windows(2) {
            let n = (w[0].distance(w[1]) / longest).ceil().max(1.0) as usize;
            for k in 1..=n {
                self.stitch(w[0].lerp(w[1], k as f64 / n as f64), true);
            }
        }
    }

    fn trim(&mut self) {
        if self.trims() {
            self.push(StitchKind::Trim, self.needle);
        }
        self.sewing = false;
        self.prev = None;
    }

    /// Writes the stops that wait, if any, as one stop of the machine.
    /// A stop before the first stitch of the design is dropped: the
    /// operator does that work before the start.
    /// Right after a color change the machine stops anyway: the stop is
    /// that color change (no second stop), with its reason.
    /// The frame goes out before it if the object asks for that (ADR 0304).
    fn stop_here(&mut self) {
        let waiting = std::mem::take(&mut self.pending_stops);
        let goes_out = std::mem::take(&mut self.goes_out);
        if waiting.is_empty() || !self.recs.iter().any(|r| r.kind == StitchKind::Stitch) {
            return;
        }
        let at_change = self
            .recs
            .iter()
            .rposition(|r| matches!(r.kind, StitchKind::Stitch | StitchKind::ColorChange))
            .filter(|&i| self.recs[i].kind == StitchKind::ColorChange);
        let mut record = at_change.unwrap_or(self.recs.len());
        if let Some(to) = self.frame_out.filter(|_| goes_out) {
            record += usize::from(self.cut_before(record));
            self.move_out(record, to);
            record += 1;
        }
        if at_change.is_none() {
            self.push(StitchKind::Stop, self.needle);
        }
        // Each one that tells the operator what to do; with none, the last.
        let design = self.design;
        let tells = |p: &Pending| {
            p.reason != StopReason::Function
                || p.function.is_some_and(|i| {
                    let f = design.object(p.object).and_then(|o| o.stitch_functions.get(i));
                    matches!(f.map(|f| &f.kind), Some(FunctionKind::Stop { note }) if !note.trim().is_empty())
                })
        };
        let any = waiting.iter().any(tells);
        let last = waiting.len() - 1;
        for (k, p) in waiting.iter().enumerate() {
            if if any { tells(p) } else { k == last } {
                self.stops.push(PlanStop {
                    record,
                    object: p.object,
                    reason: p.reason,
                    function: p.function,
                });
            }
            if let Some(index) = p.function {
                self.functions.push(PlanFunction {
                    record,
                    object: p.object,
                    index,
                });
            }
        }
    }

    /// Cuts the thread before the record `at`, where the frame goes out, if
    /// the file has no trims (ADR 0333): else the move pulls a thread over the
    /// fabric. `true` if there is a new record. The borer has no thread.
    fn cut_before(&mut self, at: usize) -> bool {
        let kinds = [StitchKind::Stitch, StitchKind::Trim, StitchKind::ColorChange];
        let last = self.recs[..at].iter().rfind(|r| kinds.contains(&r.kind));
        let changes = self.recs[at..].iter().filter(|r| r.kind == StitchKind::ColorChange);
        let thread = self.threads.len().checked_sub(1 + changes.count());
        let borer = self.opts.borer && thread.is_some_and(|k| self.threads[k].borer);
        let Some(pos) = last
            .filter(|r| r.kind == StitchKind::Stitch && !borer)
            .map(|_| self.recs[at - 1].pos)
        else {
            return false;
        };
        self.insert(at, StitchRecord::new(pos, StitchKind::Trim));
        true
    }

    /// The frame goes out to `to` before the record `at`: the last one, or
    /// the color change (with nothing after it that has a move). The needle
    /// is there then, and the next run starts with a jump back.
    fn move_out(&mut self, at: usize, to: Point) {
        self.insert(at, StitchRecord::new(to, StitchKind::FrameOut));
        for r in &mut self.recs[at..] {
            r.pos = to;
        }
        self.needle = to;
    }

    /// Puts a record before the record `at`: what is at the color change
    /// moves with it.
    fn insert(&mut self, at: usize, r: StitchRecord) {
        self.recs.insert(at, r);
        for r in (self.functions.iter_mut().map(|f| &mut f.record)).chain(self.stops.iter_mut().map(|s| &mut s.record))
        {
            *r += usize::from(*r >= at);
        }
    }

    /// The next stitches sew with thread `id`: a tie-off, a trim and a color
    /// change if another thread is in the needle.
    fn change_thread(&mut self, id: ThreadId) {
        if self.thread == Some(id) {
            return;
        }
        self.finish_block();
        if !self.threads.is_empty() {
            // The machine stops at the color change: no stop of an object
            // before it, but a note stays (`stop_here` puts it there).
            self.pending_stops.retain(|p| p.function.is_some());
            self.push(StitchKind::ColorChange, self.needle);
        }
        self.thread = Some(id);
        self.threads
            .push(self.design.thread(id).cloned().unwrap_or_else(|| Thread {
                id,
                name: format!("Thread {}", id.0),
                color: emb_model::Rgb(0, 0, 0),
                brand: None,
                code: None,
                ..Default::default()
            }));
    }

    /// Does the function `index` of the object that sews now. `inside`: at a
    /// needle point of a run, else between two runs (a stop then waits for
    /// the next run, as the other stops).
    fn act(&mut self, index: usize, inside: bool) {
        let object = self.now;
        let Some(f) = self.design.object(object).and_then(|o| o.stitch_functions.get(index)) else {
            return;
        };
        let mut before = self.recs.len();
        let made = match &f.kind {
            FunctionKind::EmptyStitches { .. } | FunctionKind::EmptyJumps { .. } => {
                let kind = match f.kind {
                    // With the needle out there is no penetration.
                    FunctionKind::EmptyStitches { .. } if !self.out => StitchKind::Stitch,
                    FunctionKind::EmptyStitches { .. } => return,
                    _ => StitchKind::Jump,
                };
                // After a trim here: the thread goes in first, and the first
                // jump after a trim is the trim of some files.
                if kind == StitchKind::Stitch && !self.sewing {
                    self.go_on();
                } else if kind == StitchKind::Jump {
                    self.start_at(self.needle);
                }
                before = self.recs.len();
                for _ in 0..f.kind.count().unwrap_or(0) {
                    self.push(kind, self.needle);
                }
                self.functions.push(PlanFunction {
                    record: before,
                    object,
                    index,
                });
                return;
            }
            FunctionKind::NeedleOut | FunctionKind::NeedleIn => {
                let out = matches!(f.kind, FunctionKind::NeedleOut);
                if out == self.out {
                    return;
                }
                // A full object with the needle out starts after a trim, as
                // the frame would pull the thread along its way.
                if out && !inside && self.spans.last().is_none_or(|s| s.object != object) && self.sewing {
                    let mode = self.spans.last().and_then(|s| self.design.object(s.object));
                    let mode = mode.map_or(TrimMode::Auto, |o| o.functions.trim);
                    if matches!(mode, TrimMode::Auto | TrimMode::Always | TrimMode::Hidden) {
                        self.finish_block();
                    }
                }
                // The thread holds on both sides of the path: some machines
                // cut it there, and on the others the operator does.
                if out && self.sewing {
                    self.tie_off();
                    self.tied = true;
                }
                self.out = out;
                let back = self.lifted;
                if !out && inside && self.sewing {
                    self.stitch(self.needle, true);
                }
                // The record where the needle is out or in again.
                self.functions.push(PlanFunction {
                    record: self.recs.len() - usize::from(!out && self.sewing && !self.recs.is_empty()),
                    object,
                    index,
                });
                if back && !out && inside && self.sewing {
                    self.lock_in();
                }
                return;
            }
            // (The router puts the steps of the object there.)
            FunctionKind::Object { .. } => return,
            FunctionKind::Stop { .. } => {
                self.pending_stops.push(Pending {
                    object,
                    reason: StopReason::Function,
                    function: Some(index),
                });
                if inside {
                    self.stop_here();
                }
                return;
            }
            FunctionKind::Trim => {
                // (A second trim here is the same trim.)
                self.own_trim |= self.sewing;
                self.finish_block();
                StitchKind::Trim
            }
            FunctionKind::Color { thread } => {
                self.own_trim = false;
                self.change_thread(*thread);
                StitchKind::ColorChange
            }
        };
        if let Some(k) = self.recs[before..].iter().rposition(|r| r.kind == made) {
            self.functions.push(PlanFunction {
                record: before + k,
                object,
                index,
            });
        }
    }

    /// Sews one run. `join` says how to go from the last run to this one;
    /// `tie_in` adds lock stitches when the run starts after a trim; `exact`
    /// keeps stitches shorter than the minimum. `acts` are the functions
    /// after its points (the point, the function).
    fn sew_run(
        &mut self,
        run: &[Point],
        travel: &[bool],
        join: Join,
        tie_in: bool,
        exact: bool,
        acts: &[(usize, usize)],
    ) {
        let Some((&first, rest)) = run.split_first() else {
            return;
        };
        // The thread is cut before the frame goes out.
        if self.goes_out && self.frame_out.is_some() {
            self.finish_block();
        }
        // The needle comes in after a path with the needle out: at the start
        // of the run, and with lock stitches.
        let back = self.sewing && self.lifted && !self.out;
        let join = match join {
            Join::Trim(TrimMode::Always) => join,
            Join::Trim(TrimMode::Auto | TrimMode::Hidden) if self.needle.distance(first) > self.opts.trim_mm => join,
            _ if back => Join::Jump,
            _ => join,
        };
        let mode = match join {
            Join::Trim(m) => m,
            Join::Jump | Join::Travel => TrimMode::Never,
        };
        // A travel stitch to a run that starts where the needle is: no
        // stitch (see [`SAME_PLACE_MM`]); nor one shorter than the shortest
        // stitch of the machine (it breaks the thread; P21 Milestone 14: the
        // travel run of a letter ended 0.23 mm from the first needle point
        // of the column after it).
        let mut tie_way = false;
        let apart = exact || self.needle.distance(first) >= SAME_PLACE_MM.max(self.opts.min_stitch_mm);
        if self.sewing && join == Join::Travel {
            self.stop_here();
            self.run_at = self.recs.len();
            let at = self.recs.len();
            self.stitch(first, apart);
            self.mark_travel(at);
        } else if self.sewing && join == Join::Jump {
            self.stop_here();
            self.run_at = self.recs.len();
            self.jump(first);
            self.stitch(first, true);
            tie_way = back && tie_in;
        } else if self.sewing {
            let gap = self.needle.distance(first);
            let near = gap <= self.opts.trim_mm;
            // Lock stitches at a way with no trim, if an object wants them.
            // (A trim below makes its own.)
            tie_way = self.between && tie_in && self.next_ties.at_way(gap);
            let tie_here = self.between && self.ties.at_way(gap);
            // Hidden travel: a way that later objects cover, if there is one.
            let hidden = match (&self.cover, mode) {
                (Some(c), TrimMode::Hidden) if !near => c.way(self.needle, first, self.place),
                _ => None,
            };
            match mode {
                TrimMode::Always => {
                    self.tie_off();
                    self.trim();
                    self.stop_here();
                }
                TrimMode::Hidden if hidden.is_some() => {
                    if tie_here {
                        self.tie_off();
                    }
                    self.stop_here();
                    self.run_at = self.recs.len();
                    let at = self.recs.len();
                    self.travel(hidden.as_deref().unwrap_or_default());
                    self.mark_travel(at);
                }
                TrimMode::Auto | TrimMode::Hidden if !near => {
                    self.tie_off();
                    self.trim();
                    self.stop_here();
                }
                // Travel stitch to the next run of the same color.
                TrimMode::Auto | TrimMode::Never | TrimMode::Hidden if near => {
                    if tie_here {
                        self.tie_off();
                    }
                    self.stop_here();
                    self.run_at = self.recs.len();
                    let at = self.recs.len();
                    if self.opts.travel_mm.is_some_and(|l| gap > l) {
                        self.travel(&[self.needle, first]);
                    } else {
                        self.stitch(first, apart);
                    }
                    self.mark_travel(at);
                }
                // The user wants travel stitches at any distance.
                TrimMode::Run => {
                    if tie_here {
                        self.tie_off();
                    }
                    self.stop_here();
                    self.run_at = self.recs.len();
                    let at = self.recs.len();
                    if apart {
                        self.travel(&[self.needle, first]);
                    }
                    self.mark_travel(at);
                }
                // A long gap with no trim: the thread stays and the needle jumps.
                TrimMode::Never | TrimMode::Auto | TrimMode::Hidden | TrimMode::Jump => {
                    if tie_here {
                        self.tie_off();
                    }
                    self.stop_here();
                    self.run_at = self.recs.len();
                    self.jump(first);
                    self.stitch(first, true);
                }
            }
        }
        if !self.sewing {
            self.stop_here();
            self.run_at = self.recs.len();
            if !self.out {
                self.start_at(first);
                self.jump(first);
                self.stitch(first, true);
                tie_way = tie_in;
                self.sewing = true;
            } else {
                self.jump(first);
            }
        }
        // A point nearer than two lock lengths gives lock stitches that
        // hold nothing: lock toward the next point past it.
        let ties = self.next_ties;
        let reach = self.lock_reach(&ties);
        if tie_way
            && !self.out
            && let Some(&next) = rest.iter().find(|p| p.distance(self.needle) >= reach).or(rest.first())
        {
            self.lock(next, &ties);
        }
        self.ties = self.next_ties;
        self.tie_off_enabled = self.next_tie_off;
        let mut acts = acts.iter().peekable();
        // Where the lock stitches at the needle point `at` go to.
        let toward = |at: Point, rest: &[Point]| {
            let far = rest.iter().find(|p| p.distance(at) >= reach).or(rest.first());
            far.filter(|_| tie_in).copied()
        };
        if acts.peek().is_some_and(|(at, _)| *at == 0) {
            self.toward = toward(self.needle, rest);
        }
        while let Some((_, index)) = acts.next_if(|(at, _)| *at == 0) {
            self.act(*index, true);
        }
        for (k, &p) in rest.iter().enumerate() {
            let at = self.recs.len();
            let act_here = acts.peek().is_some_and(|(at, _)| *at == k + 1);
            if exact || act_here || !self.leaves_out(p, rest.get(k + 1)) {
                self.stitch(p, exact);
            }
            if travel.get(k).copied().unwrap_or(false) {
                self.mark_travel(at);
            }
            if acts.peek().is_some_and(|(at, _)| *at == k + 1) {
                self.toward = toward(self.needle, &rest[k + 1..]);
            }
            while let Some((_, index)) = acts.next_if(|(at, _)| *at == k + 1) {
                self.act(*index, true);
            }
            // After a trim or a color change the run goes on at the same
            // place, with new lock stitches.
            if !self.sewing && !self.out && k + 1 < rest.len() {
                self.toward = toward(self.needle, &rest[k + 1..]);
                self.go_on();
            }
        }
    }

    fn finish_block(&mut self) {
        if self.sewing {
            self.tie_off();
            self.trim();
        }
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;
    use emb_model::{FillParams, HoopSelection, ObjectKind, Rgb, Rotation, RunningParams};

    use super::*;

    #[test]
    fn a_run_that_starts_near_the_needle_gets_no_travel_stitch() {
        let (d, opts) = (Design::new("t"), PlanOptions::default());
        let stitches = |start: Point, exact: bool| {
            let mut b = Builder::new(&d, &opts);
            b.sew_run(
                &[Point::new(0.0, 0.0), Point::new(3.0, 0.0)],
                &[],
                Join::Travel,
                false,
                false,
                &[],
            );
            b.sew_run(&[start, Point::new(3.0, 3.0)], &[], Join::Travel, false, exact, &[]);
            b.recs
                .iter()
                .filter(|r| r.kind == StitchKind::Stitch)
                .map(|r| r.pos)
                .collect::<Vec<_>>()
        };
        // 0.08 mm from the needle: no stitch there.
        let near = Point::new(3.06, 0.05);
        assert_eq!(
            stitches(near, false),
            vec![Point::new(0.0, 0.0), Point::new(3.0, 0.0), Point::new(3.0, 3.0)]
        );
        // A run of exact stitches (from a machine file) keeps each point.
        assert_eq!(stitches(near, true).len(), 4);
        // A travel stitch shorter than the shortest stitch of the machine
        // (0.3 mm) is not made either: it breaks the thread (P21 Milestone
        // 14). A longer one is a stitch.
        assert_eq!(stitches(Point::new(3.2, 0.0), false).len(), 3);
        assert_eq!(stitches(Point::new(3.35, 0.0), false).len(), 4);
    }

    fn kinds(p: &StitchPlan) -> Vec<StitchKind> {
        p.stitches.records.iter().map(|r| r.kind).collect()
    }

    fn count(p: &StitchPlan, k: StitchKind) -> usize {
        p.stitches.records.iter().filter(|r| r.kind == k).count()
    }

    /// A design with one object, a line from (0, 0) to (30, 0) with 3 mm
    /// stitches, red; and a blue thread.
    fn line_with(functions: Vec<StitchFunction>) -> (Design, ObjectId, [ThreadId; 2]) {
        let mut d = Design::new("f");
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        let blue = d.add_thread("Blue", Rgb(0, 0, 200));
        let id = add_line(&mut d, red, (0.0, 0.0), (30.0, 0.0), 3.0);
        d.object_mut(id).unwrap().stitch_functions = functions;
        (d, id, [red, blue])
    }

    fn at(x: f64, kind: FunctionKind) -> StitchFunction {
        StitchFunction::new(StitchPlace::at(Point::new(x, 0.0)), kind)
    }

    fn stop(note: &str) -> FunctionKind {
        FunctionKind::Stop { note: note.into() }
    }

    /// The kinds and places of the records, a short text for each: `S9` is
    /// a stitch at x = 9.
    fn text_of(p: &StitchPlan) -> String {
        p.stitches
            .records
            .iter()
            .map(|r| {
                let k = match r.kind {
                    StitchKind::Stitch => 'S',
                    StitchKind::Jump => 'J',
                    StitchKind::Trim => 'T',
                    StitchKind::ColorChange => 'C',
                    StitchKind::Stop => 'P',
                    StitchKind::End => 'E',
                    _ => '?',
                };
                format!("{k}{}", (r.pos.x * 10.0).round() / 10.0)
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// P26 Milestone 1: a stop at a stitch keeps the thread in the fabric,
    /// with no lock stitches and no second needle point.
    #[test]
    fn a_stop_at_a_stitch() {
        let (d, id, _) = line_with(vec![at(9.2, stop("Put the badge on"))]);
        let p = plan(&d);
        assert!(text_of(&p).contains("S9 P9 S12"), "{}", text_of(&p));
        assert_eq!(p.functions.len(), 1);
        assert_eq!(p.stitches.records[p.functions[0].record].kind, StitchKind::Stop);
        assert_eq!((p.stops.len(), p.functions[0].object), (1, id));
        assert!(
            p.stop_notes(&d)[0].ends_with("Put the badge on"),
            "{:?}",
            p.stop_notes(&d)
        );
        // Without the function, the same stitches.
        let (plain, ..) = line_with(vec![]);
        let stitches = |p: &StitchPlan| {
            p.stitches
                .records
                .iter()
                .filter(|r| r.kind != StitchKind::Stop)
                .copied()
                .collect::<Vec<_>>()
        };
        assert_eq!(stitches(&p), stitches(&plan(&plain)));
    }

    /// A trim at a stitch: lock stitches before it, and the object goes on at
    /// the same needle point with lock stitches.
    #[test]
    fn a_trim_at_a_stitch() {
        let (mut d, id, _) = line_with(vec![at(9.0, FunctionKind::Trim)]);
        let t = text_of(&plan(&d));
        assert!(t.contains("S9 S8.5 S9 S8.5 S9 T9 J9 S9 S9.5 S9 S9.5 S9 S12"), "{t}");
        // The object says if there are lock stitches.
        let f = &mut d.object_mut(id).unwrap().functions;
        (f.tie_in, f.tie_off) = (false, false);
        let t = text_of(&plan(&d));
        assert!(t.contains("S6 S9 T9 J9 S9 S12"), "{t}");
    }

    /// P26 Milestone 2: empty stitches and jumps at a needle point, the first
    /// and the last one too.
    #[test]
    fn empty_stitches_and_jumps_at_a_stitch() {
        let empty = |count| FunctionKind::EmptyStitches { count };
        let (d, ..) = line_with(vec![at(9.0, empty(3)), at(12.0, FunctionKind::EmptyJumps { count: 2 })]);
        let p = plan(&d);
        let t = text_of(&p);
        assert!(t.contains("S6 S9 S9 S9 S9 S12 J12 J12 S15"), "{t}");
        assert_eq!(p.functions.len(), 2);
        // At the start they come after the lock stitches, at the end before.
        let (d, ..) = line_with(vec![at(0.0, empty(2)), at(30.0, empty(2))]);
        let t = text_of(&plan(&d));
        assert!(t.contains("S0.5 S0 S0 S0 S3"), "{t}");
        assert!(t.contains("S30 S30 S30 S29.5"), "{t}");
        // A count that no machine has is cut.
        let (d, ..) = line_with(vec![at(9.0, empty(u32::MAX)), at(12.0, empty(0))]);
        assert!(plan(&d).stitches.stitch_count() < 100);
    }

    /// The needle out in the middle of an object, and in again: moves with no
    /// penetration, and the thread stays.
    /// A line of 30 mm with a small square inside it at 15 mm, `far` mm
    /// from the line.
    fn with_a_guest(far: f64, blue: bool) -> (Design, ObjectId, ObjectId) {
        let mut d = Design::new("t");
        let red = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
        let other = d.add_thread("Blue", emb_model::Rgb(0, 0, 200));
        let line = |pts: &[(f64, f64)]| ObjectKind::Running {
            path: {
                let mut p = Path::new().move_to(Point::new(pts[0].0, pts[0].1));
                for q in &pts[1..] {
                    p = p.line_to(Point::new(q.0, q.1));
                }
                p
            },
            params: RunningParams {
                stitch_length_mm: 3.0,
                ..Default::default()
            },
        };
        let host = d.add_object(red, line(&[(0.0, 0.0), (30.0, 0.0)]));
        let guest = d.add_object(
            if blue { other } else { red },
            line(&[(15.0, far), (18.0, far), (18.0, far + 3.0)]),
        );
        d.add_object(red, line(&[(30.0, 0.0), (30.0, 9.0)]));
        assert_eq!(d.insert_into(host, StitchPlace::at(Point::new(15.0, 0.0)), &[guest]), 1);
        (d, host, guest)
    }

    #[test]
    fn an_object_sews_inside_another_one() {
        let plan = |d: &Design| build_plan(d, &Default::default(), &mut Default::default());
        let count = |p: &StitchPlan, k: StitchKind| p.stitches.records.iter().filter(|r| r.kind == k).count();
        for far in [1.0, 5.0, 8.0] {
            let (d, host, guest) = with_a_guest(far, false);
            let p = plan(&d);
            // The exit test of P26 Milestone 4: the same thread, no trim
            // but the one at the end.
            assert_eq!(count(&p, StitchKind::Trim), 1, "{far}");
            assert_eq!(count(&p, StitchKind::Jump), 0, "{far}");
            let spans: Vec<ObjectId> = p.spans.iter().map(|s| s.object).collect();
            assert_eq!(spans[..3], [host, guest, host]);
            // The host has all its stitches: those of a plan with no guest,
            // and a second time the needle point where it goes on.
            let mut alone = d.clone();
            alone.free_inserted(guest);
            alone.remove_object(guest);
            let own = |p: &StitchPlan| -> Vec<Point> {
                let spans = p.spans.iter().filter(|s| s.object == host);
                spans
                    .flat_map(|s| p.stitches.records[s.records.clone()].iter().map(|r| r.pos))
                    .collect()
            };
            let mut mine = own(&p);
            let at = Point::new(15.0, 0.0);
            let again = mine.iter().rposition(|q| *q == at).unwrap();
            // (The way back to the line is travel of the host.)
            let back = mine.iter().position(|q| *q == at).unwrap();
            mine.drain(back + 1..=again);
            assert_eq!(mine, own(&plan(&alone)), "{far}");
            // Travel stitches there and back are travel.
            assert!(!p.travel.is_empty());
        }
        // (`functions` has the start of the object.)
        let (d, host, guest) = with_a_guest(5.0, false);
        let p = plan(&d);
        let start = p.spans.iter().find(|s| s.object == guest).unwrap().records.start;
        assert_eq!(
            p.functions,
            [PlanFunction {
                record: start,
                object: host,
                index: 0
            }]
        );
        // Too far: a trim there and one back.
        let (d, ..) = with_a_guest(25.0, false);
        assert_eq!(count(&plan(&d), StitchKind::Trim), 3);
        // Another thread: a color change there and back, and no more.
        let (d, host, guest) = with_a_guest(5.0, true);
        let p = plan(&d);
        assert_eq!(count(&p, StitchKind::ColorChange), 2);
        assert_eq!(p.stitches.threads.len(), 3);
        // The place of a stitch of the second part of the host.
        let last = p.spans.iter().rposition(|s| s.object == host).unwrap();
        let record = p.spans[last].records.end - 3;
        let (id, place) = function_place(&d, &mut Default::default(), &p, record).unwrap();
        assert_eq!(id, host);
        assert!(place.at.distance(p.stitches.records[record].pos) < 0.6 && place.along > 0.6);
        // A host that cannot sew: the object sews in its place.
        let mut empty = d.clone();
        if let ObjectKind::Running { path, .. } = &mut empty.object_mut(host).unwrap().kind {
            *path = Path::new();
        }
        assert!(plan(&empty).spans.iter().any(|s| s.object == guest));
    }

    #[test]
    fn functions_of_the_host_go_on_after_the_object_in_it() {
        let (mut d, host, guest) = with_a_guest(2.0, false);
        let blue = d.threads[1].id;
        let at = |x: f64| StitchPlace::at(Point::new(x, 0.0));
        let fs = &mut d.object_mut(host).unwrap().stitch_functions;
        fs.push(StitchFunction::new(at(6.0), FunctionKind::Color { thread: blue }));
        fs.push(StitchFunction::new(at(24.0), FunctionKind::Trim));
        let p = build_plan(&d, &Default::default(), &mut Default::default());
        // Red, blue, the object in it red, blue again, then the next line.
        let threads: Vec<u32> = p.stitches.threads.iter().map(|t| t.id.0).collect();
        assert_eq!(threads, [0, 1, 0, 1, 0]);
        assert_eq!(p.functions.len(), 3);
        assert!(p.functions.iter().all(|f| f.object == host));
        // The needle is out before and after it, and in for the object.
        let fs = &mut d.object_mut(host).unwrap().stitch_functions;
        fs.truncate(1);
        fs.push(StitchFunction::new(at(6.0), FunctionKind::NeedleOut));
        let p = build_plan(&d, &Default::default(), &mut Default::default());
        let recs = &p.stitches.records;
        let after = |x: f64, y: f64| {
            recs.iter()
                .any(|r| r.kind == StitchKind::Stitch && r.pos == Point::new(x, y))
        };
        assert!(!after(9.0, 0.0) && !after(24.0, 0.0), "the needle is out");
        assert!(after(18.0, 2.0));
        assert!(p.spans.iter().any(|s| s.object == guest));
    }

    #[test]
    fn objects_in_objects_sew_one_time_each() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
        let ids: Vec<ObjectId> = (0..100)
            .map(|k| {
                let y = f64::from(k);
                let path = Path::new().move_to(Point::new(0.0, y)).line_to(Point::new(30.0, y));
                d.add_object(
                    t,
                    ObjectKind::Running {
                        path,
                        params: RunningParams::default(),
                    },
                )
            })
            .collect();
        // Each in the one before, and the first in the last: a circle, and
        // too deep.
        for k in 0..100 {
            let id = ids[(k + 1) % 100];
            let place = StitchPlace::at(Point::new(f64::from(k as u32), 0.0));
            let f = StitchFunction::new(place, FunctionKind::Object { id });
            d.object_mut(ids[k]).unwrap().stitch_functions = vec![f.clone(), f];
        }
        let p = build_plan(&d, &Default::default(), &mut Default::default());
        for id in ids {
            let own = p.spans.iter().filter(|s| s.object == id);
            let n: usize = own
                .map(|s| {
                    p.stitches.records[s.records.clone()]
                        .iter()
                        .filter(|r| r.kind == StitchKind::Stitch)
                        .count()
                })
                .sum();
            assert!((12..40).contains(&n), "{id:?}: {n}");
        }
    }

    #[test]
    fn the_needle_goes_out_and_in() {
        let (d, id, _) = line_with(vec![at(9.0, FunctionKind::NeedleOut), at(18.0, FunctionKind::NeedleIn)]);
        let p = plan(&d);
        let t = text_of(&p);
        assert!(
            t.contains("S6 S9 S8.5 S9 S8.5 S9 J12 J15 J18 S18 S18.5 S18 S18.5 S18 S21"),
            "{t}"
        );
        assert_eq!(count(&p, StitchKind::Trim), 1);
        assert_eq!(p.functions.len(), 2);
        assert_eq!(p.stitches.records[p.functions[1].record].kind, StitchKind::Stitch);
        // Up to the end: lock stitches where the needle goes out, and none
        // in the air.
        let (d, ..) = line_with(vec![at(9.0, FunctionKind::NeedleOut)]);
        let t = text_of(&plan(&d));
        assert!(t.contains("S9 S8.5 S9 S8.5 S9 J12 J15 J18 J21 J24 J27 J30 T30"), "{t}");
        // With a trim there: the lock stitches are stitches, and the object
        // starts again with lock stitches.
        let (mut d, ..) = line_with(vec![
            at(9.0, FunctionKind::NeedleOut),
            at(9.0, FunctionKind::Trim),
            at(18.0, FunctionKind::NeedleIn),
        ]);
        let t = text_of(&plan(&d));
        assert!(t.contains("S9 S8.5 S9 S8.5 S9 T9 J12 J15 J18 S18 S18.5 S18"), "{t}");
        // The next object sews.
        let red = d.object(id).unwrap().thread;
        d.object_mut(id).unwrap().stitch_functions.truncate(1);
        add_line(&mut d, red, (31.0, 0.0), (40.0, 0.0), 3.0);
        let t = text_of(&plan(&d));
        assert!(t.contains("J30 J31 S31 S31.5 S31 S31.5 S31 S34"), "{t}");
        // The object says if there are lock stitches.
        let (mut d, id, _) = line_with(vec![at(9.0, FunctionKind::NeedleOut), at(18.0, FunctionKind::NeedleIn)]);
        let f = &mut d.object_mut(id).unwrap().functions;
        (f.tie_in, f.tie_off) = (false, false);
        let t = text_of(&plan(&d));
        assert!(t.contains("S6 S9 J12 J15 J18 S18 S21"), "{t}");
    }

    /// More functions at one needle point: one trim, no jump that nobody
    /// asked for, and the empty stitches after the thread goes in again.
    #[test]
    fn a_trim_with_other_functions_at_one_stitch() {
        let trim = || at(9.0, FunctionKind::Trim);
        let empty = || at(9.0, FunctionKind::EmptyStitches { count: 2 });
        let jumps = || at(9.0, FunctionKind::EmptyJumps { count: 2 });
        let text = |list| text_of(&plan(&line_with(list).0));
        for (list, wanted) in [
            (vec![trim(), trim()], "S9 T9 J9 S9 S9.5 S9 S9.5 S9 S12"),
            (vec![trim(), empty()], "S9 T9 J9 S9 S9.5 S9 S9.5 S9 S9 S9 S12"),
            (vec![trim(), jumps()], "S9 T9 J9 J9 J9 S9 S9.5 S9 S9.5 S9 S12"),
            (vec![trim(), at(9.0, stop("x"))], "S9 T9 P9 S9 S9.5 S9 S9.5 S9 S12"),
            (vec![empty(), trim()], "S6 S9 S9 S9 S8.5 S9 S8.5 S9 T9 J9 S9"),
        ] {
            let t = text(list);
            assert!(t.contains(wanted), "{t}");
            assert_eq!(t.matches('T').count(), 2, "{t}");
        }
    }

    /// Two stops at one place are one stop of the machine, with the texts of
    /// both (the independent review: one was lost).
    #[test]
    fn stops_at_one_place_keep_all_notes() {
        let (mut d, _, [red, _]) = line_with(vec![at(30.0, stop("Turn the hoop"))]);
        let next = add_line(&mut d, red, (31.0, 0.0), (40.0, 0.0), 3.0);
        d.object_mut(next).unwrap().stitch_functions = vec![at(31.0, stop("Put the badge on"))];
        let notes = |p: &StitchPlan| p.stop_notes(&d).join(" | ");
        let p = plan(&d);
        assert_eq!((count(&p, StitchKind::Stop), p.stops.len()), (1, 2));
        assert!(notes(&p).contains("Turn the hoop") && notes(&p).contains("Put the badge on"));
        assert_eq!(p.functions.len(), 2);
        // The stop for the foam, and a stop with no text.
        let mut d = d.clone();
        d.object_mut(next).unwrap().stitch_functions.clear();
        let foam = d.add_object(
            red,
            ObjectKind::Satin {
                geometry: emb_model::SatinGeometry::from_centerline(
                    &Path::new().move_to(Point::new(0.0, 9.0)).line_to(Point::new(30.0, 9.0)),
                    4.0,
                ),
                params: emb_model::SatinParams {
                    puff: true,
                    ..Default::default()
                },
            },
        );
        d.move_object(foam, 1);
        let p = plan(&d);
        let all = p.stop_notes(&d).join(" | ");
        assert_eq!(count(&p, StitchKind::Stop), 1, "{all}");
        assert!(
            all.contains("Turn the hoop") && all.contains(StopReason::PlaceFoam.text()),
            "{all}"
        );
        d.object_mut(ObjectId(1)).unwrap().stitch_functions = vec![at(30.0, stop(""))];
        assert_eq!(plan(&d).stops.len(), 1, "a stop with no text says nothing");
    }

    /// A full object with the needle out: the way of the frame, after a trim.
    #[test]
    fn a_path_with_the_needle_out() {
        let (mut d, first, [red, _]) = line_with(vec![]);
        let path = add_line(&mut d, red, (30.5, 0.0), (39.5, 0.0), 3.0);
        d.object_mut(path).unwrap().stitch_functions = vec![at(30.5, FunctionKind::NeedleOut)];
        let last = add_line(&mut d, red, (40.0, 0.0), (49.0, 0.0), 3.0);
        let p = plan(&d);
        let t = text_of(&p);
        assert!(t.contains("S30 T30 J30.5 J33.5 J36.5 J39.5 J40 S40 S40.5"), "{t}");
        let spans: Vec<_> = p.spans.iter().map(|s| s.object).collect();
        assert_eq!(spans, [first, path, last]);
        let records = p.spans[1].records.clone();
        assert_eq!(records.len(), 4, "{records:?}");
        // The way back: a function at a record of the path.
        let (id, place) = function_place(&d, &mut StitchCache::default(), &p, records.start + 1).unwrap();
        assert_eq!((id, place.at), (path, Point::new(33.5, 0.0)));
    }

    /// A color change inside an object, and back at its end: the next object
    /// of the thread of the object has a color change before it, and the
    /// next one of the other thread none.
    #[test]
    fn a_color_change_at_a_stitch() {
        let (mut d, id, [red, blue]) = line_with(vec![at(15.0, FunctionKind::Color { thread: ThreadId(1) })]);
        let p = plan(&d);
        let t = text_of(&p);
        assert!(t.contains("S15 S14.5 S15 T15 C15 S15 S15.5"), "{t}");
        assert_eq!(p.stitches.threads.iter().map(|t| t.id).collect::<Vec<_>>(), [red, blue]);
        assert_eq!(p.spans.len(), 1);
        let next = add_line(&mut d, red, (31.0, 0.0), (40.0, 0.0), 3.0);
        let p = plan(&d);
        assert_eq!(p.stitches.threads.len(), 3, "red, blue, red");
        assert_eq!(count(&p, StitchKind::ColorChange), 2);
        assert_eq!(p.spans[1].object, next);
        // The next object is blue: it goes on with no trim (1 mm).
        d.object_mut(next).unwrap().thread = blue;
        let p = plan(&d);
        assert_eq!(count(&p, StitchKind::ColorChange), 1);
        assert_eq!(count(&p, StitchKind::Trim), 2, "at the change and at the end");
        // Back to the first thread in the object.
        d.object_mut(id)
            .unwrap()
            .stitch_functions
            .push(at(21.0, FunctionKind::Color { thread: red }));
        let p = plan(&d);
        assert_eq!(
            p.stitches.threads.iter().map(|t| t.id).collect::<Vec<_>>(),
            [red, blue, red, blue]
        );
    }

    /// A function at the first needle point comes before the object, one at
    /// the last needle point after it.
    #[test]
    fn functions_at_the_ends_of_an_object() {
        let blue = FunctionKind::Color { thread: ThreadId(1) };
        // All of the line is blue: no red at all.
        let (d, ..) = line_with(vec![at(0.0, blue.clone())]);
        let p = plan(&d);
        assert_eq!(p.stitches.threads.len(), 1);
        assert_eq!(p.stitches.threads[0].id, ThreadId(1));
        // After the last stitch no stitch is left for the color.
        let (d, ..) = line_with(vec![at(30.0, blue)]);
        assert_eq!(count(&plan(&d), StitchKind::ColorChange), 0);
        // A trim at the end cuts before the next object, a short way off.
        let (mut d, ..) = line_with(vec![at(30.0, FunctionKind::Trim)]);
        add_line(&mut d, ThreadId(0), (31.0, 0.0), (40.0, 0.0), 3.0);
        assert_eq!(count(&plan(&d), StitchKind::Trim), 2);
        // A note at the end shows at the color change after it.
        let (mut d, ..) = line_with(vec![at(30.0, stop("Turn"))]);
        add_line(&mut d, ThreadId(1), (31.0, 0.0), (40.0, 0.0), 3.0);
        let p = plan(&d);
        assert_eq!(count(&p, StitchKind::Stop), 0);
        assert_eq!(p.stitches.records[p.stops[0].record].kind, StitchKind::ColorChange);
        assert!(p.stop_notes(&d)[0].ends_with("Turn"));
    }

    /// The exit test of the milestone: after a reshape, another density or
    /// another stitch type, the stop is at the nearest needle point, in the
    /// top stitches if it was there.
    #[test]
    fn a_function_stays_at_the_nearest_stitch() {
        let block = |w: f64, h: f64, params: FillParams| ObjectKind::Fill {
            outer: Path::rect(emb_geom::BBox::new(Point::new(0.0, 0.0), Point::new(w, h))),
            holes: vec![],
            params,
        };
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let id = d.add_object(t, block(20.0, 20.0, FillParams::default()));
        // At a stitch in the middle of the top rows.
        let p = plan(&d);
        let record = p.spans[0].records.end * 3 / 4;
        let (o, place) = function_place(&d, &mut StitchCache::default(), &p, record).unwrap();
        assert_eq!(o, id);
        assert!(!place.under);
        assert!(p.stitches.records[record].pos.distance(place.at) < 1e-9);
        d.object_mut(id).unwrap().stitch_functions = vec![StitchFunction::new(place, stop(""))];
        // Exactly there with no change.
        let q = plan(&d);
        assert_eq!(q.stops[0].record, record + 1);
        assert_eq!(q.stitches.records[record + 1].pos, p.stitches.records[record].pos);
        for kind in [
            block(26.0, 21.0, FillParams::default()),
            block(
                20.0,
                20.0,
                FillParams {
                    spacing_mm: 0.7,
                    angle_deg: 30.0,
                    ..FillParams::default()
                },
            ),
            ObjectKind::Satin {
                geometry: emb_model::SatinGeometry {
                    rail_a: Path::new().move_to(Point::new(0.0, 6.0)).line_to(Point::new(20.0, 6.0)),
                    rail_b: Path::new()
                        .move_to(Point::new(0.0, 14.0))
                        .line_to(Point::new(20.0, 14.0)),
                    rungs: vec![],
                },
                params: Default::default(),
            },
        ] {
            d.object_mut(id).unwrap().kind = kind;
            let q = plan(&d);
            assert_eq!(q.stops.len(), 1);
            let at = q.stops[0].record;
            // The needle points of the top stitches: those after the first
            // third (the underlay sews first).
            let recs = &q.stitches.records;
            let span = q.spans[0].records.clone();
            let near = recs[span.start + span.len() / 2..span.end]
                .iter()
                .filter(|r| r.kind == StitchKind::Stitch)
                .map(|r| r.pos.distance(place.at))
                .fold(f64::INFINITY, f64::min);
            assert!(
                at > span.start + span.len() / 4,
                "in the top stitches: {at} of {span:?}"
            );
            assert!(recs[at].pos.distance(place.at) <= near + SAME_POINT_MM + 1e-9);
        }
    }

    /// A line that goes and comes back sews each needle point two times: the
    /// hint keeps the function on its way.
    #[test]
    fn a_function_on_the_way_back_stays_there() {
        let (mut d, id, _) = line_with(vec![]);
        if let ObjectKind::Running { params, .. } = &mut d.object_mut(id).unwrap().kind {
            params.pass = RunPass::Backtrack;
        }
        let p = plan(&d);
        let back = p.stitches.records.iter().rposition(|r| r.pos.x == 9.0).unwrap();
        let (_, place) = function_place(&d, &mut StitchCache::default(), &p, back).unwrap();
        d.object_mut(id).unwrap().stitch_functions = vec![StitchFunction::new(place, stop(""))];
        assert!(text_of(&plan(&d)).contains("S12 S9 P9 S6"));
        if let ObjectKind::Running { params, .. } = &mut d.object_mut(id).unwrap().kind {
            params.stitch_length_mm = 1.5;
        }
        assert!(text_of(&plan(&d)).contains("S10.5 S9 P9 S7.5"));
    }

    /// Wrong values from a file: no panic, no endless work.
    #[test]
    fn wrong_functions_do_no_harm() {
        let mut list = vec![at(f64::NAN, stop("")), at(1e300, FunctionKind::Trim)];
        list.push(at(9.0, FunctionKind::Color { thread: ThreadId(77) }));
        list.extend((0..5000).map(|k| at(f64::from(k % 30), FunctionKind::Trim)));
        list[5].place.along = f64::NAN;
        let (d, ..) = line_with(list);
        let p = plan(&d);
        assert!(p.stitches.records.len() < 20_000);
        assert!(p.stitches.records.iter().all(|r| r.pos.x.is_finite()));
    }

    /// The slow function: a `Slow` record before the first stitch of the
    /// object (after the jump to it), and `Fast` before the next object
    /// that is not slow. The lock stitches of an object have its speed.
    #[test]
    fn slow_objects_get_speed_records() {
        let mut d = Design::new("speed");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let line = |y: f64| ObjectKind::Running {
            path: Path::new().move_to(Point::new(0.0, y)).line_to(Point::new(30.0, y)),
            params: RunningParams::default(),
        };
        let a = d.add_object(t, line(0.0));
        let b = d.add_object(t, line(20.0));
        let c = d.add_object(t, line(40.0));
        d.object_mut(b).unwrap().functions.slow = true;
        let p = build_plan(&d, &PlanOptions::default(), &mut StitchCache::default());
        let k = kinds(&p);
        assert_eq!(count(&p, StitchKind::Slow), 1);
        assert_eq!(count(&p, StitchKind::Fast), 1);
        let slow = k.iter().position(|x| *x == StitchKind::Slow).unwrap();
        let fast = k.iter().position(|x| *x == StitchKind::Fast).unwrap();
        assert_eq!(k[slow - 1], StitchKind::Jump, "after the jump to object b");
        assert_eq!(k[slow + 1], StitchKind::Stitch);
        // The trims of b come before Fast (b's lock stitches are slow).
        assert!(k[slow..fast].contains(&StitchKind::Trim), "{k:?}");
        let spans: Vec<_> = p.spans.iter().map(|s| (s.object, s.records.clone())).collect();
        let sb = &spans.iter().find(|s| s.0 == b).unwrap().1;
        assert!(sb.start > slow, "the span of b starts after the speed record");
        let _ = (a, c);
        // No slow object: no speed records, so the other designs do not change.
        d.object_mut(b).unwrap().functions.slow = false;
        let p = build_plan(&d, &PlanOptions::default(), &mut StitchCache::default());
        assert!(
            !kinds(&p)
                .iter()
                .any(|x| matches!(x, StitchKind::Slow | StitchKind::Fast))
        );
    }

    fn add_line(d: &mut Design, t: emb_model::ThreadId, a: (f64, f64), b: (f64, f64), len: f64) -> ObjectId {
        d.add_object(
            t,
            ObjectKind::Running {
                path: Path::new().move_to(Point::new(a.0, a.1)).line_to(Point::new(b.0, b.1)),
                params: RunningParams {
                    stitch_length_mm: len,
                    ..RunningParams::default()
                },
            },
        )
    }

    fn plan(d: &Design) -> StitchPlan {
        build_plan(d, &PlanOptions::default(), &mut StitchCache::default())
    }

    /// The trim distance of the design wins over the one of the machine
    /// (P22 Milestone 2): a 3 mm gap is a trim at the 2 mm of the machine,
    /// and a travel stitch at 4 mm.
    #[test]
    fn the_trim_distance_of_the_design_wins() {
        let mut d = Design::new("gap");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        add_line(&mut d, t, (0.0, 0.0), (20.0, 0.0), 2.5);
        add_line(&mut d, t, (23.0, 0.0), (40.0, 0.0), 2.5);
        let trims = |d: &Design| count(&plan(d), StitchKind::Trim);
        assert_eq!(trims(&d), 2, "a trim at the gap and at the end");
        d.trim_gap_mm = Some(4.0);
        assert_eq!(trims(&d), 1, "only at the end");
        assert_eq!(plan(&d).travel.len(), 1, "the stitch over the gap is travel");
    }

    #[test]
    fn single_line_structure() {
        let mut d = Design::new("t");
        let red = d.add_thread("Red", Rgb(255, 0, 0));
        add_line(&mut d, red, (5.0, 0.0), (15.0, 0.0), 2.5);
        let p = plan(&d);
        let k = kinds(&p);
        assert_eq!(k.first(), Some(&StitchKind::Jump));
        assert_eq!(&k[k.len() - 2..], &[StitchKind::Trim, StitchKind::End]);
        assert_eq!(p.stitches.threads.len(), 1);
        assert_eq!(count(&p, StitchKind::ColorChange), 0);
        // 5 line points + 4 tie-in + 4 tie-off.
        assert_eq!(count(&p, StitchKind::Stitch), 13);
        // Tie-in stitches are 0.5 mm.
        let s: Vec<Point> = p
            .stitches
            .records
            .iter()
            .filter(|r| r.kind == StitchKind::Stitch)
            .map(|r| r.pos)
            .collect();
        assert_eq!(s[0], Point::new(5.0, 0.0));
        assert!((s[1].x - 5.5).abs() < 1e-12);
        assert!(p.warnings.is_empty());
    }

    #[test]
    fn vectors_sew_nothing_and_do_not_split_a_color() {
        let mut d = Design::new("t");
        let red = d.add_thread("Red", Rgb(255, 0, 0));
        let blue = d.add_thread("Blue", Rgb(0, 0, 255));
        add_line(&mut d, red, (0.0, 0.0), (10.0, 0.0), 2.5);
        let before = count(&plan(&d), StitchKind::Stitch);
        d.add_object(
            blue,
            ObjectKind::Vector {
                path: emb_geom::Path::rect(emb_geom::BBox::new(Point::new(0.0, 5.0), Point::new(9.0, 9.0))),
                style: emb_model::VectorStyle::filled(Rgb(0, 0, 255)),
            },
        );
        add_line(&mut d, red, (0.0, 1.0), (10.0, 1.0), 2.5);
        let p = plan(&d);
        assert_eq!(
            count(&p, StitchKind::ColorChange),
            0,
            "red, (artwork), red is one color"
        );
        assert_eq!(p.stitches.threads.len(), 1);
        assert!(count(&p, StitchKind::Stitch) > before);
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    }

    #[test]
    fn tie_in_locks_toward_a_point_far_enough() {
        let mut d = Design::new("t");
        let red = d.add_thread("Red", Rgb(255, 0, 0));
        d.add_object(
            red,
            ObjectKind::Running {
                path: Path::new()
                    .move_to(Point::new(0.0, 0.0))
                    .line_to(Point::new(0.05, 0.0))
                    .line_to(Point::new(0.05, 10.0)),
                params: RunningParams::default(),
            },
        );
        let p = plan(&d);
        let s: Vec<Point> = p
            .stitches
            .records
            .iter()
            .filter(|r| r.kind == StitchKind::Stitch)
            .map(|r| r.pos)
            .collect();
        // The lock stitches go 0.5 mm toward (0.05, 10), not 0.025 mm
        // toward (0.05, 0), which a machine file would put in one hole.
        assert!(s[1].distance(s[0]) > 0.4, "{:?}", &s[..4]);
    }

    /// No lock stitch is shorter than the shortest stitch of the machine:
    /// where the first or last stitch is very short (a column that ends in
    /// a point), the lock goes toward a needle point farther on (ADR 0163).
    #[test]
    fn lock_stitches_are_not_shorter_than_the_shortest_stitch() {
        let mut d = Design::new("t");
        let red = d.add_thread("Red", Rgb(255, 0, 0));
        d.add_object(
            red,
            ObjectKind::Running {
                path: Path::new()
                    .move_to(Point::new(0.0, 0.0))
                    .line_to(Point::new(0.2, 0.0))
                    .line_to(Point::new(0.2, 10.0))
                    .line_to(Point::new(0.4, 10.0)),
                params: RunningParams {
                    style: emb_model::RunStyle::Manual,
                    ..RunningParams::default()
                },
            },
        );
        let p = plan(&d);
        let min = PlanOptions::default().min_stitch_mm;
        let s: Vec<Point> = p
            .stitches
            .records
            .iter()
            .filter(|r| r.kind == StitchKind::Stitch)
            .map(|r| r.pos)
            .collect();
        // The tie-in: four stitches from the start; the tie-off: the last
        // four (the path keeps its own short corners: a manual run).
        let n = s.len();
        let locks: Vec<f64> = s[..5]
            .windows(2)
            .chain(s[n - 5..].windows(2))
            .map(|w| w[0].distance(w[1]))
            .collect();
        assert!(locks.iter().all(|&l| l >= min - 1e-9), "{locks:?} in {s:?}");
    }

    #[test]
    fn small_gap_travels_large_gap_trims() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        add_line(&mut d, t, (0.0, 0.0), (10.0, 0.0), 2.5);
        add_line(&mut d, t, (11.0, 0.0), (20.0, 0.0), 2.5); // 1 mm gap
        add_line(&mut d, t, (40.0, 0.0), (50.0, 0.0), 2.5); // 20 mm gap
        let p = plan(&d);
        assert_eq!(
            count(&p, StitchKind::Trim),
            2,
            "one between lines 2 and 3, one at the end"
        );
    }

    /// Three lines of one color: a 1 mm gap, then a 20 mm gap.
    fn three_lines() -> (Design, [ObjectId; 3]) {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        let a = add_line(&mut d, t, (0.0, 0.0), (10.0, 0.0), 2.5);
        let b = add_line(&mut d, t, (11.0, 0.0), (20.0, 0.0), 2.5);
        let c = add_line(&mut d, t, (40.0, 0.0), (50.0, 0.0), 2.5);
        (d, [a, b, c])
    }

    #[test]
    fn auto_start_and_end_and_a_turned_hoop() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        add_line(&mut d, t, (10.0, 0.0), (20.0, 0.0), 2.0);
        d.start_end.start = Some(emb_model::Anchor::Point {
            point: Point::new(30.0, 0.0),
        });
        d.start_end.end = Some(emb_model::Anchor::HoopCenter);
        let mut cache = StitchCache::default();
        let plan = build_plan(&d, &PlanOptions::default(), &mut cache);
        let r = &plan.stitches.records;
        assert_eq!((r[0].kind, r[0].pos), (StitchKind::Jump, Point::new(30.0, 0.0)));
        // The line starts at its end near the start point.
        let first = r.iter().find(|x| x.kind == StitchKind::Stitch).unwrap();
        assert_eq!(first.pos, Point::new(20.0, 0.0));
        let n = r.len();
        assert_eq!((r[n - 2].kind, r[n - 2].pos), (StitchKind::Jump, Point::ZERO));
        assert_eq!(r[n - 3].kind, StitchKind::Trim);

        // A hoop turned 90° clockwise: the line right of the center is above it in the file.
        d.start_end = Default::default();
        d.hoop.angle_deg = 90.0;
        let plan = build_plan(&d, &PlanOptions::default(), &mut cache);
        let ys: Vec<f64> = plan
            .stitches
            .records
            .iter()
            .filter(|x| x.kind == StitchKind::Stitch)
            .map(|x| x.pos.y)
            .collect();
        assert!(ys.iter().all(|y| (-20.0 - 1e-9..=-10.0 + 1e-9).contains(y)), "{ys:?}");
    }

    #[test]
    fn trim_always_and_never() {
        let (mut d, [a, b, _]) = three_lines();
        d.object_mut(a).unwrap().functions.trim = TrimMode::Always;
        d.object_mut(b).unwrap().functions.trim = TrimMode::Never;
        let p = plan(&d);
        assert_eq!(count(&p, StitchKind::Trim), 2, "after line 1 (always) and at the end");
        // Line 2 to line 3 is a jump with the thread still in the fabric.
        let k = kinds(&p);
        let jumps: Vec<usize> = (0..k.len()).filter(|&i| k[i] == StitchKind::Jump).collect();
        // Line 1 starts at the origin, where the needle is, so it needs no jump.
        assert_eq!(jumps.len(), 2, "after the trim, and the 20 mm gap");
        assert_eq!(k[jumps[1] - 1], StitchKind::Stitch, "no trim before the last jump");
        assert_eq!(p.stitches.records[jumps[1]].pos, Point::new(40.0, 0.0));
    }

    #[test]
    fn no_lock_stitches_when_off() {
        let (d, _) = three_lines();
        let with = count(&plan(&d), StitchKind::Stitch);
        let mut d2 = d.clone();
        for id in d.objects().iter().map(|o| o.id).collect::<Vec<_>>() {
            let f = &mut d2.object_mut(id).unwrap().functions;
            f.tie_in = false;
            f.tie_off = false;
        }
        // Two trims, so two tie-ins and two tie-offs of four stitches each.
        assert_eq!(with - count(&plan(&d2), StitchKind::Stitch), 16);
    }

    #[test]
    fn stop_after_an_object() {
        let (mut d, [a, _, c]) = three_lines();
        d.object_mut(a).unwrap().functions.stop = true;
        // The last object: the end follows, so no stop.
        d.object_mut(c).unwrap().functions.stop = true;
        let p = plan(&d);
        assert_eq!(count(&p, StitchKind::Stop), 1);
        let i = p
            .stitches
            .records
            .iter()
            .position(|r| r.kind == StitchKind::Stop)
            .unwrap();
        assert_eq!(p.stitches.records[i].pos, Point::new(10.0, 0.0), "where line 1 ends");
        // The stop does not cut the thread: line 2 follows with a travel stitch.
        assert_eq!(p.stitches.records[i + 1].kind, StitchKind::Stitch);
        assert!(p.spans[0].records.end <= i);

        // With a trim after the object, the stop comes after the trim.
        d.object_mut(a).unwrap().functions.trim = TrimMode::Always;
        let p = plan(&d);
        let k = kinds(&p);
        let i = k.iter().position(|x| *x == StitchKind::Stop).unwrap();
        assert_eq!(k[i - 1], StitchKind::Trim);
        assert_eq!(k[i + 1], StitchKind::Jump);
    }

    #[test]
    fn applique_sews_in_order_with_stops() {
        use emb_model::{AppliqueParams, AppliquePiece};
        let mut d = Design::new("t");
        let t = d.add_thread("navy", Rgb(0, 0, 80));
        let square = Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(30.0, 30.0)));
        let id = d.add_object(
            t,
            ObjectKind::Applique {
                pieces: vec![AppliquePiece::new(square, Vec::new())],
                params: AppliqueParams::default(),
            },
        );
        let p = plan(&d);
        assert_eq!(count(&p, StitchKind::Stop), 2);
        let reasons: Vec<StopReason> = p.stops.iter().map(|s| s.reason).collect();
        assert_eq!(reasons, [StopReason::PlaceFabric, StopReason::TrimFabric]);
        assert_eq!(
            p.stop_notes(&d),
            [
                "Color 1, object #1 Appliqué: Put the appliqué fabric on",
                "Color 1, object #1 Appliqué: Cut away the appliqué fabric outside the tack-down"
            ]
        );
        assert!(p.stops.iter().all(|s| s.object == id));
        for s in &p.stops {
            assert_eq!(p.stitches.records[s.record].kind, StitchKind::Stop);
        }
        // Stitches before the first stop (placement), between (tack-down) and after (cover).
        let (a, b) = (p.stops[0].record, p.stops[1].record);
        let stitches = |r: std::ops::Range<usize>| {
            p.stitches.records[r]
                .iter()
                .filter(|x| x.kind == StitchKind::Stitch)
                .count()
        };
        assert!(stitches(0..a) > 30 && stitches(a..b) > 30 && stitches(b..p.stitches.records.len()) > 100);
        // The thread is not cut at the stops.
        assert_eq!(count(&p, StitchKind::Trim), 1);
        // With no placement line and the object first, the fabric goes on before the start: no stop.
        if let ObjectKind::Applique { params, .. } = &mut d.object_mut(id).unwrap().kind {
            params.placement = false;
        }
        let p = plan(&d);
        assert_eq!(p.stops.len(), 1);
        assert_eq!(p.stops[0].reason, StopReason::TrimFabric);
    }

    /// ADR 0257: the pattern of a sculpture run keeps the times of each
    /// stitch when the plan reverses the line or starts a closed line at
    /// another point.
    /// P29 Milestone 4: the frame goes out before each stop, and the
    /// stitches are the same as with no frame-out but for the lock stitches.
    #[test]
    fn the_frame_goes_out_before_the_stops_and_comes_back() {
        use emb_model::{AppliqueParams, AppliquePiece};
        let design = |out: bool, line_first: bool, two_colors: bool| {
            let mut d = Design::new("t");
            let t = d.add_thread("navy", Rgb(0, 0, 80));
            d.hoop.selection = HoopSelection::Preset { id: "round_120".into() };
            if line_first {
                add_line(&mut d, t, (-30.0, -30.0), (-10.0, -30.0), 2.0);
            }
            let t = if two_colors {
                d.add_thread("red", Rgb(90, 0, 0))
            } else {
                t
            };
            let square = Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(30.0, 30.0)));
            let params = AppliqueParams {
                frame_out: out,
                // The first run of the appliqué has the stop then.
                placement: !line_first,
                ..Default::default()
            };
            d.add_object(
                t,
                ObjectKind::Applique {
                    pieces: vec![AppliquePiece::new(square, Vec::new())],
                    params,
                },
            );
            d
        };
        let hoops = emb_model::HoopCatalog::builtin();
        for (line_first, two_colors) in [(false, false), (true, false), (true, true)] {
            let mut d = design(true, line_first, two_colors);
            let field = hoops.get("round_120").expect("the hoop").clone();
            for own in [None, Some(Point::new(20.0, 10.0)), Some(Point::new(900.0, -900.0))] {
                d.frame_out = own;
                let p = plan(&d);
                let r = &p.stitches.records;
                let to = field.frame_out_place(own);
                assert!(field.contains(to, 4.9), "{to:?}");
                if own == Some(Point::new(20.0, 10.0)) {
                    assert_eq!(to, Point::new(20.0, 10.0));
                }
                let outs: Vec<usize> = (0..r.len()).filter(|&i| r[i].kind == StitchKind::FrameOut).collect();
                assert_eq!((outs.len(), p.stops.len()), (2, 2), "{line_first} {two_colors}");
                for (&i, s) in outs.iter().zip(&p.stops) {
                    assert_eq!(r[i - 1].kind, StitchKind::Trim);
                    assert!(matches!(r[i + 1].kind, StitchKind::Stop | StitchKind::ColorChange));
                    assert_eq!(s.record, i + 1);
                    assert_eq!((r[i].pos, r[i + 1].pos), (to, to));
                    // The way back to the first stitch of the next run.
                    assert_eq!((r[i + 2].kind, r[i + 3].kind), (StitchKind::Jump, StitchKind::Stitch));
                    assert_eq!(r[i + 2].pos, r[i + 3].pos);
                }
                // The box of the design does not have the place.
                let plain = plan(&design(false, line_first, two_colors));
                assert_eq!(p.stitches.extents(), plain.stitches.extents());
                // The same needle points in the same order.
                let points = |p: &StitchPlan| {
                    let mut v: Vec<Point> = Vec::new();
                    for r in p.stitches.records.iter().filter(|r| r.kind == StitchKind::Stitch) {
                        v.push(r.pos);
                    }
                    v
                };
                let mut all = points(&p).into_iter();
                assert!(points(&plain).iter().all(|q| all.any(|a| a == *q)));
                // Each object has its own records.
                for s in &p.spans {
                    assert!(s.records.clone().all(|i| i < r.len()));
                    assert_eq!(r[s.records.start].kind, StitchKind::Stitch);
                }
            }
        }
        // With no hoop, in the box of the design.
        let mut d = design(true, false, false);
        d.hoop.selection = HoopSelection::OpenField;
        for own in [None, Some(Point::new(500.0, 500.0))] {
            d.frame_out = own;
            let p = plan(&d);
            let b = p.stitches.extents().expect("stitches").expand(0.01);
            let outs = p.stitches.records.iter().filter(|r| r.kind == StitchKind::FrameOut);
            assert!(outs.clone().all(|r| b.contains(r.pos)));
            assert_eq!(outs.count(), 2);
        }
    }

    #[test]
    fn a_sculpture_pattern_goes_with_its_stitches() {
        let sculpt = emb_model::Sculpt {
            first: emb_model::SculptPart {
                stitch_mm: 3.0,
                times: 3,
                in_a_row: 2,
            },
            second: emb_model::SculptPart {
                stitch_mm: 1.0,
                times: 1,
                in_a_row: 1,
            },
        };
        let params = RunningParams {
            style: RunStyle::Sculpture,
            sculpt: Some(sculpt),
            ..RunningParams::default()
        };
        // How often each stitch sews, by its length.
        let check = |path: Path, start: Point| {
            let mut d = Design::new("t");
            let t = d.add_thread("Red", Rgb(255, 0, 0));
            let id = d.add_object(
                t,
                ObjectKind::Running {
                    path,
                    params: params.clone(),
                },
            );
            let o = d.object_mut(id).unwrap();
            o.start = Some(start);
            (o.functions.tie_in, o.functions.tie_off) = (false, false);
            let p = plan(&d);
            let pts: Vec<Point> = p
                .stitches
                .records
                .iter()
                .filter(|r| r.kind == StitchKind::Stitch)
                .map(|r| r.pos)
                .collect();
            let mut k = 1;
            while k < pts.len() {
                let len = pts[k].distance(pts[k - 1]);
                let long = (len - 3.0).abs() < 1e-6;
                assert!(long || (len - 1.0).abs() < 1e-6, "{len}");
                if long {
                    assert_eq!((pts[k + 1], pts[k + 2]), (pts[k - 1], pts[k]));
                }
                k += if long { 3 } else { 1 };
            }
            pts[0]
        };
        let line = Path::new().move_to(Point::ZERO).line_to(Point::new(20.0, 0.0));
        assert_eq!(check(line.clone(), Point::ZERO), Point::ZERO);
        assert_eq!(check(line, Point::new(25.0, 0.0)), Point::new(20.0, 0.0));
        let square = Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(14.0, 14.0)));
        check(square, Point::new(14.0, 5.0));
    }

    #[test]
    fn routing_starts_at_the_nearer_end() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        add_line(&mut d, t, (0.0, 0.0), (10.0, 0.0), 2.5);
        // Drawn from far to near: the plan reverses it.
        add_line(&mut d, t, (30.0, 0.0), (10.5, 0.0), 2.5);
        let p = plan(&d);
        assert_eq!(
            count(&p, StitchKind::Trim),
            1,
            "0.5 mm gap after reversing: travel, no trim"
        );
    }

    #[test]
    fn cut_lines_trim_between_their_parts_and_have_no_locks() {
        let mut d = Design::new("cut");
        let t = d.add_thread("Black", Rgb(0, 0, 0));
        let square = d.add_object(
            t,
            ObjectKind::Running {
                path: Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(20.0, 20.0))),
                params: RunningParams::default(),
            },
        );
        let new = d.make_cutwork(&[square], emb_model::cutwork::CutBrand::Bernina, 1.0);
        assert_eq!(new.len(), 2, "upright and level sides");
        let p = plan(&d);
        assert_eq!(p.stitches.color_count(), 2);
        // Each stitch is a cut of at most the penetration spacing: the
        // needle lifts (a trim) from one side to the next, with no travel
        // and no lock.
        let r = &p.stitches.records;
        for w in r.windows(2) {
            if w[0].kind == StitchKind::Stitch && w[1].kind == StitchKind::Stitch {
                let len = w[0].pos.distance(w[1].pos);
                assert!(len <= 1.0 + 1e-6, "{len} mm");
                assert!(len > 0.0 || w[0].pos == w[1].pos);
            }
        }
        assert!(r.iter().filter(|x| x.kind == StitchKind::Trim).count() >= 2);
    }

    #[test]
    fn puff_objects_stop_once_for_the_foam() {
        let column = |d: &mut Design, t, y: f64, puff: bool| {
            d.add_object(
                t,
                ObjectKind::Satin {
                    geometry: emb_model::SatinGeometry::from_centerline(
                        &Path::new().move_to(Point::new(0.0, y)).line_to(Point::new(20.0, y)),
                        4.0,
                    ),
                    params: emb_model::SatinParams {
                        puff,
                        ..Default::default()
                    },
                },
            )
        };
        let mut d = Design::new("puff");
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        let blue = d.add_thread("Blue", Rgb(0, 0, 200));
        column(&mut d, red, 0.0, false);
        let a = column(&mut d, red, 10.0, true);
        column(&mut d, red, 20.0, true);
        let p = plan(&d);
        // One stop, before the first puff column; the second needs none.
        assert_eq!(p.stops.len(), 1);
        assert_eq!((p.stops[0].object, p.stops[0].reason), (a, StopReason::PlaceFoam));
        assert_eq!(p.stitches.records[p.stops[0].record].kind, StitchKind::Stop);
        assert!(p.stop_notes(&d)[0].contains("foam"));
        // After a color change the machine stops anyway: no second stop.
        let mut d = Design::new("puff");
        column(&mut d, red, 0.0, false);
        let b = column(&mut d, blue, 10.0, true);
        let p = plan(&d);
        assert_eq!(p.stops.len(), 1);
        assert_eq!(p.stops[0].object, b);
        assert_eq!(p.stitches.records[p.stops[0].record].kind, StitchKind::ColorChange);
        assert_eq!(
            p.stitches.records.iter().filter(|r| r.kind == StitchKind::Stop).count(),
            0
        );
        assert!(p.stop_notes(&d)[0].starts_with("Color 2"), "{:?}", p.stop_notes(&d));
    }

    #[test]
    fn color_blocks_make_color_changes_and_threads() {
        let mut d = Design::new("t");
        let red = d.add_thread("Red", Rgb(255, 0, 0));
        let blue = d.add_thread("Blue", Rgb(0, 0, 255));
        add_line(&mut d, red, (0.0, 0.0), (10.0, 0.0), 2.5);
        add_line(&mut d, blue, (0.0, 5.0), (10.0, 5.0), 2.5);
        add_line(&mut d, red, (0.0, 10.0), (10.0, 10.0), 2.5);
        let p = plan(&d);
        assert_eq!(count(&p, StitchKind::ColorChange), 2);
        let names: Vec<&str> = p.stitches.threads.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, vec!["Red", "Blue", "Red"]);
        // A trim comes before each color change.
        let k = kinds(&p);
        for (i, kind) in k.iter().enumerate() {
            if *kind == StitchKind::ColorChange {
                assert_eq!(k[i - 1], StitchKind::Trim);
            }
        }
    }

    #[test]
    fn long_stitches_are_split() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        add_line(&mut d, t, (0.0, 0.0), (30.0, 0.0), 30.0);
        let opts = PlanOptions {
            max_stitch_mm: 7.0,
            ..PlanOptions::default()
        };
        let p = build_plan(&d, &opts, &mut StitchCache::default());
        let s: Vec<Point> = p
            .stitches
            .records
            .iter()
            .filter(|r| r.kind == StitchKind::Stitch)
            .map(|r| r.pos)
            .collect();
        assert!(s.windows(2).all(|w| w[0].distance(w[1]) <= 7.0 + 1e-9));
    }

    #[test]
    fn origin_is_hoop_center_and_rotation_applies() {
        let mut d = Design::new("t");
        d.hoop.selection = HoopSelection::Preset {
            id: "small_100x100".into(),
        };
        d.hoop.center = Point::new(100.0, 100.0);
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        add_line(&mut d, t, (110.0, 100.0), (120.0, 100.0), 10.0);
        let p = plan(&d);
        assert_eq!(p.stitches.records[0].pos, Point::new(10.0, 0.0));
        d.rotation = Rotation::Deg90;
        let p = plan(&d);
        // A quarter turn clockwise on screen: +X goes to +Y.
        assert_eq!(p.stitches.records[0].pos, Point::new(0.0, 10.0));
    }

    #[test]
    fn closed_loop_starts_near_needle_and_returns() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        d.add_object(
            t,
            ObjectKind::Running {
                path: Path::rect(emb_geom::BBox::new(Point::new(-10.0, -10.0), Point::new(10.0, 10.0))),
                params: RunningParams::default(),
            },
        );
        let p = plan(&d);
        let s: Vec<Point> = p
            .stitches
            .records
            .iter()
            .filter(|r| r.kind == StitchKind::Stitch)
            .map(|r| r.pos)
            .collect();
        // From the origin, the mid-side stitches (10 mm away) are nearer than the
        // corners (14 mm). Four are equally near; the first in path order wins.
        assert_eq!(s[0], Point::new(0.0, -10.0));
        // The loop closes: the last line point (before the tie-off) is the start.
        assert_eq!(s[s.len() - 5], s[0]);
    }

    #[test]
    fn start_point_overrides_routing() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        let id = add_line(&mut d, t, (0.0, 0.0), (10.0, 0.0), 2.5);
        d.object_mut(id).unwrap().start = Some(Point::new(10.0, 0.0));
        let p = plan(&d);
        assert_eq!(p.stitches.records[0].pos, Point::new(10.0, 0.0));
    }

    #[test]
    fn fill_and_satin_are_stitched_in_one_piece() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        add_line(&mut d, t, (-30.0, -30.0), (-20.0, -30.0), 2.5);
        d.add_object(
            t,
            ObjectKind::Fill {
                outer: Path::ellipse(Point::ZERO, 10.0, 10.0),
                holes: vec![],
                params: FillParams::default(),
            },
        );
        d.add_object(
            t,
            ObjectKind::Satin {
                geometry: emb_model::SatinGeometry {
                    rail_a: Path::new()
                        .move_to(Point::new(20.0, 0.0))
                        .line_to(Point::new(20.0, 30.0)),
                    rail_b: Path::new()
                        .move_to(Point::new(24.0, 0.0))
                        .line_to(Point::new(24.0, 30.0)),
                    rungs: vec![],
                },
                params: emb_model::SatinParams::default(),
            },
        );
        let p = plan(&d);
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
        // Line, fill and satin are separate (gaps > 2 mm): three pieces, three trims.
        assert_eq!(count(&p, StitchKind::Trim), 3);
        // The fill starts on its side nearest to the end of the line.
        let recs = &p.stitches.records;
        let first_trim = recs.iter().position(|r| r.kind == StitchKind::Trim).unwrap();
        let fill_start = recs[first_trim + 1].pos;
        assert!(fill_start.x < 0.0 && fill_start.y < 0.0, "{fill_start:?}");
        // All fill stitches are in the circle (a Bézier circle is up to 0.03 % larger).
        let second_trim = first_trim
            + 1
            + recs[first_trim + 1..]
                .iter()
                .position(|r| r.kind == StitchKind::Trim)
                .unwrap();
        for r in &recs[first_trim + 1..second_trim] {
            assert!(r.pos.length() <= 10.0 * 1.0003, "{:?}", r.pos);
        }
        // 50 rows of about 6 stitches, plus the underlay.
        assert!(second_trim - first_trim > 350, "{}", second_trim - first_trim);
    }

    #[test]
    fn backtrack_ends_at_the_start_and_repeat_loops_twice() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        let id = add_line(&mut d, t, (0.0, 0.0), (10.0, 0.0), 2.5);
        if let Some(ObjectKind::Running { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
            params.pass = RunPass::Backtrack;
        }
        let p = plan(&d);
        let span = p.spans[0].clone();
        assert_eq!(span.start, span.end, "a backtracked line ends where it starts");
        // 4 stitches out and 4 back, plus the first stitch and the lock stitches.
        let stitches = count(&p, StitchKind::Stitch);
        let once = {
            let mut d1 = d.clone();
            if let Some(ObjectKind::Running { params, .. }) = d1.object_mut(id).map(|o| &mut o.kind) {
                params.pass = RunPass::Once;
            }
            count(&plan(&d1), StitchKind::Stitch)
        };
        assert_eq!(stitches, once + 4);
    }

    #[test]
    fn deterministic_and_cache_independent() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        add_line(&mut d, t, (0.0, 0.0), (17.3, 4.1), 2.7);
        add_line(&mut d, t, (25.0, 3.0), (2.0, 30.0), 3.1);
        let mut cache = StitchCache::default();
        let a = build_plan(&d, &PlanOptions::default(), &mut cache);
        let b = build_plan(&d, &PlanOptions::default(), &mut cache);
        let c = plan(&d);
        assert_eq!(a.stitches, b.stitches);
        assert_eq!(a.stitches, c.stitches);
    }

    #[test]
    fn a_stop_point_before_each_object() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        add_line(&mut d, t, (0.0, 0.0), (17.3, 4.1), 2.7);
        add_line(&mut d, t, (25.0, 3.0), (2.0, 30.0), 3.1);
        let asked = std::cell::Cell::new(0);
        let full = build_plan_until(&d, &PlanOptions::default(), &mut StitchCache::default(), &|| {
            asked.set(asked.get() + 1);
            false
        });
        assert_eq!(asked.get(), 2, "one stop point for each object");
        assert_eq!(full.unwrap().stitches, plan(&d).stitches);
        asked.set(0);
        let stopped = build_plan_until(&d, &PlanOptions::default(), &mut StitchCache::default(), &|| {
            asked.set(asked.get() + 1);
            asked.get() > 1
        });
        assert!(stopped.is_none(), "stopped before the second object");
    }

    #[test]
    fn empty_design_is_just_end() {
        let p = plan(&Design::new("t"));
        assert_eq!(kinds(&p), vec![StitchKind::End]);
    }

    #[test]
    fn pull_compensation_adds_no_trims_to_a_fill() {
        let trims = |pull: f64| {
            let mut d = Design::new("t");
            let red = d.add_thread("Red", Rgb(255, 0, 0));
            d.add_object(
                red,
                ObjectKind::Fill {
                    outer: Path::ellipse(Point::ZERO, 40.0, 40.0),
                    holes: vec![],
                    params: FillParams {
                        pull_compensation_mm: pull,
                        ..FillParams::default()
                    },
                },
            );
            count(&plan(&d), StitchKind::Trim)
        };
        assert_eq!(trims(0.0), 1);
        assert_eq!(trims(0.2), 1);
    }

    #[test]
    fn a_satin_ring_sews_all_its_sides() {
        for (i, band) in (1..=60).flat_map(|i| [None, Some(0), Some(1)].map(|b| (i, b))) {
            let c = Point::new(0.37 * f64::from(i), 0.53 * f64::from(i));
            let ring = |s: f64| {
                Path::polygon(&[
                    c + Point::new(-s, -s),
                    c + Point::new(s, -s),
                    c + Point::new(s, s),
                    c + Point::new(-s, s),
                ])
            };
            let mut d = Design::new("ring");
            let t = d.add_thread("Red", Rgb(255, 0, 0));
            d.add_object(
                t,
                ObjectKind::Satin {
                    geometry: emb_model::SatinGeometry {
                        rail_a: ring(18.0),
                        rail_b: ring(13.0),
                        rungs: vec![],
                    },
                    params: emb_model::SatinParams {
                        band: band.map(|index| emb_model::ColumnBand {
                            index,
                            count: 2,
                            overlap_mm: 0.0,
                        }),
                        underlay: emb_model::Underlay::None,
                        ..Default::default()
                    },
                },
            );
            let p = plan(&d);
            let to_out = d.output_transform();
            // The band at rail B is in the inner half of the ring.
            let s = if band == Some(1) { 13.0 } else { 18.0 };
            for m in [(0.0, -s), (s, 0.0), (0.0, s), (-s, 0.0)] {
                let q = to_out.apply(c + Point::new(m.0, m.1));
                let near = p
                    .stitches
                    .records
                    .iter()
                    .filter(|r| r.kind == StitchKind::Stitch)
                    .map(|r| r.pos.distance(q))
                    .fold(f64::MAX, f64::min);
                assert!(
                    near < 2.0,
                    "ring {i}, band {band:?}: {near:.1} mm with no stitch at {m:?}"
                );
            }
        }
    }

    #[test]
    fn a_closed_line_of_two_points_keeps_its_far_end() {
        let mut d = Design::new("two");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        d.add_object(
            t,
            ObjectKind::Running {
                path: Path::new().move_to(Point::ZERO).line_to(Point::new(10.0, 0.0)).close(),
                params: RunningParams {
                    stitch_length_mm: 2.5,
                    ..Default::default()
                },
            },
        );
        let end = d.output_transform().apply(Point::new(10.0, 0.0));
        let p = plan(&d);
        assert!(
            p.stitches
                .records
                .iter()
                .any(|r| r.kind == StitchKind::Stitch && r.pos.distance(end) < 1e-6)
        );
    }

    #[test]
    fn the_span_of_an_auto_jump_satin_has_all_its_stitches() {
        let mut d = Design::new("wide");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        let line = Path::new().move_to(Point::ZERO).line_to(Point::new(40.0, 0.0));
        d.add_object(
            t,
            ObjectKind::Satin {
                geometry: emb_model::SatinGeometry::from_centerline(&line, 20.0),
                params: emb_model::SatinParams {
                    auto_jump: true,
                    ..Default::default()
                },
            },
        );
        let p = plan(&d);
        assert!(
            p.spans[0].records.len() > p.stitches.records.len() / 2,
            "{:?}",
            p.spans[0].records
        );
    }

    /// P25 Milestone 6: the ways of an object to the next one of the same
    /// color, and when and how the lock stitches sew.
    #[test]
    fn connectors_and_lock_stitches() {
        let line = |x: f64| ObjectKind::Running {
            path: Path::new()
                .move_to(Point::new(x, 0.0))
                .line_to(Point::new(x + 10.0, 0.0)),
            params: RunningParams::default(),
        };
        // Two lines `gap` apart.
        let plan = |gap: f64, set: &dyn Fn(&mut Design, ObjectId, ObjectId)| {
            let mut d = Design::new("t");
            let t = d.add_thread("Black", Rgb(0, 0, 0));
            let a = d.add_object(t, line(0.0));
            let b = d.add_object(t, line(10.0 + gap));
            set(&mut d, a, b);
            build_plan(&d, &PlanOptions::default(), &mut StitchCache::default())
        };
        let count = |p: &StitchPlan, k: StitchKind| p.stitches.records.iter().filter(|r| r.kind == k).count();
        let of = |gap: f64, f: &dyn Fn(&mut emb_model::Functions)| {
            plan(gap, &|d, a, b| {
                f(&mut d.object_mut(a).unwrap().functions);
                f(&mut d.object_mut(b).unwrap().functions);
            })
        };
        let standard = of(20.0, &|_| {});
        assert_eq!(count(&standard, StitchKind::Trim), 2);
        // Travel stitches at any distance: no trim, no long stitch.
        let run = of(20.0, &|f| f.trim = TrimMode::Run);
        assert_eq!(count(&run, StitchKind::Trim), 1);
        assert_eq!(
            run.travel.iter().map(std::iter::ExactSizeIterator::len).sum::<usize>(),
            8
        );
        // A jump, also over a short gap.
        for gap in [1.0, 20.0] {
            let jump = of(gap, &|f| f.trim = TrimMode::Jump);
            assert_eq!(count(&jump, StitchKind::Trim), 1);
            assert!(jump.travel.is_empty());
            assert_eq!(count(&jump, StitchKind::Jump), 1, "{gap}");
        }
        // The length of the travel stitches of the design.
        let long = plan(20.0, &|d, a, _| {
            d.object_mut(a).unwrap().functions.trim = TrimMode::Run;
            d.travel_stitch_mm = Some(5.0);
        });
        assert_eq!(
            long.travel.iter().map(std::iter::ExactSizeIterator::len).sum::<usize>(),
            4
        );
        // Lock stitches at a way with no trim: a tie-off and a tie-in.
        let stitches = |p: &StitchPlan| count(p, StitchKind::Stitch);
        let plain = of(1.0, &|_| {});
        let ties = |when, stitches, length_mm| Ties {
            when,
            stitches,
            length_mm,
        };
        use emb_model::TieWhen;
        let always = of(1.0, &|f| f.ties = ties(TieWhen::Always, 0, 0.0));
        assert_eq!(stitches(&always), stitches(&plain) + 8);
        let far = |over_mm| of(1.0, &|f| f.ties = ties(TieWhen::Far { over_mm }, 0, 0.0));
        assert_eq!(stitches(&far(0.5)), stitches(&always));
        assert_eq!(far(3.0).stitches, plain.stitches);
        assert_eq!(far(f64::NAN).stitches, plain.stitches);
        // With no tie-off, only the tie-in of the next object.
        let half = of(1.0, &|f| {
            f.ties = ties(TieWhen::Always, 0, 0.0);
            f.tie_off = false;
        });
        // (And none at the end of the design.)
        assert_eq!(stitches(&half), stitches(&plain));
        // Number and length: the first lock stitch goes 1.2 mm forward.
        let own = of(20.0, &|f| f.ties = ties(TieWhen::Trim, 6, 1.2));
        assert_eq!(stitches(&own), stitches(&standard) + 4 * 2);
        let recs = &own.stitches.records;
        let i = recs.iter().position(|r| r.kind == StitchKind::Stitch).unwrap();
        assert!((recs[i].pos.distance(recs[i + 1].pos) - 1.2).abs() < 1e-9);
        // The spans have the records of their objects, with the lock stitches.
        assert_eq!(always.spans.len(), 2);
        for bad in [f64::NAN, f64::INFINITY, -1.0, 1e300] {
            let p = of(20.0, &|f| f.ties = ties(TieWhen::Far { over_mm: bad }, 255, bad));
            assert!(p.stitches.records.len() < 100);
            assert!(p.stitches.records.iter().all(|r| (-1.0..=41.0).contains(&r.pos.x)));
        }
    }
}
