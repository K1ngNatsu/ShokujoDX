//! Tatami fill: rows of stitches at the fill angle, sewn back and forth.
//!
//! Not a port. The method is a scan-line fill with a boustrophedon cell
//! decomposition, which is common knowledge:
//!
//! 1. Turn the shape so that the rows are horizontal.
//! 2. Rows are on a grid at `(k + 0.5) * spacing` from the origin, so that the
//!    rows of two objects with the same settings line up. Each row is cut
//!    where it crosses the edge of the shape (even-odd rule).
//! 3. A row segment continues a section if it overlaps exactly one segment of
//!    the previous row, and that segment overlaps only it. Otherwise it starts
//!    a new section. In a section, each row connects to the next at one side.
//! 4. Sections are sewn back and forth. The next section is the one with the
//!    corner nearest to the needle. Travel to it goes inside the shape (`travel`),
//!    along the rows where it can (ADR 0166).
//! 5. Needle points in a row are on a grid along the row. The grid moves by
//!    `1 / staggers` of the stitch length from one row to the next, so the
//!    needle points make the diagonal tatami pattern and do not line up.
//! 6. Pull compensation makes each row longer at both ends.
//! 7. Patterned stitching (P5 Milestone 5) changes step 5: a program-split
//!    pattern puts the needle points of row `k` where row `k` of its tile
//!    says (on a grid of tile widths, so all objects line up); split lines
//!    (user split, carving stamps) add a needle point where a row crosses
//!    them, and remove grid points nearer than [`CROSS_GAP_MM`]. With user
//!    split only the crossings are used, and longer stitches get needle
//!    points at the stitch length.

use emb_geom::{Point, Transform};
use emb_model::{FillParams, RowEnds};

use crate::travel::{Sewer, Shape};

/// Settings of one tatami layer (top stitching or underlay).
#[derive(Debug, Clone, PartialEq)]
pub struct Tatami {
    pub spacing_mm: f64,
    /// Row direction in degrees. 0° is along +X; positive turns clockwise on screen.
    pub angle_deg: f64,
    pub stitch_len_mm: f64,
    /// Extra row length at each end.
    pub pull_comp_mm: f64,
    /// Rows until the needle point pattern repeats. 1 makes all needle points line up.
    pub staggers: u32,
    /// Patterned stitching: a program split or split lines.
    pub split: RowSplit,
}

/// Where the needle goes in along the rows, besides the row ends.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RowSplit {
    /// A program-split pattern: the rows of the tile (fractions of its
    /// width), and the tile width in mm.
    pub pattern: Option<(Vec<Vec<f64>>, f64)>,
    /// A pattern with artwork, distances or a place of its own, in place of
    /// `pattern` (P31, ADR 0321), and the place of its first tile (design
    /// coordinates).
    pub tiles: Option<(emb_model::split::Tiles, Point)>,
    /// Lines (design coordinates) where the rows get needle points.
    pub lines: Vec<Vec<Point>>,
    /// Needle points only at the lines (user split).
    pub only_lines: bool,
    /// Jagged edge: the ends of the rows (at the start and at the end of
    /// the angle) move in at random by up to this much.
    pub jagged_mm: (f64, f64),
    /// Accordion spacing: rows are left out so the spacing grows to this
    /// factor across the rows.
    pub accordion: Option<emb_model::Accordion>,
    /// Only the rows of one layer of a blend (P31, ADR 0327).
    pub share: Option<emb_model::RowShare>,
    /// Only some rows are sewn (a tartan stripe or a gradient color).
    pub keep: Option<RowKeep>,
    /// Each row goes there and back on the same needle points (a lace
    /// mesh), so the next row starts at the same side.
    pub double: bool,
    /// The offsets of the needle points of the rows in place of
    /// [`Tatami::staggers`].
    pub offsets: Option<emb_model::RowOffsets>,
    /// How much the grid points move at random, 0 to 1 ([`RANDOM_PART`]).
    pub random: f64,
    /// The ends of the rows. Not for `double` rows.
    pub ends: RowEnds,
    /// Extra row length at the end `u1`, in place of [`Tatami::pull_comp_mm`].
    pub pull_b_mm: Option<f64>,
    /// More extra length at both ends, in percent of the row.
    pub pull_percent: f64,
}

/// Which rows a tatami layer sews. `v` is the place of a row across the
/// rows (turned coordinates).
#[derive(Debug, Clone, PartialEq)]
pub enum RowKeep {
    /// The rows in these bands `(v0, v1)`. The sections stop at the rows
    /// that are left out, and each section starts a new needle path, so no
    /// stitch or travel goes across another stripe.
    Bands(Vec<(f64, f64)>),
    /// The rows of color `own` of a gradient from `v0` (place 0) to `v1`
    /// (place 1); see [`gradient_color`]. The rows of a section that are
    /// left out are passed along the edge.
    Gradient {
        v0: f64,
        v1: f64,
        stops: Vec<f64>,
        own: usize,
    },
}

/// The fraction part of the golden ratio: the colors of rows `k` and
/// `k + 1` come from places far apart in [0, 1), so the rows of each color
/// spread evenly.
const GOLDEN: f64 = 0.618_033_988_749_894_9;

/// The color of row `k` at place `t` of a gradient whose color `i` is at
/// place `stops[i]`. Between two stops (in order of place) the share of
/// the second color goes from 0 to 1; a row gets the second color when
/// its golden-ratio number is below that share. Each row has one color.
pub fn gradient_color(k: i64, t: f64, stops: &[f64]) -> usize {
    if stops.is_empty() {
        return 0;
    }
    let mut order: Vec<usize> = (0..stops.len()).collect();
    order.sort_by(|&a, &b| stops[a].total_cmp(&stops[b]).then(a.cmp(&b)));
    let first = order[0];
    if t.is_nan() || t <= stops[first] {
        return first;
    }
    for w in order.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (sa, sb) = (stops[a], stops[b]);
        if t <= sb {
            let share = if sb > sa { (t - sa) / (sb - sa) } else { 1.0 };
            let x = (k.rem_euclid(1 << 30) as f64 * GOLDEN).fract();
            return if x < share { b } else { a };
        }
    }
    order[order.len() - 1]
}

/// Seed of the jagged row ends.
const JAGGED_SEED: u64 = 0x4A46;

