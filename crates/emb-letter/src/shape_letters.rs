//! Lettering from shapes (ADR 0182, P23): letters made from the outlines
//! of shapes (the text of a logo that has no font), with the steps of a
//! letter of a TrueType font (`Font::make_route`): the split into strokes,
//! the stroke finder, the tuning of the ends and the route.
//!
//! - [`find_letters`]: the letters of the shapes (a region with its marks)
//!   in groups of about the same size, each in reading order.
//! - [`make_letters`]: the columns of the letters of the groups, on threads.
//! - [`ShapesSource`]: the letters of lettering from shapes for the layout.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use emb_geom::{BBox, Path, Point, Transform, region};
use emb_model::{FillParams, FontRef, LetterStitch, ObjectKind, ShapeLetter, ShapeLetters};

use crate::embfont::{DESIGN_CAP_MM, EmbLetter};
use crate::glyph::GlyphShapes;
use crate::source::LetterSource;
use crate::stroke::Split;

/// A region at most this part of the height of a letter, over or under
/// it, is a mark of the letter (the dot of an "i", an accent).
const MARK_HEIGHT: f64 = 0.5;
/// A mark is at most this far from its letter (a part of the height of the
/// letter).
const MARK_GAP: f64 = 0.6;
/// A mark can go this far into the height of its letter (a part of the
/// height of the letter): an accent that touches the top of its letter.
const MARK_INTO: f64 = 0.1;
/// At least this part of the width of a mark is in the width of its
/// letter.
const MARK_OVERLAP: f64 = 0.5;
/// The strokes of a mark are at least this part of the width of the
/// strokes of its letter (a dot is about one stroke wide, so its mean width
/// is about half a stroke). Small text under a large word is not marks of
/// its letters: its strokes are narrower.
const MARK_STROKE: f64 = 0.4;
/// A shape in a hole of a letter (the dot or the bar in a zero, the R in
/// a ®) is a part of the letter if its area is at least this part of the
/// area of the hole. Text in the hole of a ring (a badge) is not: each
/// letter is a small part of the hole.
const ISLAND_PART: f64 = 0.05;
/// Letters whose strokes are less than this factor apart in width are in
/// one group (the letters in the order of their stroke widths, one after
/// the other). The capitals and the small letters of a text have strokes
/// of about the same width; text of another size has wider or narrower
/// strokes.
const GROUP_RATIO: f64 = 1.6;
/// A letter with less area than this part of the middle area of the
/// letters (a full stop, a comma, a hyphen) does not start a group: it goes
/// in the group of the nearest letter.
const SMALL: f64 = 0.2;
/// Two letters are on one line if their heights overlap by this part of
/// the lower one at least. A small letter that starts in the height of a
/// line (a comma, whose tail goes under the line) is on it too.
const LINE_OVERLAP: f64 = 0.5;
/// The bottoms of the letters of a line are in steps: a new step where the
/// next bottom is lower by more than this part of the middle height of the
/// letters. Round letters go a few percent under the line of the others.
const BOTTOM_STEP: f64 = 0.08;
/// A step of bottoms is the line of the descenders if it is lower than the
/// step over it by this part of the middle height of the letters at least
/// (a descender goes about 0.3 of it under the baseline).
const DESCENDER: f64 = 0.15;
/// The columns with no split replace the columns with the split of Latin
/// letters only if they have less than this part of their faults, and at
/// least [`OFF_LESS`] fewer: the split of Latin letters is the choice of
/// the trial of P21 Milestone 8 for letters (the measure of faults does
/// not see all that the eye sees; with no split, the "f" of a condensed
/// font is one column).
const OFF_PART: f64 = 0.5;
const OFF_LESS: f64 = 1.0;
/// A part of a shape that its columns do not cover gets its own columns if
/// a circle of this radius fits in it, mm (ADR 0240): a hole that shows.
/// Pull compensation and the tuning of the ends close a thinner band along
/// a column.
const GAP_RADIUS_MM: f64 = 0.75;
/// The advance of a letter is at least this part of its width (a next
/// letter that starts far to the left of it is not after it).
const MIN_ADVANCE: f64 = 0.5;
/// The last letter of a line: its advance is its width and this part of the
/// capital height (no tail into a next letter).
pub(crate) const LAST_GAP: f64 = 0.1;
/// The capital height of the units that the stroke finder works in: the
/// numbers of the outline of a font (its limits are for such numbers).
const UNITS_CAP: f64 = 1000.0;
/// Rings with less area than this are left out, in mm².
pub(crate) const MIN_AREA_MM2: f64 = 0.01;
/// Two letters of a line join with no trim (ADR 0207) if the needle can go
/// from the end of one to the start of the next in the default **Trim
/// over** less this, in mm: the needle is at the end of a satin stitch,
/// which pull compensation makes longer than the column.
const JOIN_MARGIN_MM: f64 = 0.15;
/// Two letters are joined if the gap between the end of one and the start
/// of the next ([`letter_jump`]) is at most the default **Trim over** less
/// this, in mm.
const JOIN_SLACK_MM: f64 = 0.05;
/// The next letter of a letter is on its line if their baselines are at
/// most this part of the capital height apart.
const SAME_LINE: f64 = 0.25;
/// The leads of the letters are set again from the ends of the letters
/// before them, and the letters are routed again, at most this many times.
const JOIN_PASSES: usize = 3;

/// A letter that [`find_letters`] found: its rings in the letter frame
/// (the origin at the bottom left corner of its box, Y down) and the
/// origin of its frame in lettering space.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundLetter {
    pub at: Point,
    pub rings: Vec<Vec<Point>>,
    /// The baseline of the line of the letter: its Y in the letter frame.
    pub baseline: f64,
    /// From the left of the letter to the left of the next letter on its
    /// line: the place of the letter in the line, as the advance of a
    /// letter of a font. The route takes a stroke that ends after it as the
    /// tail of a script letter into the next letter.
    pub advance: f64,
}

/// Letters of about the same size: one lettering object.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundGroup {
    /// The origin of lettering space in the design: the bottom left
    /// corner of the box of the letters.
    pub origin: Point,
    /// The capital height of the letters, in mm ([`capital_height`]).
    pub height_mm: f64,
    /// The letters in reading order.
    pub letters: Vec<FoundLetter>,
    /// The text is Japanese ([`ShapeLetters::japanese`], ADR 0218).
    pub japanese: bool,
}

impl FoundGroup {
    /// The rings of all the letters in the design.
    pub fn rings(&self) -> Vec<Vec<Point>> {
        self.letters
            .iter()
            .flat_map(|l| {
                let shift = l.at + self.origin;
                l.rings.iter().map(move |r| r.iter().map(|&p| p + shift).collect())
            })
            .collect()
    }
}

/// A region: an outer ring with its holes.
struct Region {
    rings: Vec<Vec<Point>>,
    bbox: BBox,
    area: f64,
    /// The middle of the area (the centroid).
    middle: Point,
    /// The length of the edge of the region (all its rings).
    edge: f64,
}

impl Region {
    /// The mean width of the strokes of the region: a stroke of length L
    /// and width w has an area of about L·w and an edge of about 2·L.
    fn stroke(&self) -> f64 {
        if self.edge > 0.0 {
            2.0 * self.area / self.edge
        } else {
            0.0
        }
    }
}

/// A letter while it is found: its main region and its marks.
struct Letter {
    /// The rings of the main region, then the rings of the marks.
    rings: Vec<Vec<Point>>,
    /// The number of rings of the main region.
    main_rings: usize,
    /// The box of the main region (the height of the letter).
    main: BBox,
    /// The area, the middle of the area and the mean stroke width of the
    /// main region.
    area: f64,
    middle: Point,
    stroke: f64,
    /// The box of all its rings.
    bbox: BBox,
}

