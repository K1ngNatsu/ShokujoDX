//! The shapes of one glyph, in font units: fill regions and satin strokes.

use emb_geom::region::{self, Join, Region, ring_contains};
use emb_geom::{Path, Point, Polyline};
use emb_model::{ColumnPattern, FillParams, ObjectKind, RunningParams, SatinParams};

use crate::stroke::{Strokes, strokes};

/// Satin is used in `Auto` only when the strokes cover this much of the glyph.
pub const AUTO_MIN_COVERAGE: f64 = 0.85;
/// A part of a letter of a font that its columns do not cover gets its own
/// columns if a circle of this radius fits in it, as a part of the capital
/// height (ADR 0245): 0.75 mm at 25 mm, as a hole of a shape (ADR 0240).
pub const HOLE_RADIUS_CAP: f64 = 0.03;
/// The directions that a column across a hole with almost no middle line
/// can have (ADR 0245): every 22.5 degrees.
const HOLE_DIRECTIONS: usize = 8;
/// The share of a hole that its straight column must cover (ADR 0245).
const HOLE_ALONG_COVER: f64 = 0.9;
/// In `Auto`, the columns of a text with a typical width up to this (mm,
/// [`auto_stitches`]) are satin columns, and their stitches longer than
/// `SATIN_SPLIT_MM` (7 mm) are split. Wider: tatami columns (P20), rows
/// across the column that follow the stroke. The value is the longest
/// satin stitch ([`crate::quality::LONG_MM`]).
pub const AUTO_MAX_SATIN_MM: f64 = crate::quality::LONG_MM;
/// In satin text, a column wider than this (mm) is a tatami column.
pub const AUTO_ALONE_MM: f64 = 1.5 * AUTO_MAX_SATIN_MM;
/// In `Auto`, a column narrower than this in its middle (mm) sews as a run
/// (P20 Milestone 5): the narrowest satin of the fonts for small text.
pub const AUTO_MIN_SATIN_MM: f64 = crate::source::SMALL_TEXT_MIN_SATIN_MM;
/// The run of a narrow column at least this long (mm) is a bean stitch (a
/// stroke of its own); a shorter one is a single run.
pub const AUTO_BEAN_MM: f64 = 2.0;
/// The stitch length of the run of a narrow column, in mm.
pub const AUTO_RUN_STITCH_MM: f64 = 1.8;
/// The step along a column for its middle width, in mm (as the lettering
/// bench measures it).
const THIN_STEP_MM: f64 = 0.25;
/// [`thin_run`] measures a column at this many places at most (a column of
/// 5 m at [`THIN_STEP_MM`]; a stitch object is at most 3 m).
const THIN_MAX_PAIRS: f64 = 20_000.0;
/// The stitch length of the rows of a tatami column of `Auto`, in mm.
pub const AUTO_TATAMI_STITCH_MM: f64 = 3.5;
/// A part of the glyph that the strokes do not cover is broad (a stroke
/// that the first pass lost) if a circle fits in it with this radius (a
/// factor of the widest stroke) or this radius (a factor of the capital
/// height), the smaller of the two. One very wide stroke (the bowl of a
/// heavy "p") does not make a lost stem a sliver.
const BROAD_RADIUS: f64 = 0.25;
const BROAD_RADIUS_CAP: f64 = 0.035;
/// A part smaller than this part of the area of the glyph gets no strokes:
/// a notch where strokes meet, not a lost stroke.
const LEFT_MIN_PART: f64 = 0.03;
/// A stroke of the second pass is kept if it covers at least this part of
/// the area of its part; smaller ones are bits at the corners of the part.
const LEFT_MIN_SHARE: f64 = 0.15;
/// A part that is not broad is a sliver along a stroke (the stroke is a
/// little narrower than the outline there) if at least this part of its
/// edge touches the strokes. Else it is a thin stroke on its own.
const SLIVER_TOUCH: f64 = 0.3;
/// A sliver is at most this thick on average (a factor of the widest
/// stroke).
const SLIVER_THICK: f64 = 0.16;
/// The strokes of a part go this far (a factor of the widest stroke) into
/// the strokes around it, so that there is no gap at the join.
const LEFT_OVERLAP: f64 = 0.05;

#[derive(Debug, Clone, Default)]
pub struct GlyphShapes {
    /// Outer rings with their holes.
    pub fills: Vec<(Vec<Point>, Vec<Vec<Point>>)>,
    pub strokes: Strokes,
}

/// Makes each end of the column `g` that is in the letter (not on its edge:
/// there another column goes on) longer by `part` of its width, if the longer
/// end is in the letter.
fn longer_inner_ends(g: &mut emb_model::SatinGeometry, fills: &[(Vec<Point>, Vec<Vec<Point>>)], part: f64) {
    let inside = |p: Point| {
        use emb_geom::region::ring_contains;
        fills
            .iter()
            .any(|(o, holes)| ring_contains(o, p) && !holes.iter().any(|h| ring_contains(h, p)))
    };
    let line = |p: &emb_geom::Path| p.flatten(1.0).into_iter().next();
    let (Some(mut a), Some(mut b)) = (line(&g.rail_a), line(&g.rail_b)) else {
        return;
    };
    if a.closed || b.closed || a.points.len() < 2 || b.points.len() < 2 {
        return;
    }
    let mut changed = false;
    for _ in 0..2 {
        a.points.reverse();
        b.points.reverse();
        let (a0, b0) = (a.points[0], b.points[0]);
        let width = a0.distance(b0);
        let Some(across) = (b0 - a0).normalized() else { continue };
        // Out of the column: across the end, away from its other points.
        let out = across.perp();
        let back = a.points[1].midpoint(b.points[1]) - a0.midpoint(b0);
        let out = if out.dot(back) > 0.0 { out * -1.0 } else { out };
        let room = |len: f64| [0.1, 0.5, 0.9].iter().all(|&t| inside(a0.lerp(b0, t) + out * len));
        // On the edge of the letter there is nothing to overlap.
        if !room(0.05 * width) {
            continue;
        }
        if let Some(len) = [part * width, 0.5 * part * width].into_iter().find(|&l| room(l)) {
            a.points.insert(0, a0 + out * len);
            b.points.insert(0, b0 + out * len);
            changed = true;
        }
    }
    if changed {
        let path = |pts: &[Point]| {
            pts[1..]
                .iter()
                .fold(emb_geom::Path::new().move_to(pts[0]), |p, q| p.line_to(*q))
        };
        (g.rail_a, g.rail_b) = (path(&a.points), path(&b.points));
    }
}

impl GlyphShapes {
    pub fn new(rings: &[Vec<Point>], cap_height: f64) -> GlyphShapes {
        GlyphShapes::with_split(rings, cap_height, crate::stroke::Split::Off)
    }

