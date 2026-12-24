//! Patterns that keep their copies in place (ADR 0231).
//!
//! A pattern copies curves to places round a center point (circular) or
//! in rows along two directions (rectangular). Each copied point gets a
//! constraint that ties it to its point of the source: `Rotated` (turned
//! by an angle round the center point) or `Shifted` (moved by a vector).
//! A copied circle gets an `Equal` constraint. So a change of the source
//! changes each copy, and a copy cannot move alone. The sketch keeps a
//! record of each pattern (`Sketch::patterns`): its settings, its source
//! and its copies, so the pattern can change later (`edit_pattern`).

use std::collections::BTreeMap;

use emb_geom::{Point, math};
use serde::{Deserialize, Serialize};

use crate::edit::{EditError, MAX_COPIES};
use crate::{Constraint, CurveId, Geometry, MAX_MM, PointId, Sketch};

/// The settings of a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PatternSpec {
    /// `count` places round point `center`; the first place is the
    /// source. With `fitted`, `angle_deg` is the angle from the first
    /// place to the last (360: all round, the places at equal angles);
    /// else it is the angle between two places next to each other. A
    /// positive angle turns from the x axis toward the y axis of the
    /// sketch.
    Circular {
        center: PointId,
        count: u32,
        angle_deg: f64,
        fitted: bool,
    },
    /// `count[i]` places in direction `i` (`dir_deg[i]` from the x axis
    /// toward the y axis of the sketch), `spacing_mm[i]` apart; with
    /// `fitted`, `spacing_mm[i]` is the distance from the first place to
    /// the last. The first place is the source.
    Rectangular {
        count: [u32; 2],
        spacing_mm: [f64; 2],
        dir_deg: [f64; 2],
        fitted: bool,
    },
}

/// A pattern of a sketch: its settings, the curves that it copies and the
/// curves of each copy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SketchPattern {
    pub spec: PatternSpec,
    pub source: Vec<CurveId>,
    /// The new curves of each place after the first. A curve that is its
    /// own copy (a circle round the center of a circular pattern) has no
    /// copy.
    pub copies: Vec<Vec<CurveId>>,
}

impl SketchPattern {
    /// All the curves of the pattern: the source, then the copies.
    pub fn curves(&self) -> Vec<CurveId> {
        self.source
            .iter()
            .chain(self.copies.iter().flatten())
            .copied()
            .collect()
    }
}

/// Where a copy goes.
#[derive(Debug, Clone, Copy)]
enum Place {
    /// Turned by this angle (degrees) round the center.
    Turn(Point, f64),
    Shift(Point),
}

impl Place {
    fn apply(self, p: Point) -> Point {
        match self {
            Place::Turn(c, deg) => {
                let (s, k) = math::sin_cos_deg(deg);
                let v = p - c;
                c + Point::new(v.x * k - v.y * s, v.x * s + v.y * k)
            }
            Place::Shift(d) => p + d,
        }
    }
}

/// The places `places` if no copy is on top of the source or of another
/// copy (a turn of a whole turn, an angle with a multiple of a whole turn
/// and Fitted off, a spacing of 0; the audit of 2026-12-15).
fn apart(places: Vec<Place>) -> Result<Vec<Place>, EditError> {
    let same = |a: &Place, b: &Place| match (*a, *b) {
        (Place::Turn(_, x), Place::Turn(_, y)) => {
            let d = (x - y).rem_euclid(360.0);
            d < 1e-6 || 360.0 - d < 1e-6
        }
        (Place::Shift(x), Place::Shift(y)) => x.distance(y) < 1e-6,
        _ => false,
    };
    let source = |p: &Place| match *p {
        Place::Turn(c, _) => same(p, &Place::Turn(c, 0.0)),
        Place::Shift(_) => same(p, &Place::Shift(Point::new(0.0, 0.0))),
    };
    let on_top = places
        .iter()
        .enumerate()
        .any(|(i, p)| source(p) || places[..i].iter().any(|q| same(p, q)));
    if on_top {
        return no("The copies are on top of each other.");
    }
    Ok(places)
}

