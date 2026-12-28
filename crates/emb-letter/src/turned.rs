//! Routes that the program makes at run time for letters that sew the other
//! way, or that start and end near the baseline (P27 Milestone 4, ADR 0294).
//!
//! The letters of a font have the route of its script: in Latin text, from
//! the left to the right, with the travel under the columns. When a line
//! sews from its other end, the needle would go from the end of a letter
//! back to its far side. Here the columns of the letter get a new route
//! ([`crate::route`]) with the ends on the other side. The font does not
//! change, and a route is made one time for each letter.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use emb_geom::{Point, Transform};
use emb_model::ObjectKind;

use crate::embfont::{DESIGN_CAP_MM, EmbLetter};
use crate::route::{self, LetterJoins};

/// How a letter sews. The points and lengths are in the units of the parts
/// of the letter.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Way {
    /// From its right side to its left side.
    pub to_left: bool,
    /// Its start and its end are near the baseline, for a join along it.
    pub baseline: bool,
    /// The place near which the letter before it ends, if the two letters
    /// touch or nearly touch.
    pub lead: Option<Point>,
    /// The outline of the next letter and how near the end of this one must
    /// come to it, if the two letters touch or nearly touch.
    pub target: Option<(Vec<Vec<Point>>, f64)>,
}

/// How far from the baseline a letter starts and ends for a join along it,
/// as a factor of the capital height.
pub const NEAR_BASELINE: f64 = 0.12;

/// The most routes that the program keeps.
const MOST_KEPT: usize = 4096;

/// The routes that were made: `None` for a letter that keeps the route of
/// its font.
type Kept = Mutex<HashMap<u64, Option<Arc<Vec<ObjectKind>>>>>;

fn kept() -> &'static Kept {
    static KEPT: OnceLock<Kept> = OnceLock::new();
    KEPT.get_or_init(Default::default)
}

/// `true` for a travel run of a route.
fn is_travel(k: &ObjectKind) -> bool {
    matches!(k, ObjectKind::Running { params, .. } if *params == route::run_params())
}

/// The parts of a routed letter with a route for `way`. `cap` is the
/// capital height in the units of the parts, `advance` the width of the
/// letter. `rtl`: the script of the letter goes from right to left, so its
/// own route starts on the right. `None`: the letter keeps its route (its
/// own way, or no columns).
pub fn turned(parts: &[ObjectKind], cap: f64, advance: f64, rtl: bool, way: &Way) -> Option<Arc<Vec<ObjectKind>>> {
    let own = way.to_left == rtl && !way.baseline;
    if own || !(cap.is_finite() && cap > 0.0) {
        return None;
    }
    let key = {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (way.to_left, way.baseline, rtl, cap.to_bits(), advance.to_bits()).hash(&mut h);
        // The numbers of `Debug` are exact.
        format!("{:?} {:?}", way.lead, way.target).hash(&mut h);
        serde_json::to_string(parts).ok()?.hash(&mut h);
        h.finish()
    };
    if let Some(found) = kept().lock().ok().and_then(|k| k.get(&key).cloned()) {
        return found;
    }
    // A fault in the route of a letter: it keeps the route of its font.
    let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| make(parts, cap, advance, way)))
        .unwrap_or(None)
        .map(Arc::new);
    if let Ok(mut k) = kept().lock() {
        if k.len() >= MOST_KEPT {
            k.clear();
        }
        k.insert(key, made.clone());
    }
    made
}