    /// [`GlyphShapes::new`] with the outline split into strokes first
    /// (`stroke::Split::for_char` of the character of the glyph, ADR 0152).
    ///
    /// The cuts of elbows (ADR 0159), the cuts from notches that go along a
    /// stroke (ADR 0160), and then the bridges to curves (the brackets of
    /// serifs, the shoulder of an "n") and the cuts of balls, are kept only
    /// if the columns have no more faults than the split without them
    /// ([`split_faults`]): in some shapes (the bowls of a condensed font, a
    /// short hook at the end of a stroke, the stem of a heavy "n" beside its
    /// narrow counter) the pieces sew worse.
    pub fn with_split(rings: &[Vec<Point>], cap_height: f64, split: crate::stroke::Split) -> GlyphShapes {
        GlyphShapes::with_split_wide(rings, cap_height, split, false)
    }

    /// [`GlyphShapes::with_split`] with the settings `f` of the converter
    /// (P32, ADR 0341).
    pub fn with_finder(
        rings: &[Vec<Point>],
        cap_height: f64,
        split: crate::stroke::Split,
        f: crate::stroke::Finder,
    ) -> GlyphShapes {
        GlyphShapes::made(rings, cap_height, split, false, f)
    }

    /// [`GlyphShapes::with_split`], with `wide` also the wide bridges of
    /// shapes that are not letters (a wide stroke that ends on a thin one:
    /// Convert to Satin and lettering from shapes, the audit of P24). The
    /// shapes keep them only if their columns sew no worse, as the other
    /// optional links.
    pub fn with_split_wide(
        rings: &[Vec<Point>],
        cap_height: f64,
        split: crate::stroke::Split,
        wide: bool,
    ) -> GlyphShapes {
        GlyphShapes::made(rings, cap_height, split, wide, Default::default())
    }

    fn made(
        rings: &[Vec<Point>],
        cap_height: f64,
        split: crate::stroke::Split,
        wide: bool,
        finder: crate::stroke::Finder,
    ) -> GlyphShapes {
        use crate::stroke::{Optional, Split};
        let fills = regions(rings);
        // A glyph much larger than its capital height (a damaged font) is
        // not a letter, and it is not split: each piece gets a grid of the
        // largest size (`grid::MAX_SIDE`), and the measure of the faults
        // sews the columns at 25 mm for each capital height, so such a
        // glyph took ten times as long as with no split (the audit of P21).
        let side =
            emb_geom::BBox::from_points(rings.iter().flatten().copied()).map_or(0.0, |b| b.width().max(b.height()));
        let split = if side > SPLIT_MAX_CAPS * cap_height {
            Split::Off
        } else {
            split
        };
        let make = |with: Optional, wide: bool| {
            let (mut strokes, used, wide_used) =
                crate::stroke::strokes_split_wide(rings, cap_height, split, with, wide, finder);
            add_missed_strokes(&fills, &mut strokes, cap_height, None);
            tune_ends(&fills, &mut strokes, cap_height);
            untangle(&mut strokes, cap_height);
            (strokes, used, wide_used)
        };
        let mut with = Optional::ALL;
        let (mut strokes, mut used, wide_used) = make(with, wide);
        let faults = |s: &Strokes| split_faults(s, &fills, cap_height);
        let mut wide = wide;
        if wide_used {
            let (without, used_without, _) = make(with, false);
            if faults(&without) < faults(&strokes) {
                strokes = without;
                used = used_without;
                wide = false;
            }
        }
        let make = |with: Optional| {
            let (s, used, _) = make(with, wide);
            (s, used)
        };
        if used.elbows {
            let (without, _) = make(Optional { elbows: false, ..with });
            if faults(&without) < faults(&strokes) {
                strokes = without;
                with.elbows = false;
            }
        }
        if used.along {
            let (without, _) = make(Optional { along: false, ..with });
            if faults(&without) < faults(&strokes) {
                strokes = without;
                with.along = false;
            }
        }
        if used.soft {
            let (without, _) = make(Optional { soft: false, ..with });
            if faults(&without) < faults(&strokes) {
                strokes = without;
            }
        }
        // A larger overlap (P32, ADR 0341): the pieces of a split only touch.
        let more = finder.overlap - crate::stroke::Finder::default().overlap;
        if more > 1e-9 {
            for g in &mut strokes.satins {
                longer_inner_ends(g, &fills, more);
            }
        }
        GlyphShapes { fills, strokes }
    }

    pub fn is_empty(&self) -> bool {
        self.fills.is_empty()
    }

    /// Columns for the holes of a shape (lettering from shapes, Convert to
    /// Satin; ADR 0240): each part that the columns do not cover and that a
    /// circle of radius `gap` (units) fits in gets its own columns, also if
    /// the columns cover enough of the shape for `Auto`. The share of the
    /// area that the second pass of a font letter uses does not find such a
    /// part in a shape: a word in a script whose letters touch is one shape,
    /// so a hole that shows is a small part of it. The other columns stay
    /// as they are.
    pub(crate) fn fill_holes(&mut self, cap_height: f64, gap: f64) {
        let n = self.strokes.satins.len();
        add_missed_strokes(&self.fills, &mut self.strokes, cap_height, Some(gap));
        for g in &mut self.strokes.satins[n..] {
            untangle_column(g, cap_height);
        }
    }

    /// The columns for the holes of the columns `satins` in the outline of
    /// these shapes, as [`GlyphShapes::fill_holes`] makes them: for the
    /// columns of a route, whose ends the tuning changed (a round part gets
    /// one column in place of more, so the column of a hole can go). The
    /// units of `satins`, `max_width` (the widest column) and `gap` are
    /// those of `fills` (the outline at `cap_height`).
    pub(crate) fn hole_columns(
        fills: &[(Vec<Point>, Vec<Vec<Point>>)],
        satins: &[emb_model::SatinGeometry],
        cap_height: f64,
        max_width: f64,
        gap: f64,
    ) -> Vec<emb_model::SatinGeometry> {
        let mut s = Strokes {
            satins: satins.to_vec(),
            coverage: 1.0,
            max_width,
            typical_width: max_width,
        };
        add_missed_strokes(fills, &mut s, cap_height, Some(gap));
        let mut added = s.satins.split_off(satins.len());
        for g in &mut added {
            untangle_column(g, cap_height);
        }
        added
    }

    /// The faults of the columns in the outline, as the choice of a split
    /// measures them ([`split_faults`]): for the choice between the shapes
    /// of more splits (ADR 0182).
    pub(crate) fn faults(&self, cap_height: f64) -> f64 {
        split_faults(&self.strokes, &self.fills, cap_height)
    }