fn no<T>(why: &'static str) -> Result<T, EditError> {
    Err(EditError::Refused(why))
}

impl PatternSpec {
    /// The places of the copies (not of the source), in `s`.
    fn places(&self, s: &Sketch) -> Result<Vec<Place>, EditError> {
        match *self {
            PatternSpec::Circular {
                center,
                count,
                angle_deg,
                fitted,
            } => {
                let c = s
                    .point(center)
                    .ok_or(EditError::Refused("A circular pattern needs its center point."))?;
                let n = count as usize;
                if !(2..=MAX_COPIES).contains(&n) {
                    return no("A pattern needs 2 to 400 places.");
                }
                if !(angle_deg.is_finite() && angle_deg.abs() > 1e-6 && angle_deg.abs() <= 360.0) {
                    return no("The angle must be more than 0° and at most 360°.");
                }
                let step = if !fitted {
                    angle_deg
                } else if (angle_deg.abs() - 360.0).abs() < 1e-9 {
                    angle_deg / n as f64
                } else {
                    angle_deg / (n - 1) as f64
                };
                apart((1..n).map(|k| Place::Turn(c, step * k as f64)).collect())
            }
            PatternSpec::Rectangular {
                count,
                spacing_mm,
                dir_deg,
                fitted,
            } => {
                let [n1, n2] = count.map(|c| c as usize);
                // No overflow on a 32-bit target with a count from a file.
                let n = n1.saturating_mul(n2);
                if n1 == 0 || n2 == 0 || !(2..=MAX_COPIES).contains(&n) {
                    return no("A pattern needs 2 to 400 places.");
                }
                if spacing_mm
                    .iter()
                    .chain(&dir_deg)
                    .any(|v| !(v.is_finite() && v.abs() <= MAX_MM))
                {
                    return no("The spacing must be a distance.");
                }
                let step = |i: usize, n: usize| {
                    let (sn, cs) = math::sin_cos_deg(dir_deg[i]);
                    let d = if fitted && n > 1 {
                        spacing_mm[i] / (n - 1) as f64
                    } else {
                        spacing_mm[i]
                    };
                    Point::new(cs, sn) * d
                };
                let (u, v) = (step(0, n1), step(1, n2));
                let mut out = Vec::new();
                for j in 0..n2 {
                    for i in 0..n1 {
                        if i > 0 || j > 0 {
                            out.push(Place::Shift(u * i as f64 + v * j as f64));
                        }
                    }
                }
                apart(out)
            }
        }
    }

    /// The number of places (the source too).
    pub fn places_count(&self) -> usize {
        match *self {
            PatternSpec::Circular { count, .. } => count as usize,
            PatternSpec::Rectangular { count, .. } => count[0] as usize * count[1] as usize,
        }
    }
}

/// A pattern and the patterns made from its copies.
struct Tree {
    pattern: SketchPattern,
    next: Vec<Tree>,
}

impl Sketch {
    /// Makes a pattern of `curves` with the settings `spec`. With `keep`,
    /// each copied point is tied to its point of the source (`Rotated` or
    /// `Shifted`; a point at the center of a circular pattern is shared)
    /// and the sketch records the pattern (ADR 0231). Else the copies are
    /// free, with the constraints of the source between them. The
    /// constraints are not solved yet. Returns the new curves.
    pub fn add_pattern(
        &mut self,
        curves: &[CurveId],
        spec: PatternSpec,
        keep: bool,
    ) -> Result<Vec<CurveId>, EditError> {
        let mut list: Vec<CurveId> = Vec::new();
        for c in curves {
            if self.curve(*c).is_some() && !list.contains(c) {
                list.push(*c);
            }
        }
        if list.is_empty() {
            return no("Select the curves to copy.");
        }
        let places = spec.places(self)?;
        if !keep {
            let mut made = Vec::new();
            for place in places {
                let turned = matches!(place, Place::Turn(..));
                made.extend(self.copy_curves(&list, &|p| place.apply(p), turned));
            }
            return Ok(made);
        }
        let center = match spec {
            PatternSpec::Circular { center, .. } => Some(center),
            PatternSpec::Rectangular { .. } => None,
        };
        let mut copies = Vec::new();
        for place in places {
            copies.push(self.tied_copy(&list, place, center));
        }
        let made: Vec<CurveId> = copies.iter().flatten().copied().collect();
        self.patterns.push(crate::SketchPattern {
            spec,
            source: list,
            copies,
        });
        Ok(made)
    }