fn make(parts: &[ObjectKind], cap: f64, advance: f64, way: &Way) -> Option<Vec<ObjectKind>> {
    let s = DESIGN_CAP_MM / cap;
    let letter_of = |t: &Transform| EmbLetter {
        advance_mm: advance * s,
        parts: parts
            .iter()
            .filter(|k| !is_travel(k))
            .map(|k| {
                let mut k = k.clone();
                k.transform(t);
                k
            })
            .collect(),
        fixed: false,
        tuning: Vec::new(),
        fill_parts: Vec::new(),
        sizes: Vec::new(),
    };
    // The routes go from left to right: the mirror image of the letter goes
    // from right to left.
    let place = |to_left: bool| {
        if to_left {
            Transform::scale(-s, s).then(Transform::translate(advance * s, 0.0))
        } else {
            Transform::scale(s, s)
        }
    };
    let there = place(way.to_left);
    let letter = letter_of(&there);
    let b = letter
        .parts
        .iter()
        .filter_map(|p| p.control_bbox())
        .reduce(|a, b| a.union(b))?;
    let foot = |x: f64| Point::new(x, 0.0);
    // A letter that touches the next one ends there; the others end near
    // the baseline, if the join goes along it.
    let lead = match way.lead {
        Some(p) => Some(there.apply(p)),
        None => way.baseline.then(|| foot(b.min.x)),
    };
    let target = match &way.target {
        Some((rings, reach)) => Some((
            rings
                .iter()
                .map(|r| r.iter().map(|p| there.apply(*p)).collect())
                .collect(),
            reach * s,
        )),
        None => way
            .baseline
            .then(|| (vec![vec![foot(b.min.x), foot(b.max.x)]], NEAR_BASELINE * DESIGN_CAP_MM)),
    };
    let joins = LetterJoins {
        lead: lead.map(|p| start_near(&letter.parts, p)),
        target,
        ..LetterJoins::default()
    };
    let (routed, _) = route::route_with_splits_joined(&letter, DESIGN_CAP_MM, None, route::threads(), &joins);
    let back = there.inverse()?;
    let mut out = routed.parts;
    for p in &mut out {
        p.transform(&back);
    }
    Some(out)
}

/// A way to sew a letter of a line, for [`best_ways`]: its parts, and what
/// the choice needs to know of them.
pub struct Choice {
    /// `None`: the route of the font.
    pub route: Option<Arc<Vec<ObjectKind>>>,
    /// The trims in the letter.
    trims: usize,
    start: Option<Edge>,
    end: Option<Edge>,
    areas: Vec<Vec<Vec<Point>>>,
}

type Edge = (Point, Point);

impl Choice {
    /// `route`, or the route `own` of the font. `reach` is the longest step
    /// with no trim, in the units of the parts.
    pub fn new(route: Option<Arc<Vec<ObjectKind>>>, own: &[ObjectKind], reach: f64) -> Choice {
        let parts: &[ObjectKind] = route.as_deref().map_or(own, |v| v);
        let areas: Vec<Vec<Vec<Point>>> = parts.iter().map(|k| route::area_of(k).0).collect();
        let edges: Vec<Option<(Edge, Edge)>> = parts.iter().map(route::part_edges).collect();
        let mut trims = 0;
        for k in 1..parts.len() {
            if let (Some((_, a)), Some((b, _))) = (edges[k - 1], edges[k]) {
                trims += usize::from(!joins(a, b, reach, &areas[k..]));
            }
        }
        let (start, end) = (
            edges.first().copied().flatten().map(|e| e.0),
            edges.last().copied().flatten().map(|e| e.1),
        );
        Choice {
            route,
            trims,
            start,
            end,
            areas,
        }
    }
}

/// `true` if the needle goes from the edge `a` to the edge `b` with no trim,
/// as in the stitch engine: the edges are near, or one of the `areas` that
/// sew from now on covers the way.
fn joins(a: Edge, b: Edge, reach: f64, areas: &[Vec<Vec<Point>>]) -> bool {
    let (p, q) = nearest(a, b);
    let gap = p.distance(q);
    if gap <= reach {
        return true;
    }
    (1..16).map(|i| p.lerp(q, f64::from(i) / 16.0)).all(|x| {
        areas
            .iter()
            .any(|rings| rings.iter().any(|r| emb_geom::region::ring_contains(r, x)))
    })
}