    /// `true` if the columns of the strokes cover enough of the glyph for
    /// `Auto` ([`AUTO_MIN_COVERAGE`]); else the letter is a fill.
    pub fn columns_cover(&self) -> bool {
        !self.strokes.satins.is_empty() && self.strokes.coverage >= AUTO_MIN_COVERAGE
    }

    /// The parts of the glyph in `Auto`, in font units: the satin columns
    /// if they cover the glyph, else fills. The layout chooses the stitch
    /// of the columns for the whole text ([`auto_stitches`]).
    pub fn auto_parts(&self) -> Vec<ObjectKind> {
        if self.columns_cover() {
            self.satin_parts()
        } else {
            self.fill_parts()
        }
    }

    /// Satin parts in font units.
    pub fn satin_parts(&self) -> Vec<ObjectKind> {
        self.strokes
            .satins
            .iter()
            .map(|g| ObjectKind::Satin {
                geometry: g.clone(),
                params: SatinParams::default(),
            })
            .collect()
    }

    /// Fill parts in font units.
    pub fn fill_parts(&self) -> Vec<ObjectKind> {
        self.fills
            .iter()
            .map(|(outer, holes)| ObjectKind::Fill {
                outer: Path::polygon(outer),
                holes: holes.iter().map(|h| Path::polygon(h)).collect(),
                params: FillParams::default(),
            })
            .collect()
    }
}

/// The stitch of the columns of a text in `Auto` (P20 Milestones 2 and 3),
/// for the parts in mm of all the letters of the text with the stitch type
/// Auto. One stitch for all, so that the letters and their strokes look
/// the same: the typical width of the satin columns of the standard type
/// (the width that half of their length is narrower than,
/// [`column_width`]) decides. Up to [`AUTO_MAX_SATIN_MM`] they stay satin
/// (their long stitches are split), and only a column wider than
/// [`AUTO_ALONE_MM`] is a tatami column; wider, all are tatami columns.
/// With `thin`, a column narrower than [`AUTO_MIN_SATIN_MM`] in its middle
/// sews as a run first ([`thin_run`], P20 Milestone 5): for the columns that
/// the stroke finder makes from the outlines of a TrueType font (the letters
/// of an embroidery font were checked at their sizes). Other parts do not
/// change.
pub fn auto_stitches(parts: &mut [&mut ObjectKind], thin: bool) {
    // A column narrower than the narrowest satin sews as a run along its
    // middle (P20 Milestone 5).
    for p in parts.iter_mut().filter(|_| thin) {
        if let ObjectKind::Satin { geometry, params } = &**p
            && params.pattern.is_satin()
            && let Some(run) = thin_run(geometry)
        {
            **p = run;
        }
    }
    let widths: Vec<Option<(f64, f64)>> = parts
        .iter()
        .map(|p| match &**p {
            ObjectKind::Satin { geometry, params } if params.pattern.is_satin() => column_measure(geometry),
            _ => None,
        })
        .collect();
    let mut sorted: Vec<(f64, f64)> = widths.iter().flatten().copied().collect();
    if sorted.is_empty() {
        return;
    }
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = sorted.iter().map(|(_, l)| l).sum::<f64>() / 2.0;
    let mut sum = 0.0;
    let typical = sorted
        .iter()
        .find(|(_, l)| {
            sum += l;
            sum >= half
        })
        .map_or(sorted[0].0, |(w, _)| *w);
    let all = typical > AUTO_MAX_SATIN_MM;
    for (p, w) in parts.iter_mut().zip(widths) {
        let Some((w, _)) = w else { continue };
        if (all || w > AUTO_ALONE_MM)
            && let ObjectKind::Satin { params, .. } = &mut **p
        {
            *params = params.with_type(ColumnPattern::Tatami {
                stitch_mm: AUTO_TATAMI_STITCH_MM,
            });
        }
    }
}

/// The run of a column (in mm) that is narrower than
/// [`AUTO_MIN_SATIN_MM`] in its middle (the width that half of its length
/// is narrower than): its middle line, a bean stitch if it is at least
/// [`AUTO_BEAN_MM`] long. `None` for a wider column.
fn thin_run(g: &emb_model::SatinGeometry) -> Option<ObjectKind> {
    let pairs = thin_pairs(g);
    if middle_of(&pairs)? >= AUTO_MIN_SATIN_MM {
        return None;
    }
    let line: Vec<Point> = pairs.iter().map(|(a, b, _)| a.lerp(*b, 0.5)).collect();
    let (first, rest) = line.split_first()?;
    let mut path = Path::new().move_to(*first);
    for p in rest {
        path = path.line_to(*p);
    }
    let long: f64 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    Some(ObjectKind::Running {
        path,
        params: RunningParams {
            stitch_length_mm: AUTO_RUN_STITCH_MM,
            repeats: if long >= AUTO_BEAN_MM { 3 } else { 1 },
            ..Default::default()
        },
    })
}

/// The width of a column in its middle, as [`thin_run`] measures it: the
/// width that half of its length is narrower than. The layout makes a
/// column of the stitch type Auto narrower than [`AUTO_MIN_SATIN_MM`] (in
/// mm) a run along its middle line.
pub(crate) fn middle_width(g: &emb_model::SatinGeometry) -> Option<f64> {
    middle_of(&thin_pairs(g))
}

/// The pairs across a column at which [`thin_run`] measures it.
fn thin_pairs(g: &emb_model::SatinGeometry) -> Vec<(Point, Point, f64)> {
    // At most `THIN_MAX_PAIRS` pairs: the time for lettering much larger
    // than a design can be went up with its height (the audit of P21).
    let long: f64 = crate::quality::column_widths(g, f64::INFINITY)
        .iter()
        .map(|(_, l)| l)
        .sum();
    crate::quality::column_pairs(g, THIN_STEP_MM.max(long / THIN_MAX_PAIRS))
}

/// The width that half of the length of the pairs is narrower than.
fn middle_of(pairs: &[(Point, Point, f64)]) -> Option<f64> {
    let mut widths: Vec<(f64, f64)> = pairs
        .iter()
        .map(|(a, b, l)| (a.distance(*b), *l))
        .filter(|(w, l)| w.is_finite() && *l > 0.0)
        .collect();
    widths.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = widths.iter().map(|(_, l)| l).sum::<f64>() / 2.0;
    let mut sum = 0.0;
    widths
        .iter()
        .find(|(_, l)| {
            sum += l;
            sum >= half
        })
        .map(|w| w.0)
}

/// The width of a column ([`column_width`]) and its length along its
/// middle.
fn column_measure(g: &emb_model::SatinGeometry) -> Option<(f64, f64)> {
    let width = column_width(g)?;
    let length: f64 = crate::quality::column_widths(g, f64::INFINITY)
        .iter()
        .map(|(_, l)| l)
        .sum();
    Some((width, length))
}

