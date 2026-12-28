//! Machine functions at a stitch of an object (P26, ADR 0280), with no
//! split of the object: a stop, a trim, a change of the thread.
//!
//! A function has an anchor, not the number of a stitch: a place in design
//! coordinates, which goes with each transform of its object, with two hints
//! for a place where the object sews more than one time (its underlay and
//! its top stitches, a line that goes and comes back). The stitch plan puts
//! the function at the needle point that is nearest to the place
//! (`emb_stitch::plan`). So a reshape, another density or another stitch
//! type keeps it.

use std::collections::{HashMap, HashSet};

use emb_geom::Point;
use serde::{Deserialize, Serialize};

use crate::{Design, DesignObject, ObjectId, ObjectKind, ThreadId};

/// What the machine does at the stitch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FunctionKind {
    /// The machine stops. The note says what the operator does.
    Stop {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        note: String,
    },
    /// Lock stitches and a trim. The object goes on at the same place.
    Trim,
    /// The object goes on with another thread, up to the next color change
    /// of the object or to its end.
    Color {
        #[serde(rename = "to")]
        thread: ThreadId,
    },
    /// More needle penetrations at the same point.
    EmptyStitches { count: u32 },
    /// Jump records with no move: a command for some machines.
    EmptyJumps { count: u32 },
    /// The needle stays out from here: the stitches after it are moves of
    /// the frame, up to the next [`FunctionKind::NeedleIn`] of the object or
    /// to its end.
    NeedleOut,
    /// The needle goes in again from here.
    NeedleIn,
    /// Another object sews here, and then this object goes on (ADR 0284).
    Object { id: ObjectId },
}

impl FunctionKind {
    /// The most empty stitches or jumps of one function.
    pub const MAX_EMPTY: u32 = 50;

    /// The number of empty stitches or jumps, in its range.
    pub fn count(&self) -> Option<u32> {
        match self {
            FunctionKind::EmptyStitches { count } | FunctionKind::EmptyJumps { count } => {
                Some((*count).clamp(1, Self::MAX_EMPTY))
            }
            _ => None,
        }
    }
}

/// Where a function is in its object.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StitchPlace {
    /// The needle point, in design coordinates.
    pub at: Point,
    /// How much of the object sews before it, from 0 to 1. It decides
    /// between needle points at the same place.
    #[serde(default)]
    pub along: f64,
    /// The needle point is in the underlay.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub under: bool,
}

impl StitchPlace {
    pub fn at(at: Point) -> StitchPlace {
        StitchPlace {
            at,
            along: 0.0,
            under: false,
        }
    }
}

/// A machine function at one stitch of an object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StitchFunction {
    #[serde(flatten)]
    pub place: StitchPlace,
    #[serde(flatten)]
    pub kind: FunctionKind,
}

impl StitchFunction {
    /// The plan sews at most this many functions of an object: more come
    /// from a damaged file, and each one looks at all needle points.
    pub const MAX: usize = 500;
    /// The longest note of a stop that a sheet shows, in characters.
    pub const MAX_NOTE: usize = 200;

    pub fn new(place: StitchPlace, kind: FunctionKind) -> StitchFunction {
        StitchFunction { place, kind }
    }

    /// The thread that the function changes to.
    pub fn thread(&self) -> Option<ThreadId> {
        match self.kind {
            FunctionKind::Color { thread } => Some(thread),
            _ => None,
        }
    }

    /// The object that sews at the function.
    pub fn inserted(&self) -> Option<ObjectId> {
        match self.kind {
            FunctionKind::Object { id } => Some(id),
            _ => None,
        }
    }

    pub fn thread_mut(&mut self) -> Option<&mut ThreadId> {
        match &mut self.kind {
            FunctionKind::Color { thread } => Some(thread),
            _ => None,
        }
    }

    /// `true` if a program that does not know the function would sew
    /// something wrong without it: no stop for the operator, a part in
    /// another color, an object on top of another one (ADR 0281). A design with one has file version 2.
    pub fn is_needed(&self) -> bool {
        match self.kind {
            FunctionKind::Stop { .. }
            | FunctionKind::Color { .. }
            | FunctionKind::NeedleOut
            | FunctionKind::Object { .. } => true,
            FunctionKind::Trim
            | FunctionKind::EmptyStitches { .. }
            | FunctionKind::EmptyJumps { .. }
            | FunctionKind::NeedleIn => false,
        }
    }
}

/// An object that sews inside another one ([`Design::inserted`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inserted {
    /// The object that it sews in.
    pub host: ObjectId,
    /// The number of the function of the host.
    pub index: usize,
    /// 1, or more in an object that is itself in another one.
    pub depth: usize,
}

/// An object in an object in an object: not deeper than this.
/// (A branched object is a tree of them.)
const MAX_INSERTED_DEPTH: usize = 64;