/// A ring that the letters can use: three points or more, real numbers,
/// and an area of at least [`MIN_AREA_MM2`].
fn ring_ok(r: &[Point]) -> bool {
    r.len() >= 3
        && r.iter().all(|p| p.x.is_finite() && p.y.is_finite())
        && region::ring_signed_area(r).abs() >= MIN_AREA_MM2
}

/// `true` if a shape with these rings can be a letter or a part of one.
/// A shape with no area (a line, a speck, a ring that crosses itself so
/// that its parts cancel) is not: Lettering from Shapes leaves it as it is.
pub fn usable(rings: &[Vec<Point>]) -> bool {
    rings.iter().any(|r| ring_ok(r))
}

/// The letters of `shapes` (each the rings of one shape, in mm in the
/// design, Y down; the rings of a shape are outer rings and holes, by the
/// even-odd rule) in groups of about the same size, largest first. Each
/// group is one lettering object.
pub fn find_letters(shapes: &[Vec<Vec<Point>>]) -> Vec<FoundGroup> {
    let mut regions: Vec<Region> = shapes
        .iter()
        .flat_map(|rings| {
            let rings: Vec<Vec<Point>> = rings.iter().filter(|r| ring_ok(r)).cloned().collect();
            crate::glyph::regions(&rings)
        })
        .filter_map(|(outer, holes)| {
            let bbox = BBox::from_points(outer.iter().copied())?;
            let area = region::ring_signed_area(&outer).abs()
                - holes.iter().map(|h| region::ring_signed_area(h).abs()).sum::<f64>();
            let mut rings = vec![outer];
            rings.extend(holes);
            let edge = rings
                .iter()
                .map(|r| (0..r.len()).map(|i| r[i].distance(r[(i + 1) % r.len()])).sum::<f64>())
                .sum();
            let middle = centroid(&rings).unwrap_or(bbox.center());
            Some(Region {
                rings,
                bbox,
                area,
                middle,
                edge,
            })
        })
        .collect();
    // The largest regions first: a mark goes to a larger letter.
    regions.sort_by(|a, b| b.area.total_cmp(&a.area));
    let letters = with_marks(regions);
    groups(letters)
}

