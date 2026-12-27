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
    /// another color (ADR 0281). A design with one has file version 2.
    pub fn is_needed(&self) -> bool {
        match self.kind {
            FunctionKind::Stop { .. } | FunctionKind::Color { .. } | FunctionKind::NeedleOut => true,
            FunctionKind::Trim
            | FunctionKind::EmptyStitches { .. }
            | FunctionKind::EmptyJumps { .. }
            | FunctionKind::NeedleIn
            // (The object then sews at its place in the sew order.)
            | FunctionKind::Object { .. } => false,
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
    let mut parts: Vec<(ThreadId, Vec<StitchFunction>)> = vec![(thread, Vec::new()); kinds.len()];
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
    let mut now = thread;
    for (t, fs) in &mut parts {
        *t = now;
        let last = fs
            .iter()
            .filter(|f| f.thread().is_some())
            .max_by(|a, b| a.place.along.total_cmp(&b.place.along));
        now = last.and_then(StitchFunction::thread).unwrap_or(now);
    }
    parts
}

impl DesignObject {
    /// The threads that the object sews with: its own thread first, then
    /// those of its color changes, each one time.
    pub fn threads(&self) -> Vec<ThreadId> {
        let mut all = vec![self.thread];
        for t in self.stitch_functions.iter().filter_map(StitchFunction::thread) {
            if !all.contains(&t) {
                all.push(t);
            }
        }
        all
    }

    /// Each place of the object that names a thread.
    pub fn threads_mut(&mut self) -> impl Iterator<Item = &mut ThreadId> {
        std::iter::once(&mut self.thread).chain(self.stitch_functions.iter_mut().filter_map(StitchFunction::thread_mut))
    }

    /// `true` if the object sews with thread `t` (see [`Self::threads`]).
    pub fn uses_thread(&self, t: ThreadId) -> bool {
        self.thread == t || self.stitch_functions.iter().any(|f| f.thread() == Some(t))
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
                } else if f.inserted() != Some(id) {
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
        assert_eq!(crate::project::version_of(doc.design()), 1);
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
}