impl Design {
    /// The objects that sew inside another object (ADR 0284), each with its
    /// host. An object sews one time: the first function that names it
    /// counts. A function counts for nothing if its object is not there,
    /// does not sew, or has the host in it.
    pub fn inserted(&self) -> HashMap<ObjectId, Inserted> {
        let mut out: HashMap<ObjectId, Inserted> = HashMap::new();
        if self
            .objects()
            .iter()
            .all(|o| o.stitch_functions.iter().all(|f| f.inserted().is_none()))
        {
            return out;
        }
        let sews: HashSet<ObjectId> = (self.objects().iter())
            .filter(|o| o.kind.sews())
            .map(|o| o.id)
            .collect();
        for o in self.objects().iter().filter(|o| o.kind.sews()) {
            for (index, f) in o.stitch_functions.iter().enumerate().take(StitchFunction::MAX) {
                let Some(id) = f.inserted() else { continue };
                if !sews.contains(&id) || out.contains_key(&id) {
                    continue;
                }
                // Up from the host: the object must not be there.
                let (mut at, mut depth, mut round) = (o.id, 1, o.id == id);
                while let Some(up) = out.get(&at).filter(|_| !round) {
                    at = up.host;
                    depth += 1;
                    round = at == id || depth > MAX_INSERTED_DEPTH;
                }
                if !round {
                    out.insert(
                        id,
                        Inserted {
                            host: o.id,
                            index,
                            depth: 1,
                        },
                    );
                }
            }
        }
        // The depth, now that all the hosts are known; one that is too deep
        // sews at its place in the sew order.
        let hosts: HashMap<ObjectId, ObjectId> = out.iter().map(|(id, i)| (*id, i.host)).collect();
        out.retain(|_, i| {
            let mut at = i.host;
            while let Some(up) = hosts.get(&at).filter(|_| i.depth <= MAX_INSERTED_DEPTH) {
                at = *up;
                i.depth += 1;
            }
            i.depth <= MAX_INSERTED_DEPTH
        });
        out
    }

    /// Removes the functions that name an object that is not there, or their
    /// own object. After each change of the design: a new object can get the
    /// id of one that went, and it must not sew in its place.
    pub(crate) fn settle_inserted(&mut self) {
        let wrong = |o: &DesignObject, ids: &HashSet<ObjectId>| {
            let bad = |f: &StitchFunction| f.inserted().is_some_and(|id| id == o.id || !ids.contains(&id));
            o.stitch_functions.iter().any(bad)
        };
        if self
            .objects()
            .iter()
            .all(|o| o.stitch_functions.iter().all(|f| f.inserted().is_none()))
        {
            return;
        }
        let ids: HashSet<ObjectId> = self.objects().iter().map(|o| o.id).collect();
        let all: Vec<ObjectId> = (self.objects().iter())
            .filter(|o| wrong(o, &ids))
            .map(|o| o.id)
            .collect();
        for id in all {
            if let Some(o) = self.object_mut(id) {
                o.stitch_functions
                    .retain(|f| f.inserted().is_none_or(|i| i != id && ids.contains(&i)));
            }
        }
    }

    /// The objects `guests` sew inside object `host` at `place`, one after
    /// the other, and come right after it in the sew order. Returns how many
    /// do: not the host, an object that it sews in, or one that does not
    /// sew.
    pub fn insert_into(&mut self, host: ObjectId, place: StitchPlace, guests: &[ObjectId]) -> usize {
        let hosts = self.inserted();
        // The host and the objects that it sews in.
        let mut up = vec![host];
        while let Some(i) = up.last().and_then(|id| hosts.get(id)) {
            up.push(i.host);
        }
        let depth = |id: ObjectId| hosts.get(&id).map_or(0, |i| i.depth);
        let mut n = 0;
        for &id in guests {
            let sews = self.object(id).is_some_and(|o| o.kind.sews());
            if !sews || up.contains(&id) || depth(host) >= MAX_INSERTED_DEPTH {
                continue;
            }
            self.free_inserted(id);
            let (Some(from), Some(at)) = (self.index_of(id), self.index_of(host)) else {
                continue;
            };
            let Some(o) = self.object_mut(host) else { continue };
            if o.stitch_functions.len() >= StitchFunction::MAX {
                break;
            }
            o.stitch_functions
                .push(StitchFunction::new(place, FunctionKind::Object { id }));
            n += 1;
            self.move_object(id, if from < at { at + n - 1 } else { at + n });
        }
        n
    }