/// A column keeps its width ([`column_width`]) over at least this many
/// times the width.
pub const KEEP_LENGTH: f64 = 1.5;

/// The width of a column between its two sides (P20 Milestone 2): the
/// largest width that the column keeps over a length of [`KEEP_LENGTH`]
/// times that width. Where a column crosses another stroke or another
/// stroke meets it, its rails go into that stroke, so the column is wider
/// there over about the width of that stroke: that width does not count.
/// A column that is shorter than that (a dot) has its middle width. In the
/// units of the column; `None` if it has no width.
pub fn column_width(g: &emb_model::SatinGeometry) -> Option<f64> {
    let coarse = crate::quality::column_widths(g, f64::INFINITY);
    let total: f64 = coarse.iter().map(|(_, l)| l).sum();
    if !(total.is_finite() && total > 0.0) {
        return None;
    }
    // The width at each pair of rail points, and the length along the
    // middle of the column: where the column is wider, its rails go round
    // the wide part and are longer than the column.
    let pairs = crate::quality::column_pairs(g, total / 400.0);
    let middle: Vec<Point> = pairs.iter().map(|(a, b, _)| a.lerp(*b, 0.5)).collect();
    let mut w: Vec<(f64, f64)> = (0..pairs.len())
        .map(|i| {
            let before = middle[i.saturating_sub(1)].distance(middle[i]);
            let after = middle[i].distance(middle[(i + 1).min(middle.len() - 1)]);
            (pairs[i].0.distance(pairs[i].1), (before + after) / 2.0)
        })
        .collect();
    w.retain(|(width, len)| width.is_finite() && *width > 0.0 && *len > 0.0);
    if w.is_empty() {
        return None;
    }
    // The longest piece of the column that is at least `x` wide.
    let run = |x: f64| -> f64 {
        let (mut best, mut now) = (0.0f64, 0.0);
        for &(width, len) in &w {
            now = if width >= x { now + len } else { 0.0 };
            best = best.max(now);
        }
        best
    };
    let mut sorted: Vec<f64> = w.iter().map(|(width, _)| *width).collect();
    sorted.sort_by(f64::total_cmp);
    // The test is true for the narrowest widths and false for the widest:
    // find where it changes.
    let keeps = |x: f64| run(x) >= KEEP_LENGTH * x;
    if !keeps(sorted[0]) {
        let mut by_width = w.clone();
        by_width.sort_by(|a, b| a.0.total_cmp(&b.0));
        let half = by_width.iter().map(|(_, l)| l).sum::<f64>() / 2.0;
        let mut sum = 0.0;
        return by_width
            .iter()
            .find(|(_, l)| {
                sum += l;
                sum >= half
            })
            .map(|(width, _)| *width);
    }
    let (mut lo, mut hi): (usize, usize) = (0, sorted.len() - 1);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if keeps(sorted[mid]) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    Some(sorted[lo])
}

/// A round part of the letter (a dot) gets a column to its edge
/// ([`crate::tune::round_parts`], as the converter does for the embroidery
/// fonts; P20 Milestone 3).
fn tune_ends(fills: &[(Vec<Point>, Vec<Vec<Point>>)], s: &mut Strokes, cap_height: f64) {
    if s.satins.is_empty() {
        return;
    }
    let mut parts: Vec<ObjectKind> = s
        .satins
        .iter()
        .map(|g| ObjectKind::Satin {
            geometry: g.clone(),
            params: SatinParams::default(),
        })
        .collect();
    // The rings of the outline and the cell of the stroke finder, for the
    // rails of the columns that change.
    let rings: Vec<Vec<Point>> = fills
        .iter()
        .flat_map(|(o, h)| std::iter::once(o.clone()).chain(h.iter().cloned()))
        .collect();
    let cell = cap_height / crate::stroke::GRID_CELLS;
    if crate::tune::round_parts(&mut parts, fills, cap_height) == 0 {
        // The second pass of the stroke finder can add columns.
        crate::stroke::trim_column_ends(&mut s.satins, &rings, cell);
        return;
    }
    // The parts are the columns again (a round part can have one column
    // in place of more).
    s.satins = parts
        .into_iter()
        .filter_map(|p| match p {
            ObjectKind::Satin { geometry, .. } => Some(geometry),
            _ => None,
        })
        .collect();
    // The ends that went on into other columns stop at them again.
    crate::stroke::trim_column_ends(&mut s.satins, &rings, cell);
}

/// The outline of a satin column: rail A, then rail B back. It crosses
/// itself where the rails cross.
fn satin_ring(g: &emb_model::SatinGeometry) -> Vec<Point> {
    let a: Vec<Point> = g.rail_a.flatten(0.5).into_iter().flat_map(|p| p.points).collect();
    let b: Vec<Point> = g.rail_b.flatten(0.5).into_iter().flat_map(|p| p.points).collect();
    a.into_iter().chain(b.into_iter().rev()).collect()
}

/// The parts of the outline `fills` that the satin columns of `parts` do
/// not cover and that a circle of radius `radius` fits in, their areas (in
/// the units of `fills`): the holes that show (ADR 0240, ADR 0245).
#[cfg(test)]
pub(crate) fn holes_that_show(
    fills: &[(Vec<Point>, Vec<Vec<Point>>)],
    parts: &[ObjectKind],
    cap_height: f64,
    radius: f64,
) -> Vec<f64> {
    let glyph: Vec<Region> = fills.iter().map(|(o, h)| Region::new(o.clone(), h.clone())).collect();
    let satins: Vec<emb_model::SatinGeometry> = parts
        .iter()
        .filter_map(|p| match p {
            ObjectKind::Satin { geometry, .. } => Some(geometry.clone()),
            _ => None,
        })
        .collect();
    region::difference(&glyph, &columns_area(&satins, cap_height))
        .iter()
        .filter(|p| !region::offset(std::slice::from_ref(*p), -radius, Join::Miter).is_empty())
        .map(Region::area)
        .collect()
}

/// The area that the columns `satins` cover: the quads between the pairs
/// across each column, all the same way round (as the letter fault bench
/// measures it). The ring between the rails is not enough: a column that
/// crosses itself (the ring of an "8") goes over its crossing two times,
/// the other way round the second time, so with any fill rule the
/// crossing is open.
pub(crate) fn columns_area(satins: &[emb_model::SatinGeometry], cap_height: f64) -> Vec<Region> {
    let step = cap_height / crate::stroke::GRID_CELLS;
    let mut rings = Vec::new();
    for g in satins {
        let pairs = emb_stitch::satin::Column::new(g)
            .map(|c| c.pairs(step))
            .unwrap_or_default();
        if pairs.len() < 2 {
            rings.push(satin_ring(g));
        }
        rings.extend(pairs.windows(2).map(|w| vec![w[0].0, w[1].0, w[1].1, w[0].1]));
    }
    for r in &mut rings {
        if region::ring_signed_area(r) < 0.0 {
            r.reverse();
        }
    }
    region::fill_nonzero(&rings)
}

