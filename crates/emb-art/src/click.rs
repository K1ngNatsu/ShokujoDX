//! Click-to-stitch: embroidery objects from one traced color area (P6
//! Milestone 6; ADR 0028).
//!
//! - **Fill**: a fill with the outline and the holes of the area; or with
//!   no holes (the holes sew over).
//! - **Satin**: satin columns along the middle lines of the area, from the
//!   stroke finder of the satin letters (`emb_letter::stroke`), so narrow
//!   areas and letters share one method.
//! - **Center line**: a running line along the same middle lines. The
//!   middle lines of an area with branches meet: they sew as one network
//!   (`RunPass::Branch`), out along each branch and back, so the needle
//!   does not jump from branch to branch (ADR 0213).
//! - **Outline**: a running line round the outline and the holes.

use emb_geom::{BBox, Path, Point};
use emb_model::{CurrentProperties, ObjectKind};

/// Tolerance to flatten the area outline for the stroke finder, in mm.
const FLATTEN_MM: f64 = 0.05;
/// A rail point this near the outline counts as inside, in mm.
const ON_EDGE_MM: f64 = 0.05;

/// What a click on a color area makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClickStitch {
    #[default]
    Fill,
    FillNoHoles,
    Satin,
    CenterLine,
    Outline,
}

impl ClickStitch {
    pub const ALL: [ClickStitch; 5] = [
        ClickStitch::Fill,
        ClickStitch::FillNoHoles,
        ClickStitch::Satin,
        ClickStitch::CenterLine,
        ClickStitch::Outline,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ClickStitch::Fill => "Click fill",
            ClickStitch::FillNoHoles => "Click fill, no holes",
            ClickStitch::Satin => "Click satin",
            ClickStitch::CenterLine => "Click center line",
            ClickStitch::Outline => "Click outline",
        }
    }
}

/// A closed ring of points from a closed path, with the area on the left
/// (`outer`) or on the right (a hole), so that nonzero winding gives the area.
fn ring(p: &Path, outer: bool) -> Option<Vec<Point>> {
    let mut pts = p.flatten(FLATTEN_MM).into_iter().next()?.points;
    if pts.len() < 3 {
        return None;
    }
    let n = pts.len();
    let twice: f64 = (0..n).map(|i| pts[i].cross(pts[(i + 1) % n])).sum();
    if (twice > 0.0) != outer {
        pts.reverse();
    }
    Some(pts)
}

/// The embroidery objects that `how` makes from an area with the outline
/// `outer` and the `holes` (in mm), with the current properties. Empty if
/// nothing can be made.
pub fn objects(outer: &Path, holes: &[Path], how: ClickStitch, current: &CurrentProperties) -> Vec<ObjectKind> {
    match how {
        ClickStitch::Fill | ClickStitch::FillNoHoles => vec![ObjectKind::Fill {
            outer: outer.clone(),
            holes: if how == ClickStitch::Fill {
                holes.to_vec()
            } else {
                Vec::new()
            },
            params: current.fill.clone(),
        }],
        ClickStitch::Outline => vec![ObjectKind::Running {
            path: Path::joined(std::iter::once(outer).chain(holes)),
            params: current.running.clone(),
        }],
        ClickStitch::Satin => satins(outer, holes)
            .into_iter()
            .map(|geometry| ObjectKind::Satin {
                geometry,
                params: current.satin.clone(),
            })
            .collect(),
        ClickStitch::CenterLine => {
            let strokes: Vec<emb_model::SatinGeometry> = satins(outer, holes)
                .into_iter()
                .filter(|g| g.rungs.len() >= 2)
                .collect();
            let mids: Vec<Vec<Point>> = strokes
                .iter()
                .map(|g| {
                    let mid: Vec<Point> = g.rungs.iter().map(|(a, b)| a.lerp(*b, 0.5)).collect();
                    emb_geom::path::simplify(&mid, FLATTEN_MM)
                })
                .collect();
            let rings: Vec<Vec<Point>> = ring(outer, true)
                .into_iter()
                .chain(holes.iter().filter_map(|h| ring(h, false)))
                .collect();
            let mids = joined_ends(&strokes, mids, &rings);
            let lines: Vec<Path> = strokes
                .iter()
                .zip(&mids)
                .map(|(g, mid)| {
                    let mut p = Path::new().move_to(mid[0]);
                    for q in &mid[1..] {
                        p = p.line_to(*q);
                    }
                    if g.rail_a.is_closed() { p.close() } else { p }
                })
                .collect();
            if lines.is_empty() {
                return Vec::new();
            }
            let mut params = current.running.clone();
            if lines.len() > 1 {
                params.pass = emb_model::RunPass::Branch;
            }
            vec![ObjectKind::Running {
                path: Path::joined(&lines),
                params,
            }]
        }
    }
}

