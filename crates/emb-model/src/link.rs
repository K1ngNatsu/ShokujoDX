//! Linked shapes (ADR 0026): cuts that stay up to date.
//!
//! Flatten, Divide and Remove overlaps can keep a link: a record with each
//! cut object as it was before the cut and the pieces that the cut made of
//! it (and, for Remove overlaps, the objects that cut). When a linked
//! object moves (move, scale, turn, mirror), its stored original moves
//! with it, and the cut is made again from the originals. Border traces
//! (`trace`) work the same way.
//!
//! The pieces keep their object ids when they are made again (if there
//! are as many), so a selection and a drag on the canvas go on with them.
//! A change of the stitch settings or the thread of the first piece goes
//! back to its original. A change of the shape of a piece by hand does
//! not stay: unlink first.
//!
//! The objects that cut (Remove overlaps, the lettering of Flatten) stay
//! as they are, and a change of their area makes the cut again after
//! each edit, as for the traced objects of a border trace
//! ([`Design::settle_links`], ADR 0234).

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use emb_geom::region::{self, Region};
use emb_geom::{BBox, Transform};
use serde::{Deserialize, Serialize};

use crate::shaping::{Part, ShapeError, area_of, clean, cut_area_of, rebuild, shrink};
use crate::trace::TraceCut;
use crate::{Design, DesignObject, ObjectId, ObjectKind, ShapeOp};

/// The command that a link makes again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkOp {
    Flatten,
    Divide,
    RemoveOverlaps,
}

impl LinkOp {
    pub fn name(self) -> &'static str {
        match self {
            LinkOp::Flatten => "Flatten",
            LinkOp::Divide => "Divide",
            LinkOp::RemoveOverlaps => "Remove overlaps",
        }
    }
}

/// A linked shaping result in a design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShapeLink {
    pub id: u32,
    pub op: LinkOp,
    #[serde(default)]
    pub overlap_mm: f64,
    /// The objects that cut and stay as they are (Remove overlaps; for
    /// Flatten, the lettering of the selection, ADR 0093).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cutters: Vec<ObjectId>,
    pub cuts: Vec<TraceCut>,
}

/// A record that reads objects of the design: a border trace or a
/// linked shape, by its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Record {
    Trace(u32),
    Shape(u32),
}

/// For each record, the key of the area of the objects that it reads when
/// it was made last (ADR 0234).
pub(crate) type Seen = BTreeMap<Record, u64>;

/// Hashes an area: the bits of its points, ring by ring.
pub(crate) fn hash_area(area: &[Region], h: &mut impl Hasher) {
    area.len().hash(h);
    for r in area {
        for ring in std::iter::once(&r.outer).chain(&r.holes) {
            ring.len().hash(h);
            for p in ring {
                p.x.to_bits().hash(h);
                p.y.to_bits().hash(h);
            }
        }
        r.holes.len().hash(h);
    }
}

/// The settings and the place of the fills that a cut made of each satin
/// column.
pub(crate) type FillsOfColumns = BTreeMap<ObjectId, Vec<(crate::FillParams, BBox)>>;

/// Gives `original` the settings that belong to a place in the design, and
/// that the user changed on its `pieces` after the cut: the stamps, the
/// center, the direction line and the rows of a blend. (The other settings of
/// a piece go to the original as a style does, without these.)
fn keep_places(original: &mut ObjectKind, pieces: &[&ObjectKind]) {
    let ObjectKind::Fill { params: own, .. } = original else {
        return;
    };
    let of = |k: &&ObjectKind| match k {
        ObjectKind::Fill { params, .. } => Some(params.clone()),
        _ => None,
    };
    let pieces: Vec<crate::FillParams> = pieces.iter().filter_map(of).collect();
    // The first piece that is not as the original was.
    let center = pieces
        .iter()
        .map(crate::FillParams::center)
        .find(|c| *c != own.center());
    if let Some(p) = pieces.iter().find(|p| p.direction != own.direction) {
        own.direction = p.direction.clone();
    }
    if let Some(p) = pieces.iter().find(|p| p.share != own.share) {
        own.share = p.share.clone();
    }
    if let Some(c) = center {
        own.set_center(c);
    }
    own.stamps = stamps_of(&own.stamps, &pieces);
}

/// The stamps of the `pieces` together. Each piece got all stamps `before`:
/// one that is not in a piece any more is gone.
fn stamps_of(before: &[crate::StampPlacement], pieces: &[crate::FillParams]) -> Vec<crate::StampPlacement> {
    let there = |s: &&crate::StampPlacement| pieces.iter().all(|p| p.stamps.contains(s));
    let mut all: Vec<_> = before.iter().filter(there).cloned().collect();
    for s in pieces.iter().flat_map(|p| &p.stamps) {
        if !before.contains(s) && !all.contains(s) {
            all.push(s.clone());
        }
    }
    all
}

/// The most times that [`Design::settle_links`] goes through the records:
/// a record made again can change the objects that a later record reads.
const SETTLE_PASSES: usize = 8;

impl ShapeLink {
    /// Returns `true` if object `id` is part of the link.
    pub fn has(&self, id: ObjectId) -> bool {
        self.cutters.contains(&id) || self.cuts.iter().any(|c| c.pieces.contains(&id))
    }
}

impl Design {
    /// The shape link that object `id` is part of.
    pub fn link_of(&self, id: ObjectId) -> Option<&ShapeLink> {
        self.shape_links.iter().find(|l| l.has(id))
    }

    /// Returns `true` if object `id` is in a shape link, a border trace or
    /// a sketch link (an object made from a sketch).
    pub fn is_linked(&self, id: ObjectId) -> bool {
        self.link_of(id).is_some() || self.trace_of(id).is_some() || self.sketch_link_of(id).is_some()
    }

    /// Removes the link `id`: the pieces stay as plain objects.
    pub fn unlink(&mut self, id: u32) -> bool {
        let n = self.shape_links.len();
        self.shape_links.retain(|l| l.id != id);
        self.drop_lost_origins();
        self.shape_links.len() != n
    }