/// The edges of a region as closed lines.
fn edges(r: &Region) -> Vec<Polyline> {
    std::iter::once(&r.outer)
        .chain(r.holes.iter())
        .map(|ring| Polyline {
            points: ring.clone(),
            closed: true,
        })
        .collect()
}

/// The area of a region given as rings (the first is the outer ring).
fn g_area(rings: &[Vec<Point>]) -> f64 {
    match rings.split_first() {
        Some((outer, holes)) => Region::new(outer.clone(), holes.to_vec()).area(),
        None => 0.0,
    }
}

fn length(lines: &[Polyline]) -> f64 {
    lines
        .iter()
        .map(|l| {
            let mut n: f64 = l.points.windows(2).map(|w| w[0].distance(w[1])).sum();
            if l.closed
                && let (Some(a), Some(b)) = (l.points.first(), l.points.last())
            {
                n += a.distance(*b);
            }
            n
        })
        .sum()
}

/// A second pass of the stroke finder, for a letter that the first pass
/// does not cover well enough for satin. The first pass can lose a stroke
/// where strokes meet (the stem of a "p", a leg of an "x"); Auto then made
/// the whole letter a fill, so a satin font got fill letters. Each part of
/// the glyph that the strokes do not cover is now:
///
/// - broad: a lost stroke; it gets its own strokes;
/// - a sliver along a stroke (the stroke is a little narrower than the
///   outline): no stitches, and it counts as covered;
/// - else a thin stroke on its own (a hairline): it gets its own strokes.
///
/// A very small part (a notch where strokes meet) counts as a sliver.
///
/// The coverage is then the part of the area of the glyph that the strokes
/// cover, with the slivers.
///
/// With `holes` ([`GlyphShapes::fill_holes`]), only the parts that a circle
/// of that radius fits in get strokes, whatever the coverage is, and the
/// coverage gets the area that their strokes add.
fn add_missed_strokes(fills: &[(Vec<Point>, Vec<Vec<Point>>)], s: &mut Strokes, cap_height: f64, holes: Option<f64>) {
    // A letter that is satin already stays as it is.
    if s.satins.is_empty() || s.max_width <= 0.0 || (holes.is_none() && s.coverage >= AUTO_MIN_COVERAGE) {
        return;
    }
    let glyph: Vec<Region> = fills.iter().map(|(o, h)| Region::new(o.clone(), h.clone())).collect();
    let glyph_area: f64 = glyph.iter().map(Region::area).sum();
    if glyph_area <= 0.0 {
        return;
    }
    let w = s.max_width;
    // The area of the columns: for the holes, as the letter fault bench
    // measures it ([`columns_area`]).
    let area_of = |satins: &[emb_model::SatinGeometry]| match holes {
        None => region::fill_nonzero(&satins.iter().map(satin_ring).collect::<Vec<_>>()),
        Some(_) => columns_area(satins, cap_height),
    };
    let covered = area_of(&s.satins);
    let mut parts = region::difference(&glyph, &covered);
    let before = match holes {
        Some(r) => {
            parts.retain(|p| !region::offset(std::slice::from_ref(p), -r, Join::Miter).is_empty());
            if parts.is_empty() {
                return;
            }
            region::intersection(&glyph, &covered).iter().map(Region::area).sum()
        }
        None => 0.0,
    };
    // The edges of the satins, a little wide, to find the edges of a part
    // that touch them.
    let near = region::offset(&covered, 0.01 * w, Join::Miter);
    let mut slivers = 0.0;
    let mut added = Vec::new();
    for part in parts {
        if holes.is_none() && part.area() < LEFT_MIN_PART * glyph_area {
            slivers += part.area();
            continue;
        }
        let radius = (BROAD_RADIUS * w).min(BROAD_RADIUS_CAP * cap_height);
        let broad = holes.is_some() || !region::offset(std::slice::from_ref(&part), -radius, Join::Miter).is_empty();
        if !broad {
            let edge = edges(&part);
            let touch = length(&region::clip_lines(&near, &edge)) / length(&edge).max(1e-9);
            // The mean thickness of the part: a sliver is a thin band
            // along the edge of a stroke, not the narrow tail of a comma
            // (P21: with the rails on the outline, the tail of the comma
            // of Lato was not broad, and it counted as covered).
            let thick = 2.0 * part.area() / length(&edge).max(1e-9);
            if touch >= SLIVER_TOUCH && thick <= SLIVER_THICK * w {
                slivers += part.area();
                continue;
            }
        }
        let grown = region::intersection(
            &region::offset(std::slice::from_ref(&part), LEFT_OVERLAP * w, Join::Miter),
            &glyph,
        );
        for g in grown {
            let rings: Vec<Vec<Point>> = std::iter::once(g.outer).chain(g.holes).collect();
            let mut more = strokes(&rings, cap_height);
            // A hole that is a short wide part (a spoke of a "¤") has almost
            // no middle line: one straight column along the direction that
            // covers it best, if it covers almost all of it (ADR 0245; not a
            // long curved band, whose straight column crosses the columns
            // round it).
            if holes.is_some() && more.coverage < 0.5 {
                let best = (0..HOLE_DIRECTIONS)
                    .map(|k| {
                        let a = std::f64::consts::PI * k as f64 / HOLE_DIRECTIONS as f64;
                        crate::stroke::along(
                            &rings,
                            cap_height,
                            Point::new(emb_geom::math::cos(a), emb_geom::math::sin(a)),
                        )
                    })
                    .max_by(|a, b| a.coverage.total_cmp(&b.coverage));
                if let Some(best) = best.filter(|b| b.coverage >= HOLE_ALONG_COVER) {
                    more = best;
                }
            }
            if more.coverage >= 0.5 {
                let min_area = LEFT_MIN_SHARE * g_area(&rings);
                for satin in more.satins {
                    let area: f64 = region::fill_nonzero(&[satin_ring(&satin)])
                        .iter()
                        .map(Region::area)
                        .sum();
                    if area >= min_area {
                        s.max_width = s.max_width.max(more.max_width);
                        added.push(satin);
                    }
                }
            }
        }
    }
    if holes.is_some() && added.is_empty() {
        return;
    }
    s.satins.extend(added);
    let areas = area_of(&s.satins);
    let on_glyph: f64 = region::intersection(&glyph, &areas).iter().map(Region::area).sum();
    s.coverage = match holes {
        None => (on_glyph + slivers) / glyph_area,
        // The coverage of the first pass (a grid of cells), with the area
        // that the strokes of the holes add.
        Some(_) => s.coverage + (on_glyph - before) / glyph_area,
    }
    .clamp(0.0, 1.0);
}

