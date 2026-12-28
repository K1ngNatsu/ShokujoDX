//! Copies of objects in their own design (P30 Milestone 3, ADR 0313): the
//! base of Duplicate, of the copy with a drag, of Copy Again and of the
//! arrangements.
//!
//! A copy has all that its object has: the functions at a stitch, the
//! objects that sew inside it (when they are copied too, see
//! [`Design::with_inserted`]), the thread, a group of its own, and the link
//! of a border trace or of linked shapes when all of its objects are copied.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use emb_geom::Transform;

use crate::object::fresh_revision;
use crate::{Design, DesignObject, ObjectId};

impl Design {
    /// The objects `ids` and all that sews inside them, in sew order.
    pub fn with_inserted(&self, ids: &[ObjectId]) -> Vec<ObjectId> {
        let mut set: HashSet<ObjectId> = ids.iter().copied().collect();
        let inside = self.inserted();
        // An object can sew in one that sews in another one.
        loop {
            let more: Vec<ObjectId> = inside
                .iter()
                .filter(|(id, i)| !set.contains(id) && set.contains(&i.host))
                .map(|(id, _)| *id)
                .collect();
            if more.is_empty() {
                break;
            }
            set.extend(more);
        }
        self.objects
            .iter()
            .map(|o| o.id)
            .filter(|id| set.contains(id))
            .collect()
    }

    /// Copies the objects `ids` one time for each transform, to the end of
    /// the sew order. Returns the new objects of each copy, in the sew order
    /// of `ids` in the design.
    pub fn copies_of(&mut self, ids: &[ObjectId], transforms: &[Transform]) -> Vec<Vec<ObjectId>> {
        let set: HashSet<ObjectId> = ids.iter().copied().collect();
        let base: Vec<Arc<DesignObject>> = self.objects.iter().filter(|o| set.contains(&o.id)).cloned().collect();
        if base.is_empty() || transforms.is_empty() {
            return Vec::new();
        }
        let first = self.next_object_id();
        let mut next_group = self.new_group_id();
        let mut next_blend = self.new_blend_id();
        let mut out = Vec::with_capacity(transforms.len());
        for (k, t) in transforms.iter().enumerate() {
            let start = ObjectId(first.0 + (k * base.len()) as u64);
            let mut groups: BTreeMap<u32, u32> = BTreeMap::new();
            let mut blends: BTreeMap<u32, u32> = BTreeMap::new();
            let copies = base.iter().map(|o| {
                let mut c = o.transformed(t);
                if let Some(g) = c.group {
                    c.group = Some(*groups.entry(g).or_insert_with(|| {
                        next_group += 1;
                        next_group - 1
                    }));
                }
                c.blend = c.blend.map(|b| {
                    *blends.entry(b).or_insert_with(|| {
                        next_blend += 1;
                        next_blend - 1
                    })
                });
                c
            });
            let copies: Vec<DesignObject> = copies.collect();
            out.push(self.push_copies(start, copies));
        }
        // The links after all objects: their originals take the next ids.
        if !self.border_traces.is_empty() || !self.shape_links.is_empty() {
            for (t, new) in transforms.iter().zip(&out) {
                let map: HashMap<ObjectId, ObjectId> = base.iter().map(|o| o.id).zip(new.iter().copied()).collect();
                self.copy_links(&map, t);
            }
        }
        out
    }

    /// The links whose objects are all in `new` (the id of each copy by the
    /// id of its original), again for the copies. A link with an object that
    /// is not copied stays with the originals only: a copy of a part of it
    /// is a plain object, as before.
    fn copy_links(&mut self, new: &HashMap<ObjectId, ObjectId>, t: &Transform) {
        let mut next = self.next_object_id().0;
        let mut cut = |c: &crate::trace::TraceCut| -> Option<crate::trace::TraceCut> {
            let pieces = c
                .pieces
                .iter()
                .map(|p| new.get(p).copied())
                .collect::<Option<Vec<_>>>()?;
            let mut o = c.original.transformed(t);
            o.id = new.get(&o.id).copied().unwrap_or_else(|| {
                next += 1;
                ObjectId(next - 1)
            });
            o.revision = fresh_revision();
            crate::function::functions_of_copy(&mut o.stitch_functions, new);
            Some(crate::trace::TraceCut {
                original: Arc::new(o),
                pieces,
            })
        };
        let all = |ids: &[ObjectId]| ids.iter().map(|p| new.get(p).copied()).collect::<Option<Vec<_>>>();
        let mut traces = Vec::new();
        let mut id = self.border_traces.iter().map(|t| t.id + 1).max().unwrap_or(1);
        for tr in &self.border_traces {
            let Some(objects) = all(&tr.objects).filter(|v| !v.is_empty()) else {
                continue;
            };
            let border = match tr.border {
                Some(b) => match new.get(&b) {
                    Some(n) => Some(*n),
                    None => continue,
                },
                None => None,
            };
            let Some(cuts) = tr.cuts.iter().map(&mut cut).collect::<Option<Vec<_>>>() else {
                continue;
            };
            traces.push(crate::BorderTrace {
                id,
                objects,
                border,
                spec: tr.spec,
                cuts,
                column: tr.column.clone(),
            });
            id += 1;
        }
        let mut links = Vec::new();
        let mut id = self.shape_links.iter().map(|l| l.id + 1).max().unwrap_or(1);
        for l in &self.shape_links {
            let Some(cutters) = all(&l.cutters) else { continue };
            let Some(cuts) = l.cuts.iter().map(&mut cut).collect::<Option<Vec<_>>>() else {
                continue;
            };
            links.push(crate::link::ShapeLink {
                id,
                op: l.op,
                overlap_mm: l.overlap_mm,
                cutters,
                cuts,
            });
            id += 1;
        }
        self.add_copied_links(traces, links);
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path, Point};

