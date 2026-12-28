//! Border trace (P6 Milestone 4, owner request of 2026-10-22; ADR 0025).
//!
//! One command on the selected objects: a border round them in a thread
//! that the user chooses, a gap round that (or round the objects), or
//! both, cut out of the objects that sew before them (the objects under
//! them), so no area sews twice. In a gap the fabric shows. The border is
//! a column of a column type (satin, zigzag, E stitch and the others), or
//! a run or triple run. It sews after the objects (fill then border) or
//! before them (border then fill). The traced objects and the border are
//! one group, so they move together. The border sits outside the edge of
//! the objects (a column goes a little over the edge), centered on the
//! edge, or inside it ([`BorderPlace`], owner request of 2026-10-26).
//!
//! A record (`Design::border_traces`) keeps the objects, the border and
//! each cut object as it was before the cut. A change of the settings, a
//! move of the objects or of a cut piece, or a change of the area of the
//! traced objects (a node edit, a change of their sketch; ADR 0234) puts
//! the cut objects back and cuts them again, so the cut always fits (see
//! `link`). The traced objects can be in other links (made from a
//! sketch, linked shapes): the trace only reads them. The border keeps its
//! stitch settings when it is made again.

use std::collections::BTreeMap;
use std::sync::Arc;

use emb_geom::region::{self, Join};
use serde::{Deserialize, Serialize};

use crate::shaping::{ShapeError, area_of, takes_part};
use crate::{
    BorderPlace, ColumnPattern, Design, DesignObject, LineBorder, ObjectId, ObjectKind, RunningParams, ThreadId,
};

/// A column border goes this far over the edge of the objects, so no
/// fabric shows between them (pull of the fill), in mm.
pub const BORDER_INSET_MM: f64 = 0.4;
/// With no gap, the cut objects go this far under a column border, in mm.
pub const UNDER_BORDER_MM: f64 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraceOrder {
    /// The objects sew first, then their border.
    #[default]
    FillThenBorder,
    /// The border sews first, then the objects.
    BorderThenFill,
}

/// The stitch of a border.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TraceStitch {
    /// A column of this type (a line with a width).
    Column { pattern: ColumnPattern },
    /// A running line in the middle of the border width.
    Run,
    /// A triple (bean) run in the middle of the border width.
    TripleRun,
}

impl Default for TraceStitch {
    fn default() -> Self {
        TraceStitch::Column {
            pattern: ColumnPattern::Satin,
        }
    }
}

impl TraceStitch {
    pub fn name(&self) -> &'static str {
        match self {
            TraceStitch::Column { pattern } => pattern.name(),
            TraceStitch::Run => "Run",
            TraceStitch::TripleRun => "Triple run",
        }
    }

    /// All choices: each column type, run and triple run.
    pub fn all() -> Vec<TraceStitch> {
        ColumnPattern::ALL
            .iter()
            .map(|p| TraceStitch::Column { pattern: *p })
            .chain([TraceStitch::Run, TraceStitch::TripleRun])
            .collect()
    }
}

/// The settings of a border trace. A border, a gap, or both.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "TraceSpecFile")]
pub struct TraceSpec {
    /// The width of the border; 0: no border.
    pub border_mm: f64,
    /// The width of the gap round the border (or round the objects with no
    /// border); 0: no gap.
    pub gap_mm: f64,
    #[serde(default)]
    pub stitch: TraceStitch,
    /// The thread of the border.
    pub thread: ThreadId,
    #[serde(default)]
    pub order: TraceOrder,
    /// Where the border sits on the edge of the objects.
    #[serde(default, skip_serializing_if = "BorderPlace::is_outside")]
    pub place: BorderPlace,
}

/// The fields of a trace in a file, also in the first form of
/// 2026-10-23 (`mode` border or gap, and one `width_mm`).
#[derive(Deserialize)]
struct TraceSpecFile {
    #[serde(default)]
    border_mm: Option<f64>,
    #[serde(default)]
    gap_mm: Option<f64>,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    width_mm: Option<f64>,
    #[serde(default)]
    stitch: TraceStitch,
    thread: ThreadId,
    #[serde(default)]
    order: TraceOrder,
    #[serde(default)]
    place: BorderPlace,
}

impl From<TraceSpecFile> for TraceSpec {
    fn from(f: TraceSpecFile) -> TraceSpec {
        let w = f.width_mm.unwrap_or(0.0);
        let gap_mode = f.mode.as_deref() == Some("gap");
        TraceSpec {
            border_mm: f.border_mm.unwrap_or(if gap_mode { 0.0 } else { w }),
            gap_mm: f.gap_mm.unwrap_or(if gap_mode { w } else { 0.0 }),
            stitch: f.stitch,
            thread: f.thread,
            order: f.order,
            place: f.place,
        }
    }
}

/// An object under the traced objects (or of a shape link), as it was
/// before the cut, and the pieces that the cut made of it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceCut {
    pub original: Arc<DesignObject>,
    pub pieces: Vec<ObjectId>,
}

impl PartialEq for TraceCut {
    fn eq(&self, o: &TraceCut) -> bool {
        self.original.same_content(&o.original) && self.pieces == o.pieces
    }
}

/// A border trace in a design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BorderTrace {
    pub id: u32,
    /// The traced objects.
    pub objects: Vec<ObjectId>,
    /// The border object (none with no border).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<ObjectId>,
    pub spec: TraceSpec,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cuts: Vec<TraceCut>,
    /// The column settings of the border while it sews as a run, so a
    /// column again gets them back (Column, Run, Column took the settings
    /// of the program; the audit of 2026-12-15).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<crate::LineBorder>,
}

impl BorderTrace {
    /// Returns `true` if object `id` is part of the trace: a traced object,
    /// the border, or a cut piece.
    pub fn has(&self, id: ObjectId) -> bool {
        self.objects.contains(&id) || self.border == Some(id) || self.cuts.iter().any(|c| c.pieces.contains(&id))
    }
}

