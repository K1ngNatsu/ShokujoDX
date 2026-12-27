//! Which objects can come to one place in the sew order with no change of
//! what lies on top (P26, ADR 0285): Branching and Redwork put the selected
//! objects together, and an object of another color between them must not go
//! from the top to the bottom, or the other way.

use std::collections::HashMap;

use emb_geom::region::{self, Region};
use emb_geom::{BBox, Point};

use crate::shaping::{cut_area_of, overlaps};
use crate::{Design, ObjectId, ObjectKind};

/// Half the width of a line of thread, mm.
const THREAD_MM: f64 = 0.2;
/// The step along a line to look what it lies on, mm.
const STEP_MM: f64 = 0.25;

/// What [`Design::together`] found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Together {
    /// The objects that can come to one place, in sew order.
    pub ids: Vec<ObjectId>,
    /// The others: with them, an object that is not in the list would go
    /// under an object that it lies on, or over it.
    pub left: Vec<ObjectId>,
    /// The place: so many of the objects that are not in `ids` come before
    /// them in the list of the design.
    pub at: usize,
}

/// Where the stitches of an object are.
struct Cover {
    bbox: BBox,
    area: Vec<Region>,
    /// Points along the lines, and how far the thread goes to each side.
    line: Vec<Point>,
    half: f64,
}

impl Cover {
    fn of(kind: &ObjectKind) -> Option<Cover> {
        let bbox = kind.control_bbox()?;
        let mut cover = Cover {
            bbox,
            area: Vec::new(),
            line: Vec::new(),
            half: THREAD_MM,
        };
        match kind {
            ObjectKind::Running { params, .. } if params.motif.is_none() && params.ripple.is_none() => {
                if let Some(b) = &params.border {
                    cover.half = (b.width_mm / 2.0).clamp(THREAD_MM, 50.0);
                }
            }
            ObjectKind::Stitches { .. } => {}
            _ => {
                // An object with no area that is known: its box.
                let whole = || {
                    let (a, b) = (bbox.min, bbox.max);
                    let ring = vec![a, Point::new(b.x, a.y), b, Point::new(a.x, b.y)];
                    vec![Region::new(ring, Vec::new())]
                };
                cover.area = cut_area_of(kind).unwrap_or_else(whole);
                return Some(cover);
            }
        }
        cover.bbox = bbox.expand(cover.half);
        for line in kind.paths().flat_map(|p| p.flatten(0.1)) {
            for (a, b) in line.segments() {
                let n = (a.distance(b) / STEP_MM).ceil().clamp(1.0, 1.0e4) as usize;
                cover.line.extend((0..n).map(|k| a.lerp(b, k as f64 / n as f64)));
            }
            cover.line.extend(line.points.last());
        }
        Some(cover)
    }

    fn touches(&self, other: &Cover) -> bool {
        if !self.bbox.intersects(&other.bbox) {
            return false;
        }
        let near = |b: &BBox, p: Point, d: f64| {
            p.x >= b.min.x - d && p.x <= b.max.x + d && p.y >= b.min.y - d && p.y <= b.max.y + d
        };
        match (self.area.is_empty(), other.area.is_empty()) {
            (false, false) => overlaps(&self.area, &other.area),
            (true, true) => {
                // The points of one of the two in cells.
                let reach = (self.half + other.half).max(STEP_MM);
                let cell = |p: Point| ((p.x / reach).floor() as i64, (p.y / reach).floor() as i64);
                let mut cells: HashMap<(i64, i64), Vec<Point>> = HashMap::new();
                for p in other.line.iter().filter(|p| near(&self.bbox, **p, reach)) {
                    cells.entry(cell(*p)).or_default().push(*p);
                }
                self.line.iter().filter(|p| near(&other.bbox, **p, reach)).any(|p| {
                    let (x, y) = cell(*p);
                    (x - 1..=x + 1)
                        .flat_map(|x| (y - 1..=y + 1).map(move |y| (x, y)))
                        .filter_map(|c| cells.get(&c))
                        .any(|ps| ps.iter().any(|q| q.distance(*p) < reach))
                })
            }
            (true, false) => self.on(other),
            (false, true) => other.on(self),
        }
    }