/// Seed of the random part of the needle points in the rows.
const RANDOM_SEED: u64 = 0x5257;
/// A grid point moves at random by at most this part of the stitch length to
/// each side, so a stitch is from 0.4 to 1.6 times its length.
const RANDOM_PART: f64 = 0.3;
/// Slanted ends: the two needle points of a turn become one when they are
/// not farther apart along the rows than this part of the stitch length ...
const SLANT_ALONG: f64 = 0.3;
/// ... and the rows are not farther apart than this many times the spacing.
const SLANT_ROWS: f64 = 2.5;

/// Grid points nearer than this to a split line crossing are not used, in mm.
pub const CROSS_GAP_MM: f64 = 0.5;

/// Smallest row spacing that the generator accepts, in mm.
pub const MIN_SPACING_MM: f64 = 0.1;
/// Grid points nearer than this fraction of the stitch length to a row end are not used.
const END_GAP: f64 = 0.25;

/// One row segment, in turned coordinates: row index, `v`, and the ends `u0 < u1`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Seg {
    pub k: i64,
    pub v: f64,
    pub u0: f64,
    pub u1: f64,
}

/// Row segments of the turned rings, row by row.
pub(crate) fn row_segments(rings: &[Vec<Point>], spacing: f64) -> Vec<Vec<Seg>> {
    let (mut vmin, mut vmax) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in rings.iter().flatten() {
        vmin = vmin.min(p.y);
        vmax = vmax.max(p.y);
    }
    if !vmin.is_finite() || vmin >= vmax {
        return Vec::new();
    }
    let k0 = (vmin / spacing - 0.5).floor() as i64;
    let k1 = (vmax / spacing - 0.5).ceil() as i64;
    let mut rows = Vec::new();
    let mut xs: Vec<f64> = Vec::new();
    for k in k0..=k1 {
        let v = (k as f64 + 0.5) * spacing;
        xs.clear();
        for r in rings {
            for i in 0..r.len() {
                let (a, b) = (r[i], r[(i + 1) % r.len()]);
                if (a.y > v) != (b.y > v) {
                    xs.push(a.x + (v - a.y) * (b.x - a.x) / (b.y - a.y));
                }
            }
        }
        xs.sort_by(f64::total_cmp);
        let segs: Vec<Seg> = xs
            .as_chunks::<2>()
            .0
            .iter()
            .filter(|c| c[1] - c[0] > 1e-9)
            .map(|c| Seg {
                k,
                v,
                u0: c[0],
                u1: c[1],
            })
            .collect();
        rows.push(segs);
    }
    rows
}

/// Groups row segments into sections (see the module comment, step 3).
pub(crate) fn sections(rows: Vec<Vec<Seg>>) -> Vec<Vec<Seg>> {
    let mut out: Vec<Vec<Seg>> = Vec::new();
    // For each segment of the previous row: its section.
    let mut prev: Vec<(Seg, usize)> = Vec::new();
    for row in rows {
        let overlaps = |a: &Seg, b: &Seg| a.u0 < b.u1 && b.u0 < a.u1;
        let mut next = Vec::with_capacity(row.len());
        for s in &row {
            let above: Vec<usize> = (0..prev.len()).filter(|&i| overlaps(&prev[i].0, s)).collect();
            let section = match above.as_slice() {
                [i] if row.iter().filter(|t| overlaps(&prev[*i].0, t)).count() == 1 => prev[*i].1,
                _ => {
                    out.push(Vec::new());
                    out.len() - 1
                }
            };
            out[section].push(*s);
            next.push((*s, section));
        }
        prev = next;
    }
    out
}