    /// A copy of `list` at `place`, each point tied to its point of the
    /// source; `center` stays itself.
    fn tied_copy(&mut self, list: &[CurveId], place: Place, center: Option<PointId>) -> Vec<CurveId> {
        let mut map: BTreeMap<PointId, PointId> = BTreeMap::new();
        for c in list {
            for p in self.curve(*c).map(|c| c.points()).unwrap_or_default() {
                if map.contains_key(&p) {
                    continue;
                }
                if Some(p) == center {
                    map.insert(p, p);
                    continue;
                }
                let Some(sp) = self.points.iter().find(|x| x.id == p).copied() else {
                    continue;
                };
                let q = self.add_point(place.apply(sp.pos));
                if sp.center
                    && let Some(x) = self.points.iter_mut().find(|x| x.id == q)
                {
                    x.center = true;
                }
                map.insert(p, q);
                let tie = match place {
                    Place::Turn(_, deg) => Constraint::Rotated {
                        a: p,
                        b: q,
                        center: center.expect("a turn has a center"),
                        deg,
                    },
                    Place::Shift(d) => Constraint::Shifted {
                        a: p,
                        b: q,
                        dx: d.x,
                        dy: d.y,
                    },
                };
                let _ = self.add_constraint(tie);
            }
        }
        let m = |p: PointId| map.get(&p).copied().unwrap_or(p);
        let mut made = Vec::new();
        for c in list {
            let Some(curve) = self.curve(*c).copied() else { continue };
            if curve.points().iter().all(|p| m(*p) == *p) {
                // At the center: it is its own copy.
                continue;
            }
            let g = match curve.geometry {
                Geometry::Line { a, b } => Geometry::Line { a: m(a), b: m(b) },
                Geometry::Bezier { start, c1, c2, end } => Geometry::Bezier {
                    start: m(start),
                    c1: m(c1),
                    c2: m(c2),
                    end: m(end),
                },
                Geometry::Circle { center, radius } => Geometry::Circle {
                    center: m(center),
                    radius,
                },
                Geometry::Arc {
                    center,
                    start,
                    end,
                    radius,
                } => Geometry::Arc {
                    center: m(center),
                    start: m(start),
                    end: m(end),
                    radius,
                },
            };
            let new = self.add_curve(g);
            self.set_construction(new, curve.construction);
            if curve.centerline {
                self.set_centerline(new, true);
            }
            // The points of an arc set its radius; a circle needs its own.
            if matches!(curve.geometry, Geometry::Circle { .. }) {
                let _ = self.add_constraint(Constraint::Equal { a: *c, b: new });
            }
            made.push(new);
        }
        made
    }

    /// The index of the pattern that has curve `c` (in its source or in a
    /// copy).
    pub fn pattern_of(&self, c: CurveId) -> Option<usize> {
        self.patterns.iter().position(|p| p.curves().contains(&c))
    }

    /// Gives pattern `index` the settings `spec`: its copies go, and new
    /// copies of its source come with the new settings (the pattern keeps
    /// its place in the list). The constraints are not solved yet.
    /// Returns the new curves.
    pub fn edit_pattern(&mut self, index: usize, spec: PatternSpec) -> Result<Vec<CurveId>, EditError> {
        let Some(old) = self.patterns.get(index).cloned() else {
            return no("The sketch has no such pattern.");
        };
        // Check the settings first: a refused edit changes nothing.
        spec.places(self)?;
        let tree = self.take_pattern(index, &mut Vec::new());
        self.put_pattern(&tree, old.source, spec, index)
    }