/// The nearest points of two edges.
fn nearest(a: Edge, b: Edge) -> (Point, Point) {
    [
        (a.0, a.0.nearest_on_segment(b.0, b.1)),
        (a.1, a.1.nearest_on_segment(b.0, b.1)),
        (b.0.nearest_on_segment(a.0, a.1), b.0),
        (b.1.nearest_on_segment(a.0, a.1), b.1),
    ]
    .into_iter()
    .min_by(|x, y| x.0.distance(x.1).total_cmp(&y.0.distance(y.1)))
    .unwrap_or((a.0, b.0))
}

/// The way of each letter of a line, in sew order, with the fewest trims in
/// the letters and between them, then the shortest steps between them.
/// `steps[k]` is the move from the space of letter `k` to the one of letter
/// `k + 1`, and if the two are letters of one word that can join along the
/// baseline (`Some`: the largest distance from it).
pub fn best_ways(choices: &[Vec<Choice>], steps: &[(Point, Option<f64>)], reach: f64) -> Vec<usize> {
    let cost = |k: usize, a: &Choice, b: &Choice| -> (usize, f64) {
        let (move_by, base) = steps[k];
        let (Some(e), Some(s)) = (a.end, b.start) else {
            return (1, 0.0);
        };
        let e = (e.0 - move_by, e.1 - move_by);
        let (p, q) = nearest(e, s);
        let low = |e: Edge| e.0.midpoint(e.1).y.abs();
        let free = joins(e, s, reach, &b.areas) || base.is_some_and(|m| low(e) <= m && low(s) <= m);
        (usize::from(!free), p.distance(q))
    };
    let add = |x: (usize, f64), y: (usize, f64)| (x.0 + y.0, x.1 + y.1);
    let less = |x: (usize, f64), y: (usize, f64)| x.0 < y.0 || (x.0 == y.0 && x.1 < y.1 - 1e-9);
    // The best sum for each choice of the letter, and the choice before it.
    let mut table: Vec<Vec<((usize, f64), usize)>> = Vec::with_capacity(choices.len());
    for (k, of_letter) in choices.iter().enumerate() {
        let row = of_letter
            .iter()
            .map(|b| {
                let mut best = ((usize::MAX, f64::MAX), 0);
                match table.last() {
                    None => best = ((0, 0.0), 0),
                    Some(before) => {
                        for (i, a) in choices[k - 1].iter().enumerate() {
                            let c = add(before[i].0, cost(k - 1, a, b));
                            if less(c, best.0) {
                                best = (c, i);
                            }
                        }
                    }
                }
                (add(best.0, (b.trims, 0.0)), best.1)
            })
            .collect();
        table.push(row);
    }
    let mut out = vec![0; choices.len()];
    let Some(last) = table.last() else { return out };
    let mut at = 0;
    for i in 1..last.len() {
        if less(last[i].0, last[at].0) {
            at = i;
        }
    }
    for k in (0..choices.len()).rev() {
        out[k] = at;
        at = table[k][at].1;
    }
    out
}

/// The outline of the columns and fills `parts`, as rings.
pub fn outline(parts: &[ObjectKind]) -> Vec<Vec<Point>> {
    parts.iter().flat_map(|k| route::area_of(k).0).collect()
}

/// Where the route `parts` ends: the middle of the end of its last part.
pub fn end_of(parts: &[ObjectKind]) -> Option<Point> {
    route::part_ends(parts.last()?).map(|e| e.1)
}

/// The place in the columns `parts` nearest `p`.
pub fn start_near(parts: &[ObjectKind], p: Point) -> Point {
    parts
        .iter()
        .flat_map(|k| k.paths())
        .flat_map(|path| path.flatten(0.1))
        .flat_map(|pl| {
            let mut v = pl.points;
            if pl.closed && !v.is_empty() {
                v.push(v[0]);
            }
            v.windows(2)
                .map(|w| p.nearest_on_segment(w[0], w[1]))
                .collect::<Vec<_>>()
        })
        .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
        .unwrap_or(p)
}