/// Needle points of one row from `ua` to `ub` (`u` values; both ends
/// included). `lines` are the split lines in row coordinates.
fn row_points(seg: &Seg, ua: f64, ub: f64, t: &Tatami, lines: &[Vec<Point>], out: &mut Vec<Point>) {
    let len = t.stitch_len_mm;
    let gap = END_GAP * len;
    let (lo, hi) = (ua.min(ub) + gap, ua.max(ub) - gap);
    let mut us: Vec<f64> = Vec::new();
    if lo < hi && !t.split.only_lines {
        match &t.split.pattern {
            _ if t.split.tiles.is_some() => {
                if let Some((tiles, at)) = &t.split.tiles {
                    let k = seg.k - (at.y / t.spacing_mm).round() as i64;
                    let ends = (lo - at.x, hi - at.x);
                    tiles.points(k, seg.v - at.y, t.spacing_mm, len, ends, &mut us);
                    us.iter_mut().for_each(|u| *u += at.x);
                }
            }
            Some((rows, w)) if !rows.is_empty() && *w > 0.0 => {
                let row = &rows[seg.k.rem_euclid(rows.len() as i64) as usize];
                let (n0, n1) = ((lo / w).floor() as i64 - 1, (hi / w).ceil() as i64);
                for n in n0..=n1 {
                    us.extend(row.iter().map(|f| (n as f64 + f) * w).filter(|u| *u >= lo && *u <= hi));
                }
            }
            _ => {
                let phase = match &t.split.offsets {
                    Some(o) => o.phase(seg.k),
                    None => seg.k.rem_euclid(i64::from(t.staggers.max(1))) as f64 / f64::from(t.staggers.max(1)),
                };
                let n0 = (lo / len - phase).ceil() as i64;
                let n1 = (hi / len - phase).floor() as i64;
                us.extend((n0..=n1).map(|n| (n as f64 + phase) * len));
                if t.split.random > 0.0 {
                    let far = 2.0 * RANDOM_PART * len * t.split.random;
                    for (u, n) in us.iter_mut().zip(n0..) {
                        let key = (seg.k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ n as u64;
                        *u = (*u + far * (crate::effects::hash01(RANDOM_SEED, key) - 0.5)).clamp(lo, hi);
                    }
                }
            }
        }
    }
    // Where the row crosses the split lines.
    let (a, b) = (ua.min(ub), ua.max(ub));
    let mut cross: Vec<f64> = Vec::new();
    for l in lines {
        for w in l.windows(2) {
            let (p, q) = (w[0], w[1]);
            if (p.y - seg.v) * (q.y - seg.v) <= 0.0 && p.y != q.y {
                let u = p.x + (seg.v - p.y) / (q.y - p.y) * (q.x - p.x);
                if u > a + CROSS_GAP_MM && u < b - CROSS_GAP_MM {
                    cross.push(u);
                }
            }
        }
    }
    if !cross.is_empty() {
        us.retain(|u| cross.iter().all(|c| (u - c).abs() > CROSS_GAP_MM));
        us.extend(cross);
    }
    us.sort_by(f64::total_cmp);
    us.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
    if t.split.only_lines {
        // No stitch longer than the stitch length.
        let mut all = vec![a];
        all.extend(us.iter().copied());
        all.push(b);
        us.clear();
        for w in all.windows(2) {
            let n = ((w[1] - w[0]) / len).ceil().max(1.0) as usize;
            us.extend((1..n).map(|k| w[0] + (w[1] - w[0]) * k as f64 / n as f64));
            if w[1] < b {
                us.push(w[1]);
            }
        }
    }
    out.push(Point::new(ua, seg.v));
    let grid = us.into_iter().map(|u| Point::new(u, seg.v));
    if ua < ub {
        out.extend(grid);
    } else {
        out.extend(grid.rev());
    }
    out.push(Point::new(ub, seg.v));
}

/// Where a section starts if it is sewn from `last_row_first` and `right_first`.
fn corner(sec: &[Seg], last_row_first: bool, right_first: bool, t: &Tatami) -> Point {
    let s = if last_row_first { sec[sec.len() - 1] } else { sec[0] };
    let (l, r) = row_ends(&s, t);
    Point::new(if right_first { r } else { l }, s.v)
}

/// The largest pull compensation of a row, mm (`object::too_large` refuses
/// an object before that).
const MAX_PULL_MM: f64 = 1000.0;

/// The ends of a row with pull compensation.
fn row_ends(s: &Seg, t: &Tatami) -> (f64, f64) {
    // (A pull that is not a number is none; an infinite one would give a row
    // with no end.)
    let pull = |v: f64| if v.is_finite() { v.clamp(0.0, MAX_PULL_MM) } else { 0.0 };
    let a = pull(t.pull_comp_mm);
    let b = t.split.pull_b_mm.map_or(a, pull);
    let more = if t.split.pull_percent > 0.0 {
        ((s.u1 - s.u0) * t.split.pull_percent / 100.0).min(FillParams::MAX_PERCENT_PULL_MM)
    } else {
        0.0
    };
    (s.u0 - (a + more), s.u1 + (b + more))
}

/// A row that is ready to sew, in turned coordinates.
struct Row {
    seg: Seg,
    pts: Vec<Point>,
}

/// Slanted ends: of the two needle points of each turn, the one nearer to
/// the edge stays. The row after goes on from there at a slant, or the row
/// before goes there. Where the edge runs almost along the rows (the points
/// are far apart), both stay.
fn slant(rows: &mut [Row], t: &Tatami) {
    for i in 1..rows.len() {
        let (before, after) = rows.split_at_mut(i);
        let (prev, next) = (&mut before[i - 1], &mut after[0]);
        let (Some(&e), Some(&s)) = (prev.pts.last(), next.pts.first()) else {
            continue;
        };
        if (e.x - s.x).abs() > SLANT_ALONG * t.stitch_len_mm || (e.y - s.y).abs() > SLANT_ROWS * t.spacing_mm {
            continue;
        }
        // The side of the turn: the right end of the rows or the left one.
        let right = e.x > 0.5 * (prev.seg.u0 + prev.seg.u1);
        let next_out = if right { s.x > e.x } else { s.x < e.x };
        if next_out && prev.pts.len() > 1 {
            prev.pts.pop();
        } else if next.pts.len() > 1 {
            next.pts.remove(0);
        }
    }
}

/// What sews before the rows of a section (its underlay).
pub trait BeforeSection<'a> {
    /// Sews under `part`, the shape of the section.
    fn sew(&self, part: &Shape, sewer: &mut Sewer<'a>);
}

/// The shape of a section: the ends of its rows, with half a row more at its
/// first and its last row.
fn section_shape(sec: &[Seg], spacing: f64, from_rows: &Transform) -> Shape {
    let (Some(first), Some(last)) = (sec.first(), sec.last()) else {
        return Shape { regions: Vec::new() };
    };
    let half = if last.v < first.v { -spacing } else { spacing } / 2.0;
    let mut ring = vec![
        Point::new(first.u1, first.v - half),
        Point::new(first.u0, first.v - half),
    ];
    ring.extend(sec.iter().map(|s| Point::new(s.u0, s.v)));
    ring.extend([Point::new(last.u0, last.v + half), Point::new(last.u1, last.v + half)]);
    ring.extend(sec.iter().rev().map(|s| Point::new(s.u1, s.v)));
    let line = emb_geom::Polyline {
        points: ring.into_iter().map(|p| from_rows.apply(p)).collect(),
        closed: true,
    };
    Shape::new(&[line], &[])
}

/// Sews a tatami layer over `shape`. The first section starts at the corner
/// nearest to the needle (or to `entry` if nothing is sewn yet). If `exit` is
/// set, the section that can end nearest to it is sewn last, ending there.
pub fn sew_tatami(shape: &Shape, t: &Tatami, entry: Point, exit: Option<Point>, sewer: &mut Sewer) {
    sew_tatami_with(shape, t, entry, exit, sewer, None);
}

/// As [`sew_tatami`]; `before` sews before the rows of each section (its
/// underlay). The rows of the section then start at the corner from which
/// they end nearest to the next section: the way to that corner is under
/// the rows, and the way on from their end would be on top of them.
pub fn sew_tatami_with<'a>(
    shape: &Shape,
    t: &Tatami,
    entry: Point,
    exit: Option<Point>,
    sewer: &mut Sewer<'a>,
    before: Option<&dyn BeforeSection<'a>>,
) {
    let mut t = Tatami {
        spacing_mm: t.spacing_mm.max(MIN_SPACING_MM),
        stitch_len_mm: t.stitch_len_mm.max(crate::running::MIN_SETTING_MM),
        ..t.clone()
    };
    let to_rows = Transform::rotate_deg(-t.angle_deg);
    if let Some((_, at)) = &mut t.split.tiles {
        *at = to_rows.apply(*at);
    }
    let from_rows = Transform::rotate_deg(t.angle_deg);
    let rings: Vec<Vec<Point>> = shape
        .rings()
        .map(|r| r.iter().map(|p| to_rows.apply(*p)).collect())
        .collect();
    let lines: Vec<Vec<Point>> = t
        .split
        .lines
        .iter()
        .map(|l| l.iter().map(|p| to_rows.apply(*p)).collect())
        .collect();
    let mut rows = row_segments(&rings, t.spacing_mm);
    match &t.split.keep {
        None => {}
        Some(RowKeep::Bands(bands)) => {
            for row in &mut rows {
                if let Some(v) = row.first().map(|s| s.v)
                    && !bands.iter().any(|(a, b)| v >= *a && v < *b)
                {
                    // An empty row stops the sections.
                    row.clear();
                }
            }
        }
        Some(RowKeep::Gradient { v0, v1, stops, own }) => {
            rows.retain(|row| {
                row.first().is_some_and(|s| {
                    let tt = if v1 != v0 { (s.v - v0) / (v1 - v0) } else { 0.0 };
                    gradient_color(s.k, tt, stops) == *own
                })
            });
        }
    }
    if let Some(a) = &t.split.accordion {
        // Keep a row when it is the accordion spacing from the row kept before.
        let (v0, v1) = rows
            .iter()
            .flatten()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| {
                (lo.min(s.v), hi.max(s.v))
            });
        let mut last = f64::NEG_INFINITY;
        rows.retain(|row| {
            let Some(v) = row.first().map(|s| s.v) else {
                return false;
            };
            let tt = if v1 > v0 { (v - v0) / (v1 - v0) } else { 0.0 };
            let keep = v - last >= t.spacing_mm * a.factor(tt) - 1e-9;
            if keep {
                last = v;
            }
            keep
        });
    }
    if let Some(share) = &t.split.share {
        // The rows have the same numbers in each layer.
        let ends = rows.iter().flatten().map(|s| (s.k, s.v));
        let (first, last) = ends.fold(((i64::MAX, 0.0), (i64::MIN, 0.0)), |(a, b), s| {
            (if s.0 < a.0 { s } else { a }, if s.0 > b.0 { s } else { b })
        });
        rows.retain(|row| {
            row.first().is_some_and(|s| {
                let tt = if last.1 != first.1 {
                    (s.v - first.1) / (last.1 - first.1)
                } else {
                    0.0
                };
                share.sews(s.k - first.0, last.0 - first.0, tt)
            })
        });
    }
    let mut todo = sections(rows);
    // The rows to sew last, and how, if an exit is set: the row end nearest
    // to the exit. If that row is inside a section, the section is split
    // there, so the last part can end on that row.
    let mut last = None;
    if let Some(x) = exit.map(|x| to_rows.apply(x)) {
        let mut best = (f64::INFINITY, 0, 0, false);
        for (i, sec) in todo.iter().enumerate() {
            for (r, seg) in sec.iter().enumerate() {
                let (left_end, right_end) = row_ends(seg, &t);
                for right in [false, true] {
                    let end = Point::new(if right { right_end } else { left_end }, seg.v);
                    let d = end.distance(x);
                    if d < best.0 {
                        best = (d, i, r, right);
                    }
                }
            }
        }
        if best.0.is_finite() {
            let (_, i, r, ends_right) = best;
            let mut sec = todo.remove(i);
            // The larger part is sewn last and ends on row `r`; the rest is sewn before.
            let mut chunk = if 2 * r >= sec.len() {
                let rest = sec.split_off(r + 1);
                std::mem::replace(&mut sec, rest)
            } else {
                let mut chunk = sec.split_off(r);
                chunk.reverse();
                chunk
            };
            if !sec.is_empty() {
                todo.push(sec);
            }
            // Rows alternate, so the start side follows from the end side and the row count.
            let right_first = !ends_right != chunk.len().is_multiple_of(2);
            chunk.shrink_to_fit();
            last = Some((chunk, false, right_first));
        }
    }
    // Travel between the sections goes along the rows where it can: these
    // rows, or the rows that the sewer has (the top rows of a fill, for its
    // underlay).
    let rows_before = sewer.rows;
    if sewer.rows.is_none() {
        sewer.rows = Some(from_rows.apply_vector(Point::new(1.0, 0.0)));
    }
    while !todo.is_empty() || last.is_some() {
        let ends_at_exit = todo.is_empty();
        // The nearest corner of a section to `at`: (distance, last row
        // first, right end first).
        let nearest = |sec: &[Seg], at: Point| {
            let mut best = (f64::INFINITY, false, false);
            for (last_first, right_first) in [(false, false), (false, true), (true, false), (true, true)] {
                let d = corner(sec, last_first, right_first, &t).distance(at);
                if d < best.0 {
                    best = (d, last_first, right_first);
                }
            }
            best
        };
        let (mut sec, mut last_first, mut right) = if todo.is_empty() {
            last.take().expect("checked above")
        } else {
            let at = to_rows.apply(sewer.needle().unwrap_or(entry));
            // The nearest corner of all sections. Ties go to the first, so the result is deterministic.
            let mut best = (f64::INFINITY, 0, false, false);
            for (i, sec) in todo.iter().enumerate() {
                let (d, last_first, right_first) = nearest(sec, at);
                if d < best.0 {
                    best = (d, i, last_first, right_first);
                }
            }
            let (_, i, last_first, right) = best;
            (todo.remove(i), last_first, right)
        };
        if let Some(before) = before {
            let from = sewer.needle();
            before.sew(&section_shape(&sec, t.spacing_mm, &from_rows), sewer);
            let to = sewer.needle();
            if from != to
                && !ends_at_exit
                && let Some(at) = to
            {
                (_, last_first, right) = nearest(&sec, to_rows.apply(at));
                let mut best = f64::INFINITY;
                for (start_last, start_right) in [
                    (last_first, right),
                    (last_first, !right),
                    (!last_first, right),
                    (!last_first, !right),
                ] {
                    // The rows go there and back, one after the other.
                    let odd = t.split.double || !sec.len().is_multiple_of(2);
                    let end_right = start_right == odd;
                    let end = corner(&sec, !start_last, end_right, &t);
                    let d = todo.iter().map(|s| nearest(s, end).0).fold(f64::INFINITY, f64::min);
                    if d < best {
                        (best, last_first, right) = (d, start_last, start_right);
                    }
                }
            }
        }
        if last_first {
            sec.reverse();
        }
        let mut ready: Vec<Row> = Vec::with_capacity(sec.len());
        for seg in &sec {
            let (mut l, mut r) = row_ends(seg, &t);
            if t.split.jagged_mm.0 > 0.0 || t.split.jagged_mm.1 > 0.0 {
                let most = (r - l) * 0.3;
                let (ja, jb) = (t.split.jagged_mm.0.min(most), t.split.jagged_mm.1.min(most));
                let key = (seg.k as u64).wrapping_mul(2654435761) ^ seg.u0.to_bits();
                l += ja * crate::effects::hash01(JAGGED_SEED, key);
                r -= jb * crate::effects::hash01(JAGGED_SEED, key ^ 1);
            }
            if let RowEnds::Staggered { short_mm } = t.split.ends
                && seg.k.rem_euclid(2) == 1
                && short_mm > 0.0
            {
                let short = short_mm.min((r - l) * 0.3);
                l += short;
                r -= short;
            }
            let (ua, ub) = if right { (r, l) } else { (l, r) };
            let mut pts = Vec::new();
            row_points(seg, ua, ub, &t, &lines, &mut pts);
            ready.push(Row { seg: *seg, pts });
            if !t.split.double {
                right = !right;
            }
        }
        if t.split.ends == RowEnds::Slanted && !t.split.double {
            slant(&mut ready, &t);
        }
        for (i, Row { seg, pts }) in ready.iter().enumerate() {
            let (Some(first), Some(last)) = (pts.first(), pts.last()) else {
                continue;
            };
            // The ends of the row on the outline: the travel goes there.
            let edge = |p: &Point| from_rows.apply(Point::new(p.x.clamp(seg.u0, seg.u1), seg.v));
            // The step from the previous row goes along the edge. Where the
            // edge bends inward, the step goes around it as travel.
            if i > 0 && t.split.ends == RowEnds::Slanted {
                // A stitch at a row end can be 1.25 times longer, and a slant
                // adds up to SLANT_ALONG.
                let longest = (1.0 + END_GAP + SLANT_ALONG) * t.stitch_len_mm + t.spacing_mm;
                sewer.slant_to_row(from_rows.apply(*first), edge(first), longest);
            } else if i > 0 {
                sewer.step_to_row(from_rows.apply(*first), edge(first));
            } else if matches!(t.split.keep, Some(RowKeep::Bands(_))) {
                sewer.jump_to(from_rows.apply(*first));
            } else {
                sewer.go_to_row(from_rows.apply(*first), edge(first));
            }
            sewer.stitch(pts[1..].iter().map(|p| from_rows.apply(*p)));
            if t.split.double {
                sewer.stitch(pts.iter().rev().skip(1).map(|p| from_rows.apply(*p)));
                sewer.end_row(edge(first));
            } else {
                sewer.end_row(edge(last));
            }
        }
    }
    sewer.rows = rows_before;
}