/// The letters of `regions` (largest first): each region is a letter, or a
/// mark of a larger letter over or under it: of the letter whose outline is
/// nearest to it (the loop of a script "j" goes under the "i" before it,
/// so the dot of the "i" is over both).
fn with_marks(regions: Vec<Region>) -> Vec<Letter> {
    let mut letters: Vec<Letter> = Vec::new();
    for r in regions {
        // The smallest hole of a letter that has the region in it.
        let island = letters
            .iter()
            .enumerate()
            .filter(|(_, l)| l.main.contains_box(&r.bbox))
            .filter_map(|(i, l)| {
                l.rings[1..l.main_rings]
                    .iter()
                    .filter(|h| r.rings[0].iter().all(|&p| region::ring_contains(h, p)))
                    .map(|h| region::ring_signed_area(h).abs())
                    .filter(|&hole| r.area >= ISLAND_PART * hole)
                    .map(|hole| (i, hole))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let gap_to = |l: &Letter| -> Option<f64> {
            let (h, w) = (l.main.height(), r.bbox.width());
            if r.bbox.height() > MARK_HEIGHT * h || r.area <= 0.0 || r.stroke() < MARK_STROKE * l.stroke {
                return None;
            }
            let overlap = r.bbox.max.x.min(l.main.max.x) - r.bbox.min.x.max(l.main.min.x);
            if overlap < MARK_OVERLAP * w {
                return None;
            }
            // Over the letter (Y down) or under it.
            let gap = if r.bbox.center().y < l.main.center().y {
                l.main.min.y - r.bbox.max.y
            } else {
                r.bbox.min.y - l.main.max.y
            };
            (gap >= -MARK_INTO * h && gap <= MARK_GAP * h).then(|| edge_distance(&r.rings[0], &l.rings[..l.main_rings]))
        };
        let best = letters
            .iter()
            .enumerate()
            .filter_map(|(i, l)| gap_to(l).map(|g| (i, g)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match island.or(best) {
            Some((i, _)) => {
                let l = &mut letters[i];
                let touch = l.bbox.intersects(&r.bbox);
                l.bbox = l.bbox.union(r.bbox);
                match touch.then(|| overlap(&l.rings, &r)).flatten() {
                    // A mark drawn into its letter: one area.
                    Some(one) => {
                        l.main_rings = one.len();
                        l.rings = one;
                    }
                    None => l.rings.extend(r.rings),
                }
            }
            None => letters.push(Letter {
                main_rings: r.rings.len(),
                stroke: r.stroke(),
                area: r.area,
                middle: r.middle,
                rings: r.rings,
                main: r.bbox,
                bbox: r.bbox,
            }),
        }
    }
    letters
}

/// The shortest distance from a point of `ring` to the edge of `rings`.
fn edge_distance(ring: &[Point], rings: &[Vec<Point>]) -> f64 {
    ring.iter()
        .flat_map(|&p| {
            rings
                .iter()
                .flat_map(move |r| (0..r.len()).map(move |i| p.distance_to_segment(r[i], r[(i + 1) % r.len()])))
        })
        .fold(f64::INFINITY, f64::min)
}

/// The letters in groups of about the same size (the width of their
/// strokes), the group with the tallest letters first; each group in
/// reading order.
fn groups(letters: Vec<Letter>) -> Vec<FoundGroup> {
    if letters.is_empty() {
        return Vec::new();
    }
    let mut areas: Vec<f64> = letters.iter().map(|l| l.area).collect();
    areas.sort_by(f64::total_cmp);
    let middle = areas[areas.len() / 2];
    let small = |l: &Letter| l.area < SMALL * middle;
    // The group of each letter that is not small: the stroke widths one
    // after the other, a new group where the step is larger than
    // GROUP_RATIO.
    let mut order: Vec<usize> = (0..letters.len()).filter(|&i| !small(&letters[i])).collect();
    order.sort_by(|&a, &b| letters[a].stroke.total_cmp(&letters[b].stroke));
    let mut group_of: Vec<Option<usize>> = vec![None; letters.len()];
    let mut count = 0;
    for (k, &i) in order.iter().enumerate() {
        if k == 0 || letters[i].stroke > GROUP_RATIO * letters[order[k - 1]].stroke {
            count += 1;
        }
        group_of[i] = Some(count - 1);
    }
    // A small letter goes in the group of the nearest letter that is not
    // small; with no such letter, all are one group.
    let distance = |a: &BBox, b: &BBox| {
        let dx = (a.min.x - b.max.x).max(b.min.x - a.max.x).max(0.0);
        let dy = (a.min.y - b.max.y).max(b.min.y - a.max.y).max(0.0);
        emb_geom::math::hypot(dx, dy)
    };
    for i in 0..letters.len() {
        if group_of[i].is_some() {
            continue;
        }
        let near = order.iter().copied().min_by(|&a, &b| {
            distance(&letters[i].bbox, &letters[a].bbox).total_cmp(&distance(&letters[i].bbox, &letters[b].bbox))
        });
        group_of[i] = Some(near.and_then(|n| group_of[n]).unwrap_or(0));
    }
    let count = count.max(1);
    let mut out: Vec<FoundGroup> = (0..count)
        .filter_map(|g| {
            let members: Vec<&Letter> = letters
                .iter()
                .zip(&group_of)
                .filter(|(_, x)| **x == Some(g))
                .map(|(l, _)| l)
                .collect();
            group(&members, &small)
        })
        .collect();
    out.sort_by(|a, b| b.height_mm.total_cmp(&a.height_mm));
    out
}

/// A letter is tall (a capital, a letter with an ascender) if its height
/// over the baseline is more than this factor of the middle height of the
/// letters ([`capital_height`]). The capital height of a font is 1.15
/// (a condensed font with a large x-height, Anton) to 2 times its x-height;
/// a round letter goes only a few percent over the line of the others.
const TALL: f64 = 1.1;

/// The capital height of lines of letters (each with its baseline): the
/// middle height over the baseline of the tall letters ([`TALL`]), or of
/// all the letters if no letter is tall (text of capitals). The heights
/// are over the baseline, so a descender does not count (a script "f" goes
/// from under the baseline to over the capitals), and the marks do not
/// count. Small letters (a full stop, a hyphen) do not count.
fn capital_height(lines: &[(f64, Vec<&Letter>)], small: &dyn Fn(&Letter) -> bool) -> f64 {
    let over = |keep: &dyn Fn(&Letter) -> bool| -> Vec<f64> {
        let mut h: Vec<f64> = lines
            .iter()
            .flat_map(|(base, line)| line.iter().filter(|l| keep(l)).map(move |l| base - l.main.min.y))
            .collect();
        h.sort_by(f64::total_cmp);
        h
    };
    let mut heights = over(&|l| !small(l));
    if heights.is_empty() {
        heights = over(&|_| true);
    }
    let Some(&middle) = heights.get(heights.len() / 2) else {
        return 0.0;
    };
    let tall: Vec<f64> = heights.iter().copied().filter(|&h| h > TALL * middle).collect();
    tall.get(tall.len() / 2).copied().unwrap_or(middle)
}

/// The baseline of a line of letters: the bottom of most letters (not of
/// the small ones). If the letters at that bottom have descenders (most
/// letters of "egg", the audit of 2026-12-07), it is the bottom of the
/// letters over them: the bottoms are in two steps ([`BOTTOM_STEP`]), the
/// middle bottom is in the lower step, the steps are [`DESCENDER`] apart or
/// more, and no letter of the lower step starts lower than each letter of
/// the upper step (a descender hangs from the line of the other letters;
/// a letter that is lower on an arc or in bouncing text is lower at its
/// top too). A word of only descenders and capitals ("Egg") keeps the
/// middle bottom: the boxes of its letters do not show which is right.
fn baseline_of(line: &[&Letter], small: &dyn Fn(&Letter) -> bool) -> f64 {
    let mut sitters: Vec<&Letter> = line.iter().copied().filter(|l| !small(l)).collect();
    if sitters.is_empty() {
        sitters = line.to_vec();
    }
    sitters.sort_by(|a, b| a.main.max.y.total_cmp(&b.main.max.y));
    let bottom = |l: &Letter| l.main.max.y;
    let middle = bottom(sitters[sitters.len() / 2]);
    let mut heights: Vec<f64> = sitters.iter().map(|l| l.main.height()).collect();
    heights.sort_by(f64::total_cmp);
    let h = heights[heights.len() / 2];
    // The first letter of the lower step (Y down: lower is larger).
    let steps: Vec<usize> = (1..sitters.len())
        .filter(|&i| bottom(sitters[i]) - bottom(sitters[i - 1]) > BOTTOM_STEP * h)
        .collect();
    let [split] = steps[..] else {
        return middle;
    };
    let (upper, lower) = sitters.split_at(split);
    let gap = bottom(lower[0]) - bottom(upper[upper.len() - 1]);
    let upper_top = upper.iter().map(|l| l.main.min.y).fold(f64::NEG_INFINITY, f64::max);
    let hangs = lower.iter().all(|l| l.main.min.y <= upper_top + BOTTOM_STEP * h);
    if sitters.len() / 2 < split || gap < DESCENDER * h || !hangs {
        return middle;
    }
    bottom(upper[upper.len() / 2])
}

/// The rings of `letter` and of the region `mark` as one area, if they
/// overlap (a cedilla drawn into its letter, the audit of 2026-12-07: by
/// the even-odd rule the overlap was a hole, and the part of the mark out
/// of the letter was lost in a fill). `None` if they do not overlap: then
/// the rings stay as they are. Each outer ring goes one way and each hole
/// the other way, so the nonzero rule of `without_overlaps` joins them.
fn overlap(letter: &[Vec<Point>], mark: &Region) -> Option<Vec<Vec<Point>>> {
    let mut rings: Vec<Vec<Point>> = Vec::new();
    for (outer, holes) in crate::glyph::regions(letter)
        .into_iter()
        .chain([(mark.rings[0].clone(), mark.rings[1..].to_vec())])
    {
        rings.push(turned(outer, true));
        rings.extend(holes.into_iter().map(|h| turned(h, false)));
    }
    let one = region::without_overlaps(&rings);
    let before = area_of(letter) + mark.area;
    (area_of(&one) < before - OVERLAP_PART * mark.area).then_some(one)
}

/// A mark overlaps its letter when the area of both is smaller than the
/// sum of their areas by more than this part of the area of the mark.
const OVERLAP_PART: f64 = 0.001;

/// `ring` with a positive signed area (`outer`) or a negative one.
pub(crate) fn turned(mut ring: Vec<Point>, outer: bool) -> Vec<Point> {
    if (region::ring_signed_area(&ring) > 0.0) != outer {
        ring.reverse();
    }
    ring
}

/// `rings` (even-odd) for the stroke finder, which reads the nonzero rule:
/// as they are if each hole goes the other way from its outer ring, else
/// each outer ring counterclockwise and each hole clockwise (the audit of
/// P24: a hole drawn in the direction of its outer ring got columns across
/// it).
pub(crate) fn nonzero(rings: &[Vec<Point>]) -> Vec<Vec<Point>> {
    let regions = crate::glyph::regions(rings);
    let sign = |r: &[Point]| region::ring_signed_area(r) > 0.0;
    let first = regions.first().map(|(o, _)| sign(o));
    let right = regions
        .iter()
        .all(|(o, hs)| Some(sign(o)) == first && hs.iter().all(|h| sign(h) != sign(o)));
    if right {
        return rings.to_vec();
    }
    regions
        .into_iter()
        .flat_map(|(o, hs)| std::iter::once(turned(o, true)).chain(hs.into_iter().map(|h| turned(h, false))))
        .collect()
}

/// The area of rings by the even-odd rule.
fn area_of(rings: &[Vec<Point>]) -> f64 {
    crate::glyph::regions(rings)
        .iter()
        .map(|(outer, holes)| {
            region::ring_signed_area(outer).abs() - holes.iter().map(|h| region::ring_signed_area(h).abs()).sum::<f64>()
        })
        .sum()
}

/// The middle of the area of rings (outer rings and holes, the even-odd
/// rule): the centroid. `None` for no area.
fn centroid(rings: &[Vec<Point>]) -> Option<Point> {
    // The signed areas and moments of the rings; a hole has the sign
    // opposite to its outer ring.
    let (mut area, mut mx, mut my) = (0.0, 0.0, 0.0);
    for (k, r) in rings.iter().enumerate() {
        let (mut a, mut x, mut y) = (0.0, 0.0, 0.0);
        for i in 0..r.len() {
            let (p, q) = (r[i], r[(i + 1) % r.len()]);
            let c = p.x * q.y - q.x * p.y;
            a += c;
            x += (p.x + q.x) * c;
            y += (p.y + q.y) * c;
        }
        // The outer ring (the first) counts with its area, the holes
        // against it.
        let sign = if (k == 0) == (a >= 0.0) { 1.0 } else { -1.0 };
        area += sign * a;
        mx += sign * x;
        my += sign * y;
    }
    (area.abs() > 1e-12).then(|| Point::new(mx / (3.0 * area), my / (3.0 * area)))
}

/// One group of letters, in reading order: lines from top to bottom,
/// letters from left to right.
fn group(members: &[&Letter], small: &dyn Fn(&Letter) -> bool) -> Option<FoundGroup> {
    let bbox = members.iter().map(|l| l.bbox).reduce(BBox::union)?;
    // The lines: a letter goes on the first line whose height overlaps its
    // height enough (from the top of the letters).
    let mut by_top: Vec<&Letter> = members.to_vec();
    by_top.sort_by(|a, b| a.main.min.y.total_cmp(&b.main.min.y));
    let mut lines: Vec<(f64, f64, Vec<&Letter>)> = Vec::new();
    for l in by_top {
        let (top, bottom) = (l.main.min.y, l.main.max.y);
        let on = |(t, b, _): &(f64, f64, Vec<&Letter>)| {
            let overlap = bottom.min(*b) - top.max(*t);
            overlap >= LINE_OVERLAP * (bottom - top).min(*b - *t)
        };
        // A comma: its tail goes under the line (the audit of 2026-12-07:
        // it was a line of its own, with one more trim).
        let starts_in = |(t, b, _): &(f64, f64, Vec<&Letter>)| small(l) && top >= *t && top <= *b;
        let i = lines.iter().position(on).or_else(|| lines.iter().position(starts_in));
        match i.map(|i| &mut lines[i]) {
            Some((t, b, v)) => {
                *t = t.min(top);
                *b = b.max(bottom);
                v.push(l);
            }
            None => lines.push((top, bottom, vec![l])),
        }
    }
    lines.sort_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
    let lines: Vec<(f64, Vec<&Letter>)> = lines
        .into_iter()
        .map(|(_, _, mut line)| {
            // By the middle of the area: the long tail of a script letter
            // moves the middle of its box (ADR 0182).
            line.sort_by(|a, b| a.middle.x.total_cmp(&b.middle.x));
            (baseline_of(&line, small), line)
        })
        .collect();
    let height_mm = capital_height(&lines, small);
    let origin = Point::new(bbox.min.x, bbox.max.y);
    let mut letters = Vec::new();
    for (baseline, line) in &lines {
        let baseline = *baseline;
        for (i, l) in line.iter().enumerate() {
            let corner = Point::new(l.bbox.min.x, l.bbox.max.y);
            let width = l.bbox.width();
            let advance = match line.get(i + 1) {
                Some(next) => (next.bbox.min.x - l.bbox.min.x).max(MIN_ADVANCE * width),
                None => width + LAST_GAP * height_mm,
            };
            letters.push(FoundLetter {
                at: corner - origin,
                rings: l
                    .rings
                    .iter()
                    .map(|r| r.iter().map(|&p| p - corner).collect())
                    .collect(),
                baseline: baseline - corner.y,
                advance,
            });
        }
    }
    Some(FoundGroup {
        origin,
        height_mm,
        letters,
        japanese: false,
    })
}

/// The letters of `groups` with their columns, as [`ShapeLetters`] (one
/// for each group, in the same order). The letters are made on threads
/// (`route::threads`); `done` counts the letters that are made. `None` if
/// `stop` is set before all are made.
///
/// Two letters of a line that are near each other join with no trim (ADR
/// 0207): the letter before ends near the next letter (its route has a
/// target), and the next letter starts there (its route has a lead from the
/// end of the letter before, a run under its columns to its first part).
/// The letters are routed again where a lead changes, at most
/// [`JOIN_PASSES`] times; then the joins that are not made go.
pub fn make_letters(groups: &[FoundGroup], stop: &AtomicBool, done: &AtomicUsize) -> Option<Vec<ShapeLetters>> {
    // The letters of each group in the order in which they sew: a line can
    // sew from right to left (ADR 0221).
    let sewings: Vec<Sewing> = groups.iter().map(sewing).collect();
    let mut made = make_sewn(groups, &sewings, stop, done)?;
    let mut sewings = sewings;
    // A group with a line from right to left is made in reading order too,
    // and keeps the order with fewer trims (the audit of 2026-12-14: the
    // letters of a script font join to the right, and two lines of
    // "minimum" got three more trims from right to left).
    let back: Vec<usize> = (0..groups.len()).filter(|&g| sewings[g].is_back()).collect();
    if !back.is_empty() {
        let again: Vec<FoundGroup> = back.iter().map(|&g| groups[g].clone()).collect();
        let plain: Vec<Sewing> = again.iter().map(Sewing::reading).collect();
        let other = make_sewn(&again, &plain, stop, done)?;
        for ((g, plain), other) in back.into_iter().zip(plain).zip(other) {
            if trims(&other, &plain.order) < trims(&made[g], &sewings[g].order) {
                made[g] = other;
                sewings[g] = plain;
            }
        }
    }
    Some(
        groups
            .iter()
            .zip(made)
            .zip(sewings)
            .map(|((g, made), sewn)| shape_letters_of(g, made, sewn))
            .collect(),
    )
}

/// The letters of `group` (made, in reading order) that sew in the order
/// of `sewn`, as [`ShapeLetters`].
fn shape_letters_of(group: &FoundGroup, made: Vec<Made>, sewn: Sewing) -> ShapeLetters {
    let mut letters = Vec::with_capacity(made.len());
    let mut widths = Vec::new();
    for Made { letter, width, .. } in made {
        if width > 0.0 {
            widths.push(width);
        }
        letters.push(letter);
    }
    widths.sort_by(f64::total_cmp);
    let in_reading_order = sewn.order.iter().enumerate().all(|(k, &i)| k == i);
    ShapeLetters {
        height_mm: group.height_mm,
        japanese: group.japanese,
        stroke_mm: widths.get(widths.len() / 2).copied().unwrap_or(0.0),
        letters,
        sew_order: if in_reading_order { Vec::new() } else { sewn.order },
    }
}

/// The number of letters that [`make_letters`] makes for `groups`, for its
/// count `done`: a group with a line from right to left is made two times.
pub fn letters_to_make(groups: &[FoundGroup]) -> usize {
    groups
        .iter()
        .map(|g| g.letters.len() * if sewing(g).is_back() { 2 } else { 1 })
        .sum()
}

/// The trims of the letters `made` (in reading order) that sew in the
/// order `order`: in a letter, where a part ends farther from the start of
/// the next part than the default **Trim over**, and between letters that
/// do not join.
fn trims(made: &[Made], order: &[usize]) -> usize {
    let reach = emb_model::lettering::TRIM_OVER_MM - JOIN_SLACK_MM;
    let inside: usize = made
        .iter()
        .map(|m| {
            m.letter
                .columns
                .windows(2)
                .filter(|w| part_gap(&w[0], &w[1]).is_none_or(|g| g > reach))
                .count()
        })
        .sum();
    let between = order
        .windows(2)
        .filter(|w| !joined(&made[w[0]].letter, &made[w[1]].letter))
        .count();
    inside + between
}

/// The letters of `groups` with their columns, made in the order of
/// `sewings` with the joins of each line, in reading order.
fn make_sewn(
    groups: &[FoundGroup],
    sewings: &[Sewing],
    stop: &AtomicBool,
    done: &AtomicUsize,
) -> Option<Vec<Vec<Made>>> {
    let work: Vec<(usize, usize)> = sewings
        .iter()
        .enumerate()
        .flat_map(|(g, x)| x.order.iter().map(move |&i| (g, i)))
        .collect();
    // The joins of each letter of `work`, in its letter frame.
    let mut joins: Vec<Joins> = groups.iter().zip(sewings).flat_map(|(g, x)| line_joins(g, x)).collect();
    let letter_of = |k: usize| &groups[work[k].0].letters[work[k].1];
    let cap_of = |k: usize| groups[work[k].0].height_mm;
    let japanese_of = |k: usize| groups[work[k].0].japanese;
    let back_of = |k: usize| sewings[work[k].0].back[work[k].1];
    let mut made: Vec<Made> = on_threads(work.len(), stop, Some(done), |k| {
        make_letter(letter_of(k), cap_of(k), &joins[k], japanese_of(k), back_of(k))
    })?;
    // A change of the joins of a letter routes its strokes again.
    let redo = |made: &mut [Made], joins: &[Joins], again: &[bool]| -> Option<bool> {
        let which: Vec<usize> = (0..work.len()).filter(|&k| again[k]).collect();
        if which.is_empty() {
            return Some(false);
        }
        let kept: &[Made] = made;
        let letters = on_threads(which.len(), stop, None, |w| {
            let k = which[w];
            letter_from(
                letter_of(k),
                cap_of(k),
                &kept[k].strokes,
                &joins[k],
                japanese_of(k),
                back_of(k),
            )
        })?;
        for (k, letter) in which.into_iter().zip(letters) {
            made[k].letter = letter;
        }
        Some(true)
    };
    for _ in 0..JOIN_PASSES {
        // Where the letter before ends near the next letter, the next
        // letter starts there.
        let mut again = vec![false; work.len()];
        for k in 0..work.len().saturating_sub(1) {
            if joins[k].target.is_none() || joined(&made[k].letter, &made[k + 1].letter) {
                continue;
            }
            let lead = lead_after(&made[k].letter, letter_of(k + 1));
            if lead.is_some() && joins[k + 1].lead != lead {
                joins[k + 1].lead = lead;
                again[k + 1] = true;
            }
        }
        if !redo(&mut made, &joins, &again)? {
            break;
        }
    }
    // The joins that are not made go: those letters are routed again with
    // no such join. A new route can lose the join on its other side, so
    // again until all the joins that stay are made.
    for _ in 0..work.len() {
        let mut again = vec![false; work.len()];
        for k in 0..work.len().saturating_sub(1) {
            if joins[k].target.is_some() && !joined(&made[k].letter, &made[k + 1].letter) {
                joins[k].target = None;
                again[k] = true;
                if joins[k + 1].lead.take().is_some() {
                    again[k + 1] = true;
                }
            }
        }
        if !redo(&mut made, &joins, &again)? {
            break;
        }
    }
    // Back in reading order: letter `i` of each group is letter `i` of its
    // lettering.
    let mut slots: Vec<Vec<Option<Made>>> = groups
        .iter()
        .map(|g| g.letters.iter().map(|_| None).collect())
        .collect();
    for (&(g, i), m) in work.iter().zip(made) {
        slots[g][i] = Some(m);
    }
    slots.into_iter().map(|g| g.into_iter().collect()).collect()
}

/// The order in which the letters of a group sew (ADR 0221).
#[derive(Debug, Clone, PartialEq)]
struct Sewing {
    /// The letters (indexes into `FoundGroup::letters`) in the order in
    /// which they sew.
    order: Vec<usize>,
    /// The line of each letter (in reading order).
    line: Vec<usize>,
    /// For each letter of a line that sews from right to left, the advance
    /// of its mirror image, in mm: from its right edge to the right edge of
    /// the letter that sews after it on its line (`FoundLetter::advance`
    /// mirrored). `None` for a line from left to right.
    back: Vec<Option<f64>>,
}

impl Sewing {
    /// The letters of `group` in reading order, each line from left to
    /// right.
    fn reading(group: &FoundGroup) -> Sewing {
        let mut sewn = sewing(group);
        sewn.order = (0..group.letters.len()).collect();
        sewn.back = vec![None; group.letters.len()];
        sewn
    }

    /// A line sews from right to left.
    fn is_back(&self) -> bool {
        self.back.iter().any(Option::is_some)
    }
}

/// A line sews from right to left only if its right end is at least this
/// much nearer the end of the line before than its left end, in mm.
const BACK_GAIN_MM: f64 = 1.0;

/// The order in which the letters of `group` sew (ADR 0221). The lines sew
/// in reading order: the first line from left to right, and each next line
/// from its end that is nearer the end of the line before (the right end
/// by [`BACK_GAIN_MM`] at least). So after a line that ends at the right,
/// a line under it sews from right to left, and the needle does not go
/// back across the design. A letter is on the line of the letter before it
/// (in reading order) if their baselines are at most [`SAME_LINE`] of the
/// capital height apart, as in [`found_again`] (the lines of [`group`] are
/// in reading order and each has one baseline; the audit of 2026-12-14:
/// a test of the middles split a line at the two dots of a colon, whose
/// middles were a rounding apart).
fn sewing(group: &FoundGroup) -> Sewing {
    let letters = &group.letters;
    let n = letters.len();
    let bbox = |l: &FoundLetter| BBox::from_points(l.rings.iter().flatten().map(|&p| p + l.at));
    let base = |l: &FoundLetter| l.at.y + l.baseline;
    let mut line = vec![0; n];
    for i in 1..n {
        let (a, b) = (&letters[i - 1], &letters[i]);
        let same = (base(b) - base(a)).abs() <= SAME_LINE * group.height_mm;
        line[i] = line[i - 1] + usize::from(!same);
    }
    let mut order = Vec::with_capacity(n);
    let mut back = vec![None; n];
    let mut needle: Option<Point> = None;
    let mut start = 0;
    while start < n {
        let end = (start..n).find(|&i| line[i] != line[start]).unwrap_or(n);
        let boxes: Vec<BBox> = letters[start..end].iter().filter_map(bbox).collect();
        let Some(all) = boxes.iter().copied().reduce(BBox::union) else {
            order.extend(start..end);
            start = end;
            continue;
        };
        let y = base(&letters[start]);
        let (left, right) = (Point::new(all.min.x, y), Point::new(all.max.x, y));
        let rtl = needle.is_some_and(|p| p.distance(right) + BACK_GAIN_MM <= p.distance(left));
        if rtl {
            order.extend((start..end).rev());
            for i in start..end {
                let Some(b) = bbox(&letters[i]) else { continue };
                // As `group` gives the advance, mirrored: to the right edge
                // of the letter on its left, else the width and a gap.
                let advance = match (i > start).then(|| bbox(&letters[i - 1])).flatten() {
                    Some(next) => (b.max.x - next.max.x).max(MIN_ADVANCE * b.width()),
                    None => b.width() + LAST_GAP * group.height_mm,
                };
                back[i] = Some(advance);
            }
            needle = Some(left);
        } else {
            order.extend(start..end);
            needle = Some(right);
        }
        start = end;
    }
    Sewing { order, line, back }
}

/// The joins of a letter with the letters before and after it on its line,
/// in its letter frame.
#[derive(Debug, Clone, Default, PartialEq)]
struct Joins {
    /// Where the letter starts (the place of its outline nearest the end of
    /// the letter before).
    lead: Option<Point>,
    /// The outline of the next letter: the letter ends near it.
    target: Option<Vec<Vec<Point>>>,
}

/// The joins of the letters of `group`, in the order in which they sew
/// (`sewn`, ADR 0207 and 0221): two letters of a line join where the gap
/// between them is at most the default **Trim over** less
/// [`JOIN_MARGIN_MM`].
fn line_joins(group: &FoundGroup, sewn: &Sewing) -> Vec<Joins> {
    let letters = &group.letters;
    let mut out = vec![Joins::default(); sewn.order.len()];
    let reach = emb_model::lettering::TRIM_OVER_MM - JOIN_MARGIN_MM;
    for (k, pair) in sewn.order.windows(2).enumerate() {
        let (ia, ib) = (pair[0], pair[1]);
        if sewn.line[ia] != sewn.line[ib] {
            continue;
        }
        let (a, b) = (&letters[ia], &letters[ib]);
        let ring_a: Vec<Vec<Point>> = a.rings.iter().map(|r| r.iter().map(|&p| p + a.at).collect()).collect();
        let ring_b: Vec<Vec<Point>> = b.rings.iter().map(|r| r.iter().map(|&p| p + b.at).collect()).collect();
        // Letters whose boxes are farther apart than the reach do not join:
        // the search of the nearest points (each point of one letter with
        // each side of the other) is not needed (the audit of 2026-12-11:
        // 3.8 s for 12 letters of 6000 points each).
        let (Some(box_a), Some(box_b)) = (
            BBox::from_points(ring_a.iter().flatten().copied()),
            BBox::from_points(ring_b.iter().flatten().copied()),
        ) else {
            continue;
        };
        let gap_x = (box_b.min.x - box_a.max.x).max(box_a.min.x - box_b.max.x);
        let gap_y = (box_b.min.y - box_a.max.y).max(box_a.min.y - box_b.max.y);
        if gap_x.max(gap_y) > reach {
            continue;
        }
        if nearest_between(&ring_a, &ring_b).is_some_and(|(gap, _)| gap <= reach) {
            out[k].target = Some(
                b.rings
                    .iter()
                    .map(|r| r.iter().map(|&p| p + b.at - a.at).collect())
                    .collect(),
            );
        }
    }
    out
}

/// The gap between the end edge of the last column of `a` and the start
/// edge of the first part of the next letter `b` (in lettering space): the
/// stitch engine goes along the two edges to their nearest points, on the
/// end stitches, and sews a travel stitch between them if it is at most the
/// **Trim over** of the lettering (ADR 0207). `None` if one of them has no
/// columns.
fn letter_jump(a: &ShapeLetter, b: &ShapeLetter) -> Option<f64> {
    edge_gap(
        part_edge(a.columns.last()?, true)?.map(|p| p + a.at),
        part_edge(b.columns.first()?, false)?.map(|p| p + b.at),
    )
}

/// As [`letter_jump`], for two parts of one letter: from the end of `a` to
/// the start of `b`.
fn part_gap(a: &ObjectKind, b: &ObjectKind) -> Option<f64> {
    edge_gap(part_edge(a, true)?, part_edge(b, false)?)
}

/// The distance between an end edge and a start edge.
fn edge_gap([e0, e1]: [Point; 2], [s0, s1]: [Point; 2]) -> Option<f64> {
    Some(
        e0.distance_to_segment(s0, s1)
            .min(e1.distance_to_segment(s0, s1))
            .min(s0.distance_to_segment(e0, e1))
            .min(s1.distance_to_segment(e0, e1)),
    )
}

/// The end edge (`last`) or the start edge of a part of a letter, in its
/// letter frame. A column that the layout makes a run along its middle
/// line (the stitch type Auto) ends at the middle of its edge.
fn part_edge(k: &ObjectKind, last: bool) -> Option<[Point; 2]> {
    let end = |p: &Path| if last { p.points().last() } else { p.points().next() };
    match k {
        ObjectKind::Satin { geometry, .. }
            if crate::glyph::middle_width(geometry).is_some_and(|w| w < crate::glyph::AUTO_MIN_SATIN_MM) =>
        {
            let c = end(&geometry.rail_a)?.midpoint(end(&geometry.rail_b)?);
            Some([c, c])
        }
        ObjectKind::Satin { geometry, .. } => Some([end(&geometry.rail_a)?, end(&geometry.rail_b)?]),
        ObjectKind::Running { path, .. } => end(path).map(|p| [p, p]),
        _ => None,
    }
}

/// The letters `a` and `b` (the next one) join: the needle goes from the
/// end of `a` to the start of `b` with no trim.
fn joined(a: &ShapeLetter, b: &ShapeLetter) -> bool {
    letter_jump(a, b).is_some_and(|j| j <= emb_model::lettering::TRIM_OVER_MM - JOIN_SLACK_MM)
}

/// The lead of the letter `next` after the letter `a` (made): the place of
/// its outline nearest the end of `a`, in its letter frame, if it is in
/// reach.
fn lead_after(a: &ShapeLetter, next: &FoundLetter) -> Option<Point> {
    let end: Vec<Point> = part_edge(a.columns.last()?, true)?.map(|p| p + a.at).to_vec();
    let rings: Vec<Vec<Point>> = next
        .rings
        .iter()
        .map(|r| r.iter().map(|&p| p + next.at).collect())
        .collect();
    let reach = emb_model::lettering::TRIM_OVER_MM - JOIN_MARGIN_MM;
    let (gap, q) = nearest_between(&[end], &rings)?;
    (gap <= reach).then(|| q - next.at)
}

/// The point of `b` nearest `a` and its distance from `a` (rings as
/// closed polygons; the nearest pair has a corner of one of them).
fn nearest_between(a: &[Vec<Point>], b: &[Vec<Point>]) -> Option<(f64, Point)> {
    let on = |p: Point, s: Point, e: Point| {
        let d = e - s;
        let len = d.dot(d);
        if len <= 0.0 {
            return s;
        }
        s + d * ((p - s).dot(d) / len).clamp(0.0, 1.0)
    };
    let mut best: Option<(f64, Point)> = None;
    let mut take = |d: f64, q: Point| {
        if best.is_none_or(|(b, _)| d < b) {
            best = Some((d, q));
        }
    };
    for (from, to, from_a) in [(a, b, true), (b, a, false)] {
        for r in from {
            for &p in r {
                for t in to {
                    for i in 0..t.len() {
                        let q = on(p, t[i], t[(i + 1) % t.len()]);
                        // The point on `b`: `q` from a corner of `a`, or the corner
                        // of `b`.
                        if from_a {
                            take(p.distance(q), q);
                        } else {
                            take(p.distance(q), p);
                        }
                    }
                }
            }
        }
    }
    best
}

/// `f` of each index below `n`, on threads. `done` counts the results.
/// `None` if `stop` is set before all are made.
fn on_threads<T: Send>(
    n: usize,
    stop: &AtomicBool,
    done: Option<&AtomicUsize>,
    f: impl Fn(usize) -> T + Sync,
) -> Option<Vec<T>> {
    let next = AtomicUsize::new(0);
    let made: Mutex<Vec<Option<T>>> = Mutex::new((0..n).map(|_| None).collect());
    let threads = crate::route::threads().min(n).max(1);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    if k >= n {
                        return;
                    }
                    let one = f(k);
                    if let Ok(mut m) = made.lock() {
                        m[k] = Some(one);
                    }
                    if let Some(done) = done {
                        done.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    if stop.load(Ordering::Relaxed) {
        return None;
    }
    made.into_inner().ok()?.into_iter().collect()
}

/// [`find_letters`] and [`make_letters`] with no stop: each group as the
/// origin of its lettering space and its letters.
pub fn letters_from_shapes(shapes: &[Vec<Vec<Point>>]) -> Vec<(Point, ShapeLetters)> {
    let groups = find_letters(shapes);
    let made = make_letters(&groups, &AtomicBool::new(false), &AtomicUsize::new(0)).unwrap_or_default();
    groups.iter().map(|g| g.origin).zip(made).collect()
}

/// The kept letters of lettering from shapes as a group that
/// [`find_letters`] found (Make Letters Again, ADR 0215): the same outlines,
/// places and baselines at the same capital height, in lettering space
/// (the origin is 0). [`make_letters`] makes their columns, joins and route
/// again with the engine of this version; the letters stay the same
/// letters, in the same order.
pub fn found_again(shapes: &ShapeLetters) -> FoundGroup {
    let cap = shapes.height_mm;
    let letters = &shapes.letters;
    let line = |l: &ShapeLetter| l.at.y + l.baseline;
    let found = letters
        .iter()
        .enumerate()
        .map(|(i, l)| {
            // As [`group`] gives it: to the left of the next letter on the
            // line, else the width and a gap.
            let width = l.bbox().map_or(0.0, |b| b.width());
            let advance = match letters.get(i + 1) {
                Some(next) if (line(next) - line(l)).abs() <= SAME_LINE * cap => {
                    (next.at.x - l.at.x).max(MIN_ADVANCE * width)
                }
                _ => width + LAST_GAP * cap,
            };
            FoundLetter {
                at: l.at,
                rings: l.outline.clone(),
                baseline: l.baseline,
                advance,
            }
        })
        .collect();
    FoundGroup {
        origin: Point::ZERO,
        height_mm: cap,
        letters: found,
        japanese: shapes.japanese,
    }
}

/// One letter, as a letter of a TrueType font is made (`Font::make_route`):
/// the stroke finder with the split of Latin letters, or with no split if
/// that has much fewer faults ([`OFF_PART`]; a shape that is not a Latin
/// letter), the ends of the columns to the
/// corners of the outline, and the route with the outline, at the capital
/// height of the embroidery fonts. Also the typical width of its columns
/// (0: none).
///
/// The route has the joins `joins` to the letters before and after (ADR
/// 0207). A letter of `japanese` text has the choice of the split with
/// bridges and no tuning of the ends (ADR 0218). A letter with `back` (the
/// advance of its mirror image) is in a line that sews from right to left:
/// its route goes from right to left (ADR 0221).
fn make_letter(found: &FoundLetter, cap: f64, joins: &Joins, japanese: bool, back: Option<f64>) -> Made {
    let strokes = strokes_of(found, cap, None, japanese);
    let width = if strokes.shapes.strokes.satins.is_empty() {
        0.0
    } else {
        strokes.shapes.strokes.typical_width / strokes.u
    };
    let letter = letter_from(found, cap, &strokes, joins, japanese, back);
    Made { strokes, letter, width }
}

/// A letter of shapes as [`make_letter`] makes it: its strokes (a change of
/// its joins routes them again), the letter and the typical width of its
/// columns (0: none).
struct Made {
    strokes: InUnits,
    letter: ShapeLetter,
    width: f64,
}

/// The strokes of a letter in the units of a font: the shapes of the
/// stroke finder, the rings in units, and the scale of units for each mm.
struct InUnits {
    shapes: GlyphShapes,
    rings: Vec<Vec<Point>>,
    u: f64,
}

/// The strokes of `found` at the capital height `cap`, mm: the stroke
/// finder with the split `split`, or with the choice of [`make_letter`] for
/// `None`. For a letter of `japanese` text, the choice also has the split
/// with bridges (the split of kana and kanji, `Split::for_char`): it
/// replaces the other if it has fewer faults (ADR 0218).
fn strokes_of(found: &FoundLetter, cap: f64, split: Option<Split>, japanese: bool) -> InUnits {
    // The stroke finder works in the units of a font: the rings at a
    // capital height of UNITS_CAP (its limits are for such numbers), with
    // the baseline at Y = 0 (the route starts a letter there).
    let u = UNITS_CAP / cap.max(1e-9);
    let base = Point::new(0.0, found.baseline);
    let in_units: Vec<Vec<Point>> = nonzero(&found.rings)
        .iter()
        .map(|r| r.iter().map(|&p| (p - base) * u).collect())
        .collect();
    // Shapes are not letters: a wide stroke can end on a thin one (the
    // wide bridges of the split, kept if no worse).
    let mut shapes = match split {
        Some(split) => GlyphShapes::with_split_wide(&in_units, UNITS_CAP, split, true),
        None => {
            let notches = GlyphShapes::with_split_wide(&in_units, UNITS_CAP, Split::Notches, true);
            let off = GlyphShapes::with_split(&in_units, UNITS_CAP, Split::Off);
            let (with, without) = (notches.faults(UNITS_CAP), off.faults(UNITS_CAP));
            let (chosen, faults) = if without < OFF_PART * with && without + OFF_LESS <= with {
                (off, without)
            } else {
                (notches, with)
            };
            match japanese.then(|| GlyphShapes::with_split_wide(&in_units, UNITS_CAP, Split::Bridges, true)) {
                Some(bridges) if bridges.faults(UNITS_CAP) < faults => bridges,
                _ => chosen,
            }
        }
    };
    // The holes that show get columns: a script word is one shape, and a
    // hole between its columns is a small part of it (ADR 0240).
    shapes.fill_holes(UNITS_CAP, GAP_RADIUS_MM * u);
    InUnits {
        shapes,
        rings: in_units,
        u,
    }
}

/// The letter `found` from its strokes, with the joins `joins`; the ends of
/// the columns of a letter of `japanese` text stay as they are. With
/// `back`, the route goes from right to left (see [`make_letter`]).
fn letter_from(
    found: &FoundLetter,
    cap: f64,
    strokes: &InUnits,
    joins: &Joins,
    japanese: bool,
    back: Option<f64>,
) -> ShapeLetter {
    let columns = if strokes.shapes.strokes.satins.is_empty() {
        Vec::new()
    } else {
        let tune = !japanese;
        columns_in(found, cap, strokes, joins, tune, back, 0.0, crate::route::threads()).0
    };
    ShapeLetter {
        at: found.at,
        outline: found.rings.clone(),
        baseline: found.baseline,
        routed: !columns.is_empty(),
        columns_cover: strokes.shapes.columns_cover(),
        columns,
    }
}

/// The columns of `found` for Convert to Satin (P24 Milestone 4, ADR 0189):
/// `None` if they cover less than `min_cover` of it or are more than
/// `most` (the stroke finder only: the ends and the route, which take the
/// most time and memory, come after the check; the audit of P24).
pub(crate) fn convert_columns(found: &FoundLetter, cap: f64, min_cover: f64, most: usize) -> Option<Vec<ObjectKind>> {
    let strokes = strokes_of(found, cap, None, false);
    let s = &strokes.shapes.strokes;
    if s.satins.is_empty() || s.coverage < min_cover || s.satins.len() > most {
        return None;
    }
    // A shape of many strokes (the hair of a drawing) can have no way
    // under the parts that are not sewn: where the route has a trim, a run
    // along the edges of the sewn columns (ADR 0214).
    // One thread for the cuts: Convert works on one shape at a time, and a
    // router for each cut on each processor took up to 0.7 GB at the size
    // limits (the audit of 2026-12-11).
    let (columns, _) = columns_in(found, cap, &strokes, &Joins::default(), true, None, SEWN_EDGE_MM, 1);
    (!columns.is_empty()).then_some(columns)
}

/// A travel run of Convert to Satin can go along the edge of a column
/// sewn before it, at most this far in from the edge, mm (ADR 0214): where
/// the satin stitches turn.
const SEWN_EDGE_MM: f64 = 0.3;

/// The columns of the strokes `strokes` of `found`: with `tune`, the ends to
/// the corners of the outline (`tune::round_parts`, `tune::extend_ends`);
/// the route with the joins `joins` (in the letter frame); in mm in the
/// letter frame, and the trims of the route. With `back` (the advance of
/// the mirror image, mm), the route goes from right to left: the letter is
/// routed as its mirror image (ADR 0221, as a letter of a script from
/// right to left, `route::route_with_splits_dir`). With `sewn_edge_mm`, a
/// travel run can go along the edge of a sewn column
/// (`route::LetterJoins::sewn_edge`).
#[allow(clippy::too_many_arguments)]
fn columns_in(
    found: &FoundLetter,
    cap: f64,
    strokes: &InUnits,
    joins: &Joins,
    tune: bool,
    back: Option<f64>,
    sewn_edge_mm: f64,
    threads: usize,
) -> (Vec<ObjectKind>, usize) {
    let (shapes, in_units, u) = (&strokes.shapes, &strokes.rings, strokes.u);
    let base = Point::new(0.0, found.baseline);
    // The ends and the route at the capital height of the embroidery fonts.
    let s = DESIGN_CAP_MM / UNITS_CAP;
    let up = Transform::scale(s, s);
    let mut parts = shapes.satin_parts();
    for p in &mut parts {
        p.transform(&up);
    }
    let scale = |r: &Vec<Point>| -> Vec<Point> { r.iter().map(|&p| p * s).collect() };
    let fills: Vec<(Vec<Point>, Vec<Vec<Point>>)> = shapes
        .fills
        .iter()
        .map(|(outer, holes)| (scale(outer), holes.iter().map(scale).collect()))
        .collect();
    // Not for Japanese text: the route of kana and kanji with tuned ends
    // puts needle points out of the outline (ADR 0217, 0218), as in a
    // font (ADR 0154).
    if tune {
        crate::tune::round_parts(&mut parts, &fills, DESIGN_CAP_MM);
        crate::tune::extend_ends(&mut parts, &fills, DESIGN_CAP_MM);
        // The tuning can take the column of a hole away: the holes get
        // columns again (ADR 0240).
        let satins: Vec<emb_model::SatinGeometry> = parts
            .iter()
            .filter_map(|p| match p {
                ObjectKind::Satin { geometry, .. } => Some(geometry.clone()),
                _ => None,
            })
            .collect();
        let holes = GlyphShapes::hole_columns(
            &fills,
            &satins,
            DESIGN_CAP_MM,
            shapes.strokes.max_width * s,
            GAP_RADIUS_MM * DESIGN_CAP_MM / cap.max(1e-9),
        );
        parts.extend(holes.into_iter().map(|geometry| ObjectKind::Satin {
            geometry,
            params: emb_model::SatinParams::default(),
        }));
    }
    let mut emb = EmbLetter {
        advance_mm: found.advance * u * s,
        parts,
        fixed: false,
        tuning: Vec::new(),
        fill_parts: Vec::new(),
    };
    let mut outline: Vec<Vec<Point>> = in_units.iter().map(scale).collect();
    // The joins in the coordinates of the route: at the capital height of
    // the embroidery fonts, with the baseline at Y = 0.
    let to_route = DESIGN_CAP_MM / cap.max(1e-9);
    let at = |p: Point| (p - base) * to_route;
    let reach = (emb_model::lettering::TRIM_OVER_MM - JOIN_MARGIN_MM) * to_route;
    let mut letter_joins = crate::route::LetterJoins {
        lead: joins.lead.map(at),
        target: joins.target.as_ref().map(|rings| {
            (
                rings.iter().map(|r| r.iter().map(|&p| at(p)).collect()).collect(),
                reach,
            )
        }),
        thin: crate::glyph::AUTO_MIN_SATIN_MM * to_route,
        sewn_edge: sewn_edge_mm * to_route,
    };
    // The cuts of the letter on `threads` threads: for lettering, the
    // letters are on threads too, but a letter of many parts can be the
    // last one, alone (ADR 0207).
    // From right to left: the mirror image about the middle of the box of
    // the letter, so the letter stays where it is.
    let mirror = back
        .zip(BBox::from_points(outline.iter().flatten().copied()))
        .map(|(advance, b)| {
            emb.advance_mm = advance * u * s;
            Transform::scale(-1.0, 1.0).then(Transform::translate(b.min.x + b.max.x, 0.0))
        });
    if let Some(m) = &mirror {
        for p in &mut emb.parts {
            p.transform(m);
        }
        for q in outline.iter_mut().flatten() {
            *q = m.apply(*q);
        }
        letter_joins.lead = letter_joins.lead.map(|q| m.apply(q));
        for q in letter_joins
            .target
            .iter_mut()
            .flat_map(|(rings, _)| rings.iter_mut().flatten())
        {
            *q = m.apply(*q);
        }
    }
    let (mut routed, found_route) =
        crate::route::route_with_splits_joined(&emb, DESIGN_CAP_MM, Some(&outline), threads, &letter_joins);
    if let Some(m) = &mirror {
        for p in &mut routed.parts {
            p.transform(m);
        }
    }
    // Back to mm, in the letter frame.
    let k = cap / DESIGN_CAP_MM;
    let down = Transform::scale(k, k).then(Transform::translate(base.x, base.y));
    let mut columns = routed.parts;
    for p in &mut columns {
        p.transform(&down);
    }
    (columns, found_route.trims)
}

/// The letters of lettering from shapes for the layout
/// (`layout::shapes_layout`). Letter `i` is `ShapeLetters::letters[i]`.
pub struct ShapesSource<'a> {
    shapes: &'a ShapeLetters,
}

impl<'a> ShapesSource<'a> {
    pub fn new(shapes: &'a ShapeLetters) -> ShapesSource<'a> {
        ShapesSource { shapes }
    }

    pub fn shapes(&self) -> &'a ShapeLetters {
        self.shapes
    }
}

/// `true` if `letter` sews as its columns with the stitch type `stitch`
/// (as a letter of a TrueType font, `source::columns`).
fn columns(letter: &ShapeLetter, stitch: LetterStitch) -> bool {
    match stitch {
        LetterStitch::Satin => !letter.columns.is_empty(),
        LetterStitch::Fill => false,
        LetterStitch::Auto => letter.columns_cover && !letter.columns.is_empty(),
    }
}

/// The fills of a letter: its regions.
fn fills(letter: &ShapeLetter) -> Vec<ObjectKind> {
    crate::glyph::regions(&letter.outline)
        .into_iter()
        .map(|(outer, holes)| ObjectKind::Fill {
            outer: Path::polygon(&outer),
            holes: holes.iter().map(|h| Path::polygon(h)).collect(),
            params: FillParams::default(),
        })
        .collect()
}

impl LetterSource for ShapesSource<'_> {
    /// The letters are made from outlines, as the letters of a TrueType
    /// font: the layout makes thin columns runs.
    fn font_ref(&self) -> FontRef {
        FontRef::new("", "")
    }

    fn cap_height(&self) -> f64 {
        self.shapes.height_mm
    }

    fn line_height(&self) -> f64 {
        1.2 * self.shapes.height_mm
    }

    fn space(&self) -> f64 {
        0.25 * self.shapes.height_mm
    }

    /// The layout of shapes does not use characters.
    fn letter(&self, _c: char) -> Option<u32> {
        None
    }

    fn advance(&self, letter: u32) -> f64 {
        self.shapes
            .letters
            .get(letter as usize)
            .and_then(ShapeLetter::bbox)
            .map_or(0.0, |b| b.width())
    }

    fn kerning(&self, _left: u32, _right: u32) -> f64 {
        0.0
    }

    fn parts(&self, letter: u32, stitch: LetterStitch, _scale: f64) -> Vec<ObjectKind> {
        let Some(l) = self.shapes.letters.get(letter as usize) else {
            return Vec::new();
        };
        if columns(l, stitch) {
            l.columns.clone()
        } else {
            fills(l)
        }
    }

    fn fixed(&self, letter: u32, stitch: LetterStitch, _scale: f64) -> bool {
        self.shapes
            .letters
            .get(letter as usize)
            .is_some_and(|l| l.routed && columns(l, stitch))
    }

    fn size_range(&self, stitch: LetterStitch) -> Option<(f64, f64)> {
        let ratio = self.shapes.stroke_mm / self.shapes.height_mm;
        if ratio > 0.0 {
            crate::source::size_range(ratio, stitch)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests;