    /// The objects `new` are in the place of the objects `old` now: an
    /// object that `old` sewed inside has the new ones there.
    pub fn replace_inserted(&mut self, old: &[ObjectId], new: &[ObjectId]) {
        let names = |f: &StitchFunction| f.inserted().is_some_and(|id| old.contains(&id));
        let hosts: Vec<ObjectId> = (self.objects().iter())
            .filter(|o| o.stitch_functions.iter().any(names))
            .map(|o| o.id)
            .collect();
        for h in hosts {
            let Some(o) = self.object_mut(h) else { continue };
            let mut done: HashSet<ObjectId> = HashSet::from([h]);
            let mut list = Vec::with_capacity(o.stitch_functions.len());
            for f in std::mem::take(&mut o.stitch_functions) {
                if !names(&f) {
                    list.push(f);
                    continue;
                }
                let here = new.iter().filter(|id| done.insert(**id));
                list.extend(here.map(|id| StitchFunction::new(f.place, FunctionKind::Object { id: *id })));
            }
            o.stitch_functions = list;
        }
    }

    /// The color changes at stitches of all objects: a command that joins
    /// objects says how many went.
    pub fn color_functions(&self) -> usize {
        let all = self.objects().iter().flat_map(|o| &o.stitch_functions);
        all.filter(|f| f.thread().is_some()).count()
    }

    /// Object `id` sews at its own place in the sew order again. Returns
    /// `true` if it was inside another object.
    pub fn free_inserted(&mut self, id: ObjectId) -> bool {
        let hosts: Vec<ObjectId> = (self.objects().iter())
            .filter(|o| o.stitch_functions.iter().any(|f| f.inserted() == Some(id)))
            .map(|o| o.id)
            .collect();
        for h in &hosts {
            if let Some(o) = self.object_mut(*h) {
                o.stitch_functions.retain(|f| f.inserted() != Some(id));
            }
        }
        !hosts.is_empty()
    }
}

impl Design {
    /// Checks a list of functions that comes from a script or an agent.
    pub fn check_functions(&self, list: &[StitchFunction]) -> Result<(), String> {
        use emb_geom::text;
        if list.len() > StitchFunction::MAX {
            return Err(text::fill(
                "an object has at most {} functions at stitches",
                &[&StitchFunction::MAX],
            ));
        }
        for f in list {
            if !crate::project::place_is_right(&f.place) {
                return Err(text::tr("the place of a function is not a point of a design").into());
            }
            if let Some(t) = f.thread()
                && self.thread(t).is_none()
            {
                return Err(text::fill("there is no thread {}", &[&t.0]));
            }
            if let Some(id) = f.inserted()
                && !self.object(id).is_some_and(|o| o.kind.sews())
            {
                return Err(text::fill("there is no object {} that sews", &[&id.0]));
            }
        }
        Ok(())
    }
}

/// The functions of a copy of an object: an object that sews in it is the
/// copy of that object. `new` has the id of each copy; an object sews one
/// time, so with no copy of it the function goes.
pub fn functions_of_copy(list: &mut Vec<StitchFunction>, new: &HashMap<ObjectId, ObjectId>) {
    list.retain_mut(|f| match &mut f.kind {
        FunctionKind::Object { id } => new.get(id).map(|n| *id = *n).is_some(),
        _ => true,
    });
}

impl Design {
    /// After the objects of a copy are in the design: `new` has the id of
    /// each copy by the id of its original ([`functions_of_copy`]).
    pub fn settle_copies(&mut self, new: &HashMap<ObjectId, ObjectId>) {
        for id in new.values() {
            let inside = |o: &DesignObject| o.stitch_functions.iter().any(|f| f.inserted().is_some());
            if self.object(*id).is_some_and(inside)
                && let Some(o) = self.object_mut(*id)
            {
                functions_of_copy(&mut o.stitch_functions, new);
            }
        }
    }
}

/// How far `p` is from the shape of `kind`: 0 in it.
fn distance_to(kind: &ObjectKind, p: Point) -> f64 {
    if kind.hit_test(p, 0.01) {
        return 0.0;
    }
    kind.paths()
        .flat_map(|path| path.flatten(0.1))
        .flat_map(|pl| {
            pl.segments()
                .map(|(a, b)| p.distance_to_segment(a, b))
                .collect::<Vec<_>>()
        })
        .fold(f64::INFINITY, f64::min)
}

/// Gives the functions `list` of an object of thread `thread` to the parts
/// `kinds` that the object becomes, in their sew order: each to the part that
/// is nearest to its place. A part after a color change starts with the
/// thread that the object has there. Returns for each part its thread and
/// its functions.
pub fn share_functions(
    list: &[StitchFunction],
    thread: ThreadId,
    kinds: &[&ObjectKind],
) -> Vec<(ThreadId, Vec<StitchFunction>)> {
    // Letters in threads of their own: the change ends with its letters, so
    // each piece of the lettering keeps the thread.
    let colored = |k: &&ObjectKind| matches!(k, ObjectKind::Lettering(l) if l.named_threads().any(|t| t != thread));
    if kinds.iter().any(colored) {
        let mut parts = share_functions_of(list, &vec![thread; kinds.len()], kinds);
        parts.iter_mut().for_each(|p| p.0 = thread);
        return parts;
    }
    share_functions_of(list, &vec![thread; kinds.len()], kinds)
}

