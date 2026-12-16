//! The analysis at turning points (sketch robustness plan, Milestone 5,
//! ADR 0228).
//!
//! The rank of the rows of the Jacobian is read at one place. Where a
//! constraint is at a turning point along a free motion, that motion does
//! not change it to first order, and the parts that the motion moves
//! look fixed: a point that slides on a line at a distance from a point
//! off the line, at the foot of the perpendicular, lets the line turn,
//! but only to second order. A short step along the free motions, solved
//! back onto the constraints, leaves the turning point; the rank read
//! there shows the parts that can move.
//!
//! Ported from SolidCraft (MIT OR Apache-2.0), `crates/sketch/src/solver.rs`
//! (`Nearby::determined`, `NEARBY_STEP`, `NEARBY_ITERS`, `chord_arcs`,
//! `lifted_pose`, `nudge_arc_centres`, `ARC_LIFT`, `CHORD_TOL`), at commit
//! 614710fde88ceef857150bfd9dd4f3b49eb6ce0f. Changed: the null-space
//! direction is the weighted vector less its part in our row basis, the
//! step goes back with our solver, and a center that several arcs share
//! gets the sum of their lifts.

use emb_geom::Point;

use crate::equations::Layout;
use crate::{Constraint, Geometry, Sketch};

/// How far the step goes off the sketch, as a part of its largest
/// coordinate (at least 1 mm).
pub(crate) const NEARBY_STEP: f64 = 1e-4;

/// A short step away, a variable is free if more than this part of it
/// (squared) is out of the span of the rows. Along a motion that was a
/// turning point, a part moves in proportion to the step (about 10⁻⁴), so
/// its part out of the span is about 10⁻⁸; the noise of a fixed variable
/// is far less.
pub(crate) const NEARBY_FREE: f64 = 1e-12;

/// A group with more variables than this gets no step (the analysis is
/// dense; the value of SolidCraft, `MAX_REDUNDANCY_VARS`).
pub(crate) const MAX_VARS: usize = 400;

/// How near to its chord the center of an arc must be for the arc to be
/// a half circle: its radius is at a turning point there.
const CHORD_TOL: f64 = 1e-9;

/// How far a center of a half circle goes off its chord, as a part of
/// the radius.
const ARC_LIFT: f64 = 1e-3;

/// The weights of the free motions in the step: values that no simple
/// relation ties together (the golden ratio), so that the step mixes all
/// of them.
pub(crate) fn weight(k: usize) -> f64 {
    1.0 + 0.5 * ((k as f64 + 1.0) * 0.618_033_988_749_895).fract()
}

/// The arcs of `s` whose centers are on their chords and that a driving
/// radius or diameter sizes; with `other_radius`, only those whose
/// dimension asks for another radius. Each with the point of its center
/// and the lift of the center off the chord (to the side away from the
/// arc, so the arc stays a cap over its chord when it grows).
pub(crate) fn chord_arcs(s: &Sketch, other_radius: bool) -> Vec<(crate::PointId, Point)> {
    let mut out: Vec<(crate::PointId, Point)> = Vec::new();
    for c in &s.curves {
        let Geometry::Arc {
            center,
            start,
            end,
            radius,
        } = c.geometry
        else {
            continue;
        };
        let want = s
            .constraints
            .iter()
            .filter(|k| !k.driven)
            .find_map(|k| match k.constraint {
                Constraint::Radius { curve, mm } if curve == c.id => Some(mm),
                Constraint::Diameter { curve, mm } if curve == c.id => Some(mm / 2.0),
                _ => None,
            });
        let Some(want) = want else { continue };
        if other_radius && (want - radius).abs() <= 1e-6 * radius.max(1.0) {
            continue;
        }
        let (Some(m), Some(a), Some(b)) = (s.point(center), s.point(start), s.point(end)) else {
            continue;
        };
        let chord = b - a;
        let len = chord.length();
        if len <= 0.0 {
            continue;
        }
        let u = chord * (1.0 / len);
        let along = (m - a).dot(u);
        if !(along > 0.0 && along < len) || (m - a).cross(u).abs() > radius * CHORD_TOL {
            continue;
        }
        // The middle of the arc (counterclockwise from its start).
        let sweep = {
            let (p, q) = (a - m, b - m);
            let t = emb_geom::math::atan2(p.cross(q), p.dot(q));
            if t <= 0.0 { t + std::f64::consts::TAU } else { t }
        };
        let a0 = emb_geom::math::atan2((a - m).y, (a - m).x) + sweep / 2.0;
        let middle = m + Point::new(emb_geom::math::cos(a0), emb_geom::math::sin(a0)) * radius;
        let left = Point::new(-u.y, u.x);
        let off = if u.cross(middle - a) >= 0.0 { left * -1.0 } else { left };
        let lift = off * (radius * ARC_LIFT);
        match out.iter_mut().find(|(p, _)| *p == center) {
            Some((_, l)) => *l += lift,
            None => out.push((center, lift)),
        }
    }
    out
}

/// Moves the centers of the half circles of `s` off their chords in the
/// variables `x` (see [`chord_arcs`]).
pub(crate) fn lift(layout: &Layout, x: &mut [f64], arcs: &[(crate::PointId, Point)]) {
    for (c, l) in arcs {
        if let Some(i) = layout.point(*c) {
            x[i] += l.x;
            x[i + 1] += l.y;
        }
    }
}