    /// Removes pattern `index` and the patterns made from its copies, and
    /// returns them. `above`: the patterns that this one is made from. In a
    /// damaged file a pattern can be made from itself (ADR 0251).
    fn take_pattern(&mut self, index: usize, above: &mut Vec<SketchPattern>) -> Tree {
        let pattern = self.patterns[index].clone();
        let mut next = Vec::new();
        above.push(pattern.clone());
        while let Some(i) = self.patterns.iter().position(|p| {
            p.source.iter().any(|c| pattern.copies.iter().flatten().any(|x| x == c)) && !above.contains(p)
        }) {
            next.push(self.take_pattern(i, above));
        }
        above.pop();
        if let Some(i) = self.patterns.iter().position(|p| *p == pattern) {
            self.remove_pattern(i);
        }
        Tree { pattern, next }
    }

    /// Makes the pattern of `tree` again from `source` with `spec`, as
    /// pattern `index`, and then the patterns made from its copies, each
    /// from the new copies of its source. Returns the copies.
    fn put_pattern(
        &mut self,
        tree: &Tree,
        source: Vec<CurveId>,
        spec: PatternSpec,
        index: usize,
    ) -> Result<Vec<CurveId>, EditError> {
        let old = &tree.pattern;
        let made = self.add_pattern(&source, spec, true)?;
        let Some(new) = self.patterns.pop() else {
            return Ok(made);
        };
        self.patterns.insert(index.min(self.patterns.len()), new.clone());
        for t in &tree.next {
            // The curves of `t` that were copies become the new copies. A
            // curve that joined the source (the second piece of a split)
            // comes too if all of its copy was in `t`.
            let mut from: Vec<CurveId> = Vec::new();
            for c in &t.pattern.source {
                let place = old
                    .copies
                    .iter()
                    .enumerate()
                    .find_map(|(i, x)| x.iter().position(|x| x == c).map(|j| (i, j)));
                match place {
                    None => from.push(*c),
                    Some((i, j)) => from.extend(new.copies.get(i).and_then(|x| x.get(j))),
                }
            }
            for (i, copy) in old.copies.iter().enumerate() {
                if copy.iter().all(|c| t.pattern.source.contains(c)) {
                    from.extend(new.copies.get(i).into_iter().flat_map(|x| x.iter().skip(copy.len())));
                }
            }
            let at = self.patterns.len();
            // A pattern whose center was in a copy that is gone goes.
            let _ = self.put_pattern(t, from, t.pattern.spec, at);
        }
        Ok(made)
    }

    /// Removes pattern `index`: its copies (with their points and
    /// constraints) and its record. The source stays.
    pub fn remove_pattern(&mut self, index: usize) -> bool {
        if index >= self.patterns.len() {
            return false;
        }
        let old = self.patterns.remove(index);
        let points: Vec<PointId> = old
            .copies
            .iter()
            .flatten()
            .filter_map(|c| self.curve(*c).map(|c| c.points()))
            .flatten()
            .collect();
        for c in old.copies.iter().flatten() {
            self.remove_curve(*c);
        }
        // A copied point that another curve uses stays, free of its tie.
        self.constraints.retain(|k| match k.constraint {
            Constraint::Rotated { b, .. } | Constraint::Shifted { b, .. } => !points.contains(&b),
            _ => true,
        });
        true
    }