/// As [`share_functions`], for parts that have the threads `own` before the
/// functions (the letters of a lettering, ADR 0297): a color change goes on
/// up to the next part with another thread.
pub fn share_functions_of(
    list: &[StitchFunction],
    own: &[ThreadId],
    kinds: &[&ObjectKind],
) -> Vec<(ThreadId, Vec<StitchFunction>)> {
    let mut parts: Vec<(ThreadId, Vec<StitchFunction>)> = own.iter().map(|t| (*t, Vec::new())).collect();
    parts.truncate(kinds.len());
    if list.is_empty() || kinds.is_empty() {
        return parts;
    }
    for f in list.iter().take(StitchFunction::MAX) {
        // The first part on a tie: the needle point where two parts meet is
        // the last one of the first part.
        let (mut best, mut near) = (0, f64::INFINITY);
        for (k, kind) in kinds.iter().enumerate() {
            let d = distance_to(kind, f.place.at);
            if d < near - 1e-6 {
                (best, near) = (k, d);
            }
        }
        parts[best].1.push(f.clone());
    }
    let mut now: Option<(ThreadId, ThreadId)> = None;
    for (t, fs) in &mut parts {
        let before = *t;
        if let Some((of, changed)) = now
            && of == before
        {
            *t = changed;
        }
        let last = fs
            .iter()
            .filter(|f| f.thread().is_some())
            .max_by(|a, b| a.place.along.total_cmp(&b.place.along));
        now = Some((before, last.and_then(StitchFunction::thread).unwrap_or(*t)));
    }
    parts
}

/// What sews next in an object.
#[derive(Debug, Clone, Copy, PartialEq)]
enum SewStep {
    /// Stitches of the object with this thread.
    Thread(ThreadId),
    /// The object `id`, at the function `index`.
    Object { index: usize, id: ObjectId },
}

/// An object with all the objects that sew inside it (ADR 0284): they go
/// through the sew order as one.
#[derive(Debug, Clone)]
pub struct SewUnit {
    /// The objects, in the order of the design.
    pub objects: Vec<std::sync::Arc<DesignObject>>,
    /// The threads one after the other, no thread two times in a row.
    pub threads: Vec<ThreadId>,
}

impl SewUnit {
    /// The first and the last thread.
    pub fn ends(&self) -> (ThreadId, ThreadId) {
        let first = self.threads.first().copied().unwrap_or(ThreadId(0));
        (first, self.threads.last().copied().unwrap_or(first))
    }

    /// `false` for rhinestones, artwork and sketches: they have no stitches,
    /// so their thread is no color change.
    pub fn sews(&self) -> bool {
        self.objects.iter().any(|o| o.kind.sews())
    }
}

impl Design {
    /// The threads that `o` sews with, one after the other, with those of the
    /// objects that sew inside it at their places. `inside` is
    /// [`Design::inserted`].
    pub fn sew_threads_with(&self, o: &DesignObject, inside: &HashMap<ObjectId, Inserted>) -> Vec<ThreadId> {
        let mut out = Vec::new();
        self.add_threads(o, inside, &mut out);
        out.dedup();
        out
    }

    fn add_threads(&self, o: &DesignObject, inside: &HashMap<ObjectId, Inserted>, out: &mut Vec<ThreadId>) {
        for step in o.sew_steps() {
            match step {
                SewStep::Thread(t) => out.push(t),
                // (No ring, and a limited depth: see `inserted`.)
                SewStep::Object { index, id } => {
                    if inside.get(&id).is_some_and(|i| i.host == o.id && i.index == index)
                        && let Some(guest) = self.object(id)
                    {
                        self.add_threads(guest, inside, out);
                    }
                }
            }
        }
    }

    /// The objects in the order in which they sew, each with those that sew
    /// inside it.
    pub fn sew_units(&self) -> Vec<SewUnit> {
        let inside = self.inserted();
        let outermost = |id: ObjectId| {
            let mut at = id;
            while let Some(i) = inside.get(&at) {
                at = i.host;
            }
            at
        };
        let mut place: HashMap<ObjectId, usize> = HashMap::new();
        let mut units: Vec<SewUnit> = Vec::new();
        for o in self.objects().iter().filter(|o| !inside.contains_key(&o.id)) {
            place.insert(o.id, units.len());
            units.push(SewUnit {
                objects: Vec::new(),
                threads: self.sew_threads_with(o, &inside),
            });
        }
        for o in self.objects() {
            if let Some(&k) = place.get(&outermost(o.id)) {
                units[k].objects.push(o.clone());
            }
        }
        units
    }
}

impl DesignObject {
    /// The threads that the object sews with: its own thread first, then
    /// those of the letters of a lettering and of its color changes, each
    /// one time.
    pub fn threads(&self) -> Vec<ThreadId> {
        let mut all = vec![self.thread];
        let letters = match &self.kind {
            ObjectKind::Lettering(l) => Some(l.named_threads()),
            _ => None,
        };
        let functions = self.stitch_functions.iter().filter_map(StitchFunction::thread);
        for t in letters.into_iter().flatten().chain(functions) {
            if !all.contains(&t) {
                all.push(t);
            }
        }
        all
    }