/// No pair across a column crosses the pair before it (P21 Milestone 12):
/// where it would (a fast turn, a slanted end, the joint of a crossbar),
/// the column gets rungs on which one side stays
/// (`emb_stitch::satin::Column::untangled_rungs`).
fn untangle(strokes: &mut Strokes, cap_height: f64) {
    for g in &mut strokes.satins {
        untangle_column(g, cap_height);
    }
}

fn untangle_column(g: &mut emb_model::SatinGeometry, cap_height: f64) {
    if let Some(rungs) = emb_stitch::satin::Column::new(g).and_then(|c| c.untangled_rungs(UNTANGLE_STEP * cap_height)) {
        g.rungs = rungs;
    }
}

/// [`untangle`] for the parts of a letter with the capital height
/// `cap_height`: the layout does it last, as the pivots of the rungs do not
/// stay when the points are rounded (an embroidery font file).
pub fn untangle_parts(parts: &mut [ObjectKind], cap_height: f64) {
    for p in parts {
        if let ObjectKind::Satin { geometry, .. } = p {
            untangle_column(geometry, cap_height);
        }
    }
}

/// The pairs that [`untangle`] checks are this part of the capital height
/// apart (0.2 mm at 25 mm, as the letter fault bench).
const UNTANGLE_STEP: f64 = 0.008;

/// The capital height (mm) at which [`split_faults`] measures.
const SPLIT_CAP_MM: f64 = 25.0;
/// The pairs across a column for [`split_faults`] are this far apart (mm),
/// as in the letter fault bench.
const SPLIT_STEP_MM: f64 = 0.2;
/// A pair that crosses the next is a smaller fault than a needle point out
/// of the letter: it counts as this much (with each 1 mm2 open as 1).
const SPLIT_CROSS: f64 = 0.5;
/// A glyph larger than this many capital heights is not split
/// ([`GlyphShapes::with_split`]).
const SPLIT_MAX_CAPS: f64 = 10.0;

/// The faults of the columns of `strokes` in the outline `fills` (font
/// units), for the choice of a split: the needle points out of the outline
/// (`quality::spike_points`), the pairs across a column that cross the
/// next pair ([`SPLIT_CROSS`] each), and the open area in mm2, at a
/// capital height of [`SPLIT_CAP_MM`].
fn split_faults(strokes: &Strokes, fills: &[(Vec<Point>, Vec<Vec<Point>>)], cap_height: f64) -> f64 {
    let k = SPLIT_CAP_MM / cap_height.max(1e-9);
    let t = emb_geom::Transform::scale(k, k);
    let parts: Vec<ObjectKind> = strokes
        .satins
        .iter()
        .map(|g| {
            let mut p = ObjectKind::Satin {
                geometry: g.clone(),
                params: SatinParams::default(),
            };
            p.transform(&t);
            p
        })
        .collect();
    let scale = |r: &Vec<Point>| -> Vec<Point> { r.iter().map(|&p| p * k).collect() };
    let outline: Vec<(Vec<Point>, Vec<Vec<Point>>)> = fills
        .iter()
        .map(|(o, h)| (scale(o), h.iter().map(scale).collect()))
        .collect();
    let area: f64 = outline
        .iter()
        .map(|(o, h)| {
            region::ring_signed_area(o).abs() - h.iter().map(|r| region::ring_signed_area(r).abs()).sum::<f64>()
        })
        .sum();
    let crossing = parts
        .iter()
        .filter_map(|p| match p {
            ObjectKind::Satin { geometry, .. } => emb_stitch::satin::Column::new(geometry),
            _ => None,
        })
        .map(|c| {
            c.pairs(SPLIT_STEP_MM)
                .windows(2)
                .filter(|w| emb_stitch::satin::pairs_cross(w[0], w[1]))
                .count()
        })
        .sum::<usize>();
    crate::quality::spike_points(&parts, &outline) as f64
        + SPLIT_CROSS * crossing as f64
        + (1.0 - strokes.coverage).max(0.0) * area
}