    /// Removes the records of the appliqués that are not in the design and
    /// that no cut keeps.
    pub(crate) fn drop_lost_origins(&mut self) {
        if self.applique_origins.is_empty() {
            return;
        }
        let cuts = self.border_traces.iter().flat_map(|t| t.cuts.iter());
        let cuts = cuts.chain(self.shape_links.iter().flat_map(|l| l.cuts.iter()));
        let there: std::collections::BTreeSet<ObjectId> = (cuts.map(|c| c.original.id))
            .chain(self.objects.iter().map(|o| o.id))
            .collect();
        self.applique_origins.retain(|o| there.contains(&o.applique));
    }

    /// The ids that the records keep, so a new object never takes one of
    /// them (see `next_object_id`): the originals, and the pieces, borders,
    /// traced objects and objects that cut, also when the user deleted
    /// them. A new object with the id of a deleted piece was a piece of
    /// the record again (the audit of 2026-12-15).
    pub(crate) fn kept_ids(&self) -> impl Iterator<Item = ObjectId> + '_ {
        let traces = self.border_traces.iter().flat_map(|t| t.cuts.iter());
        let links = self.shape_links.iter().flat_map(|l| l.cuts.iter());
        let origins = self.applique_origins.iter();
        let origin_cuts = origins
            .clone()
            .flat_map(|o| o.traces.iter().flat_map(|t| t.cuts.iter()));
        let cuts = traces.chain(links).chain(origin_cuts);
        let pieces = cuts.clone().flat_map(|c| c.pieces.iter().copied());
        let traced = self
            .border_traces
            .iter()
            .flat_map(|t| t.objects.iter().copied().chain(t.border));
        let cutters = self.shape_links.iter().flat_map(|l| l.cutters.iter().copied());
        cuts.map(|c| c.original.id)
            .chain(origins.flat_map(|o| o.originals.iter().map(|x| x.id)))
            .chain(pieces)
            .chain(traced)
            .chain(cutters)
            // The objects of the other records: a new line with the id of
            // the deleted template marks became the marks.
            .chain(self.template_marks)
            .chain(self.buttonholes.iter().flat_map(|b| b.boxes.iter().copied()))
            .chain(
                self.applique_origins
                    .iter()
                    .flat_map(|o| o.before.iter().copied().chain([o.applique])),
            )
    }

    /// Puts the cut objects back in the place of their first piece, with
    /// the thread, stitch settings, functions, group, name and lock of that
    /// piece, and removes the pieces. Returns the old pieces of each original, by its id.
    ///
    /// A cut that left nothing (the object was all under the cut) has no
    /// piece: its object goes just before the object put back after it,
    /// else before `anchor` (the first traced object or the first object
    /// that cuts), so it stays under and is cut again. Before the audit of
    /// 2026-12-15 it went to the end of the sew order, on top of all. A
    /// cut whose pieces the user deleted (all of them) does not come back:
    /// it is given back as it is, and the record keeps it, so its ids stay
    /// kept (`kept_ids`) and it stays deleted at each make. The cuts are in
    /// sew order. Returns the originals put back with the ids of their
    /// pieces, and the cuts that stay deleted.
    pub(crate) fn restore_cuts(
        &mut self,
        cuts: Vec<TraceCut>,
        anchor: Option<ObjectId>,
    ) -> (BTreeMap<ObjectId, Vec<ObjectId>>, Vec<TraceCut>) {
        let mut old = BTreeMap::new();
        let mut deleted = Vec::new();
        let mut next = anchor;
        for cut in cuts.into_iter().rev() {
            if !cut.pieces.is_empty() && cut.pieces.iter().all(|id| self.object(*id).is_none()) {
                deleted.push(cut);
                continue;
            }
            let mut original = Arc::unwrap_or_clone(cut.original);
            let first = cut.pieces.iter().filter_map(|id| self.index_of(*id)).min();
            if let Some(piece) = cut.pieces.iter().find_map(|id| self.object(*id)) {
                let mut current = crate::CurrentProperties::default();
                if current.take_from(&piece.kind) {
                    current.apply_to(&mut original.kind);
                }
                let pieces = cut.pieces.iter().filter_map(|id| self.object(*id));
                let pieces: Vec<&ObjectKind> = pieces.map(|o| &o.kind).collect();
                keep_places(&mut original.kind, &pieces);
                original.thread = piece.thread;
                original.functions = piece.functions;
                // The functions at stitches of all its pieces.
                original.stitch_functions = (cut.pieces.iter())
                    .filter_map(|id| self.object(*id))
                    .flat_map(|o| o.stitch_functions.iter().cloned())
                    .collect();
                // Also what the user gave the piece: its group (a border
                // trace of the piece puts it in a group), name and lock.
                original.group = piece.group;
                original.name = piece.name.clone();
                original.locked = piece.locked;
            }
            for id in &cut.pieces {
                self.remove_object(*id);
            }
            // (An object that the pieces sew in has the original there, until
            // it has the new pieces.)
            self.replace_inserted(&cut.pieces, &[original.id]);
            if self.object(original.id).is_none() {
                let at = first
                    .or_else(|| next.and_then(|n| self.index_of(n)))
                    .unwrap_or(self.objects.len())
                    .min(self.objects.len());
                original.revision = crate::object::fresh_revision();
                next = Some(original.id);
                old.insert(original.id, cut.pieces);
                self.objects.insert(at, Arc::new(original));
            }
        }
        deleted.reverse();
        (old, deleted)
    }

    /// The settings of the fills that a cut made of satin columns, with the
    /// place of each fill, by the column: the column cannot keep them for the
    /// next cut. Each fill has the stamps of all of them.
    pub(crate) fn fills_of_columns(&self, cuts: &[TraceCut]) -> FillsOfColumns {
        let mut all = BTreeMap::new();
        for c in cuts {
            if !matches!(c.original.kind, ObjectKind::Satin { .. }) {
                continue;
            }
            let of = |id: &ObjectId| {
                let o = self.object(*id)?;
                match &o.kind {
                    ObjectKind::Fill { params, .. } => Some((params.clone(), o.control_bbox()?)),
                    _ => None,
                }
            };
            let (mut fills, boxes): (Vec<crate::FillParams>, Vec<BBox>) = c.pieces.iter().filter_map(of).unzip();
            let stamps = stamps_of(&[], &fills);
            for p in &mut fills {
                p.stamps = stamps.clone();
            }
            all.insert(c.original.id, fills.into_iter().zip(boxes).collect());
        }
        all
    }

    /// Gives each piece of `cuts` the settings of the piece of
    /// [`Design::fills_of_columns`] that was at its place.
    pub(crate) fn set_fills_of_columns(&mut self, cuts: &[TraceCut], fills: &FillsOfColumns) {
        for c in cuts {
            let Some(old) = fills.get(&c.original.id) else { continue };
            for id in &c.pieces {
                let Some(b) = self.object(*id).and_then(|o| o.control_bbox()) else {
                    continue;
                };
                // The most common area; with none, the nearest one.
                let over = |a: &BBox| {
                    let w = a.max.x.min(b.max.x) - a.min.x.max(b.min.x);
                    let h = a.max.y.min(b.max.y) - a.min.y.max(b.min.y);
                    if w > 0.0 && h > 0.0 {
                        w * h
                    } else {
                        -a.center().distance(b.center())
                    }
                };
                let best = old.iter().max_by(|x, y| over(&x.1).total_cmp(&over(&y.1)));
                if let (Some((p, _)), Some(ObjectKind::Fill { params, .. })) =
                    (best, self.object_mut(*id).map(|o| &mut o.kind))
                {
                    *params = p.clone();
                }
            }
        }
    }

    /// The object of `ids` that sews first.
    pub(crate) fn first_of(&self, ids: &[ObjectId]) -> Option<ObjectId> {
        ids.iter()
            .copied()
            .min_by_key(|id| self.index_of(*id).unwrap_or(usize::MAX))
    }

    /// Replaces object `original` with objects of `kinds` in its place.
    /// The new objects take the ids of `reuse` while there are some (and
    /// they are free), its thread, group, functions and name. Returns the
    /// new ids in sew order.
    pub(crate) fn replace_with_kinds(
        &mut self,
        original: &DesignObject,
        kinds: Vec<ObjectKind>,
        reuse: &[ObjectId],
    ) -> Vec<ObjectId> {
        let at = self.index_of(original.id).unwrap_or(self.objects.len());
        // A new id is past the id of the original, also when the original
        // had the largest id: a piece with the id of its original was taken
        // for the original when the record was made again.
        let floor = self.next_object_id().max(ObjectId(original.id.0 + 1));
        // An appliqué made from a selection keeps its record while it is
        // cut: it comes back with its id.
        let origins: Vec<_> = self
            .applique_origins
            .iter()
            .filter(|o| o.applique == original.id)
            .cloned()
            .collect();
        // (As they are now: an object in it can have new pieces already.)
        let functions = self.object(original.id).map(|o| o.stitch_functions.clone());
        let functions = functions.unwrap_or_else(|| original.stitch_functions.clone());
        self.remove_object(original.id);
        self.applique_origins.extend(origins);
        let free_ids: Vec<ObjectId> = reuse
            .iter()
            .copied()
            .filter(|id| *id != original.id && self.object(*id).is_none())
            .collect();
        let mut free = free_ids.into_iter();
        let mut new = Vec::new();
        let refs: Vec<&ObjectKind> = kinds.iter().collect();
        let shares = crate::function::share_functions(&functions, original.thread, &refs);
        let blends = crate::blend::blends_of_parts(original.blend, &refs);
        for (k, (kind, (thread, stitch_functions))) in kinds.into_iter().zip(shares).enumerate() {
            let id = free.next().unwrap_or_else(|| self.next_object_id().max(floor));
            let obj = DesignObject {
                id,
                revision: crate::object::fresh_revision(),
                kind,
                thread,
                stitch_functions,
                blend: blends[k],
                ..original.clone()
            };
            self.objects.insert((at + k).min(self.objects.len()), Arc::new(obj));
            new.push(id);
        }
        self.replace_inserted(&[original.id], &new);
        new
    }

    /// Makes a link of `op` on the objects `ids` (in sew order) and returns
    /// the new pieces. For Remove overlaps, `cutters` are the objects that
    /// cut and `ids` the objects under them.
    pub(crate) fn make_link(
        &mut self,
        op: LinkOp,
        ids: &[ObjectId],
        cutters: &[ObjectId],
        overlap_mm: f64,
    ) -> Result<Vec<ObjectId>, ShapeError> {
        if ids.iter().chain(cutters).any(|id| self.is_linked(*id)) {
            return Err(ShapeError::AlreadyLinked);
        }
        let originals: Vec<DesignObject> = ids.iter().filter_map(|id| self.object(*id).cloned()).collect();
        let link = ShapeLink {
            id: self.shape_links.iter().map(|l| l.id + 1).max().unwrap_or(1),
            op,
            overlap_mm,
            cutters: cutters.to_vec(),
            cuts: Vec::new(),
        };
        let mut link = link;
        let cuts = self.cut_link(&link, originals, &BTreeMap::new())?;
        if cuts.iter().all(|c| c.pieces.is_empty()) {
            return Err(ShapeError::NothingLeft);
        }
        let new: Vec<ObjectId> = cuts.iter().flat_map(|c| c.pieces.iter().copied()).collect();
        link.cuts = cuts;
        let key = self.link_key(&link);
        self.links_seen.insert(Record::Shape(link.id), key);
        self.shape_links.push(link);
        Ok(new)
    }

    /// Cuts the originals (which are in the design) for `link`, and puts
    /// the pieces in their place. A cut can leave nothing of all of them:
    /// a new link refuses it (`make_link`), and a link made again keeps
    /// its originals for when the objects that cut move away (the audit of
    /// 2026-12-15: the link ended and the objects were lost).
    fn cut_link(
        &mut self,
        link: &ShapeLink,
        mut originals: Vec<DesignObject>,
        reuse: &BTreeMap<ObjectId, Vec<ObjectId>>,
    ) -> Result<Vec<TraceCut>, ShapeError> {
        originals.sort_by_key(|o| self.index_of(o.id));
        let parts: Vec<Part> = originals
            .iter()
            .filter_map(|o| {
                area_of(&o.kind).map(|area| Part {
                    id: o.id,
                    kind: o.kind.clone(),
                    area,
                })
            })
            .collect();
        let cutters: Vec<(usize, Vec<Region>)> = link
            .cutters
            .iter()
            .filter_map(|id| Some((self.index_of(*id)?, cut_area_of(&self.object(*id)?.kind)?)))
            .collect();
        // The cutters in front of part `i`, made smaller by the overlap.
        // Most parts have the same cutters in front: one union for them.
        let fronts: std::cell::RefCell<BTreeMap<Vec<usize>, Vec<Region>>> = Default::default();
        let front = |i: usize| -> Vec<Region> {
            let at = self.index_of(parts[i].id).unwrap_or(0);
            let which: Vec<usize> = (0..cutters.len()).filter(|&k| cutters[k].0 > at).collect();
            (fronts.borrow_mut().entry(which))
                .or_insert_with_key(|which| {
                    let all = which
                        .iter()
                        .fold(Vec::new(), |acc, &k| region::union(&acc, &cutters[k].1));
                    shrink(&all, link.overlap_mm)
                })
                .clone()
        };
        let results: Vec<(usize, Vec<Region>)> = match link.op {
            LinkOp::Flatten => crate::shaping::op_results(&parts, ShapeOp::Flatten, link.overlap_mm)
                .into_iter()
                .map(|(i, r)| (i, region::difference(&r, &front(i))))
                .collect(),
            LinkOp::Divide => crate::shaping::op_results(&parts, ShapeOp::Divide, link.overlap_mm),
            LinkOp::RemoveOverlaps => (0..parts.len())
                .map(|i| (i, region::difference(&parts[i].area, &front(i))))
                .collect(),
        };
        let mut by_owner: Vec<Vec<Region>> = vec![Vec::new(); parts.len()];
        for (o, r) in results {
            by_owner[o].extend(clean(r));
        }
        let fill = self.current.fill.clone();
        let mut cuts = Vec::new();
        for (p, regions) in parts.iter().zip(by_owner) {
            let Some(original) = originals.iter().find(|o| o.id == p.id).cloned() else {
                continue;
            };
            // Divide makes an object of each piece; the other commands keep
            // each object one object.
            let kinds: Vec<ObjectKind> = match link.op {
                LinkOp::Divide => regions
                    .iter()
                    .flat_map(|r| rebuild(&p.kind, std::slice::from_ref(r), &fill))
                    .collect(),
                _ => rebuild(&p.kind, &regions, &fill),
            };
            let empty = Vec::new();
            let pieces = self.replace_with_kinds(&original, kinds, reuse.get(&original.id).unwrap_or(&empty));
            cuts.push(TraceCut {
                original: Arc::new(original),
                pieces,
            });
        }
        Ok(cuts)
    }

    /// Makes the cut of link `id` again from its originals.
    pub fn refresh_link(&mut self, id: u32) {
        let Some(i) = self.shape_links.iter().position(|l| l.id == id) else {
            return;
        };
        // The old record stays in the list while the new one is made, so
        // its ids stay kept (see `update_border_trace`).
        let mut link = self.shape_links[i].clone();
        let anchor = self.first_of(&link.cutters);
        let fills = self.fills_of_columns(&link.cuts);
        let (reuse, deleted) = self.restore_cuts(std::mem::take(&mut link.cuts), anchor);
        let originals: Vec<DesignObject> = reuse.keys().filter_map(|id| self.object(*id).cloned()).collect();
        if let Ok(cuts) = self.cut_link(&link, originals, &reuse) {
            link.cuts = cuts;
            self.set_fills_of_columns(&link.cuts, &fills);
            link.cuts.extend(deleted);
            let key = self.link_key(&link);
            self.links_seen.insert(Record::Shape(link.id), key);
            self.shape_links[i] = link;
        } else {
            self.shape_links.remove(i);
        }
    }

    /// Changes the kind of linked object `id` with `convert` and keeps its
    /// id (vector to fill, fill to vector and so on): the stored original
    /// that it was cut from changes the same way, and the link is made
    /// again, so it stays live. `thread` is its new thread. Fails (with no
    /// change) for the border of a trace, or if `convert` does not give one
    /// object for the object and for its original. An object made from a
    /// sketch keeps its link, which makes the new kind after a change of
    /// the sketch (`LinkSource::converted`).
    pub fn convert_linked(
        &mut self,
        id: ObjectId,
        thread: Option<crate::ThreadId>,
        convert: &dyn Fn(&ObjectKind) -> Option<ObjectKind>,
    ) -> Result<(), ShapeError> {
        if self.border_traces.iter().any(|t| t.border == Some(id)) {
            return Err(ShapeError::AlreadyLinked);
        }
        let kind = self
            .object(id)
            .and_then(|o| convert(&o.kind))
            .ok_or(ShapeError::AlreadyLinked)?;
        // An object made from a sketch: the link makes the new kind.
        let sketch_source = match self.sketch_link_of(id) {
            Some(l) => Some((l.id, l.source.converted(&kind).ok_or(ShapeError::AlreadyLinked)?)),
            None => None,
        };
        if let Some((link, source)) = sketch_source
            && let Some(l) = self.sketch_links.iter_mut().find(|l| l.id == link)
        {
            l.source = source;
        }
        // The originals of the cuts that this object is a piece of.
        let mut links = self.shape_links.clone();
        let mut traces = self.border_traces.clone();
        let cuts = links
            .iter_mut()
            .flat_map(|l| l.cuts.iter_mut())
            .chain(traces.iter_mut().flat_map(|t| t.cuts.iter_mut()))
            .filter(|c| c.pieces.contains(&id));
        for c in cuts {
            let original = Arc::make_mut(&mut c.original);
            original.kind = convert(&original.kind).ok_or(ShapeError::AlreadyLinked)?;
            if let Some(t) = thread {
                original.thread = t;
            }
        }
        self.shape_links = links;
        self.border_traces = traces;
        if let Some(o) = self.object_mut(id) {
            o.kind = kind;
            if let Some(t) = thread {
                o.thread = t;
            }
        }
        // Make the cuts again with the new kind.
        let link_ids: Vec<u32> = self.shape_links.iter().filter(|l| l.has(id)).map(|l| l.id).collect();
        let trace_ids: Vec<(u32, crate::TraceSpec)> = self
            .border_traces
            .iter()
            .filter(|t| t.has(id))
            .map(|t| (t.id, t.spec))
            .collect();
        for l in link_ids {
            self.refresh_link(l);
        }
        for (t, spec) in trace_ids {
            let _ = self.update_border_trace(t, spec);
        }
        Ok(())
    }

    /// After objects `ids` moved by `delta`: the stored originals of moved
    /// pieces and of moved appliqué made from a selection move too, and
    /// each link and border trace with a moved object is made again.
    pub fn linked_objects_moved(&mut self, ids: &[ObjectId], delta: &Transform) {
        // An appliqué that a trace or a link cuts is in the design by its
        // pieces only: it moves with them (the audit of 2026-12-23).
        let mut whole: std::collections::BTreeSet<ObjectId> = ids.iter().copied().collect();
        let traces = self.border_traces.iter().map(|t| &t.cuts);
        let cuts: Vec<&TraceCut> = traces
            .chain(self.shape_links.iter().map(|l| &l.cuts))
            .flatten()
            .collect();
        while let Some(c) = cuts
            .iter()
            .find(|c| !whole.contains(&c.original.id) && c.pieces.iter().any(|p| whole.contains(p)))
        {
            whole.insert(c.original.id);
        }
        for o in &mut self.applique_origins {
            if whole.contains(&o.applique) {
                for x in &mut o.originals {
                    Arc::make_mut(x).transform(delta);
                }
            }
        }
        if !self.sketch_links.is_empty() {
            self.sketch_objects_moved(ids, delta);
        }
        if self.shape_links.is_empty() && self.border_traces.is_empty() {
            return;
        }
        // (The other pieces of the original follow it: the places in their
        // settings go back to it.)
        let mut follow: Vec<ObjectId> = Vec::new();
        let mut moved = |cuts: &mut Vec<TraceCut>| {
            for c in cuts.iter_mut() {
                if c.pieces.iter().any(|p| ids.contains(p)) {
                    Arc::make_mut(&mut c.original).transform(delta);
                    follow.extend(c.pieces.iter().filter(|p| !ids.contains(p)));
                }
            }
        };
        let mut links = Vec::new();
        for l in &mut self.shape_links {
            if ids.iter().any(|id| l.has(*id)) {
                moved(&mut l.cuts);
                links.push(l.id);
            }
        }
        let mut traces = Vec::new();
        for t in &mut self.border_traces {
            if ids.iter().any(|id| t.has(*id)) {
                moved(&mut t.cuts);
                traces.push((t.id, t.spec));
            }
        }
        for id in follow {
            if let Some(o) = self.object_mut(id) {
                o.transform(delta);
            }
        }
        for id in links {
            self.refresh_link(id);
        }
        for (id, spec) in traces {
            let _ = self.update_border_trace(id, spec);
        }
    }

    /// Makes each border trace and linked shape again whose objects that it
    /// reads (the traced objects, the objects that cut) have another area
    /// than when it was made last: after a change of a sketch, a node edit,
    /// a conversion or a delete (ADR 0234). `before` is the design before
    /// the edit; `Document` calls this after each edit. A move made the
    /// record again already, so the area is the same and nothing more is
    /// done. A trace whose traced objects are all gone ends: its border
    /// goes and the cut objects come back. A border that the edit deleted
    /// leaves the gap of its trace, or ends a trace with no gap.
    pub fn settle_links(&mut self, before: &Design) {
        if self.border_traces.is_empty() && self.shape_links.is_empty() {
            self.links_seen.clear();
            return;
        }
        let no_border: Vec<(u32, crate::TraceSpec)> = self
            .border_traces
            .iter()
            .filter(|t| {
                t.border
                    .is_some_and(|b| self.object(b).is_none() && before.object(b).is_some())
            })
            .map(|t| (t.id, t.spec))
            .collect();
        let no_objects: Vec<u32> = self
            .border_traces
            .iter()
            .filter(|t| t.objects.is_empty())
            .map(|t| t.id)
            .collect();
        for id in no_objects {
            self.remove_border_trace(id);
        }
        for (id, spec) in no_border {
            if spec.gap_mm > 0.0 {
                let spec = crate::TraceSpec { border_mm: 0.0, ..spec };
                let _ = self.update_border_trace(id, spec);
            } else {
                self.remove_border_trace(id);
            }
        }
        // What each record read when its area was compared last (`watch`),
        // and the records made again in this settle.
        let mut checked: BTreeMap<Record, Option<u64>> = BTreeMap::new();
        let mut remade: BTreeSet<Record> = BTreeSet::new();
        for _ in 0..SETTLE_PASSES {
            let mut again = false;
            for r in self.records() {
                if remade.contains(&r) {
                    continue;
                }
                let Some(sources) = self.record_sources(r) else {
                    continue;
                };
                let now = self.watch(r);
                let last = match checked.get(&r) {
                    Some(v) => *v,
                    None => before.watch(r),
                };
                if now == last {
                    continue;
                }
                checked.insert(r, now);
                let Some(key) = self.record_key(r) else {
                    continue;
                };
                // A design from a file has no keys yet: the area of before.
                let seen = self.links_seen.get(&r).copied().or_else(|| before.record_key(r));
                if seen == Some(key) {
                    self.links_seen.insert(r, key);
                    continue;
                }
                self.remake(r, &sources);
                remade.insert(r);
                again = true;
            }
            if !again {
                break;
            }
        }
        let live: BTreeSet<Record> = self.records().into_iter().collect();
        self.links_seen.retain(|r, _| live.contains(r));
    }

    /// The records that read objects: each linked shape with objects that
    /// cut, then each border trace. The linked shapes first: a trace can
    /// read their pieces, and a trace changes no object that a linked shape
    /// reads (it does not cut linked objects).
    fn records(&self) -> Vec<Record> {
        let traces = self.border_traces.iter().map(|t| Record::Trace(t.id));
        let shapes = self
            .shape_links
            .iter()
            .filter(|l| !l.cutters.is_empty())
            .map(|l| Record::Shape(l.id));
        shapes.chain(traces).collect()
    }

    /// The objects that record `r` reads: the traced objects of a trace,
    /// the objects that cut in a linked shape. `None` if the design does
    /// not have the record.
    fn record_sources(&self, r: Record) -> Option<Vec<ObjectId>> {
        match r {
            Record::Trace(id) => self
                .border_traces
                .iter()
                .find(|t| t.id == id)
                .map(|t| t.objects.clone()),
            Record::Shape(id) => self.shape_links.iter().find(|l| l.id == id).map(|l| l.cutters.clone()),
        }
    }

    /// The key of the area of the objects that record `r` reads now (see
    /// `trace_key` and `link_key`).
    fn record_key(&self, r: Record) -> Option<u64> {
        match r {
            Record::Trace(id) => self
                .border_traces
                .iter()
                .find(|t| t.id == id)
                .map(|t| self.trace_key(t)),
            Record::Shape(id) => self.shape_links.iter().find(|l| l.id == id).map(|l| self.link_key(l)),
        }
    }

    /// Adds the records of copied objects (`copies`): their objects are made
    /// already, so nothing is made again.
    pub(crate) fn add_copied_links(&mut self, traces: Vec<crate::BorderTrace>, links: Vec<ShapeLink>) {
        let records: Vec<Record> = (traces.iter().map(|t| Record::Trace(t.id)))
            .chain(links.iter().map(|l| Record::Shape(l.id)))
            .collect();
        self.border_traces.extend(traces);
        self.shape_links.extend(links);
        for r in records {
            if let Some(key) = self.record_key(r) {
                self.links_seen.insert(r, key);
            }
        }
    }

    /// The order of the cuts of `link` and its objects that cut: for each
    /// cut that has pieces, its original, and if each object that cut
    /// sews after it. An object cuts only the objects that sew before it,
    /// and Flatten keeps the object on top, so a change of this order
    /// makes the link again (the audit of 2026-12-15).
    fn link_order(&self, link: &ShapeLink, h: &mut impl Hasher) {
        let at: BTreeMap<ObjectId, usize> = self.objects.iter().enumerate().map(|(i, o)| (o.id, i)).collect();
        let mut cuts: Vec<(usize, ObjectId)> = link
            .cuts
            .iter()
            .filter_map(|c| Some((c.pieces.iter().filter_map(|p| at.get(p)).min().copied()?, c.original.id)))
            .collect();
        cuts.sort_unstable();
        for (i, original) in cuts {
            original.hash(h);
            for c in &link.cutters {
                at.get(c).map(|k| *k > i).hash(h);
            }
        }
    }

    /// The key of linked shape `link`: the areas of its objects that cut
    /// and the order of its cuts and its objects that cut.
    pub(crate) fn link_key(&self, link: &ShapeLink) -> u64 {
        let mut h = std::hash::DefaultHasher::new();
        self.sources_key(&link.cutters).hash(&mut h);
        self.link_order(link, &mut h);
        h.finish()
    }

    /// What record `r` reads, by ids and revisions (no areas): the traced
    /// objects of a trace and the objects that it can cut; the objects
    /// that cut in a linked shape and the order of its cuts. While it stays
    /// the same, the key (which needs the areas) is not made again.
    fn watch(&self, r: Record) -> Option<u64> {
        let mut h = std::hash::DefaultHasher::new();
        let objects = |ids: &mut dyn Iterator<Item = ObjectId>, h: &mut std::hash::DefaultHasher| {
            for id in ids {
                id.hash(h);
                self.object(id).map(|o| o.revision).hash(h);
            }
        };
        match r {
            Record::Trace(id) => {
                let t = self.border_traces.iter().find(|t| t.id == id)?;
                objects(&mut t.objects.iter().copied(), &mut h);
                for o in self.trace_candidates(t) {
                    (o.id, o.revision).hash(&mut h);
                }
                self.trace_order(t, &mut h);
            }
            Record::Shape(id) => {
                let l = self.shape_links.iter().find(|l| l.id == id)?;
                objects(&mut l.cutters.iter().copied(), &mut h);
                self.link_order(l, &mut h);
            }
        }
        Some(h.finish())
    }

    /// The key of the areas of objects `ids` (the traced objects, the
    /// objects that cut), each apart: no union of the areas.
    pub(crate) fn sources_key(&self, ids: &[ObjectId]) -> u64 {
        let mut h = std::hash::DefaultHasher::new();
        for id in ids {
            id.hash(&mut h);
            match self.object(*id).and_then(|o| cut_area_of(&o.kind)) {
                Some(a) => hash_area(&a, &mut h),
                None => u64::MAX.hash(&mut h),
            }
        }
        h.finish()
    }

    /// Makes record `r` again from its objects `sources`.
    fn remake(&mut self, r: Record, sources: &[ObjectId]) {
        match r {
            Record::Trace(id) => {
                if sources.iter().all(|o| self.object(*o).is_none()) {
                    self.remove_border_trace(id);
                } else if let Some(spec) = self.border_traces.iter().find(|t| t.id == id).map(|t| t.spec) {
                    let _ = self.update_border_trace(id, spec);
                }
            }
            Record::Shape(id) => self.refresh_link(id),
        }
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path, Point};

    use super::*;
    use crate::{FillParams, Rgb, ShapeOptions};

    fn square(x: f64, y: f64, s: f64) -> ObjectKind {
        ObjectKind::Fill {
            outer: Path::rect(BBox::new(Point::new(x, y), Point::new(x + s, y + s))),
            holes: Vec::new(),
            params: FillParams::default(),
        }
    }

    fn area(d: &Design, ids: &[ObjectId]) -> f64 {
        ids.iter()
            .filter_map(|id| d.object(*id))
            .filter_map(|o| area_of(&o.kind))
            .flatten()
            .map(|r| r.area())
            .sum()
    }

    fn linked() -> ShapeOptions {
        ShapeOptions {
            linked: true,
            ..ShapeOptions::default()
        }
    }

    #[test]
    fn flatten_link_cuts_again_when_the_front_moves() {
        let mut d = Design::new("l");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let back = d.add_object(t, square(0.0, 0.0, 20.0));
        let front = d.add_object(t, square(10.0, 10.0, 20.0));
        let new = d.shape(&[back, front], ShapeOp::Flatten, linked()).unwrap();
        assert_eq!(new.len(), 2);
        assert_eq!(d.shape_links.len(), 1);
        let (back_piece, front_piece) = (new[0], new[1]);
        assert!((area(&d, &[back_piece]) - 300.0).abs() < 0.01);
        // The front moves away: the back is whole again, with the same id.
        let t = Transform::translate(50.0, 0.0);
        d.transform_objects(&[front_piece], &t);
        assert!(
            (area(&d, &[back_piece]) - 400.0).abs() < 0.01,
            "{}",
            area(&d, &[back_piece])
        );
        // And back: cut again.
        d.transform_objects(&[front_piece], &t.inverse().unwrap());
        assert!((area(&d, &[back_piece]) - 300.0).abs() < 0.01);
        assert_eq!(d.objects().len(), 2);
        // Unlink: plain objects that stay as they are.
        let id = d.shape_links[0].id;
        assert!(d.unlink(id));
        d.transform_objects(&[front_piece], &t);
        assert!((area(&d, &[back_piece]) - 300.0).abs() < 0.01);
    }

    #[test]
    fn remove_overlaps_link_follows_the_cutter_and_the_piece() {
        let mut d = Design::new("r");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let under = d.add_object(t, square(0.0, 0.0, 20.0));
        let top = d.add_object(t, square(15.0, 15.0, 10.0));
        let new = d.remove_overlaps(&[top], 0.0, true).unwrap();
        assert!((area(&d, &new) - 375.0).abs() < 0.01);
        assert!(d.is_linked(top) && d.is_linked(new[0]));
        // Moving the piece moves its original: it is cut where it is now.
        d.transform_objects(&new, &Transform::translate(-10.0, -10.0));
        assert!((area(&d, &new) - 400.0).abs() < 0.01, "{}", area(&d, &new));
        assert!(d.object(under).is_none(), "the original is kept in the record only");
        // A copy of the design saves and loads the link.
        let back = crate::project::from_str(&crate::project::to_string(&d)).unwrap();
        assert!(back.same_content(&d));
        // A new object never takes the id of a kept original.
        let n = d.add_object(t, square(100.0, 100.0, 5.0));
        assert_ne!(n, under);
    }

    /// ADR 0234: a change of the area of an object that cuts that is not a
    /// move (a node edit) cuts again after the edit; a change of its
    /// settings does not.
    #[test]
    fn remove_overlaps_follows_a_change_of_the_shape_of_the_cutter() {
        let mut d = Design::new("r");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        d.add_object(t, square(0.0, 0.0, 20.0));
        let top = d.add_object(t, square(15.0, 15.0, 10.0));
        let new = d.remove_overlaps(&[top], 0.0, true).unwrap();
        let mut doc = crate::Document::new(d);
        doc.edit("Reshape", |d| {
            if let Some(o) = d.object_mut(top) {
                o.kind = square(10.0, 10.0, 10.0);
            }
        });
        assert!(
            (area(doc.design(), &new) - 300.0).abs() < 0.01,
            "{}",
            area(doc.design(), &new)
        );
        let revision = doc.design().object(new[0]).unwrap().revision;
        doc.edit("Spacing", |d| {
            if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(top).map(|o| &mut o.kind) {
                params.spacing_mm = 0.3;
            }
        });
        assert_eq!(doc.design().object(new[0]).unwrap().revision, revision);
        // A delete of the object that cuts gives back the whole object.
        doc.edit("Delete", |d| d.remove_object(top));
        assert!(
            (area(doc.design(), &new) - 400.0).abs() < 0.01,
            "{}",
            area(doc.design(), &new)
        );
    }

    /// The audit of 2026-12-15: a piece keeps the group, name and lock that
    /// the user gave it when the cut is made again.
    #[test]
    fn a_piece_keeps_its_group_name_and_lock() {
        let mut d = Design::new("r");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        d.add_object(t, square(0.0, 0.0, 20.0));
        let top = d.add_object(t, square(15.0, 15.0, 10.0));
        let piece = d.remove_overlaps(&[top], 0.0, true).unwrap()[0];
        let group = d.new_group_id();
        {
            let o = d.object_mut(piece).unwrap();
            o.group = Some(group);
            o.name = Some("Back".into());
            o.locked = true;
        }
        d.transform_objects(&[top], &Transform::translate(-10.0, -10.0));
        let o = d.object(piece).unwrap();
        assert_eq!(
            (o.group, o.name.as_deref(), o.locked),
            (Some(group), Some("Back"), true)
        );
        assert!((area(&d, &[piece]) - 300.0).abs() < 0.01, "cut again");
    }

    /// The audit of 2026-12-15: a new object does not take the id of a
    /// piece that the user deleted while its record still has it (the
    /// record took the new object for its piece and replaced it).
    #[test]
    fn a_new_object_does_not_take_the_id_of_a_deleted_piece() {
        let mut d = Design::new("r");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        d.add_object(t, square(0.0, 0.0, 20.0));
        let top = d.add_object(t, square(15.0, 15.0, 10.0));
        let piece = d.remove_overlaps(&[top], 0.0, true).unwrap()[0];
        assert!(
            d.objects().iter().all(|o| o.id <= piece),
            "the piece has the largest id"
        );
        let mut doc = crate::Document::new(d);
        doc.edit("Delete", |d| d.remove_object(piece));
        let new = doc.edit("Add", |d| d.add_object(t, square(50.0, 0.0, 5.0)));
        assert_ne!(new, piece);
        // A move of the object that cuts: the deleted piece stays deleted,
        // and the new object stays as it is.
        doc.edit("Move", |d| d.transform_objects(&[top], &Transform::translate(1.0, 0.0)));
        let d = doc.design();
        assert!(d.object(piece).is_none());
        assert!((area(d, &[new]) - 25.0).abs() < 0.01);
    }

    /// An object cuts only the objects that sew before it: when it goes
    /// before its piece in the sew order, the object under it comes back
    /// whole, and when it goes back on top, it is cut again.
    #[test]
    fn a_linked_shape_follows_the_sew_order() {
        let mut d = Design::new("r");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        d.add_object(t, square(0.0, 0.0, 20.0));
        let top = d.add_object(t, square(15.0, 15.0, 10.0));
        d.remove_overlaps(&[top], 0.0, true).unwrap();
        let mut doc = crate::Document::new(d);
        let under_area = |doc: &crate::Document| {
            let d = doc.design();
            let ids: Vec<ObjectId> = d.shape_links[0].cuts.iter().flat_map(|c| c.pieces.clone()).collect();
            area(d, &ids)
        };
        assert!((under_area(&doc) - 375.0).abs() < 0.01);
        doc.edit("Order", |d| d.move_objects_to_start(&[top]));
        assert!((under_area(&doc) - 400.0).abs() < 0.01, "{}", under_area(&doc));
        doc.edit("Order", |d| d.move_objects_to_end(&[top]));
        assert!((under_area(&doc) - 375.0).abs() < 0.01, "{}", under_area(&doc));
    }

    /// The audit of 2026-12-15: an object that cuts all of the objects
    /// under it keeps the link, and they come back when it gets smaller
    /// (the link ended and the objects were lost).
    #[test]
    fn a_link_that_cuts_all_stays_and_gives_the_objects_back() {
        let mut d = Design::new("r");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let under = d.add_object(t, square(0.0, 0.0, 20.0));
        let top = d.add_object(t, square(15.0, 15.0, 10.0));
        d.remove_overlaps(&[top], 0.0, true).unwrap();
        let mut doc = crate::Document::new(d);
        let reshape = |doc: &mut crate::Document, s: f64| {
            doc.edit("Reshape", |d| {
                if let Some(o) = d.object_mut(top) {
                    o.kind = square(-5.0, -5.0, s);
                }
            });
        };
        reshape(&mut doc, 30.0);
        assert_eq!(doc.design().shape_links.len(), 1, "the link stays");
        assert_eq!(doc.design().objects().len(), 1, "all under the object that cuts");
        reshape(&mut doc, 15.0);
        let d = doc.design();
        let pieces: Vec<ObjectId> = d.shape_links[0].cuts.iter().flat_map(|c| c.pieces.clone()).collect();
        assert_eq!(d.shape_links[0].cuts[0].original.id, under);
        assert!((area(d, &pieces) - 300.0).abs() < 0.01, "{}", area(d, &pieces));
    }

    /// The audit of 2026-12-15: a trace round an object that cuts and the
    /// piece under it. A change of the object that cuts makes the linked
    /// shape again first, then the trace, from the new piece.
    #[test]
    fn a_trace_of_a_linked_shape_follows_its_new_piece() {
        let mut d = Design::new("r");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let black = d.add_thread("Black", Rgb(0, 0, 0));
        d.add_object(t, square(0.0, 0.0, 20.0));
        let top = d.add_object(t, square(15.0, 15.0, 10.0));
        let piece = d.remove_overlaps(&[top], 0.0, true).unwrap()[0];
        let spec = crate::TraceSpec {
            border_mm: 2.0,
            gap_mm: 0.0,
            stitch: Default::default(),
            thread: black,
            order: Default::default(),
            place: Default::default(),
        };
        let mut doc = crate::Document::new(d);
        doc.try_edit("Trace", |d| d.add_border_trace(&[top, piece], spec))
            .unwrap();
        doc.edit("Reshape", |d| {
            if let Some(o) = d.object_mut(top) {
                o.kind = square(12.0, 12.0, 6.0);
            }
        });
        let d = doc.design();
        let mut again = d.clone();
        let (id, spec) = (d.border_traces[0].id, d.border_traces[0].spec);
        again.update_border_trace(id, spec).unwrap();
        let same = |a: &Design, b: &Design| {
            a.objects().len() == b.objects().len()
                && a.objects().iter().zip(b.objects()).all(|(x, y)| x.same_content(y))
        };
        assert!(same(&again, d), "the trace is made from the new piece");
    }

    #[test]
    fn a_conversion_keeps_the_link() {
        use crate::vector::{from_vector, to_vector};
        use crate::{ConvertTo, CurrentProperties, VectorStyle};
        let mut d = Design::new("c");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let vector = |x: f64| ObjectKind::Vector {
            path: Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 20.0, 20.0))),
            style: VectorStyle::filled(Rgb(200, 0, 0)),
        };
        let back = d.add_object(t, vector(0.0));
        let front = d.add_object(t, vector(10.0));
        let new = d.shape(&[back, front], ShapeOp::Flatten, linked()).unwrap();
        let to_fill = |k: &ObjectKind| match k {
            ObjectKind::Vector { path, .. } => {
                let mut v = from_vector(path, ConvertTo::Fill, &CurrentProperties::default(), 3.0);
                (v.len() == 1).then(|| v.remove(0))
            }
            _ => None,
        };
        for id in &new {
            d.convert_linked(*id, None, &to_fill).unwrap();
        }
        assert!(
            new.iter()
                .all(|id| matches!(d.object(*id).unwrap().kind, ObjectKind::Fill { .. }))
        );
        assert_eq!(d.shape_links.len(), 1, "still linked");
        // A move still cuts again, as fills.
        d.transform_objects(&[new[1]], &Transform::translate(50.0, 0.0));
        assert!((area(&d, &[new[0]]) - 400.0).abs() < 0.01);
        assert!(matches!(d.object(new[0]).unwrap().kind, ObjectKind::Fill { .. }));
        // And back to vectors.
        let to_vec = |k: &ObjectKind| to_vector(k, Rgb(200, 0, 0));
        d.convert_linked(new[0], None, &to_vec).unwrap();
        assert!(matches!(d.object(new[0]).unwrap().kind, ObjectKind::Vector { .. }));
        // A conversion that is not one object for one fails, with no change.
        let before = d.clone();
        assert_eq!(
            d.convert_linked(new[1], None, &|_| None),
            Err(ShapeError::AlreadyLinked)
        );
        assert!(d.same_content(&before));
    }

    #[test]
    fn linked_objects_cannot_be_linked_again() {
        let mut d = Design::new("x");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let a = d.add_object(t, square(0.0, 0.0, 20.0));
        let b = d.add_object(t, square(10.0, 10.0, 20.0));
        let new = d.shape(&[a, b], ShapeOp::Divide, linked()).unwrap();
        assert_eq!(new.len(), 3);
        assert_eq!(
            d.shape(&new, ShapeOp::Flatten, linked()),
            Err(ShapeError::AlreadyLinked)
        );
    }
}