    /// How much of the object sews before the function `f`: its hint, or
    /// with no hint an estimate from its place.
    fn part_before(&self, f: &StitchFunction) -> f64 {
        let path = match &self.kind {
            _ if f.place.along > 0.0 => return f.place.along,
            ObjectKind::Running { path, .. } => path,
            ObjectKind::Satin { geometry, .. } => &geometry.rail_a,
            // A fill starts near its edge: a place away from it with no hint
            // (from a script) is somewhere in the middle.
            ObjectKind::Fill { .. } => {
                let edge = (self.kind.paths().flat_map(|p| p.flatten(0.1)))
                    .flat_map(|l| l.segments().collect::<Vec<_>>())
                    .map(|(a, b)| f.place.at.distance_to_segment(a, b))
                    .fold(f64::INFINITY, f64::min);
                return if edge > 1.5 { 0.5 } else { 0.0 };
            }
            _ => return 0.0,
        };
        let (mut before, mut best) = (0.0, (f64::INFINITY, 0.0));
        for (a, b) in path.flatten(0.1).iter().flat_map(|l| l.segments().collect::<Vec<_>>()) {
            let q = f.place.at.nearest_on_segment(a, b);
            let d = q.distance(f.place.at);
            if d < best.0 - 1e-9 {
                best = (d, before + a.distance(q));
            }
            before += a.distance(b);
        }
        if before > 0.0 { best.1 / before } else { 0.0 }
    }

    /// What sews one after the other in the object: its threads, and the
    /// functions with an object that sews inside it. The threads are the
    /// color blocks of a lettering (ADR 0297) and the color changes inside the
    /// object (ADR 0280), by their place. An object that sews nothing has its
    /// own thread.
    fn sew_steps(&self) -> Vec<SewStep> {
        let blocks = match &self.kind {
            ObjectKind::Lettering(l) => l.color_blocks(self.thread),
            _ => None,
        };
        let functions = self.stitch_functions.iter().enumerate().take(StitchFunction::MAX);
        let mut events: Vec<(f64, usize)> = functions
            .filter(|(_, f)| f.thread().is_some() || f.inserted().is_some())
            .map(|(i, f)| (self.part_before(f), i))
            .collect();
        if events.is_empty() && blocks.is_none() {
            return vec![SewStep::Thread(self.thread)];
        }
        // Stable: at one place, in the order of the object.
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The block of a function: the one with the letter part nearest to it.
        let block_of = |at: Point| -> usize {
            let mut best = (0, f64::INFINITY);
            for (k, (_, letters)) in blocks.iter().flatten().enumerate() {
                for part in letters.iter().flat_map(|x| &x.parts) {
                    let d = distance_to(part, at);
                    if d < best.1 - 1e-6 {
                        best = (k, d);
                    }
                }
            }
            best.0
        };
        let own: Vec<ThreadId> = match &blocks {
            Some(b) if !b.is_empty() => b.iter().map(|b| b.0).collect(),
            _ => vec![self.thread],
        };
        let mut of_block: Vec<Vec<(f64, usize)>> = vec![Vec::new(); own.len()];
        for (along, i) in events {
            let k = if own.len() > 1 {
                block_of(self.stitch_functions[i].place.at)
            } else {
                0
            };
            of_block[k].push((along, i));
        }
        let mut out = Vec::new();
        for (mut now, events) in own.into_iter().zip(of_block) {
            // The object sews between two functions with a way between them:
            // no stitch comes before one at its start or after one at its end.
            let mut from = 0.0;
            for (along, i) in events {
                if along > from + 1e-6 {
                    out.push(SewStep::Thread(now));
                    from = along;
                }
                let f = &self.stitch_functions[i];
                now = f.thread().unwrap_or(now);
                out.extend(f.inserted().map(|id| SewStep::Object { index: i, id }));
            }
            if from < 1.0 - 1e-6 {
                out.push(SewStep::Thread(now));
            }
        }
        out
    }

    /// The threads that the object sews with, one after the other, with no
    /// thread two times in a row. The objects that sew inside it are not
    /// here: [`Design::sew_threads_with`].
    pub fn sew_threads(&self) -> Vec<ThreadId> {
        let threads = self.sew_steps().into_iter().filter_map(|s| match s {
            SewStep::Thread(t) => Some(t),
            SewStep::Object { .. } => None,
        });
        let mut all: Vec<ThreadId> = threads.collect();
        all.dedup();
        all
    }

    /// The thread of the first stitches of the object
    /// ([`Self::sew_threads`]).
    pub fn first_thread(&self) -> ThreadId {
        self.sew_threads().first().copied().unwrap_or(self.thread)
    }