/// An open end of a middle line goes on to the middle line of another
/// stroke at most this many widths of its stroke away (the width of the
/// rung at the end), mm per mm.
const JOIN_WIDTHS: f64 = 1.0;
/// Or it makes a corner with the end of another middle line at most this
/// many widths away (two strokes that end there); the lines go on to where
/// they cross if that is at most this many widths from each end, mm per mm.
const CORNER_WIDTHS: f64 = 1.5;
/// The step of the points on a join that must be in the area, mm.
const JOIN_STEP_MM: f64 = 0.2;

/// The middle lines of `strokes`, each open end that stops at the edge of
/// a junction taken on to the nearest point of the middle line of another
/// stroke ([`JOIN_WIDTHS`]); else, with the nearest end of another middle
/// line ([`CORNER_WIDTHS`]), a corner: both lines go on to the point where
/// they cross, or this end goes to the other end. Each join is in the area
/// (`rings`, even-odd). The stroke finder ends a stroke where it meets
/// another, about half a width from the middle line of the other, and two
/// strokes that make a corner both end before it; with the ends joined, the
/// lines of the area touch, and a network walk sews them in one (ADR 0213).
fn joined_ends(strokes: &[emb_model::SatinGeometry], mids: Vec<Vec<Point>>, rings: &[Vec<Point>]) -> Vec<Vec<Point>> {
    let inside = |p: Point, q: Point| {
        let n = (p.distance(q) / JOIN_STEP_MM).ceil().max(1.0) as usize;
        (0..=n).all(|k| emb_geom::region::rings_contain(rings, p.lerp(q, k as f64 / n as f64)))
    };
    let open = |j: usize| !strokes[j].rail_a.is_closed() && mids[j].len() >= 2;
    // The nearest point to `p` on the middle line of another stroke, and
    // that line.
    let on_line = |p: Point, skip: usize| -> Option<(usize, Point)> {
        (0..mids.len())
            .filter(|&j| j != skip && mids[j].len() >= 2)
            .flat_map(|j| mids[j].windows(2).map(move |w| (j, p.nearest_on_segment(w[0], w[1]))))
            .min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p)))
    };
    // The end of another middle line nearest to `p`: the line, its side
    // (0: the first point) and the point.
    let at_end = |p: Point, skip: usize| -> Option<(usize, usize, Point)> {
        (0..mids.len())
            .filter(|&j| j != skip && open(j))
            .flat_map(|j| [(j, 0, mids[j][0]), (j, 1, mids[j][mids[j].len() - 1])])
            .min_by(|a, b| a.2.distance(p).total_cmp(&b.2.distance(p)))
    };
    let width = |i: usize, side: usize| {
        let r = if side == 0 {
            strokes[i].rungs.first()
        } else {
            strokes[i].rungs.last()
        };
        r.map_or(0.0, |(a, b)| a.distance(*b))
    };
    // The direction of a middle line out of its end.
    let out_of = |i: usize, side: usize| {
        let m = &mids[i];
        let (end, before) = if side == 0 {
            (m[0], m[1])
        } else {
            (m[m.len() - 1], m[m.len() - 2])
        };
        (end - before).normalized()
    };
    // Where two ends of a corner meet: the point where the lines go on to
    // cross, if it is near both ends and the way to it is in the area; else
    // the other end.
    let corner = |(i, si, p): (usize, usize, Point), (j, sj, q): (usize, usize, Point)| -> Point {
        let crossing = out_of(i, si).zip(out_of(j, sj)).and_then(|(u, v)| {
            let den = u.cross(v);
            if den.abs() < 1e-9 {
                return None;
            }
            let t = (q - p).cross(v) / den;
            let s = (q - p).cross(u) / den;
            let c = p + u * t;
            (t >= 0.0
                && s >= 0.0
                && t <= CORNER_WIDTHS * width(i, si)
                && s <= CORNER_WIDTHS * width(j, sj)
                && inside(p, c)
                && inside(q, c))
            .then_some(c)
        });
        crossing.unwrap_or(q)
    };
    // Each end in turn: on to the middle line of another stroke, else to
    // a corner with the nearest end of another line. An end of a corner
    // that is joined stays out of the turns after it.
    let mut ends: Vec<[Option<Point>; 2]> = vec![[None, None]; mids.len()];
    let mut taken: Vec<(usize, usize)> = Vec::new();
    for i in 0..mids.len() {
        if !open(i) {
            continue;
        }
        for side in 0..2 {
            if taken.contains(&(i, side)) {
                continue;
            }
            let m = &mids[i];
            let p = if side == 0 { m[0] } else { m[m.len() - 1] };
            let w = width(i, side);
            let near = |q: Point, widths: f64| q.distance(p) > 1e-6 && q.distance(p) <= widths * w && inside(p, q);
            // The nearest point of a line that is not its end: a junction.
            // At its end, it is a corner.
            let is_end = |(j, q): (usize, Point)| {
                open(j) && (q.distance(mids[j][0]) < 1e-6 || q.distance(mids[j][mids[j].len() - 1]) < 1e-6)
            };
            if let Some((_, q)) = on_line(p, i).filter(|&(j, q)| near(q, JOIN_WIDTHS) && !is_end((j, q))) {
                ends[i][side] = Some(q);
                continue;
            }
            let Some((j, sj, q)) = at_end(p, i).filter(|e| near(e.2, CORNER_WIDTHS)) else {
                continue;
            };
            // An end that is joined already (a junction of three strokes
            // that all end there): this end goes to its join, and the join
            // does not change.
            let joined = ends[j][sj].or_else(|| taken.contains(&(j, sj)).then_some(q));
            if let Some(c) = joined {
                if near(c, CORNER_WIDTHS) {
                    ends[i][side] = Some(c);
                }
                continue;
            }
            let c = corner((i, side, p), (j, sj, q));
            ends[i][side] = Some(c);
            if c.distance(q) > 1e-6 {
                ends[j][sj] = Some(c);
            }
            taken.push((j, sj));
        }
    }
    mids.into_iter()
        .zip(ends)
        .map(|(mut m, [first, last])| {
            if let Some(q) = first {
                m.insert(0, q);
            }
            if let Some(q) = last {
                m.push(q);
            }
            m
        })
        .collect()
}