/// Outer rings and their holes: a ring inside an even number of other
/// rings is an outer ring; a ring inside an odd number is a hole of the
/// smallest outer ring around it.
pub(crate) fn regions(rings: &[Vec<Point>]) -> Vec<(Vec<Point>, Vec<Vec<Point>>)> {
    let area = |r: &[Point]| emb_geom::region::ring_signed_area(r).abs();
    let inside =
        |a: usize, b: usize| a != b && ring_contains(&rings[b], rings[a][0]) && area(&rings[a]) < area(&rings[b]);
    let depth: Vec<usize> = (0..rings.len())
        .map(|a| (0..rings.len()).filter(|&b| inside(a, b)).count())
        .collect();
    let mut out: Vec<(usize, Vec<Vec<Point>>)> = (0..rings.len())
        .filter(|&a| depth[a].is_multiple_of(2))
        .map(|a| (a, Vec::new()))
        .collect();
    for h in (0..rings.len()).filter(|&a| !depth[a].is_multiple_of(2)) {
        let parent = out
            .iter_mut()
            .filter(|(o, _)| inside(h, *o) && depth[*o] + 1 == depth[h])
            .min_by(|x, y| area(&rings[x.0]).total_cmp(&area(&rings[y.0])));
        if let Some((_, holes)) = parent {
            holes.push(rings[h].clone());
        }
    }
    out.into_iter().map(|(a, holes)| (rings[a].clone(), holes)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(c: f64, r: f64) -> Vec<Point> {
        vec![
            Point::new(c - r, -c - r),
            Point::new(c + r, -c - r),
            Point::new(c + r, -c + r),
            Point::new(c - r, -c + r),
        ]
    }

    /// The first pass of the stroke finder and the shapes with the second.
    fn passes(family: &str, c: char) -> (Strokes, GlyphShapes) {
        let f = crate::bundled::font(family, "Regular").expect("bundled font");
        let g = f.glyph(c).expect("glyph");
        let rings = f.contours(g);
        (strokes(&rings, f.cap_height), GlyphShapes::new(&rings, f.cap_height))
    }

    #[test]
    fn a_lost_stroke_gets_a_satin_and_the_letter_stays_satin() {
        // The first pass loses a stroke of these characters (the tail of
        // the comma, a stem of the pilcrow); Auto made them fill letters in
        // satin fonts. It finds the stems of "p", "q" and "u" now (the
        // stroke finder goes on along the pen stroke at a junction).
        // Since P21 Milestone 12 the first pass covers the comma of Lato (a
        // rail follows the side of the tail that swells).
        let mut second = 0;
        for (family, c) in [("Lato", ','), ("Lato", '\u{b6}'), ("Pacifico", '\u{b6}')] {
            let (first, shapes) = passes(family, c);
            if first.coverage < AUTO_MIN_COVERAGE {
                second += 1;
                assert!(
                    shapes.strokes.satins.len() > first.satins.len(),
                    "{family} {c}: no satin for the lost stroke"
                );
            }
            assert!(
                shapes.strokes.coverage >= AUTO_MIN_COVERAGE,
                "{family} {c}: coverage {:.2}",
                shapes.strokes.coverage
            );
        }
        assert!(second > 0, "no character needs the second pass");
    }

    #[test]
    fn a_stem_goes_on_through_a_junction() {
        // The first pass lost the stem of these letters where it meets the
        // bowl or the curve. It finds it now: the direction of a stroke at
        // a junction is from a longer part of the stroke, and a stroke goes
        // on into a stroke of the same width first.
        for (family, c) in [("Anton", 'p'), ("Anton", 'q'), ("Pacifico", 'p'), ("Pacifico", 'u')] {
            let (first, shapes) = passes(family, c);
            assert!(
                first.coverage >= AUTO_MIN_COVERAGE,
                "{family} {c}: coverage {:.2}",
                first.coverage
            );
            // The same columns (the rungs can change: `untangle`).
            let rails = |s: &Strokes| {
                s.satins
                    .iter()
                    .map(|g| (g.rail_a.clone(), g.rail_b.clone()))
                    .collect::<Vec<_>>()
            };
            assert_eq!(rails(&shapes.strokes), rails(&first), "{family} {c}");
        }
    }

    #[test]
    fn a_satin_letter_does_not_change() {
        // The second pass is only for letters that would be fills.
        for (family, c) in [("Lato", 'n'), ("Lato", 'B'), ("Anton", 'A'), ("Pacifico", 'a')] {
            let (first, shapes) = passes(family, c);
            assert!(first.coverage >= AUTO_MIN_COVERAGE);
            assert_eq!(shapes.strokes.satins, first.satins, "{family} {c}");
            assert_eq!(shapes.strokes.coverage, first.coverage);
        }
    }

    /// A straight column along X from 0 to `len`, `w` wide, and `wide`
    /// wide from `from` to `to` (as where it crosses another stroke).
    fn column(len: f64, w: f64, bulge: Option<(f64, f64, f64)>) -> emb_model::SatinGeometry {
        let half = |x: f64| match bulge {
            Some((from, to, wide)) if (from..=to).contains(&x) => wide / 2.0,
            _ => w / 2.0,
        };
        let xs: Vec<f64> = (0..=(len as usize)).map(|i| i as f64).collect();
        let rail = |side: f64| {
            let mut p = Path::new().move_to(Point::new(0.0, side * half(0.0)));
            for &x in &xs[1..] {
                p = p.line_to(Point::new(x, side * half(x)));
            }
            p
        };
        emb_model::SatinGeometry {
            rail_a: rail(-1.0),
            rail_b: rail(1.0),
            rungs: xs
                .iter()
                .map(|&x| (Point::new(x, -half(x)), Point::new(x, half(x))))
                .collect(),
        }
    }

    #[test]
    fn the_width_of_a_column_is_between_its_sides() {
        let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 0.5);
        let plain = column(100.0, 10.0, None);
        assert!(near(column_width(&plain), 10.0), "{:?}", column_width(&plain));
        // Where it crosses a stroke 10 wide, the column is 20 wide over a
        // length of 10: that is not its width.
        let crossed = column(100.0, 10.0, Some((45.0, 55.0, 20.0)));
        assert!(near(column_width(&crossed), 10.0), "{:?}", column_width(&crossed));
        // A part that is wide over a length of more than 1.5 times its
        // width is the width of the column.
        let wide = column(100.0, 10.0, Some((20.0, 60.0, 20.0)));
        assert!(near(column_width(&wide), 20.0), "{:?}", column_width(&wide));
        // A dot: shorter than its width.
        let dot = column(6.0, 10.0, None);
        assert!(near(column_width(&dot), 10.0), "{:?}", column_width(&dot));
    }

    #[test]
    fn auto_chooses_one_stitch_for_the_text() {
        let part = |len: f64, w: f64, params: SatinParams| ObjectKind::Satin {
            geometry: column(len, w, None),
            params,
        };
        let patterns = |parts: &[ObjectKind]| -> Vec<ColumnPattern> {
            parts
                .iter()
                .map(|p| match p {
                    ObjectKind::Satin { params, .. } => params.pattern,
                    _ => unreachable!(),
                })
                .collect()
        };
        let run = |parts: &mut Vec<ObjectKind>| {
            let mut refs: Vec<&mut ObjectKind> = parts.iter_mut().collect();
            auto_stitches(&mut refs, true);
        };
        let tatami = ColumnPattern::Tatami {
            stitch_mm: AUTO_TATAMI_STITCH_MM,
        };
        let satin = ColumnPattern::Satin;
        // Strokes of 11 to 13 mm: the typical width is 11.5 mm, so all are
        // satin (not one stitch for each column).
        let mut parts = vec![
            part(100.0, 11.0, SatinParams::default()),
            part(100.0, 11.5, SatinParams::default()),
            part(60.0, 13.0, SatinParams::default()),
        ];
        run(&mut parts);
        assert_eq!(patterns(&parts), [satin, satin, satin]);
        // A typical width of 12.5 mm: all are tatami columns, also the
        // narrow one, with the underlay of each.
        let no_underlay = SatinParams {
            underlay: emb_model::Underlay::None,
            ..SatinParams::default()
        };
        let mut parts = vec![
            part(100.0, 12.5, no_underlay),
            part(100.0, 13.0, SatinParams::default()),
            part(60.0, 9.0, SatinParams::default()),
        ];
        run(&mut parts);
        assert_eq!(patterns(&parts), [tatami, tatami, tatami]);
        let ObjectKind::Satin { params, .. } = &parts[0] else {
            unreachable!()
        };
        assert_eq!(params.underlay, emb_model::Underlay::None);
        assert!(!params.short_stitches);
        // In satin text, only a column much wider than the limit is a
        // tatami column; a column of another type keeps it.
        let mut parts = vec![
            part(100.0, 6.0, SatinParams::default()),
            part(100.0, 6.0, SatinParams::default()),
            part(60.0, 20.0, SatinParams::default()),
            part(60.0, 20.0, SatinParams::with_pattern(ColumnPattern::Zigzag)),
        ];
        run(&mut parts);
        assert_eq!(patterns(&parts), [satin, satin, tatami, ColumnPattern::Zigzag]);
    }

    /// A glyph much larger than its capital height is not split (the audit
    /// of P21): a "T" 11 capital heights high has the columns of the stroke
    /// finder with no split.
    #[test]
    fn a_glyph_much_larger_than_its_capital_height_is_not_split() {
        let t: Vec<Point> = [
            (-10.0, 0.0),
            (10.0, 0.0),
            (10.0, 1080.0),
            (50.0, 1080.0),
            (50.0, 1100.0),
            (-50.0, 1100.0),
            (-50.0, 1080.0),
            (-10.0, 1080.0),
        ]
        .iter()
        .map(|&(x, y)| Point::new(x, y))
        .collect();
        let rings = [t];
        let split = GlyphShapes::with_split(&rings, 100.0, crate::stroke::Split::Notches);
        let plain = GlyphShapes::new(&rings, 100.0);
        assert!(!plain.strokes.satins.is_empty());
        assert_eq!(split.strokes.satins, plain.strokes.satins);
    }

    /// A column is measured at a limited number of places (the audit of
    /// P21: the time for lettering much higher than a design can be went up
    /// with its height).
    #[test]
    fn a_very_long_column_is_measured_at_few_places() {
        let rail = |y: f64| Path::new().move_to(Point::new(0.0, y)).line_to(Point::new(1e9, y));
        let g = emb_model::SatinGeometry {
            rail_a: rail(-0.25),
            rail_b: rail(0.25),
            rungs: Vec::new(),
        };
        let Some(ObjectKind::Running { path, .. }) = thin_run(&g) else {
            panic!("a column of 0.5 mm is a run");
        };
        assert!(path.points().count() <= THIN_MAX_PAIRS as usize + 2);
    }

    #[test]
    fn a_thin_column_sews_as_a_run() {
        // P20 Milestone 5: a column narrower than the narrowest satin is a
        // run along its middle; a long one is a bean stitch.
        let runs = |len: f64, w: f64| -> Option<(usize, u32)> {
            let mut parts = [ObjectKind::Satin {
                geometry: column(len, w, None),
                params: SatinParams::default(),
            }];
            let mut refs: Vec<&mut ObjectKind> = parts.iter_mut().collect();
            auto_stitches(&mut refs, true);
            match &parts[0] {
                ObjectKind::Running { path, params } => Some((path.points().count(), params.repeats)),
                _ => None,
            }
        };
        assert!(runs(10.0, 1.0).is_none(), "a satin of 1 mm stays");
        let (points, repeats) = runs(10.0, 0.5).expect("a run");
        assert!(points >= 2);
        assert_eq!(repeats, 3, "a stroke of 10 mm: a bean stitch");
        assert_eq!(runs(1.0, 0.5).map(|r| r.1), Some(1), "a short piece: one run");
    }

    #[test]
    fn rings_nest_into_regions() {
        // An outer square, a hole in it, and an island in the hole.
        let r = regions(&[square(50.0, 50.0), square(50.0, 30.0), square(50.0, 10.0)]);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].1.len(), 1, "the big square has one hole");
        assert!(r[1].1.is_empty(), "the island has none");
    }

    /// A band 1000 units long and 200 wide whose one column covers 90 % of
    /// it: the end that it does not cover is a hole of 100 by 200.
    fn band_with_a_hole() -> GlyphShapes {
        let p = Point::new;
        let column = emb_model::SatinGeometry {
            rail_a: Path::new().move_to(p(0.0, 0.0)).line_to(p(900.0, 0.0)),
            rail_b: Path::new().move_to(p(0.0, 200.0)).line_to(p(900.0, 200.0)),
            rungs: Vec::new(),
        };
        GlyphShapes {
            fills: vec![(
                vec![p(0.0, 0.0), p(1000.0, 0.0), p(1000.0, 200.0), p(0.0, 200.0)],
                Vec::new(),
            )],
            strokes: Strokes {
                satins: vec![column],
                coverage: 0.9,
                max_width: 200.0,
                typical_width: 200.0,
            },
        }
    }

    /// The parts of `shapes` that its columns do not cover and that a circle
    /// of radius `r` fits in, and the area of all the parts that they do
    /// not cover.
    fn open(shapes: &GlyphShapes, r: f64) -> (usize, f64) {
        let glyph: Vec<Region> = shapes
            .fills
            .iter()
            .map(|(o, h)| Region::new(o.clone(), h.clone()))
            .collect();
        let covered = region::fill_nonzero(&shapes.strokes.satins.iter().map(satin_ring).collect::<Vec<_>>());
        let parts = region::difference(&glyph, &covered);
        let holes = parts
            .iter()
            .filter(|p| !region::offset(std::slice::from_ref(*p), -r, Join::Miter).is_empty())
            .count();
        (holes, parts.iter().map(Region::area).sum())
    }

    /// A hole that shows in a shape gets a column, also where the columns
    /// cover enough of it for Auto (ADR 0240: a script word is one shape, so
    /// a hole is a small part of it); the other columns stay as they are.
    #[test]
    fn a_hole_that_shows_in_a_shape_gets_a_column() {
        let mut shapes = band_with_a_hole();
        assert!(shapes.columns_cover());
        // The second pass of a font letter leaves it: the letter is satin.
        let mut font = band_with_a_hole();
        add_missed_strokes(&font.fills, &mut font.strokes, 1000.0, None);
        assert_eq!(font.strokes.satins, shapes.strokes.satins);
        assert_eq!(open(&font, 30.0), (1, 20_000.0));
        let first = shapes.strokes.satins[0].clone();
        shapes.fill_holes(1000.0, 30.0);
        assert!(shapes.strokes.satins.len() > 1, "a column for the hole");
        assert_eq!(shapes.strokes.satins[0], first, "the column there stays");
        let (holes, area) = open(&shapes, 30.0);
        assert_eq!(holes, 0, "no hole shows");
        assert!(area < 0.15 * 20_000.0, "{area}");
        assert!(shapes.strokes.coverage > 0.98, "{}", shapes.strokes.coverage);
    }

    /// A part that the circle of the gap does not fit in stays open: the
    /// band along a column that pull compensation closes.
    #[test]
    fn a_thin_band_gets_no_column() {
        let mut shapes = band_with_a_hole();
        let before = shapes.strokes.clone();
        // The hole is 100 units wide: a circle of radius 60 does not fit.
        shapes.fill_holes(1000.0, 60.0);
        assert_eq!(shapes.strokes.satins, before.satins);
        assert_eq!(shapes.strokes.coverage, before.coverage);
    }
}