#[cfg(test)]
mod tests {
    use emb_geom::{Path, Polyline};

    use super::*;
    use crate::travel::Travel;

    fn tatami(angle: f64) -> Tatami {
        Tatami {
            spacing_mm: 0.4,
            angle_deg: angle,
            stitch_len_mm: 3.5,
            pull_comp_mm: 0.0,
            staggers: 4,
            split: RowSplit::default(),
        }
    }

    fn sew(shape: &Shape, t: &Tatami) -> Vec<Vec<Point>> {
        let travel = Travel::new(shape);
        let mut s = Sewer::new(&travel, 3.0);
        sew_tatami(shape, t, Point::new(-100.0, -100.0), None, &mut s);
        s.finish()
    }

    fn square(s: f64) -> Shape {
        Shape::new(
            &Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(s, s))).flatten(0.05),
            &[],
        )
    }

    #[test]
    fn square_rows_cover_the_shape() {
        let runs = sew(&square(10.0), &tatami(0.0));
        assert_eq!(runs.len(), 1);
        let pts = &runs[0];
        // 25 rows at 0.2, 0.6, ... 9.8.
        let mut ys: Vec<i64> = pts.iter().map(|p| (p.y * 10.0).round() as i64).collect();
        ys.dedup();
        assert_eq!(ys.len(), 25);
        assert_eq!(ys[0], 2);
        // Starts at the corner nearest to the entry. Grid points near a row
        // end are not used, so a stitch at a row end can be 1.25 times longer.
        assert_eq!(pts[0], Point::new(0.0, 0.2));
        for w in pts.windows(2) {
            assert!(w[0].distance(w[1]) <= 3.5 * (1.0 + END_GAP) + 1e-9, "{w:?}");
        }
        assert!(pts.iter().all(|p| p.x >= -1e-9 && p.x <= 10.0 + 1e-9));
    }

    /// The needle points of the rows of `runs`, row by row (rows at angle 0).
    fn rows_of(runs: &[Vec<Point>]) -> Vec<(i64, Vec<f64>)> {
        let mut out: Vec<(i64, Vec<f64>)> = Vec::new();
        for p in runs.iter().flatten() {
            let k = (p.y / 0.4 - 0.5).round() as i64;
            match out.last_mut() {
                Some((j, us)) if *j == k => us.push(p.x),
                _ => out.push((k, vec![p.x])),
            }
        }
        out
    }

    /// P25 Milestone 3: the standard offsets as a setting are the stitches
    /// with no setting, to the bit; other steps, a list and wrong numbers.
    #[test]
    fn row_offsets_move_the_needle_points() {
        use emb_model::RowOffsets;
        let with = |o: RowOffsets| {
            let mut t = tatami(0.0);
            t.split.offsets = Some(o);
            sew(&square(20.0), &t)
        };
        assert_eq!(with(RowOffsets::default()), sew(&square(20.0), &tatami(0.0)));
        let step = |f, b| RowOffsets::Step {
            forward_percent: f,
            back_percent: b,
        };
        // 50 and 10: the rows are at 0, 50, 60, 110, 120 ...
        let phases: Vec<i64> = (0..5)
            .map(|k| (step(50.0, 10.0).phase(k) * 100.0).round() as i64)
            .collect();
        assert_eq!(phases, [0, 50, 60, 10, 20]);
        let list = RowOffsets::List {
            offsets_percent: vec![0.0, 50.0, 25.0],
        };
        for (k, us) in rows_of(&with(list.clone())) {
            for u in &us[1..us.len() - 1] {
                let phase = (u / 3.5 - list.phase(k)).rem_euclid(1.0);
                assert!(!(1e-6..=1.0 - 1e-6).contains(&phase), "row {k}: {u}");
            }
        }
        for o in [
            step(f64::NAN, 1.0),
            step(1e300, 1e300),
            step(-30.0, -1e9),
            RowOffsets::List {
                offsets_percent: Vec::new(),
            },
            RowOffsets::List {
                offsets_percent: vec![f64::INFINITY, -20.0],
            },
        ] {
            assert!((-9..9).all(|k| (0.0..1.0).contains(&o.phase(k))), "{o:?}");
            let far = with(o)[0].windows(2).map(|w| w[0].distance(w[1])).fold(0.0, f64::max);
            assert!(far <= 3.5 * (1.0 + END_GAP) + 1e-9);
        }
    }

    /// The random part gives the same needle points each time, and no
    /// stitch is much shorter or longer than its length.
    #[test]
    fn the_random_part_is_the_same_each_time() {
        let mut t = tatami(0.0);
        t.split.random = 1.0;
        let runs = sew(&square(40.0), &t);
        assert_eq!(runs, sew(&square(40.0), &t));
        assert_ne!(runs, sew(&square(40.0), &tatami(0.0)));
        for (_, us) in rows_of(&runs) {
            for w in us.windows(2) {
                let d = (w[1] - w[0]).abs() / 3.5;
                assert!((0.2..1.6).contains(&d), "{d}");
            }
        }
    }

    /// Slanted ends: one needle point at each turn, and the edge keeps its
    /// place also where it is not square to the rows.
    #[test]
    fn slanted_ends_have_one_needle_point_at_each_turn() {
        let mut t = tatami(0.0);
        t.split.ends = RowEnds::Slanted;
        let square_ends = sew(&square(20.0), &tatami(0.0));
        let runs = sew(&square(20.0), &t);
        assert_eq!(runs.len(), 1);
        // 50 rows: 49 turns, one point less at each.
        assert_eq!(square_ends[0].len() - runs[0].len(), 49);
        assert!(runs[0].iter().all(|p| p.x >= -1e-9 && p.x <= 20.0 + 1e-9));
        // A diamond, and a narrow column (rows of one stitch).
        for ring in [
            vec![(10.0, 0.0), (20.0, 10.0), (10.0, 20.0), (0.0, 10.0)],
            vec![(0.0, 0.0), (2.0, 0.0), (2.0, 20.0), (0.0, 20.0)],
        ] {
            let line = Polyline {
                points: ring.iter().map(|&(x, y)| Point::new(x, y)).collect(),
                closed: true,
            };
            let shape = Shape::new(&[line], &[]);
            let runs = sew(&shape, &t);
            assert_eq!(runs.len(), 1);
            for w in runs[0].windows(2) {
                assert!(w[0].distance(w[1]) < 3.5 * 1.6, "{w:?}");
            }
            // At each turn the point nearer to the edge is there.
            for side in [1.0, -1.0] {
                let far = |r: &[Vec<Point>], y: f64| {
                    r.iter()
                        .flatten()
                        .filter(|p| (p.y - y).abs() < 0.41)
                        .map(|p| p.x * side)
                        .fold(f64::NEG_INFINITY, f64::max)
                };
                let whole = sew(&shape, &tatami(0.0));
                for y in [4.0, 8.0, 12.0, 16.0] {
                    assert!((far(&runs, y) - far(&whole, y)).abs() < 0.41, "{y}");
                }
            }
        }
    }

    /// Staggered ends: each second row is shorter; the pull compensation
    /// for each end and in percent.
    #[test]
    fn staggered_ends_and_pull_for_each_end() {
        let mut t = tatami(0.0);
        t.split.ends = RowEnds::Staggered { short_mm: 0.6 };
        for (k, us) in rows_of(&sew(&square(20.0), &t)) {
            let (lo, hi) = us
                .iter()
                .fold((99.0, -99.0), |(l, h): (f64, f64), u| (l.min(*u), h.max(*u)));
            let short = if k % 2 == 1 { 0.6 } else { 0.0 };
            assert!(
                (lo - short).abs() < 1e-9 && (hi - 20.0 + short).abs() < 1e-9,
                "{k} {lo} {hi}"
            );
        }
        let mut t = tatami(0.0);
        t.pull_comp_mm = 0.2;
        t.split.pull_b_mm = Some(0.5);
        t.split.pull_percent = 1.0;
        for (_, us) in rows_of(&sew(&square(20.0), &t)) {
            let (lo, hi) = us
                .iter()
                .fold((99.0, -99.0), |(l, h): (f64, f64), u| (l.min(*u), h.max(*u)));
            assert!((lo + 0.4).abs() < 1e-9 && (hi - 20.7).abs() < 1e-9, "{lo} {hi}");
        }
        t.split.pull_percent = 1e9;
        let far = sew(&square(20.0), &t)[0].iter().map(|p| p.x).fold(0.0, f64::max);
        assert!((far - 20.0 - 0.5 - FillParams::MAX_PERCENT_PULL_MM).abs() < 1e-9);
    }

    /// All the settings of the rows on a shape with a notch and a hole: the
    /// needle path stays in the shape.
    #[test]
    fn row_settings_keep_the_needle_path_in_the_shape() {
        let outer: Vec<Point> = [
            (0.0, 0.0),
            (30.0, 0.0),
            (30.0, 20.0),
            (18.0, 20.0),
            (15.0, 6.0),
            (12.0, 20.0),
            (0.0, 20.0),
        ]
        .iter()
        .map(|&(x, y)| Point::new(x, y))
        .collect();
        let outer = Polyline {
            points: outer,
            closed: true,
        };
        let hole = Path::ellipse(Point::new(6.0, 10.0), 3.0, 4.0).flatten(0.05);
        let shape = Shape::new(&[outer], &hole);
        let travel = Travel::new(&shape);
        for angle in [0.0, 37.0, 90.0] {
            for ends in [RowEnds::Square, RowEnds::Slanted, RowEnds::Staggered { short_mm: 1.0 }] {
                let mut t = tatami(angle);
                t.split.ends = ends;
                t.split.random = 1.0;
                let runs = sew(&shape, &t);
                assert_eq!(runs.len(), 1, "{angle} {ends:?}");
                for w in runs[0].windows(2) {
                    assert!(travel.visible(w[0], w[1]), "{angle} {ends:?}: {w:?}");
                }
            }
        }
    }

    #[test]
    fn needle_points_are_staggered() {
        let runs = sew(&square(20.0), &tatami(0.0));
        let row = |y: f64| -> Vec<f64> {
            runs[0]
                .iter()
                .filter(|p| (p.y - y).abs() < 1e-9 && p.x > 0.5 && p.x < 19.5)
                .map(|p| p.x)
                .collect()
        };
        let (a, b) = (row(0.2), row(0.6));
        assert!(!a.is_empty() && !b.is_empty());
        // Consecutive rows are shifted by a quarter of the stitch length.
        let shift = (b.iter().copied().fold(f64::INFINITY, f64::min) - a.iter().copied().fold(f64::INFINITY, f64::min))
            .rem_euclid(3.5);
        assert!(
            (shift - 0.875).abs() < 1e-9 || (shift - 3.5 + 0.875).abs() < 1e-9,
            "{shift}"
        );
    }

    #[test]
    fn angle_turns_the_rows() {
        let runs = sew(&square(10.0), &tatami(90.0));
        // Vertical rows: the needle points of a row have one x value.
        let xs: std::collections::BTreeSet<i64> = runs[0].iter().map(|p| (p.x * 10.0).round() as i64).collect();
        assert_eq!(xs.len(), 25);
    }

    #[test]
    fn a_hole_makes_sections_with_travel_inside() {
        let outer = Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(30.0, 30.0))).flatten(0.05);
        let hole = Path::ellipse(Point::new(15.0, 15.0), 6.0, 6.0).flatten(0.05);
        let shape = Shape::new(&outer, &hole);
        let runs = sew(&shape, &tatami(0.0));
        assert_eq!(runs.len(), 1, "one needle path, joined by travel");
        // No needle point in the hole, and no stitch crosses it. (A step
        // along the edge of the hole can cut a corner of the flattened circle.)
        let c = Point::new(15.0, 15.0);
        for w in runs[0].windows(2) {
            assert!(w[1].distance(c) >= 6.0 - 0.06, "{:?}", w[1]);
            assert!(w[0].midpoint(w[1]).distance(c) >= 6.0 - 0.06, "{w:?}");
        }
    }

    /// The travel between the sections of a fill with holes goes along the
    /// rows and the edge: no travel stitch inside the fill crosses a row
    /// sewn before it (it would show on top), and few cross rows sewn
    /// after it (a ridge under them). A disc with a hexagon hole at 45° (the
    /// sketch badge) and a box with two round holes at 0°.
    #[test]
    fn travel_between_sections_goes_along_the_rows() {
        let hexagon: Vec<Point> = (0..6)
            .map(|i| {
                let (s, c) = emb_geom::math::sin_cos_deg(60.0 * f64::from(i) + 30.0);
                Point::new(15.0 * c, 15.0 * s)
            })
            .collect();
        let cases = [
            (
                Path::ellipse(Point::ZERO, 39.0, 39.0),
                vec![Path::polygon(&hexagon)],
                45.0,
            ),
            (
                Path::rounded_rect(
                    emb_geom::BBox::new(Point::new(-35.0, -25.0), Point::new(35.0, 25.0)),
                    6.0,
                ),
                vec![
                    Path::ellipse(Point::new(-16.0, 0.0), 8.0, 8.0),
                    Path::ellipse(Point::new(16.0, 0.0), 8.0, 8.0),
                ],
                0.0,
            ),
        ];
        for (outer, holes, angle) in cases {
            let outer = outer.flatten(0.05);
            let holes: Vec<Polyline> = holes.iter().flat_map(|h| h.flatten(0.05)).collect();
            let shape = Shape::new(&outer, &holes);
            let edges: Vec<(Point, Point)> = outer
                .iter()
                .chain(&holes)
                .flat_map(|p| (0..p.points.len()).map(|i| (p.points[i], p.points[(i + 1) % p.points.len()])))
                .collect();
            let runs = sew(&shape, &tatami(angle));
            let segs: Vec<(Point, Point)> = runs.iter().flat_map(|r| r.windows(2).map(|w| (w[0], w[1]))).collect();
            let (s, c) = emb_geom::math::sin_cos_deg(angle);
            let dir = Point::new(c, s);
            let sin = |a: Point, b: Point| ((b - a).cross(dir) / a.distance(b)).abs();
            let rows: Vec<usize> = (0..segs.len())
                .filter(|&i| segs[i].0.distance(segs[i].1) > 0.5 && sin(segs[i].0, segs[i].1) < 0.1)
                .collect();
            let (mut over, mut under) = (0, 0);
            for (i, &(a, b)) in segs.iter().enumerate() {
                let inside = edges
                    .iter()
                    .all(|(p, q)| a.midpoint(b).distance_to_segment(*p, *q) > 1.0);
                if a.distance(b) < 1.0 || sin(a, b) < 0.35 || !inside {
                    continue;
                }
                for &j in &rows {
                    let crossing = Point::crossing(a, b, segs[j].0, segs[j].1)
                        .is_some_and(|(u, v)| u > 1e-6 && u < 1.0 - 1e-6 && v > 1e-6 && v < 1.0 - 1e-6);
                    if crossing {
                        if j < i {
                            over += 1;
                        } else {
                            under += 1;
                        }
                    }
                }
            }
            assert_eq!(over, 0, "travel on top of sewn rows at {angle}°");
            assert!(under <= 10, "travel under {under} rows at {angle}°");
        }
    }

    #[test]
    fn exit_sets_where_the_fill_ends() {
        let shape = square(10.0);
        let travel = Travel::new(&shape);
        for (angle, exit) in [
            (0.0, Point::new(10.0, 10.0)),
            (0.0, Point::new(0.0, 10.0)),
            (0.0, Point::new(10.0, 0.0)),
            (45.0, Point::new(9.5, 9.5)),
            (45.0, Point::new(0.5, 9.5)),
        ] {
            let mut s = Sewer::new(&travel, 3.0);
            sew_tatami(&shape, &tatami(angle), Point::new(-1.0, -1.0), Some(exit), &mut s);
            let runs = s.finish();
            let end = *runs[0].last().unwrap();
            assert!(end.distance(exit) < 0.8, "{end:?} for {exit:?} at {angle}°");
        }
    }

    #[test]
    fn pull_compensation_extends_rows() {
        let mut t = tatami(0.0);
        t.pull_comp_mm = 0.3;
        let runs = sew(&square(10.0), &t);
        let (lo, hi) = runs[0]
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.x), b.max(p.x)));
        assert!((lo + 0.3).abs() < 1e-9 && (hi - 10.3).abs() < 1e-9, "{lo} {hi}");
    }

    #[test]
    fn separate_parts_are_separate_runs() {
        let a = Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(5.0, 5.0))).flatten(0.05);
        let b = Path::rect(emb_geom::BBox::new(Point::new(20.0, 0.0), Point::new(25.0, 5.0))).flatten(0.05);
        let outers: Vec<Polyline> = a.into_iter().chain(b).collect();
        let runs = sew(&Shape::new(&outers, &[]), &tatami(0.0));
        assert_eq!(runs.len(), 2);
    }

    #[test]
    fn deterministic() {
        let shape = Shape::new(&Path::ellipse(Point::new(3.0, 4.0), 25.0, 25.0).flatten(0.05), &[]);
        let t = tatami(37.0);
        assert_eq!(sew(&shape, &t), sew(&shape, &t));
    }

    /// Needle points that are not at a row end (x away from 0 and 20).
    fn inner(runs: &[Vec<Point>]) -> Vec<Point> {
        runs.iter()
            .flatten()
            .copied()
            .filter(|p| p.x > 0.2 && p.x < 19.8)
            .collect()
    }

    #[test]
    fn a_program_split_puts_needle_points_where_the_tile_says() {
        let mut t = tatami(0.0);
        // A tile 4 mm wide: row 0 at 0.25, row 1 at 0.75.
        t.split.pattern = Some((vec![vec![0.25], vec![0.75]], 4.0));
        let pts = inner(&sew(&square(20.0), &t));
        assert!(!pts.is_empty());
        for p in &pts {
            let k = (p.y / 0.4 - 0.5).round() as i64;
            let f = (p.x / 4.0).rem_euclid(1.0);
            let want = if k.rem_euclid(2) == 0 { 0.25 } else { 0.75 };
            assert!((f - want).abs() < 1e-6, "{p:?} row {k}");
        }
    }

    /// A pattern with a center goes with the shape.
    #[test]
    fn a_split_pattern_moves_with_its_center() {
        let sewn = |x: f64| -> Vec<Vec<Point>> {
            let mut t = tatami(0.0);
            let tiles = emb_model::split::Tiles::new(&emb_model::SplitPattern::default(), 1.0);
            t.split.tiles = Some((tiles, Point::new(x, 0.0)));
            let square = emb_geom::BBox::new(Point::new(x, 0.0), Point::new(x + 20.0, 20.0));
            let shape = Shape::new(&Path::rect(square).flatten(0.05), &[]);
            let travel = Travel::new(&shape);
            let mut s = Sewer::new(&travel, 3.0);
            sew_tatami(&shape, &t, Point::new(x - 100.0, -100.0), None, &mut s);
            s.finish()
        };
        let first = sewn(0.0);
        assert!(!inner(&first).is_empty());
        for x in [40.0, -64.0] {
            let other = sewn(x);
            let (a, b): (Vec<&Point>, Vec<&Point>) =
                (first.iter().flatten().collect(), other.iter().flatten().collect());
            assert_eq!(a.len(), b.len(), "{x}");
            assert!(
                a.iter()
                    .zip(&b)
                    .all(|(p, q)| (**p + Point::new(x, 0.0)).distance(**q) < 1e-6)
            );
        }
    }

    #[test]
    fn a_user_split_sews_to_the_lines_only() {
        let mut t = tatami(0.0);
        t.stitch_len_mm = 30.0;
        t.split.lines = vec![vec![Point::new(7.0, -1.0), Point::new(13.0, 21.0)]];
        t.split.only_lines = true;
        let pts = inner(&sew(&square(20.0), &t));
        // One needle point in each row, on the line x = 7 + 6 (y + 1) / 22.
        assert!(pts.len() > 40);
        for p in &pts {
            let x = 7.0 + 6.0 * (p.y + 1.0) / 22.0;
            assert!((p.x - x).abs() < 1e-6, "{p:?}");
        }
        // With a short stitch length, longer stitches get needle points too.
        t.stitch_len_mm = 3.0;
        let fine = inner(&sew(&square(20.0), &t));
        assert!(fine.len() > pts.len() * 4);
    }

    #[test]
    fn a_stamp_line_shows_as_needle_points_in_tatami() {
        let mut t = tatami(0.0);
        t.split.lines = vec![vec![Point::new(10.0, -1.0), Point::new(10.0, 21.0)]];
        let pts = inner(&sew(&square(20.0), &t));
        // Every row has a needle point on x = 10, and none within the gap of it.
        let on = pts.iter().filter(|p| (p.x - 10.0).abs() < 1e-9).count();
        let rows = (20.0 / 0.4) as usize;
        assert!(on >= rows - 1, "{on} of {rows}");
        assert!(
            pts.iter()
                .all(|p| (p.x - 10.0).abs() < 1e-9 || (p.x - 10.0).abs() > CROSS_GAP_MM)
        );
    }

    /// The rows of a blend are counted from the first row of the shape: the
    /// same shape at another place has the same rows.
    #[test]
    fn the_rows_of_a_layer_do_not_depend_on_the_place() {
        use emb_model::{Design, FillParams, ObjectKind, Rgb, RowShare, Underlay};
        let rows = |y: f64| -> Vec<i64> {
            let mut d = Design::new("blend");
            let t = d.add_thread("a", Rgb(0, 0, 0));
            let outer = emb_geom::Path::rect(emb_geom::BBox::new(Point::new(0.0, y), Point::new(30.0, y + 20.0)));
            let mut kind = ObjectKind::Fill {
                outer,
                holes: Vec::new(),
                params: FillParams {
                    angle_deg: 0.0,
                    spacing_mm: 0.5,
                    underlay: Underlay::None,
                    ..Default::default()
                },
            };
            kind.set_share(Some(RowShare::of_layers(&[[50.0; 5]])[0]));
            let id = d.add_object(t, kind);
            let runs = crate::stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap().runs;
            // The rows with needle points in the middle of the shape.
            let inside = |q: &&Point| (5.0..25.0).contains(&q.x);
            let all = runs.iter().flat_map(|r| &r.points).filter(inside);
            let mut k: Vec<i64> = all.map(|q| ((q.y - y) / 0.5).floor() as i64).collect();
            k.sort_unstable();
            k.dedup();
            k
        };
        let first = rows(0.0);
        assert!((15..=25).contains(&first.len()), "{first:?}");
        for y in [0.5, 1.0, 1.5, 40.0] {
            assert_eq!(rows(y), first, "{y}");
        }
    }
}