impl Design {
    /// The border trace that object `id` is part of.
    pub fn trace_of(&self, id: ObjectId) -> Option<&BorderTrace> {
        self.border_traces.iter().find(|t| t.has(id))
    }

    /// Adds a border trace round the objects `ids`. Returns its id. The
    /// objects can be made from a sketch or be in linked shapes (the
    /// trace only reads them, ADR 0234), but an object is in one border
    /// trace at most (traced, its border or a cut piece).
    pub fn add_border_trace(&mut self, ids: &[ObjectId], spec: TraceSpec) -> Result<u32, ShapeError> {
        let objects: Vec<ObjectId> = ids.iter().copied().filter(|id| self.object(*id).is_some()).collect();
        if objects.iter().any(|id| self.trace_of(*id).is_some()) {
            return Err(ShapeError::AlreadyLinked);
        }
        let id = self.border_traces.iter().map(|t| t.id + 1).max().unwrap_or(1);
        let mut trace = BorderTrace {
            id,
            objects,
            border: None,
            spec,
            cuts: Vec::new(),
            column: None,
        };
        self.apply_trace(&mut trace, &BTreeMap::new(), None, None, None)?;
        // The objects and their border move together.
        let group = trace
            .objects
            .iter()
            .find_map(|id| self.object(*id).and_then(|o| o.group))
            .unwrap_or_else(|| self.new_group_id());
        for oid in trace.objects.iter().chain(&trace.border) {
            if let Some(o) = self.object_mut(*oid) {
                o.group = Some(group);
            }
        }
        self.border_traces.push(trace);
        Ok(id)
    }

    /// Changes the settings of border trace `id`, or makes it again after
    /// a move or a change of the traced objects: the cut objects come back
    /// and are cut again, and the border is made again. The border and the
    /// pieces keep their ids, and the border keeps its stitch settings,
    /// name and functions.
    pub fn update_border_trace(&mut self, id: u32, spec: TraceSpec) -> Result<(), ShapeError> {
        let Some(i) = self.border_traces.iter().position(|t| t.id == id) else {
            return Err(ShapeError::NoOutline);
        };
        // The old record stays in the list while the new one is made, so
        // its ids (the border, the pieces, the deleted pieces) stay kept and
        // a new piece does not take one of them (the audit of 2026-12-15).
        let mut trace = self.border_traces[i].clone();
        let old = trace.clone();
        let group = trace.border.and_then(|b| self.object(b)).and_then(|o| o.group);
        let border = trace.border.take();
        // The new border goes where the user has the border in the sew
        // order (before the object after it), unless the trace gets another
        // order of the border (the audit of 2026-12-15: a make put a moved
        // border back).
        let place = border
            .and_then(|b| self.index_of(b))
            .filter(|_| old.spec.order == spec.order)
            .map(|i| self.objects.get(i + 1).map(|o| o.id));
        // The border of before gives its settings, thread and lock to the
        // new one. A new stitch of the trace takes away a motif, a ripple
        // and a cut line, which sew in its place; a new thread of the trace
        // is the thread of the border.
        let kept = border.and_then(|b| self.remove_object(b)).map(|o| {
            let mut o = (*o).clone();
            if let ObjectKind::Running { params, .. } = &mut o.kind
                && old.spec.stitch != spec.stitch
            {
                params.motif = None;
                params.ripple = None;
                params.cut = false;
            }
            if old.spec.thread != spec.thread {
                o.thread = spec.thread;
            }
            o
        });
        let kept = kept.as_ref();
        let anchor = self.first_of(&trace.objects);
        let fills = self.fills_of_columns(&trace.cuts);
        let (reuse, deleted) = self.restore_cuts(std::mem::take(&mut trace.cuts), anchor);
        trace.spec = spec;
        if let Err(e) = self.apply_trace(&mut trace, &reuse, border, kept, place) {
            // Put the old trace back as it was.
            let mut back = old;
            back.border = None;
            back.cuts.clear();
            let _ = self.apply_trace(&mut back, &reuse, border, kept, place);
            back.cuts.extend(deleted);
            self.border_traces[i] = back;
            return Err(e);
        }
        self.set_fills_of_columns(&trace.cuts, &fills);
        trace.cuts.extend(deleted);
        if let Some(o) = trace.border.and_then(|b| self.object_mut(b)) {
            o.group = group;
        }
        self.border_traces[i] = trace;
        Ok(())
    }

    /// After objects `old` became objects `new` (a sketch made them again
    /// with another number of objects): the first trace of one of them
    /// traces the new objects in their place. Another trace of one of them
    /// loses it (an object is in one trace at most); a trace with no
    /// object left ends after the edit (`settle_links`).
    pub(crate) fn traced_objects_replaced(&mut self, old: &[ObjectId], new: &[ObjectId]) {
        if old == new {
            return;
        }
        let mut first = true;
        for t in &mut self.border_traces {
            if !t.objects.iter().any(|id| old.contains(id)) {
                continue;
            }
            t.objects.retain(|id| !old.contains(id));
            if std::mem::take(&mut first) {
                t.objects.extend(
                    new.iter()
                        .filter(|id| !t.objects.contains(id))
                        .copied()
                        .collect::<Vec<_>>(),
                );
            }
        }
    }

    /// Removes border trace `id`: the border goes and the cut objects come
    /// back. The traced objects stay.
    pub fn remove_border_trace(&mut self, id: u32) -> bool {
        let Some(i) = self.border_traces.iter().position(|t| t.id == id) else {
            return false;
        };
        let mut trace = self.border_traces.remove(i);
        if let Some(b) = trace.border.take() {
            self.remove_object(b);
        }
        let anchor = self.first_of(&trace.objects);
        self.restore_cuts(std::mem::take(&mut trace.cuts), anchor);
        self.drop_lost_origins();
        true
    }

    /// The area of the traced objects (lettering by its letters).
    pub(crate) fn traced_area(&self, ids: &[ObjectId]) -> Vec<region::Region> {
        ids.iter()
            .filter_map(|id| self.object(*id))
            .filter_map(|o| crate::shaping::cut_area_of(&o.kind))
            .fold(Vec::new(), |acc, a| region::union(&acc, &a))
    }

