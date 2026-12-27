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
            FunctionKind::Stop { .. } | FunctionKind::Color { .. } => true,
            FunctionKind::Trim => false,
        }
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

    /// The threads that the object sews with, one after the other, with no
    /// thread two times in a row: the color blocks of a lettering (ADR 0297)
    /// and the color changes inside the object (ADR 0280), by their place.
    /// An object that sews nothing has its own thread.
    pub fn sew_threads(&self) -> Vec<ThreadId> {
        let blocks = match &self.kind {
            ObjectKind::Lettering(l) => l.color_blocks(self.thread),
            _ => None,
        };
        let mut changes: Vec<&StitchFunction> = (self.stitch_functions.iter().take(StitchFunction::MAX))
            .filter(|f| f.thread().is_some())
            .collect();
        // Stable: of the changes at one place, the last one counts.
        changes.sort_by(|a, b| a.place.along.total_cmp(&b.place.along));
        // The block of a change: the one with the letter part nearest to it.
        let block_of = |f: &StitchFunction| -> usize {
            let mut best = (0, f64::INFINITY);
            for (k, (_, letters)) in blocks.iter().flatten().enumerate() {
                for part in letters.iter().flat_map(|x| &x.parts) {
                    let d = distance_to(part, f.place.at);
                    if d < best.1 - 1e-6 {
                        best = (k, d);
                    }
                }
            }
            best.0
        };
        let own: Vec<ThreadId> = match &blocks {
            Some(b) => b.iter().map(|b| b.0).collect(),
            None => vec![self.thread],
        };
        let mut of_block: Vec<Vec<ThreadId>> = own.iter().map(|t| vec![*t]).collect();
        for (i, f) in changes.iter().enumerate() {
            let Some(t) = f.thread() else { continue };
            // Of the changes at one needle point, only the last one is there.
            let same = |g: &&StitchFunction| g.place.at == f.place.at && g.place.along == f.place.along;
            if changes.get(i + 1).is_some_and(same) {
                continue;
            }
            // No stitch sews before a change at the start of the object, and
            // none after one at its end.
            let along = f.place.along;
            if along >= 1.0 {
                continue;
            }
            let k = if blocks.is_some() { block_of(f) } else { 0 };
            if along <= 0.0 && of_block[k].len() == 1 {
                of_block[k].clear();
            }
            of_block[k].push(t);
        }
        let mut all: Vec<ThreadId> = of_block.into_iter().flatten().collect();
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
                } else {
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