/// Satin columns along the middle lines of the area.
fn satins(outer: &Path, holes: &[Path]) -> Vec<emb_model::SatinGeometry> {
    let mut rings: Vec<Vec<Point>> = ring(outer, true).into_iter().collect();
    if rings.is_empty() {
        return Vec::new();
    }
    rings.extend(holes.iter().filter_map(|h| ring(h, false)));
    let Some(bb) = BBox::from_points(rings.iter().flatten().copied()) else {
        return Vec::new();
    };
    // The grid of the stroke finder has GRID_CELLS cells for its size: about
    // 16 cells across a typical width (twice the area over the length of
    // the edge), and at most 800 along the area.
    let area: f64 = rings
        .iter()
        .map(|r| (0..r.len()).map(|i| r[i].cross(r[(i + 1) % r.len()])).sum::<f64>() / 2.0)
        .sum();
    let edge: f64 = rings
        .iter()
        .map(|r| (0..r.len()).map(|i| r[i].distance(r[(i + 1) % r.len()])).sum::<f64>())
        .sum();
    let width = if edge > 0.0 { 2.0 * area.abs() / edge } else { 0.0 };
    let cell = (width / 16.0).max(bb.width().max(bb.height()) / 800.0).max(1e-3);
    let mut satins = emb_letter::stroke::strokes(&rings, cell * emb_letter::stroke::GRID_CELLS).satins;
    for g in &mut satins {
        keep_inside(g, &rings);
    }
    satins
}