    /// Makes the border and the cut of `trace` (which has none). The pieces
    /// take the ids of `reuse` for their original, the border `border_id`
    /// and the stitch settings, name and functions of `kept` (the border
    /// of before). With `place`, the border goes before that object (the
    /// end of the sew order for `None`), else where the order of the trace
    /// puts it.
    fn apply_trace(
        &mut self,
        trace: &mut BorderTrace,
        reuse: &BTreeMap<ObjectId, Vec<ObjectId>>,
        border_id: Option<ObjectId>,
        kept: Option<&DesignObject>,
        place: Option<Option<ObjectId>>,
    ) -> Result<(), ShapeError> {
        let spec = trace.spec;
        let (w, g) = (spec.border_mm.max(0.0), spec.gap_mm.max(0.0));
        if w <= 0.0 && g <= 0.0 {
            return Err(ShapeError::NothingToDo);
        }
        let area = self.traced_area(&trace.objects);
        if area.is_empty() {
            return Err(ShapeError::NoOutline);
        }
        let column = matches!(spec.stitch, TraceStitch::Column { .. });
        // The outer edge of the border, out from the edge of the objects
        // (outside, a column goes a little over the edge of the objects),
        // and the cut: the gap, or with no gap a little less, so the cut
        // objects go under a column border.
        let outer = match (w > 0.0, spec.place, column) {
            (false, ..) => 0.0,
            (true, BorderPlace::Outside, true) => w - BORDER_INSET_MM,
            (true, BorderPlace::Outside, false) => w,
            (true, BorderPlace::Center, _) => w / 2.0,
            (true, BorderPlace::Inside, _) => 0.0,
        };
        let cut = if g > 0.0 {
            outer + g
        } else if column {
            outer - UNDER_BORDER_MM
        } else {
            outer
        };
        let cutter = region::offset(&area, cut, Join::Round);
        let first = trace
            .objects
            .iter()
            .filter_map(|id| self.index_of(*id))
            .min()
            .ok_or(ShapeError::NoOutline)?;
        let under: Vec<DesignObject> = self.objects[..first]
            .iter()
            .filter(|o| !o.locked && takes_part(&o.kind) && !self.is_linked(o.id))
            .map(|o| (**o).clone())
            .collect();
        let empty = Vec::new();
        for o in under {
            let Some(a) = area_of(&o.kind) else { continue };
            // An object that was cut before is cut again (and keeps its
            // pieces) even if it does not overlap now.
            let was_cut = reuse.contains_key(&o.id);
            if !was_cut && region::intersection(&a, &cutter).iter().all(|r| r.area() < 0.05) {
                continue;
            }
            let rest = crate::shaping::clean(region::difference(&a, &cutter));
            let kinds = crate::shaping::rebuild(&o.kind, &rest, &self.current.fill);
            let pieces = self.replace_with_kinds(&o, kinds, reuse.get(&o.id).unwrap_or(&empty));
            trace.cuts.push(TraceCut {
                original: Arc::new(o),
                pieces,
            });
        }
        if w > 0.0 {
            let middle = outer - w / 2.0;
            let path = crate::arrange::outline_path(&region::offset(&area, middle, Join::Round));
            if !path.is_empty() {
                // The settings of the border of before, else the current ones.
                let before = kept.and_then(|o| match &o.kind {
                    ObjectKind::Running { params, .. } => Some(params),
                    _ => None,
                });
                let base = before.cloned().unwrap_or_else(|| self.current.running.clone());
                // The column of the border of before, else the column that the
                // trace kept while its border was a run.
                let column = before
                    .and_then(|p| p.border.as_ref())
                    .or(trace.column.as_ref())
                    .cloned();
                let column = column.as_ref();
                trace.column = match spec.stitch {
                    TraceStitch::Column { .. } => None,
                    TraceStitch::Run | TraceStitch::TripleRun => column.cloned(),
                };
                let params = match spec.stitch {
                    TraceStitch::Column { pattern } => RunningParams {
                        border: Some(LineBorder {
                            width_mm: w,
                            column: crate::SatinParams {
                                pattern,
                                ..column.map_or_else(|| self.current.satin.clone(), |b| b.column.clone())
                            },
                            corner: column.map(|b| b.corner).unwrap_or_default(),
                            corner_turn: column.map_or(LineBorder::DEFAULT_TURN, |b| b.corner_turn),
                            limits: column.map(|b| b.limits).unwrap_or_default(),
                        }),
                        ..base
                    },
                    TraceStitch::Run => RunningParams {
                        repeats: 1,
                        border: None,
                        ..base
                    },
                    TraceStitch::TripleRun => RunningParams {
                        repeats: 3,
                        border: None,
                        ..base
                    },
                };
                let kind = ObjectKind::Running { path, params };
                let indices: Vec<usize> = trace.objects.iter().filter_map(|id| self.index_of(*id)).collect();
                let kept_at = match place {
                    Some(Some(next)) => self.index_of(next),
                    Some(None) => Some(self.objects.len()),
                    None => None,
                };
                let at = kept_at.unwrap_or_else(|| match spec.order {
                    TraceOrder::FillThenBorder => indices.iter().max().map_or(self.objects.len(), |i| i + 1),
                    TraceOrder::BorderThenFill => indices.iter().min().copied().unwrap_or(0),
                });
                let id = border_id
                    .filter(|b| self.object(*b).is_none())
                    .unwrap_or_else(|| self.next_object_id());
                let template = DesignObject {
                    id,
                    revision: crate::object::fresh_revision(),
                    name: kept.and_then(|o| o.name.clone()),
                    thread: kept.map_or(spec.thread, |o| o.thread),
                    start: None,
                    end: None,
                    group: None,
                    blend: None,
                    locked: kept.is_some_and(|o| o.locked),
                    functions: kept.map(|o| o.functions).unwrap_or_default(),
                    stitch_functions: kept.map(|o| o.stitch_functions.clone()).unwrap_or_default(),
                    kind,
                };
                self.objects
                    .insert(at.min(self.objects.len()), std::sync::Arc::new(template));
                trace.border = Some(id);
            }
        }
        let key = self.trace_key(trace);
        self.links_seen.insert(crate::link::Record::Trace(trace.id), key);
        Ok(())
    }