    use super::*;
    use crate::{Document, FillParams, FunctionKind, ObjectKind, Rgb, RunningParams, StitchPlace, TraceSpec};

    fn rect(x: f64, y: f64, s: f64) -> ObjectKind {
        ObjectKind::Fill {
            outer: Path::rect(BBox::new(Point::new(x, y), Point::new(x + s, y + s))),
            holes: Vec::new(),
            params: FillParams::default(),
        }
    }

    #[test]
    fn a_copy_has_the_objects_inside_and_its_own_groups() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let host = d.add_object(t, rect(0.0, 0.0, 20.0));
        let guest = d.add_object(t, rect(5.0, 5.0, 4.0));
        let other = d.add_object(
            t,
            ObjectKind::Running {
                path: Path::new().move_to(Point::ZERO).line_to(Point::new(5.0, 0.0)),
                params: RunningParams::default(),
            },
        );
        assert_eq!(d.insert_into(host, StitchPlace::at(Point::new(6.0, 6.0)), &[guest]), 1);
        for id in [host, guest, other] {
            d.object_mut(id).unwrap().group = Some(4);
        }
        assert_eq!(d.with_inserted(&[host]), [host, guest]);
        let ids = d.with_inserted(&[host, other]);
        let n = d.objects().len();
        let new = d.copies_of(
            &ids,
            &[Transform::translate(30.0, 0.0), Transform::translate(60.0, 0.0)],
        );
        assert_eq!((new.len(), d.objects().len()), (2, n + 6));
        for (k, copy) in new.iter().enumerate() {
            let h = d.object(copy[0]).unwrap();
            let inside: Vec<_> = h.stitch_functions.iter().filter_map(|f| f.inserted()).collect();
            assert_eq!(inside, [copy[1]], "the copy of the guest");
            assert!(matches!(h.stitch_functions[0].kind, FunctionKind::Object { .. }));
            let x = 30.0 * (k + 1) as f64;
            assert_eq!(h.stitch_functions[0].place.at, Point::new(6.0 + x, 6.0));
            let groups: HashSet<_> = copy.iter().map(|id| d.object(*id).unwrap().group).collect();
            assert_eq!(groups.len(), 1);
            assert_ne!(h.group, Some(4));
        }
        let (a, b) = (d.object(new[0][0]).unwrap().group, d.object(new[1][0]).unwrap().group);
        assert_ne!(a, b);
        let ids: HashSet<_> = d.objects().iter().map(|o| o.id).collect();
        assert_eq!(ids.len(), d.objects().len(), "each id one time");
    }

    /// The copy of a border trace with the shape that it cuts is a trace
    /// too: a move of the copy makes its own border and cut again, and the
    /// original stays as it is.
    #[test]
    fn a_copy_of_a_border_trace_stays_linked() {
        let mut doc = Document::new(Design::new("t"));
        let (under, top) = doc.edit("t", |d| {
            let t = d.add_thread("Red", Rgb(200, 0, 0));
            (
                d.add_object(t, rect(0.0, 0.0, 30.0)),
                d.add_object(t, rect(10.0, 10.0, 8.0)),
            )
        });
        let spec = TraceSpec {
            border_mm: 2.0,
            gap_mm: 1.0,
            stitch: Default::default(),
            thread: doc.design().object(top).unwrap().thread,
            order: Default::default(),
            place: Default::default(),
        };
        doc.try_edit("t", |d| d.add_border_trace(&[top], spec)).unwrap();
        let before = doc.design().clone();
        let all: Vec<ObjectId> = before.objects().iter().map(|o| o.id).collect();
        assert!(all.len() > 2, "{under:?}");
        let new = doc
            .edit("t", |d| d.copies_of(&all, &[Transform::translate(50.0, 0.0)]))
            .remove(0);
        let d = doc.design();
        assert_eq!(d.border_traces.len(), 2);
        assert_eq!(d.border_traces[0], before.border_traces[0]);
        assert_eq!(d.objects().len(), all.len() * 2, "nothing was made again");
        for (a, b) in all.iter().zip(&new) {
            let (a, b) = (d.object(*a).unwrap(), d.object(*b).unwrap());
            let (x, y) = (a.control_bbox().unwrap(), b.control_bbox().unwrap());
            assert!((y.min.x - x.min.x - 50.0).abs() < 1e-9 && (y.max.y - x.max.y).abs() < 1e-9);
        }
        // The object of the copy moves: its border follows, the first one not.
        let copied = d.border_traces[1].clone();
        let border = |d: &Design, i: usize| {
            let b = d.border_traces[i].border.unwrap();
            d.object(b).unwrap().control_bbox().unwrap()
        };
        let (b0, b1) = (border(d, 0), border(d, 1));
        doc.edit("t", |d| {
            d.transform_objects(&copied.objects, &Transform::translate(2.0, 0.0))
        });
        let d = doc.design();
        assert_eq!(border(d, 0), b0);
        assert!((border(d, 1).min.x - b1.min.x - 2.0).abs() < 1e-6);
        // Only the traced object: a plain copy, as before.
        let mut d = before.clone();
        d.copies_of(&[top], &[Transform::translate(5.0, 0.0)]);
        assert_eq!(d.border_traces.len(), 1);
    }
}