    /// Edit `f` (trim, extend, split, fillet, chamfer) of curves `edited`
    /// with the patterns kept (the audit of 2026-12-15). An edit of a copy
    /// is refused: a copy follows its source. After an edit of a source,
    /// its pattern also copies the new curves of the edit that join its
    /// source (the second piece of a split, the arc of a fillet) and makes
    /// its copies again, so they have the edit too. A refused edit changes
    /// nothing.
    pub(crate) fn with_patterns<T>(
        &mut self,
        edited: &[CurveId],
        f: impl FnOnce(&mut Sketch) -> Result<T, EditError>,
    ) -> Result<T, EditError> {
        let copy = |c: &CurveId| self.patterns.iter().any(|p| p.copies.iter().flatten().any(|x| x == c));
        if edited.iter().any(copy) {
            return no("A copy of a pattern follows its source. Change the source, or use Edit Pattern.");
        }
        let touched: Vec<SketchPattern> = self
            .patterns
            .iter()
            .filter(|p| p.source.iter().any(|c| edited.contains(c)))
            .cloned()
            .collect();
        if touched.is_empty() {
            return f(self);
        }
        let before: std::collections::BTreeSet<CurveId> = self.curves.iter().map(|c| c.id).collect();
        let mut work = self.clone();
        let out = f(&mut work)?;
        let new: Vec<CurveId> = work
            .curves
            .iter()
            .map(|c| c.id)
            .filter(|c| !before.contains(c))
            .collect();
        for old in touched {
            // The copies did not change, so they find the pattern.
            let Some(i) = work
                .patterns
                .iter()
                .position(|p| p.spec == old.spec && p.copies == old.copies)
            else {
                continue;
            };
            let mut source = work.patterns[i].source.clone();
            loop {
                let points: std::collections::BTreeSet<PointId> = source
                    .iter()
                    .filter_map(|c| work.curve(*c))
                    .flat_map(|c| c.points())
                    .collect();
                let joined = |c: &CurveId| {
                    work.curve(*c)
                        .is_some_and(|x| x.points().iter().any(|p| points.contains(p)))
                };
                let more: Vec<CurveId> = new
                    .iter()
                    .copied()
                    .filter(|c| !source.contains(c) && joined(c))
                    .collect();
                if more.is_empty() {
                    break;
                }
                source.extend(more);
            }
            work.patterns[i].source = source;
            work.edit_pattern(i, old.spec)?;
        }
        *self = work;
        Ok(out)
    }

    /// Keeps the records of the patterns current after a curve or a point
    /// goes: a curve that is not in the sketch leaves its pattern, and a
    /// pattern with no source, no copy or no center point goes (its
    /// curves stay).
    pub(crate) fn tidy_patterns(&mut self) {
        let is_tie = |k: &crate::SketchConstraint| {
            matches!(k.constraint, Constraint::Rotated { .. } | Constraint::Shifted { .. })
        };
        if self.patterns.is_empty() && !self.constraints.iter().any(is_tie) {
            return;
        }
        let curves: std::collections::BTreeSet<CurveId> = self.curves.iter().map(|c| c.id).collect();
        let points: std::collections::BTreeSet<PointId> = self.points.iter().map(|p| p.id).collect();
        for p in &mut self.patterns {
            p.source.retain(|c| curves.contains(c));
            for copy in &mut p.copies {
                copy.retain(|c| curves.contains(c));
            }
            p.copies.retain(|c| !c.is_empty());
        }
        self.patterns.retain(|p| {
            let center = match p.spec {
                PatternSpec::Circular { center, .. } => points.contains(&center),
                PatternSpec::Rectangular { .. } => true,
            };
            !p.source.is_empty() && !p.copies.is_empty() && center
        });
        // A tie stays only on a point of a copy of a pattern that stays. A
        // point that another curve shares stays when its curve goes, and
        // its tie held it with no record to show or remove it (the audit
        // of 2026-12-15).
        let copied: std::collections::BTreeSet<PointId> = self
            .patterns
            .iter()
            .flat_map(|p| p.copies.iter().flatten())
            .filter_map(|c| self.curve(*c).map(|c| c.points()))
            .flatten()
            .collect();
        self.constraints.retain(|k| match k.constraint {
            Constraint::Rotated { b, .. } | Constraint::Shifted { b, .. } => copied.contains(&b),
            _ => true,
        });
    }
}