    /// The thread of the last stitches of the object: the needle goes on
    /// with it ([`Self::sew_threads`]).
    pub fn last_thread(&self) -> ThreadId {
        self.sew_threads().last().copied().unwrap_or(self.thread)
    }

    /// Each place of the object that names a thread.
    pub fn threads_mut(&mut self) -> impl Iterator<Item = &mut ThreadId> {
        let letters = match &mut self.kind {
            ObjectKind::Lettering(l) => Some(l.named_threads_mut()),
            _ => None,
        };
        std::iter::once(&mut self.thread)
            .chain(letters.into_iter().flatten())
            .chain(self.stitch_functions.iter_mut().filter_map(StitchFunction::thread_mut))
    }

    /// `true` if the object sews with thread `t` (see [`Self::threads`]).
    pub fn uses_thread(&self, t: ThreadId) -> bool {
        self.threads().contains(&t)
    }
}

impl Design {
    /// Takes the functions of the objects `gone` to object `id`, which has
    /// their shapes now (Combine, Branching, Redwork). The color changes go:
    /// the combined object has another sew order. Returns how many went.
    /// Call it before the objects are removed.
    pub fn join_functions(&mut self, id: ObjectId, gone: &[ObjectId]) -> usize {
        let mut kept = Vec::new();
        let mut lost = 0;
        for o in std::iter::once(id)
            .chain(gone.iter().copied().filter(|g| *g != id))
            .filter_map(|o| self.object(o))
        {
            for f in &o.stitch_functions {
                if f.thread().is_some() {
                    lost += 1;
                } else if f.inserted().is_none_or(|g| g != id && !gone.contains(&g)) {
                    kept.push(f.clone());
                }
            }
        }
        if let Some(o) = self.object_mut(id) {
            o.stitch_functions = kept;
        }
        lost
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{Path, Transform};

    use super::*;
    use crate::{Rgb, RunningParams};

    fn line(x0: f64, x1: f64) -> ObjectKind {
        ObjectKind::Running {
            path: Path::new().move_to(Point::new(x0, 0.0)).line_to(Point::new(x1, 0.0)),
            params: RunningParams::default(),
        }
    }

    fn place(x: f64, along: f64) -> StitchPlace {
        StitchPlace {
            along,
            ..StitchPlace::at(Point::new(x, 0.0))
        }
    }

    /// A line from 0 to 30 mm: a stop at 5, blue from 10, a trim at 20.
    fn design() -> (Design, ObjectId, [ThreadId; 2]) {
        let mut d = Design::new("t");
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        let blue = d.add_thread("Blue", Rgb(0, 0, 200));
        let id = d.add_object(red, line(0.0, 30.0));
        d.object_mut(id).unwrap().stitch_functions = vec![
            StitchFunction::new(
                place(5.0, 0.2),
                FunctionKind::Stop {
                    note: "Cut the thread".into(),
                },
            ),
            StitchFunction::new(place(10.0, 0.4), FunctionKind::Color { thread: blue }),
            StitchFunction::new(place(20.0, 0.7), FunctionKind::Trim),
        ];
        (d, id, [red, blue])
    }

    /// The threads one after the other, with the changes in their place.
    #[test]
    fn an_object_knows_the_order_of_its_threads() {
        let (mut d, id, [red, blue]) = design();
        assert_eq!(d.object(id).unwrap().sew_threads(), [red, blue]);
        let o = d.object_mut(id).unwrap();
        o.stitch_functions.push(StitchFunction::new(
            place(25.0, 0.9),
            FunctionKind::Color { thread: red },
        ));
        assert_eq!(o.sew_threads(), [red, blue, red]);
        // At its start and at its end.
        o.stitch_functions = vec![
            StitchFunction::new(place(30.0, 1.0), FunctionKind::Color { thread: red }),
            StitchFunction::new(place(0.0, 0.0), FunctionKind::Color { thread: blue }),
        ];
        assert_eq!(o.sew_threads(), [blue]);
    }

    /// The line of `design`, with a second line that sews inside it, and a
    /// third.
    fn nested() -> (crate::Document, [ObjectId; 3]) {
        let mut d = Design::new("t");
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        let a = d.add_object(red, line(0.0, 30.0));
        let b = d.add_object(red, line(5.0, 8.0));
        let c = d.add_object(red, line(40.0, 48.0));
        assert_eq!(d.insert_into(a, place(10.0, 0.3), &[c]), 1);
        (crate::Document::new(d), [a, b, c])
    }

    fn host_of(d: &Design, id: ObjectId) -> Option<ObjectId> {
        d.inserted().get(&id).map(|i| i.host)
    }

    #[test]
    fn an_object_inside_another_one_goes_with_copies_and_changes() {
        let (mut doc, [a, b, c]) = nested();
        let order = |d: &Design| d.objects().iter().map(|o| o.id).collect::<Vec<_>>();
        assert_eq!(order(doc.design()), [a, c, b], "right after its host");
        assert_eq!(doc.design().sewn_color_blocks()[0].1, [a, b]);
        assert_eq!(crate::project::version_of(doc.design()), 2);
        let back = crate::project::from_str(&crate::project::to_string(doc.design())).unwrap();
        assert_eq!(host_of(&back, c), Some(a));
        // A copy of both has its own object inside; a copy of the host has
        // none.
        let both = doc.edit("t", |d| d.duplicate_objects(&[a, c], Point::ZERO));
        assert_eq!(host_of(doc.design(), both[1]), Some(both[0]));
        assert_eq!(host_of(doc.design(), c), Some(a));
        let one = doc.edit("t", |d| d.duplicate_objects(&[a], Point::ZERO))[0];
        assert!(doc.design().object(one).unwrap().stitch_functions.is_empty());
        // The parts of the object sew there too.
        let parts = doc.edit("t", |d| d.replace_with(c, vec![line(40.0, 44.0), line(44.0, 48.0)]));
        assert!(parts.iter().all(|p| host_of(doc.design(), *p) == Some(a)));
        doc.undo();
        // Delete it: a new object with its id is not inside.
        doc.edit("t", |d| d.remove_object(c));
        assert!(doc.design().object(a).unwrap().stitch_functions.is_empty());
        doc.undo();
        assert_eq!(host_of(doc.design(), c), Some(a));
        // Delete the host: the object sews alone.
        doc.edit("t", |d| d.remove_object(a));
        assert_eq!(host_of(doc.design(), c), None);
        doc.undo();
        // Not in itself, and not in an object that it has in it.
        let n = doc.edit("t", |d| d.insert_into(c, place(41.0, 0.0), &[a, c]));
        assert_eq!(n, 0);
        // To another host: it leaves the first one.
        doc.edit("t", |d| d.insert_into(b, place(6.0, 0.0), &[c]));
        assert_eq!(host_of(doc.design(), c), Some(b));
        assert_eq!(order(doc.design())[..3], [a, b, c]);
        assert!(doc.design().object(a).unwrap().stitch_functions.is_empty());
    }

    #[test]
    fn functions_go_with_a_transform_and_a_copy() {
        let (mut d, id, _) = design();
        d.transform_objects(&[id], &Transform::translate(3.0, 4.0));
        assert_eq!(d.object(id).unwrap().stitch_functions[0].place.at, Point::new(8.0, 4.0));
        let copy = d.duplicate_objects(&[id], Point::new(0.0, 10.0))[0];
        let fs = &d.object(copy).unwrap().stitch_functions;
        assert_eq!(fs.len(), 3);
        assert_eq!(fs[0].place.at, Point::new(8.0, 14.0));
    }

    #[test]
    fn the_parts_of_a_split_object_have_the_functions_and_the_right_thread() {
        let (mut d, id, [red, blue]) = design();
        d.object_mut(id).unwrap().functions.stop = true;
        let new = d.replace_with(id, vec![line(0.0, 15.0), line(15.0, 30.0)]);
        let of = |i: usize| d.object(new[i]).unwrap();
        assert_eq!((of(0).thread, of(0).stitch_functions.len()), (red, 2));
        assert_eq!((of(1).thread, of(1).stitch_functions.len()), (blue, 1));
        assert_eq!(of(1).stitch_functions[0].kind, FunctionKind::Trim);
        assert!(!of(0).functions.stop && of(1).functions.stop);
    }

    #[test]
    fn the_threads_of_functions_count_as_used() {
        let (mut d, id, [red, blue]) = design();
        assert_eq!(d.used_threads(), vec![red, blue]);
        assert_eq!(d.remove_unused_threads(), 0);
        // A paste in another design takes the threads with it.
        let mut other = Design::new("o");
        other.add_thread("Green", Rgb(0, 200, 0));
        let o = d.object(id).unwrap().clone();
        let new = other.paste_objects(&[o], &d.threads)[0];
        let ts = other.object(new).unwrap().threads();
        assert_eq!(other.thread(ts[0]).unwrap().name, "Red");
        assert_eq!(other.thread(ts[1]).unwrap().name, "Blue");
        // One thread in place of another.
        d.merge_thread_into(blue, red);
        assert_eq!(d.object(id).unwrap().threads(), vec![red]);
        assert_eq!(d.remove_unused_threads(), 1);
    }

    #[test]
    fn combined_objects_keep_stops_and_trims() {
        let (mut d, id, [red, _]) = design();
        let other = d.add_object(red, line(30.0, 40.0));
        assert_eq!(d.join_functions(other, &[id]), 1, "the color change goes");
        assert_eq!(d.object(other).unwrap().stitch_functions.len(), 2);
    }

    fn square(x: f64, r: f64) -> ObjectKind {
        ObjectKind::Fill {
            outer: Path::rect(emb_geom::BBox::new(Point::new(x - r, -r), Point::new(x + r, r))),
            holes: Vec::new(),
            params: crate::FillParams::default(),
        }
    }

    /// Three fills that overlap, each inside the one before.
    fn nest() -> (Design, Vec<ObjectId>) {
        let mut d = Design::new("t");
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        d.add_thread("Blue", Rgb(0, 0, 200));
        let ids: Vec<ObjectId> = (0..3)
            .map(|k| d.add_object(red, square(15.0 * f64::from(k), 10.0)))
            .collect();
        for k in 0..2 {
            let at = StitchPlace::at(Point::new(15.0 * k as f64 + 7.0, 0.0));
            assert_eq!(d.insert_into(ids[k], at, &[ids[k + 1]]), 1);
        }
        (d, ids)
    }

    /// Remove Overlaps, also linked and after a change, keeps the objects in
    /// the objects.
    #[test]
    fn shaping_keeps_objects_in_objects() {
        for linked in [false, true] {
            let (d, ids) = nest();
            let mut doc = crate::Document::new(d);
            let opts = crate::ShapeOptions {
                linked,
                ..Default::default()
            };
            doc.edit("t", |d| d.shape(&ids, crate::ShapeOp::Flatten, opts).unwrap());
            let hosts = |d: &Design| {
                let mut all: Vec<usize> = d.inserted().values().map(|i| i.depth).collect();
                all.sort_unstable();
                all
            };
            assert_eq!(hosts(doc.design()), [1, 2], "linked: {linked}");
            let first = doc.design().objects()[0].id;
            doc.edit("t", |d| d.transform_objects(&[first], &Transform::translate(0.5, 0.0)));
            assert_eq!(hosts(doc.design()), [1, 2], "linked: {linked}, after a move");
        }
    }

    /// Weld and Exclude: the functions of all the objects go along, not the
    /// color changes, and the joined object does not sew in itself.
    #[test]
    fn a_weld_keeps_the_functions_of_all() {
        let (mut d, ids) = nest();
        let blue = d.threads[1].id;
        let at = |x: f64, kind| StitchFunction::new(StitchPlace::at(Point::new(x, 0.0)), kind);
        let o = d.object_mut(ids[1]).unwrap();
        o.stitch_functions.push(at(15.0, FunctionKind::Trim));
        o.stitch_functions.push(at(16.0, FunctionKind::Color { thread: blue }));
        assert_eq!(d.color_functions(), 1);
        let mut kept = d.clone();
        let new = d
            .shape(&ids[..2], crate::ShapeOp::Weld, crate::ShapeOptions::default())
            .unwrap();
        let fs = &d.object(new[0]).unwrap().stitch_functions;
        assert_eq!(fs.iter().filter(|f| f.kind == FunctionKind::Trim).count(), 1);
        assert_eq!(fs.len(), 2, "{fs:?}");
        assert_eq!(d.inserted()[&ids[2]].host, new[0]);
        assert_eq!(d.color_functions(), 0);
        // With the originals kept, the objects in them sew in them.
        let opts = crate::ShapeOptions {
            keep_originals: true,
            ..Default::default()
        };
        let new = kept.shape(&ids[..2], crate::ShapeOp::Weld, opts).unwrap();
        assert!(kept.object(new[0]).unwrap().stitch_functions.is_empty());
        assert_eq!(kept.inserted()[&ids[2]].host, ids[1]);
    }

    #[test]
    fn the_threads_at_the_start_and_the_end() {
        let mut d = Design::new("t");
        let [red, blue] = [Rgb(200, 0, 0), Rgb(0, 0, 200)].map(|c| d.thread_for_color(c));
        let id = d.add_object(red, line(0.0, 30.0));
        let mut ends = |list: &[(f64, f64, ThreadId)]| {
            let o = d.object_mut(id).unwrap();
            o.stitch_functions = (list.iter())
                .map(|&(x, along, thread)| {
                    let place = StitchPlace {
                        along,
                        ..StitchPlace::at(Point::new(x, 0.0))
                    };
                    StitchFunction::new(place, FunctionKind::Color { thread })
                })
                .collect();
            (o.first_thread(), o.last_thread())
        };
        assert_eq!(ends(&[]), (red, red));
        assert_eq!(ends(&[(10.0, 0.33, blue)]), (red, blue));
        // Red, blue, red: `threads` has each of them one time.
        assert_eq!(ends(&[(10.0, 0.33, blue), (20.0, 0.66, red)]), (red, red));
        // In another order of the list, and with no hints.
        assert_eq!(ends(&[(20.0, 0.0, red), (10.0, 0.0, blue)]), (red, red));
        assert_eq!(ends(&[(0.0, 0.0, blue)]), (blue, blue));
        assert_eq!(ends(&[(30.0, 1.0, blue)]), (red, red), "no stitch after it");
    }
}