    /// The order of the cuts of trace `t`: for each cut that has pieces, if
    /// they sew before its first traced object. A piece that the user
    /// moves over the traced objects is not under them any more, so the
    /// trace is made again (its object comes back whole).
    pub(crate) fn trace_order(&self, t: &BorderTrace, h: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        let at: BTreeMap<ObjectId, usize> = self.objects.iter().enumerate().map(|(i, o)| (o.id, i)).collect();
        let first = t.objects.iter().filter_map(|id| at.get(id)).min().copied().unwrap_or(0);
        for c in &t.cuts {
            if let Some(i) = c.pieces.iter().filter_map(|p| at.get(p)).min() {
                (c.original.id, *i < first).hash(h);
            }
        }
    }

    /// The objects that trace `t` can cut: the free objects that sew
    /// before its first traced object (not locked, with an area, in no
    /// record), as `apply_trace` takes them.
    pub(crate) fn trace_candidates<'a>(&'a self, t: &'a BorderTrace) -> impl Iterator<Item = &'a DesignObject> + 'a {
        let first = t.objects.iter().filter_map(|id| self.index_of(*id)).min().unwrap_or(0);
        self.objects[..first]
            .iter()
            .map(|o| &**o)
            .filter(move |o| !o.locked && takes_part(&o.kind) && !t.has(o.id) && !self.is_linked(o.id))
    }

    /// The key of the area of trace `t`: the area of each traced object,
    /// and of each object that it can cut near them. A free object that
    /// comes under the trace after it was made (a move, a change of shape
    /// or of the sew order, an Unlink) changes the key, so `settle_links`
    /// makes the trace again and it cuts the object (the audit of
    /// 2026-12-15).
    pub(crate) fn trace_key(&self, t: &BorderTrace) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        self.sources_key(&t.objects).hash(&mut h);
        self.trace_order(t, &mut h);
        let reach = t.spec.border_mm.max(0.0) + t.spec.gap_mm.max(0.0) + 1.0;
        if let Some(near) = self.bbox_of(&t.objects).map(|b| b.expand(reach)) {
            for o in self.trace_candidates(t) {
                if o.control_bbox().is_some_and(|b| b.intersects(&near)) {
                    o.id.hash(&mut h);
                    match area_of(&o.kind) {
                        Some(a) => crate::link::hash_area(&a, &mut h),
                        None => u64::MAX.hash(&mut h),
                    }
                }
            }
        }
        h.finish()
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path, Point, Transform};

    use super::*;
    use crate::{FillParams, Rgb};

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn square(x: f64, y: f64, s: f64) -> ObjectKind {
        ObjectKind::Fill {
            outer: Path::rect(BBox::new(p(x, y), p(x + s, y + s))),
            holes: Vec::new(),
            params: FillParams::default(),
        }
    }

    /// A large square under a small square.
    fn design() -> (Design, ObjectId, ObjectId, ThreadId) {
        let mut d = Design::new("t");
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        let black = d.add_thread("Black", Rgb(0, 0, 0));
        let under = d.add_object(red, square(0.0, 0.0, 40.0));
        let top = d.add_object(red, square(10.0, 10.0, 10.0));
        (d, under, top, black)
    }

    fn area(d: &Design, id: ObjectId) -> f64 {
        area_of(&d.object(id).unwrap().kind)
            .unwrap()
            .iter()
            .map(|r| r.area())
            .sum()
    }

    /// The area of a square of side `s` grown by `r` with round corners.
    fn rounded_square(s: f64, r: f64) -> f64 {
        let side = s + 2.0 * r;
        side * side - (4.0 - std::f64::consts::PI) * r * r
    }

    fn spec(border: f64, gap: f64, thread: ThreadId, order: TraceOrder) -> TraceSpec {
        TraceSpec {
            border_mm: border,
            gap_mm: gap,
            stitch: TraceStitch::default(),
            thread,
            order,
            place: BorderPlace::Outside,
        }
    }

    /// The owner request of 2026-10-26: the border outside the edge of
    /// the objects, centered on it, or inside it.
    #[test]
    fn the_border_sits_outside_centered_or_inside_the_edge() {
        let (mut d, _, top, black) = design();
        let t = d
            .add_border_trace(&[top], spec(4.0, 0.0, black, TraceOrder::FillThenBorder))
            .unwrap();
        // (place, the middle of the border out from the 10 mm square, the
        // cut out from it)
        for (place, middle, cut) in [
            (
                BorderPlace::Outside,
                2.0 - BORDER_INSET_MM,
                4.0 - BORDER_INSET_MM - UNDER_BORDER_MM,
            ),
            (BorderPlace::Center, 0.0, 2.0 - UNDER_BORDER_MM),
            (BorderPlace::Inside, -2.0, -UNDER_BORDER_MM),
        ] {
            let s = TraceSpec {
                place,
                ..d.border_traces[0].spec
            };
            d.update_border_trace(t, s).unwrap();
            let trace = &d.border_traces[0];
            let b = d.object(trace.border.unwrap()).unwrap().control_bbox().unwrap();
            assert!((b.width() - (10.0 + 2.0 * middle)).abs() < 0.01, "{place:?}: {b:?}");
            let piece = trace.cuts[0].pieces[0];
            let hole = if cut > 0.0 {
                rounded_square(10.0, cut)
            } else {
                (10.0 + 2.0 * cut).powi(2)
            };
            assert!(
                (area(&d, piece) - (1600.0 - hole)).abs() < 0.5,
                "{place:?}: {} {}",
                area(&d, piece),
                1600.0 - hole
            );
        }
        // An inside border keeps its place in the project file; the
        // outside border (the first form) writes no field.
        let back = crate::project::from_str(&crate::project::to_string(&d)).unwrap();
        assert_eq!(back.border_traces[0].spec.place, BorderPlace::Inside);
        let s = TraceSpec {
            place: BorderPlace::Outside,
            ..d.border_traces[0].spec
        };
        d.update_border_trace(t, s).unwrap();
        assert!(!crate::project::to_string(&d).contains("\"place\""));
    }

    #[test]
    fn border_and_cut_in_both_sew_orders() {
        let (mut d, _, top, black) = design();
        let t = d
            .add_border_trace(&[top], spec(3.0, 0.0, black, TraceOrder::FillThenBorder))
            .unwrap();
        let trace = d.border_traces[0].clone();
        assert_eq!(trace.id, t);
        let border = trace.border.unwrap();
        assert_eq!(d.object(border).unwrap().thread, black);
        assert_eq!(
            d.index_of(border),
            Some(d.index_of(top).unwrap() + 1),
            "fill then border"
        );
        // One group: the object and its border move together.
        assert!(d.object(top).unwrap().group.is_some());
        assert_eq!(d.object(top).unwrap().group, d.object(border).unwrap().group);
        let piece = trace.cuts[0].pieces[0];
        let want = 1600.0 - rounded_square(10.0, 3.0 - BORDER_INSET_MM - UNDER_BORDER_MM);
        assert!((area(&d, piece) - want).abs() < 0.5);

        d.update_border_trace(t, spec(3.0, 0.0, black, TraceOrder::BorderThenFill))
            .unwrap();
        assert_eq!(d.border_traces[0].border, Some(border), "the border keeps its id");
        assert_eq!(
            d.index_of(border).unwrap() + 1,
            d.index_of(top).unwrap(),
            "border then fill"
        );
        assert_eq!(d.objects().len(), 3);
        let back = crate::project::from_str(&crate::project::to_string(&d)).unwrap();
        assert!(back.same_content(&d));
    }

    #[test]
    fn border_and_gap_together_and_other_stitches() {
        let (mut d, _, top, black) = design();
        d.add_border_trace(&[top], spec(3.0, 2.0, black, TraceOrder::FillThenBorder))
            .unwrap();
        let piece = d.border_traces[0].cuts[0].pieces[0];
        // The gap is round the border: the cut is the border and the gap.
        let want = 1600.0 - rounded_square(10.0, 3.0 - BORDER_INSET_MM + 2.0);
        assert!((area(&d, piece) - want).abs() < 0.5, "{} {want}", area(&d, piece));
        let t = d.border_traces[0].id;
        let s = TraceSpec {
            stitch: TraceStitch::TripleRun,
            ..d.border_traces[0].spec
        };
        d.update_border_trace(t, s).unwrap();
        let border = d.border_traces[0].border.unwrap();
        let ObjectKind::Running { params, .. } = &d.object(border).unwrap().kind else {
            panic!()
        };
        assert!(params.border.is_none() && params.repeats == 3);
        assert_eq!(
            d.update_border_trace(
                t,
                TraceSpec {
                    border_mm: 0.0,
                    gap_mm: 0.0,
                    ..s
                }
            ),
            Err(ShapeError::NothingToDo)
        );
        assert_eq!(d.border_traces[0].spec, s, "a failed change keeps the trace");
    }

    #[test]
    fn gap_only_updates_moves_and_removes() {
        let (mut d, under, top, black) = design();
        let start = d.clone();
        let t = d
            .add_border_trace(&[top], spec(0.0, 2.0, black, TraceOrder::FillThenBorder))
            .unwrap();
        assert!(d.border_traces[0].border.is_none());
        let piece = d.border_traces[0].cuts[0].pieces[0];
        let a = area(&d, piece);
        assert!((a - (1600.0 - rounded_square(10.0, 2.0))).abs() < 0.5);
        // Moving the object out of the square: the square is whole again,
        // and the piece keeps its id.
        d.transform_objects(&[top], &Transform::translate(100.0, 0.0));
        assert!((area(&d, piece) - 1600.0).abs() < 0.5, "{}", area(&d, piece));
        d.transform_objects(&[top], &Transform::translate(-100.0, 0.0));
        assert!((area(&d, piece) - a).abs() < 0.01);
        // A changed setting on the piece stays when the trace changes.
        if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(piece).map(|o| &mut o.kind) {
            params.angle_deg = 30.0;
        }
        assert!(d.remove_border_trace(t));
        let ObjectKind::Fill { params, .. } = &d.object(under).unwrap().kind else {
            panic!()
        };
        assert_eq!(params.angle_deg, 30.0);
        if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(under).map(|o| &mut o.kind) {
            params.angle_deg = FillParams::default().angle_deg;
        }
        if let Some(o) = d.object_mut(top) {
            o.group = None;
        }
        assert!(d.same_content(&start));
    }

    #[test]
    fn the_first_file_form_still_reads() {
        let old = r#"{"mode":"gap","width_mm":2.5,"thread":1,"order":"border_then_fill"}"#;
        let s: TraceSpec = serde_json::from_str(old).unwrap();
        assert_eq!((s.border_mm, s.gap_mm, s.order), (0.0, 2.5, TraceOrder::BorderThenFill));
        let old = r#"{"mode":"border","width_mm":3.0,"thread":1}"#;
        let s: TraceSpec = serde_json::from_str(old).unwrap();
        assert_eq!((s.border_mm, s.gap_mm), (3.0, 0.0));
        let new = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<TraceSpec>(&new).unwrap(), s);
    }

    #[test]
    fn errors_and_lookup() {
        let (mut d, under, top, black) = design();
        let s = spec(3.0, 0.0, black, TraceOrder::FillThenBorder);
        let t = d.add_border_trace(&[top], s).unwrap();
        assert_eq!(d.add_border_trace(&[top], s), Err(ShapeError::AlreadyLinked));
        let border = d.border_traces[0].border.unwrap();
        assert_eq!(d.trace_of(border).map(|t| t.id), Some(t));
        assert!(d.trace_of(under).is_none(), "the original is now a piece");
        let mut d = Design::new("e");
        let th = d.add_thread("Black", Rgb(0, 0, 0));
        let line = d.add_object(
            th,
            ObjectKind::Stitches {
                path: Path::new().move_to(p(0.0, 0.0)).line_to(p(5.0, 0.0)),
                trims: Vec::new(),
            },
        );
        assert_eq!(d.add_border_trace(&[line], s), Err(ShapeError::NoOutline));
    }

    /// A design with a trace of 4 mm round the small square, in a
    /// `Document` (which settles the links after each edit). Returns the
    /// document, the large square, the small square and the border.
    fn traced() -> (crate::Document, ObjectId, ObjectId, ObjectId) {
        let (d, under, top, black) = design();
        let mut doc = crate::Document::new(d);
        doc.try_edit("Border Trace", |d| {
            d.add_border_trace(&[top], spec(4.0, 0.0, black, TraceOrder::FillThenBorder))
        })
        .unwrap();
        let border = doc.design().border_traces[0].border.unwrap();
        (doc, under, top, border)
    }

    fn width(d: &Design, id: ObjectId) -> f64 {
        d.object(id).unwrap().control_bbox().unwrap().width()
    }

    /// ADR 0234: a change of the area of a traced object that is not a
    /// move (a node edit, a change of its sketch) makes the trace again
    /// after the edit, in the same undo step.
    #[test]
    fn a_trace_follows_a_change_of_the_shape_of_its_objects() {
        let (mut doc, _, top, border) = traced();
        let first = width(doc.design(), border);
        doc.edit("Reshape", |d| {
            if let Some(o) = d.object_mut(top) {
                o.kind = square(8.0, 8.0, 14.0);
            }
        });
        let d = doc.design();
        assert!((width(d, border) - first - 4.0).abs() < 0.01, "{}", width(d, border));
        let piece = d.border_traces[0].cuts[0].pieces[0];
        let hole = rounded_square(14.0, 4.0 - BORDER_INSET_MM - UNDER_BORDER_MM);
        assert!((area(d, piece) - (1600.0 - hole)).abs() < 0.5, "{}", area(d, piece));
        // One undo takes back the change and the new trace.
        doc.undo();
        assert!((width(doc.design(), border) - first).abs() < 1e-9);
        doc.redo();
        assert!((width(doc.design(), border) - first - 4.0).abs() < 0.01);
    }

    /// A change that does not change the area (a stitch setting, the
    /// thread) does not make the trace again.
    #[test]
    fn a_change_of_settings_keeps_the_trace() {
        let (mut doc, _, top, border) = traced();
        let revision = doc.design().object(border).unwrap().revision;
        doc.edit("Spacing", |d| {
            if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(top).map(|o| &mut o.kind) {
                params.spacing_mm = 0.3;
            }
        });
        assert_eq!(doc.design().object(border).unwrap().revision, revision);
        // A design from a file has no keys yet: the area of before is the key.
        let loaded = crate::project::from_str(&crate::project::to_string(doc.design())).unwrap();
        let mut doc = crate::Document::new(loaded);
        let revision = doc.design().object(border).unwrap().revision;
        doc.edit("Spacing", |d| {
            if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(top).map(|o| &mut o.kind) {
                params.spacing_mm = 0.35;
            }
        });
        assert_eq!(doc.design().object(border).unwrap().revision, revision);
        doc.edit("Reshape", |d| {
            if let Some(o) = d.object_mut(top) {
                o.kind = square(8.0, 8.0, 14.0);
            }
        });
        assert_ne!(doc.design().object(border).unwrap().revision, revision);
    }

    /// The border keeps the stitch settings, the name and the functions
    /// that the user gave it when the trace is made again.
    #[test]
    fn the_border_keeps_its_settings_when_it_is_made_again() {
        let (mut doc, _, top, border) = traced();
        let red = doc.design().object(top).unwrap().thread;
        doc.edit("Border", |d| {
            let o = d.object_mut(border).unwrap();
            o.name = Some("Edge".into());
            o.thread = red;
            if let ObjectKind::Running { params, .. } = &mut o.kind {
                params.border.as_mut().unwrap().column.spacing_mm = 0.7;
                params.cut = true;
            }
        });
        doc.edit("Reshape", |d| {
            if let Some(o) = d.object_mut(top) {
                o.kind = square(8.0, 8.0, 14.0);
            }
        });
        let o = doc.design().object(border).unwrap();
        assert_eq!(o.name.as_deref(), Some("Edge"));
        assert_eq!(o.thread, red, "the thread that the user gave the border");
        let ObjectKind::Running { params, .. } = &o.kind else {
            panic!("{:?}", o.kind)
        };
        let column = params.border.as_ref().unwrap();
        assert_eq!(column.column.spacing_mm, 0.7);
        assert!((column.width_mm - 4.0).abs() < 1e-9);
        // A run border has no column; a column again gets the column that
        // the trace kept, also after a make of the run border.
        let id = doc.design().border_traces[0].id;
        let s = doc.design().border_traces[0].spec;
        doc.try_edit("Trace", |d| {
            d.update_border_trace(
                id,
                TraceSpec {
                    stitch: TraceStitch::Run,
                    ..s
                },
            )
        })
        .unwrap();
        let run = doc.design().border_traces[0].spec;
        doc.try_edit("Trace", |d| d.update_border_trace(id, run)).unwrap();
        doc.try_edit("Trace", |d| d.update_border_trace(id, s)).unwrap();
        let ObjectKind::Running { params, .. } = &doc.design().object(border).unwrap().kind else {
            unreachable!()
        };
        assert_eq!(params.border.as_ref().unwrap().column.spacing_mm, 0.7);
        assert!(doc.design().border_traces[0].column.is_none());
        assert!(!params.cut, "a new stitch of the trace takes the cut line away");
    }

    /// A free object that comes under a trace after it was made is cut at
    /// once: by a move, by a change of its shape and by a change of the
    /// sew order (before, only the next change of the traced objects cut
    /// it).
    #[test]
    fn an_object_that_comes_under_a_trace_is_cut() {
        let (mut d, _, top, black) = design();
        let red = d.object(top).unwrap().thread;
        let moved = d.add_object(red, square(100.0, 0.0, 10.0));
        let reshaped = d.add_object(red, square(100.0, 40.0, 10.0));
        let reordered = d.add_object(red, square(12.0, 12.0, 4.0));
        d.move_object(moved, 0);
        d.move_object(reshaped, 0);
        let mut doc = crate::Document::new(d);
        doc.try_edit("Trace", |d| {
            d.add_border_trace(&[top], spec(2.0, 1.0, black, TraceOrder::FillThenBorder))
        })
        .unwrap();
        let cut = |doc: &crate::Document, id: ObjectId| {
            doc.design().border_traces[0].cuts.iter().any(|c| c.original.id == id)
        };
        assert!(!cut(&doc, moved) && !cut(&doc, reshaped) && !cut(&doc, reordered));
        doc.edit("Move", |d| {
            d.transform_objects(&[moved], &Transform::translate(-95.0, 5.0))
        });
        assert!(cut(&doc, moved), "a move");
        doc.edit("Reshape", |d| {
            if let Some(o) = d.object_mut(reshaped) {
                o.kind = square(14.0, 5.0, 10.0);
            }
        });
        assert!(cut(&doc, reshaped), "a change of shape");
        // On top of the traced object: it is not under it, so not cut.
        assert!(!cut(&doc, reordered));
        doc.edit("Order", |d| d.move_objects_before(&[reordered], Some(top)));
        assert!(cut(&doc, reordered), "a change of the sew order");
        // Each make gives what a make from the start gives.
        let d = doc.design();
        let mut again = d.clone();
        let (id, spec) = (d.border_traces[0].id, d.border_traces[0].spec);
        again.update_border_trace(id, spec).unwrap();
        assert_eq!(again.objects().len(), d.objects().len());
        assert!(again.objects().iter().zip(d.objects()).all(|(a, b)| a.same_content(b)));
    }

    /// An appliqué that a trace cuts has its originals with it when all of
    /// the design moves (the audit of 2026-12-23).
    #[test]
    fn the_originals_of_a_cut_applique_move_with_it() {
        let (mut d, under, top, black) = design();
        let id = d.applique_from(&[under], &Default::default()).unwrap();
        let trace = d
            .add_border_trace(&[top], spec(2.0, 1.0, black, TraceOrder::FillThenBorder))
            .unwrap();
        assert!(d.object(id).is_none() || d.border_traces[0].cuts.iter().any(|c| c.original.id == id));
        let all: Vec<ObjectId> = d.objects().iter().map(|o| o.id).collect();
        d.transform_objects(&all, &Transform::translate(50.0, 0.0));
        assert!(d.remove_border_trace(trace));
        assert!(d.back_to_original(id));
        let bb = d.object(under).unwrap().control_bbox().unwrap();
        assert!((bb.min.x - 50.0).abs() < 1e-9, "{bb:?}");
    }

    /// The sew order that the user gives a trace stays: a border moved in
    /// the sew order stays there when the trace is made again; a piece
    /// moved over the traced object is not under it, so its object comes
    /// back whole there. A piece never takes the id of its original.
    #[test]
    fn a_trace_keeps_the_sew_order_of_the_user() {
        let mut d = Design::new("t");
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        let black = d.add_thread("Black", Rgb(0, 0, 0));
        let top = d.add_object(red, square(10.0, 10.0, 10.0));
        // The object under it has the largest id.
        let under = d.add_object(red, square(0.0, 0.0, 40.0));
        d.move_object(under, 0);
        let mut doc = crate::Document::new(d);
        doc.try_edit("Trace", |d| {
            d.add_border_trace(&[top], spec(2.0, 1.0, black, TraceOrder::FillThenBorder))
        })
        .unwrap();
        let t = doc.design().border_traces[0].clone();
        let pieces = t.cuts[0].pieces.clone();
        assert!(!pieces.contains(&under), "{pieces:?}");
        let border = t.border.unwrap();
        doc.edit("Order", |d| d.move_objects_to_start(&[border]));
        let reshape = |doc: &mut crate::Document, s: f64| {
            doc.edit("Reshape", |d| {
                if let Some(o) = d.object_mut(top) {
                    o.kind = square(10.0, 10.0, s);
                }
            });
        };
        reshape(&mut doc, 12.0);
        assert_eq!(doc.design().index_of(border), Some(0), "the border stays first");
        // The piece over the traced object: its object comes back whole.
        doc.edit("Order", |d| d.move_objects_to_end(&pieces));
        let d = doc.design();
        assert!(d.border_traces[0].cuts.is_empty());
        assert!((area(d, under) - 1600.0).abs() < 0.01);
        assert_eq!(d.index_of(under), Some(d.objects().len() - 1));
    }

    /// A delete of the traced objects ends the trace: the border goes and
    /// the cut objects come back.
    #[test]
    fn a_delete_of_the_traced_objects_ends_the_trace() {
        let (mut doc, under, top, border) = traced();
        doc.edit("Delete", |d| d.remove_object(top));
        let d = doc.design();
        assert!(d.border_traces.is_empty());
        assert!(d.object(border).is_none());
        assert!((area(d, under) - 1600.0).abs() < 0.01);
        assert_eq!(d.objects().len(), 1);
    }

    /// The audit of 2026-12-15: an object all under the cut has no piece.
    /// When the trace is made again, it goes back under the traced object
    /// and is cut again; it went to the end of the sew order, on top.
    #[test]
    fn an_object_all_under_the_cut_stays_under() {
        let (mut d, _, top, black) = design();
        let red = d.object(top).unwrap().thread;
        // A small square 1 mm out of the 10 mm square, in the cut (3.2 mm).
        let small = d.insert_object(1, red, square(21.0, 12.0, 1.5));
        let mut doc = crate::Document::new(d);
        doc.try_edit("Border Trace", |d| {
            d.add_border_trace(&[top], spec(4.0, 0.0, black, TraceOrder::FillThenBorder))
        })
        .unwrap();
        let cut = |doc: &crate::Document| {
            let d = doc.design();
            d.border_traces[0]
                .cuts
                .iter()
                .find(|c| c.original.id == small)
                .map(|c| c.pieces.clone())
        };
        assert_eq!(cut(&doc), Some(Vec::new()), "all under the cut");
        assert!(doc.design().object(small).is_none());
        for step in 0..2 {
            let s = 10.0 + f64::from(step);
            doc.edit("Reshape", |d| {
                if let Some(o) = d.object_mut(top) {
                    o.kind = square(10.0, 10.0, s + 0.5);
                }
            });
            assert_eq!(cut(&doc), Some(Vec::new()), "step {step}");
            assert!(doc.design().object(small).is_none(), "step {step}");
        }
        // With no trace, it comes back under the traced object.
        let id = doc.design().border_traces[0].id;
        doc.edit("Remove", |d| d.remove_border_trace(id));
        let d = doc.design();
        assert!(d.index_of(small).unwrap() < d.index_of(top).unwrap());
    }

    /// The audit of 2026-12-15: when a sketch makes other objects in the
    /// place of traced objects, the first trace takes them and another
    /// trace of the old objects ends (an object is in one trace at most).
    #[test]
    fn new_objects_of_a_sketch_go_to_one_trace() {
        let (mut d, _, top, black) = design();
        let red = d.object(top).unwrap().thread;
        let other = d.add_object(red, square(60.0, 0.0, 10.0));
        let new = d.add_object(red, square(80.0, 0.0, 10.0));
        let mut doc = crate::Document::new(d);
        for id in [top, other] {
            doc.try_edit("Trace", |d| {
                d.add_border_trace(&[id], spec(2.0, 0.0, black, TraceOrder::FillThenBorder))
            })
            .unwrap();
        }
        doc.edit("Sketch", |d| d.traced_objects_replaced(&[top, other], &[new]));
        let d = doc.design();
        assert_eq!(d.border_traces.len(), 1);
        assert_eq!(d.border_traces[0].objects, vec![new]);
    }

    /// The audit of 2026-12-15: a piece that the user deleted does not come
    /// back when the trace is made again, and a new object does not take
    /// its id.
    #[test]
    fn a_deleted_piece_stays_deleted() {
        let (mut doc, under, top, _) = traced();
        let piece = doc.design().border_traces[0].cuts[0].pieces[0];
        doc.edit("Delete", |d| d.remove_object(piece));
        doc.edit("Reshape", |d| {
            if let Some(o) = d.object_mut(top) {
                o.kind = square(8.0, 8.0, 14.0);
            }
        });
        let d = doc.design();
        assert!(d.object(piece).is_none() && d.object(under).is_none());
        assert_eq!(d.objects().len(), 2, "the square and its border");
        let new = doc.edit("Add", |d| {
            d.add_object(d.object(top).unwrap().thread, square(70.0, 0.0, 5.0))
        });
        assert_ne!(new, piece);
    }

    /// The audit of 2026-12-15: a deleted border leaves the gap of its
    /// trace; with no gap, the trace ends and the cut objects come back.
    #[test]
    fn a_deleted_border_leaves_the_gap_or_ends_the_trace() {
        let (d, under, top, black) = design();
        let mut doc = crate::Document::new(d);
        doc.try_edit("Border Trace", |d| {
            d.add_border_trace(&[top], spec(3.0, 2.0, black, TraceOrder::FillThenBorder))
        })
        .unwrap();
        let border = doc.design().border_traces[0].border.unwrap();
        doc.edit("Delete", |d| d.remove_object(border));
        let d = doc.design();
        assert_eq!(d.border_traces.len(), 1);
        let t = &d.border_traces[0];
        assert_eq!((t.spec.border_mm, t.spec.gap_mm, t.border), (0.0, 2.0, None));
        let want = 1600.0 - rounded_square(10.0, 2.0);
        assert!(
            (area(d, t.cuts[0].pieces[0]) - want).abs() < 0.5,
            "{}",
            area(d, t.cuts[0].pieces[0])
        );
        // No gap: the trace ends.
        let (mut doc, _, _, border) = traced();
        doc.edit("Delete", |d| d.remove_object(border));
        let d = doc.design();
        assert!(d.border_traces.is_empty());
        assert!((area(d, under) - 1600.0).abs() < 0.01);
    }

    /// An object made from a sketch or in linked shapes can be traced (the
    /// trace only reads it), but an object is in one trace at most.
    #[test]
    fn linked_objects_can_be_traced_once() {
        let mut d = Design::new("t");
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        let black = d.add_thread("Black", Rgb(0, 0, 0));
        let a = d.add_object(red, square(0.0, 0.0, 20.0));
        let b = d.add_object(red, square(10.0, 10.0, 20.0));
        let pieces = d
            .shape(
                &[a, b],
                crate::ShapeOp::Flatten,
                crate::ShapeOptions {
                    linked: true,
                    ..Default::default()
                },
            )
            .unwrap();
        let s = spec(2.0, 0.0, black, TraceOrder::FillThenBorder);
        let t = d.add_border_trace(&[pieces[1]], s).unwrap();
        assert!(d.link_of(pieces[1]).is_some(), "the piece stays in its linked shape");
        let border = d.border_traces[0].border.unwrap();
        assert_eq!(d.add_border_trace(&[pieces[1]], s), Err(ShapeError::AlreadyLinked));
        assert_eq!(d.add_border_trace(&[border], s), Err(ShapeError::AlreadyLinked));
        // A move of the piece makes its linked shape and its trace again.
        let x = d.object(border).unwrap().control_bbox().unwrap().min.x;
        d.transform_objects(&[pieces[1]], &Transform::translate(5.0, 0.0));
        let moved = d.object(border).unwrap().control_bbox().unwrap().min.x;
        assert!((moved - x - 5.0).abs() < 0.01, "{x} {moved}");
        assert!(d.remove_border_trace(t));
    }
}