    /// The line `self` goes over the area of `other`.
    fn on(&self, other: &Cover) -> bool {
        let grown;
        let area = match self.half > THREAD_MM {
            true => {
                grown = region::offset(&other.area, self.half, region::Join::Round);
                &grown
            }
            false => &other.area,
        };
        self.line
            .iter()
            .filter(|p| other.bbox.expand(self.half).contains(**p))
            .any(|p| area.iter().any(|r| r.contains(*p)))
    }
}

impl Design {
    /// Which of the objects `ids` can come to one place in the sew order,
    /// with each other object on the side where it is now: over or under
    /// what it lies on. An object that sews inside an object that is not in
    /// `ids` stays there.
    pub fn together(&self, ids: &[ObjectId]) -> Together {
        let inside = self.inserted();
        let index: HashMap<ObjectId, usize> = self.objects().iter().enumerate().map(|(i, o)| (o.id, i)).collect();
        let top = |id: ObjectId| {
            let mut at = id;
            while let Some(i) = inside.get(&at) {
                at = i.host;
            }
            at
        };
        struct One {
            id: ObjectId,
            /// The place in the list of the object at the top of the tree
            /// that it sews in.
            rank: usize,
            /// In `ids`.
            part: bool,
            /// The number of the object that it sews in.
            host: Option<usize>,
            cover: Option<Cover>,
        }
        let sewn: Vec<_> = self.objects().iter().filter(|o| o.kind.sews()).collect();
        let number: HashMap<ObjectId, usize> = sewn.iter().enumerate().map(|(k, o)| (o.id, k)).collect();
        let all: Vec<One> = (sewn.iter())
            .map(|o| One {
                id: o.id,
                rank: index[&top(o.id)],
                part: ids.contains(&o.id),
                host: inside.get(&o.id).and_then(|i| number.get(&i.host).copied()),
                cover: Cover::of(&o.kind),
            })
            .collect();
        let n = all.len();
        let mut known: HashMap<(usize, usize), bool> = HashMap::new();
        let mut touch = |a: usize, b: usize| {
            *known
                .entry((a.min(b), a.max(b)))
                .or_insert_with(|| match (&all[a].cover, &all[b].cover) {
                    (Some(a), Some(b)) => a.touches(b),
                    _ => false,
                })
        };
        let mut best: Option<(Vec<bool>, usize)> = None;
        let mut tried = Vec::new();
        for anchor in (0..n).filter(|k| all[*k].part) {
            let to = all[anchor].rank;
            if tried.contains(&to) {
                continue;
            }
            tried.push(to);
            let mut keep: Vec<bool> = all.iter().map(|o| o.part).collect();
            loop {
                // The part that each other object sews in: it goes with it.
                let with: Vec<Option<usize>> = (0..n)
                    .map(|x| {
                        let mut at = all[x].host.filter(|_| !keep[x]);
                        while let Some(h) = at.filter(|h| !keep[*h]) {
                            at = all[h].host;
                        }
                        at
                    })
                    .collect();
                let wrong = (0..n).filter(|k| keep[*k]).find(|&k| {
                    if all[k].host.is_some_and(|h| !keep[h]) {
                        return true;
                    }
                    let from = all[k].rank;
                    let own: Vec<usize> = (0..n).filter(|&x| x == k || with[x] == Some(k)).collect();
                    (0..n)
                        .filter(|&x| !keep[x] && with[x] != Some(k))
                        .any(|x| match with[x] {
                            // It sews in another part: before or after this one,
                            // nobody knows.
                            Some(_) => touch(k, x),
                            None => {
                                let r = all[x].rank;
                                r > from.min(to) && r < from.max(to) && own.iter().any(|&o| touch(o, x))
                            }
                        })
                });
                match wrong {
                    Some(k) => keep[k] = false,
                    None => break,
                }
            }
            let count = keep.iter().filter(|k| **k).count();
            if best
                .as_ref()
                .is_none_or(|(b, _)| count > b.iter().filter(|k| **k).count())
            {
                best = Some((keep, to));
            }
            if count == all.iter().filter(|o| o.part).count() {
                break;
            }
        }
        let Some((keep, to)) = best else {
            return Together::default();
        };
        let of = |keep_it: bool| -> Vec<ObjectId> {
            (all.iter().zip(&keep))
                .filter(|(o, k)| o.part && **k == keep_it)
                .map(|(o, _)| o.id)
                .collect()
        };
        let ids = of(true);
        Together {
            at: (self.objects().iter().take(to))
                .filter(|o| !ids.contains(&o.id))
                .count(),
            left: of(false),
            ids,
        }
    }