/// Pulls each rail point that is outside the area back to the outline,
/// along the line from the middle of its rung. The stroke finder gives the
/// end of a column the width just before it: right for the square ends of
/// letters, but it sticks out of a round end.
fn keep_inside(g: &mut emb_model::SatinGeometry, rings: &[Vec<Point>]) {
    let a: Vec<Point> = g.rail_a.points().collect();
    let b: Vec<Point> = g.rail_b.points().collect();
    if a.len() != b.len() {
        return;
    }
    let segs: Vec<(Point, Point)> = rings
        .iter()
        .flat_map(|r| (0..r.len()).map(move |k| (r[k], r[(k + 1) % r.len()])))
        .collect();
    let inside = |p: Point| {
        let crossings = segs
            .iter()
            .filter(|(s, e)| (s.y > p.y) != (e.y > p.y) && p.x < s.x + (p.y - s.y) * (e.x - s.x) / (e.y - s.y))
            .count();
        crossings % 2 == 1 || segs.iter().any(|(s, e)| p.distance_to_segment(*s, *e) < ON_EDGE_MM)
    };
    // The nearest point of the outline.
    let nearest = |p: Point| -> Point {
        segs.iter()
            .map(|&(s, e)| {
                let f = e - s;
                let len2 = f.dot(f);
                let t = if len2 > 0.0 {
                    ((p - s).dot(f) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                s + f * t
            })
            .min_by(|x, y| x.distance(p).total_cmp(&y.distance(p)))
            .unwrap_or(p)
    };
    // The first point of the outline on the line from `m` to `p` (the
    // nearest point of the outline if `m` is outside too).
    let pull = |m: Point, p: Point| -> Point {
        if inside(p) {
            return p;
        }
        if !inside(m) {
            return nearest(p);
        }
        let d = p - m;
        let t = segs
            .iter()
            .filter_map(|&(s, e)| {
                let f = e - s;
                let den = d.cross(f);
                if den.abs() < 1e-12 {
                    return None;
                }
                let t = (s - m).cross(f) / den;
                let u = (s - m).cross(d) / den;
                ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
            })
            .fold(f64::INFINITY, f64::min);
        if t.is_finite() { m + d * t } else { m }
    };
    let mid: Vec<Point> = a.iter().zip(&b).map(|(p, q)| p.lerp(*q, 0.5)).collect();
    let na: Vec<Point> = a.iter().zip(&mid).map(|(p, m)| pull(*m, *p)).collect();
    let nb: Vec<Point> = b.iter().zip(&mid).map(|(p, m)| pull(*m, *p)).collect();
    let moved = |old: &[Point], new: &[Point], p: Point| old.iter().position(|q| *q == p).map_or(p, |i| new[i]);
    for (p, q) in &mut g.rungs {
        *p = moved(&a, &na, *p);
        *q = moved(&b, &nb, *q);
    }
    let path = |p: &[Point], closed: bool| {
        if closed {
            return Path::polygon(p);
        }
        let mut path = Path::new().move_to(p[0]);
        for &q in &p[1..] {
            path = path.line_to(q);
        }
        path
    };
    g.rail_a = path(&na, g.rail_a.is_closed());
    g.rail_b = path(&nb, g.rail_b.is_closed());
}

#[cfg(test)]
mod tests {
    use super::*;
    use emb_geom::BBox;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Path {
        Path::rect(BBox::new(Point::new(x0, y0), Point::new(x1, y1)))
    }

    #[test]
    fn each_kind_of_click_makes_its_object() {
        let current = CurrentProperties::default();
        let outer = rect(0.0, 0.0, 40.0, 4.0);
        let hole = rect(18.0, 1.0, 22.0, 3.0);
        let fill = objects(&outer, std::slice::from_ref(&hole), ClickStitch::Fill, &current);
        assert!(matches!(&fill[..], [ObjectKind::Fill { holes, .. }] if holes.len() == 1));
        let no_holes = objects(&outer, std::slice::from_ref(&hole), ClickStitch::FillNoHoles, &current);
        assert!(matches!(&no_holes[..], [ObjectKind::Fill { holes, .. }] if holes.is_empty()));
        let outline = objects(&outer, std::slice::from_ref(&hole), ClickStitch::Outline, &current);
        assert!(matches!(&outline[..], [ObjectKind::Running { path, .. }] if path.subpaths().len() == 2));

        // A bar gives one satin column along it, as wide as the bar.
        let satin = objects(&outer, &[], ClickStitch::Satin, &current);
        let [ObjectKind::Satin { geometry, .. }] = &satin[..] else {
            panic!("{satin:?}");
        };
        let widths: Vec<f64> = geometry.rungs.iter().map(|(a, b)| a.distance(*b)).collect();
        let mid = widths[widths.len() / 2];
        assert!((mid - 4.0).abs() < 0.4, "{widths:?}");
        // The center line runs along the middle of the bar.
        let line = objects(&outer, &[], ClickStitch::CenterLine, &current);
        let [ObjectKind::Running { path, .. }] = &line[..] else {
            panic!("{line:?}");
        };
        let pts: Vec<Point> = path.points().collect();
        assert!(pts.iter().all(|p| (p.y - 2.0).abs() < 0.3), "{pts:?}");
        let len = pts[0].distance(pts[pts.len() - 1]);
        assert!(len > 30.0, "{len}");
    }

    /// ADR 0213: the center line of an area with branches (an E: a stem
    /// and three arms) sews as one network, with no trim between the
    /// middle lines of the strokes.
    #[test]
    fn a_center_line_with_branches_sews_with_no_trim() {
        let pts = [
            (0.0, 0.0),
            (30.0, 0.0),
            (30.0, 4.0),
            (4.0, 4.0),
            (4.0, 18.0),
            (24.0, 18.0),
            (24.0, 22.0),
            (4.0, 22.0),
            (4.0, 36.0),
            (30.0, 36.0),
            (30.0, 40.0),
            (0.0, 40.0),
        ];
        let outer = Path::polygon(&pts.map(|(x, y)| Point::new(x, y)));
        let kinds = objects(&outer, &[], ClickStitch::CenterLine, &CurrentProperties::default());
        let [ObjectKind::Running { path, params }] = &kinds[..] else {
            panic!("{kinds:?}");
        };
        assert!(path.subpaths().len() > 1, "{path:?}");
        assert_eq!(params.pass, emb_model::RunPass::Branch);
        // The lines of a corner go on to where they cross: the corners of
        // the E are sharp.
        for corner in [Point::new(2.0, 2.0), Point::new(2.0, 38.0)] {
            assert!(path.points().any(|q| q.distance(corner) < 0.1), "{corner:?} {path:?}");
        }
        let mut d = emb_model::Design::new("E");
        let t = d.add_thread("t", emb_model::Rgb(0, 0, 0));
        d.add_object(t, kinds[0].clone());
        let p = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
        // No trim between the first and the last stitch.
        let recs = &p.stitches.records;
        let last = recs
            .iter()
            .rposition(|r| r.kind == emb_model::StitchKind::Stitch)
            .unwrap();
        let trims = recs[..last]
            .iter()
            .filter(|r| r.kind == emb_model::StitchKind::Trim)
            .count();
        assert_eq!(trims, 0);
        // A corner is joined one time: no segment is in two lines.
        let segments: Vec<(Point, Point)> = path
            .subpaths()
            .iter()
            .flat_map(|sp| {
                let v: Vec<Point> = sp.points().collect();
                v.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()
            })
            .collect();
        for (k, (a, b)) in segments.iter().enumerate() {
            assert!(
                !segments[k + 1..]
                    .iter()
                    .any(|(c, d)| (a, b) == (c, d) || (a, b) == (d, c)),
                "{segments:?}"
            );
        }
    }

    /// The trims between the first and the last stitch of the center line
    /// of `outer`.
    fn center_line_trims(outer: &Path) -> usize {
        let kinds = objects(outer, &[], ClickStitch::CenterLine, &CurrentProperties::default());
        let mut d = emb_model::Design::new("lines");
        let t = d.add_thread("t", emb_model::Rgb(0, 0, 0));
        for k in kinds {
            d.add_object(t, k);
        }
        let p = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
        let recs = &p.stitches.records;
        let last = recs
            .iter()
            .rposition(|r| r.kind == emb_model::StitchKind::Stitch)
            .unwrap();
        recs[..last]
            .iter()
            .filter(|r| r.kind == emb_model::StitchKind::Trim)
            .count()
    }

    /// The audit of 2026-12-11: where three strokes all end at one
    /// junction (a Y), the third end goes to the join of the other two, so
    /// the network has one part and no trim. (A star of seven arms 3 mm
    /// wide still has one trim: its middle is wider than the arms, and one
    /// arm ends farther than a width from the other lines.)
    #[test]
    fn three_strokes_that_end_at_one_junction_sew_with_no_trim() {
        for (arms, width) in [(3, 3.0), (3, 5.0), (4, 3.0)] {
            let half = width / 2.0;
            let dir = |k: usize| {
                let a = std::f64::consts::TAU * k as f64 / arms as f64;
                Point::new(emb_geom::math::cos(a), emb_geom::math::sin(a))
            };
            let mut pts = Vec::new();
            for k in 0..arms {
                let (d, e) = (dir(k), dir((k + 1) % arms));
                let n = Point::new(-d.y, d.x);
                pts.push(d * 20.0 - n * half);
                pts.push(d * 20.0 + n * half);
                // Where the side of this arm meets the side of the next.
                let b = (d + e).normalized().unwrap();
                let turn = std::f64::consts::PI / arms as f64;
                pts.push(b * (half / emb_geom::math::sin(turn)));
            }
            let outer = Path::polygon(&pts);
            assert_eq!(center_line_trims(&outer), 0, "{arms} arms, {width} mm");
        }
    }

    #[test]
    fn satin_rails_stay_in_a_bar_with_round_ends() {
        // A bar 30 mm long and 4 mm wide with half-circle ends, on a slant.
        let (a, b) = (Point::new(0.0, 10.0), Point::new(30.0, 3.0));
        let d = (b - a).normalized().unwrap();
        let n = d.perp();
        let mut pts = Vec::new();
        for (c, from) in [(b, -90.0f64), (a, 90.0)] {
            for k in 0..=12 {
                let t = (from + 15.0 * f64::from(k)).to_radians();
                pts.push(c + (d * t.cos() + n * t.sin()) * 2.0);
            }
        }
        let outer = Path::polygon(&pts);
        let satin = objects(&outer, &[], ClickStitch::Satin, &CurrentProperties::default());
        let [ObjectKind::Satin { geometry, .. }] = &satin[..] else {
            panic!("{satin:?}");
        };
        let ring = ring(&outer, true).unwrap();
        let near = |p: Point| {
            (0..ring.len())
                .map(|i| p.distance_to_segment(ring[i], ring[(i + 1) % ring.len()]))
                .fold(f64::MAX, f64::min)
        };
        for p in geometry.rail_a.points().chain(geometry.rail_b.points()) {
            // Inside: nearer to the middle line than the half width.
            let off = p.distance_to_segment(a, b);
            assert!(off <= 2.0 + 0.1 || near(p) < 0.1, "{p:?} is {off} from the middle");
        }
    }
}