    /// Puts the objects `ids`, in this order, after the first `at` of the
    /// other objects.
    pub(crate) fn put_together(&mut self, ids: &[ObjectId], at: usize) {
        for id in ids {
            self.move_object(*id, usize::MAX);
        }
        for (i, id) in ids.iter().enumerate() {
            self.move_object(*id, at + i);
        }
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;

    use super::*;
    use crate::{FillParams, Rgb, RunningParams, StitchPlace};

    fn square(x: f64, r: f64) -> ObjectKind {
        ObjectKind::Fill {
            outer: Path::rect(BBox::new(Point::new(x - r, -r), Point::new(x + r, r))),
            holes: Vec::new(),
            params: FillParams::default(),
        }
    }

    fn line(a: (f64, f64), b: (f64, f64)) -> ObjectKind {
        ObjectKind::Running {
            path: Path::new().move_to(Point::new(a.0, a.1)).line_to(Point::new(b.0, b.1)),
            params: RunningParams::default(),
        }
    }

    fn design(kinds: Vec<ObjectKind>) -> (Design, Vec<ObjectId>) {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let ids = kinds.into_iter().map(|k| d.add_object(t, k)).collect();
        (d, ids)
    }

    #[test]
    fn what_lies_on_another_object_stays_there() {
        // C lies on B, which lies on A.
        let (d, ids) = design(vec![square(0.0, 10.0), square(12.0, 6.0), square(12.0, 3.0)]);
        let t = d.together(&[ids[0], ids[2]]);
        assert_eq!((t.ids.len(), t.left.len()), (1, 1));
        // With B away from C, C comes to A.
        let (d, ids) = design(vec![square(0.0, 10.0), square(-12.0, 6.0), square(12.0, 3.0)]);
        let t = d.together(&[ids[0], ids[2]]);
        assert_eq!((t.ids, t.at), (vec![ids[0], ids[2]], 0));
        // B away from A but under C: A comes to C.
        let (d, ids) = design(vec![square(0.0, 10.0), square(18.0, 6.0), square(12.0, 3.0)]);
        let t = d.together(&[ids[0], ids[2]]);
        assert_eq!((t.ids, t.at), (vec![ids[0], ids[2]], 1));
    }

    #[test]
    fn lines_over_areas_and_lines() {
        for (between, free) in [
            (line((0.0, -5.0), (0.0, 5.0)), false),
            (line((0.0, 5.0), (30.0, 5.0)), true),
            (square(0.0, 3.0), false),
        ] {
            let (d, ids) = design(vec![
                line((-10.0, 0.0), (10.0, 0.0)),
                between,
                line((-10.0, 0.1), (10.0, 0.1)),
            ]);
            let t = d.together(&[ids[0], ids[2]]);
            assert_eq!(t.left.is_empty(), free);
        }
    }

    #[test]
    fn objects_in_objects() {
        // X sews in A, and C lies on X.
        let (mut d, ids) = design(vec![square(0.0, 10.0), square(12.0, 6.0), square(12.0, 3.0)]);
        d.insert_into(ids[0], StitchPlace::at(Point::ZERO), &[ids[1]]);
        assert_eq!(d.together(&[ids[0], ids[2]]).left.len(), 1);
        // An object in one that is not selected stays there.
        let t = d.together(&[ids[1], ids[2]]);
        assert_eq!((t.ids, t.left), (vec![ids[2]], vec![ids[1]]));
        // Both selected: nothing is between them.
        assert!(d.together(&ids).left.is_empty());
    }
}
