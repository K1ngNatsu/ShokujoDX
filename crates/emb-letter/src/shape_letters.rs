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
/// the lower one at least.
const LINE_OVERLAP: f64 = 0.5;
/// The columns with no split replace the columns with the split of Latin
/// letters only if they have less than this part of their faults, and at
/// least [`OFF_LESS`] fewer: the split of Latin letters is the choice of
/// the trial of P21 Milestone 8 for letters (the measure of faults does
/// not see all that the eye sees; with no split, the "f" of a condensed
/// font is one column).
const OFF_PART: f64 = 0.5;
const OFF_LESS: f64 = 1.0;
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
        let line = lines.iter_mut().find(|(t, b, _)| {
            let overlap = bottom.min(*b) - top.max(*t);
            overlap >= LINE_OVERLAP * (bottom - top).min(*b - *t)
        });
        match line {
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
            // The baseline: the bottom of most letters (not of the letters
            // with descenders, and not of the small ones).
            let mut bottoms: Vec<f64> = line.iter().filter(|l| !small(l)).map(|l| l.main.max.y).collect();
            if bottoms.is_empty() {
                bottoms = line.iter().map(|l| l.main.max.y).collect();
            }
            bottoms.sort_by(f64::total_cmp);
            (bottoms[bottoms.len() / 2], line)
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
    })
}

/// The letters of `groups` with their columns, as [`ShapeLetters`] (one
/// for each group, in the same order). The letters are made on threads
/// (`route::threads`); `done` counts the letters that are made. `None` if
/// `stop` is set before all are made.
pub fn make_letters(groups: &[FoundGroup], stop: &AtomicBool, done: &AtomicUsize) -> Option<Vec<ShapeLetters>> {
    let work: Vec<(usize, usize)> = groups
        .iter()
        .enumerate()
        .flat_map(|(g, x)| (0..x.letters.len()).map(move |i| (g, i)))
        .collect();
    let next = AtomicUsize::new(0);
    let made: Mutex<Vec<Option<(ShapeLetter, f64)>>> = Mutex::new(vec![None; work.len()]);
    let threads = crate::route::threads().min(work.len()).max(1);
    emb_geom::threads::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(g, i)) = work.get(k) else { return };
                    let found = &groups[g].letters[i];
                    let letter = make_letter(found, groups[g].height_mm);
                    if let Ok(mut m) = made.lock() {
                        m[k] = Some(letter);
                    }
                    done.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    if stop.load(Ordering::Relaxed) {
        return None;
    }
    let mut made = made.into_inner().ok()?.into_iter();
    groups
        .iter()
        .map(|g| {
            let mut letters = Vec::with_capacity(g.letters.len());
            let mut widths = Vec::new();
            for _ in 0..g.letters.len() {
                let (letter, width) = made.next()??;
                if width > 0.0 {
                    widths.push(width);
                }
                letters.push(letter);
            }
            widths.sort_by(f64::total_cmp);
            Some(ShapeLetters {
                height_mm: g.height_mm,
                stroke_mm: widths.get(widths.len() / 2).copied().unwrap_or(0.0),
                letters,
            })
        })
        .collect()
}

/// [`find_letters`] and [`make_letters`] with no stop: each group as the
/// origin of its lettering space and its letters.
pub fn letters_from_shapes(shapes: &[Vec<Vec<Point>>]) -> Vec<(Point, ShapeLetters)> {
    let groups = find_letters(shapes);
    let made = make_letters(&groups, &AtomicBool::new(false), &AtomicUsize::new(0)).unwrap_or_default();
    groups.iter().map(|g| g.origin).zip(made).collect()
}

/// One letter, as a letter of a TrueType font is made (`Font::make_route`):
/// the stroke finder with the split of Latin letters, or with no split if
/// that has much fewer faults ([`OFF_PART`]; a shape that is not a Latin
/// letter), the ends of the columns to the
/// corners of the outline, and the route with the outline, at the capital
/// height of the embroidery fonts. Also the typical width of its columns
/// (0: none).
pub(crate) fn make_letter(found: &FoundLetter, cap: f64) -> (ShapeLetter, f64) {
    make_letter_in(found, cap, None)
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
/// `None`.
fn strokes_of(found: &FoundLetter, cap: f64, split: Option<Split>) -> InUnits {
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
    let shapes = match split {
        Some(split) => GlyphShapes::with_split_wide(&in_units, UNITS_CAP, split, true),
        None => {
            let notches = GlyphShapes::with_split_wide(&in_units, UNITS_CAP, Split::Notches, true);
            let off = GlyphShapes::with_split(&in_units, UNITS_CAP, Split::Off);
            let (with, without) = (notches.faults(UNITS_CAP), off.faults(UNITS_CAP));
            if without < OFF_PART * with && without + OFF_LESS <= with {
                off
            } else {
                notches
            }
        }
    };
    InUnits {
        shapes,
        rings: in_units,
        u,
    }
}

/// [`make_letter`] with the split `split`, or with the choice of
/// [`make_letter`] for `None`.
fn make_letter_in(found: &FoundLetter, cap: f64, split: Option<Split>) -> (ShapeLetter, f64) {
    let strokes = strokes_of(found, cap, split);
    let columns = if strokes.shapes.strokes.satins.is_empty() {
        Vec::new()
    } else {
        columns_in(found, cap, &strokes)
    };
    let width = if strokes.shapes.strokes.satins.is_empty() {
        0.0
    } else {
        strokes.shapes.strokes.typical_width / strokes.u
    };
    let letter = ShapeLetter {
        at: found.at,
        outline: found.rings.clone(),
        baseline: found.baseline,
        routed: !columns.is_empty(),
        columns_cover: strokes.shapes.columns_cover(),
        columns,
    };
    (letter, width)
}

/// The columns of `found` for Convert to Satin (P24 Milestone 4, ADR 0189):
/// `None` if they cover less than `min_cover` of it or are more than
/// `most` (the stroke finder only: the ends and the route, which take the
/// most time and memory, come after the check; the audit of P24).
pub(crate) fn convert_columns(found: &FoundLetter, cap: f64, min_cover: f64, most: usize) -> Option<Vec<ObjectKind>> {
    let strokes = strokes_of(found, cap, None);
    let s = &strokes.shapes.strokes;
    if s.satins.is_empty() || s.coverage < min_cover || s.satins.len() > most {
        return None;
    }
    let columns = columns_in(found, cap, &strokes);
    (!columns.is_empty()).then_some(columns)
}

/// The columns of the strokes `strokes` of `found`: the ends to the corners
/// of the outline and the route, in mm in the letter frame.
fn columns_in(found: &FoundLetter, cap: f64, strokes: &InUnits) -> Vec<ObjectKind> {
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
    crate::tune::round_parts(&mut parts, &fills, DESIGN_CAP_MM);
    crate::tune::extend_ends(&mut parts, &fills, DESIGN_CAP_MM);
    let emb = EmbLetter {
        advance_mm: found.advance * u * s,
        parts,
        fixed: false,
        tuning: Vec::new(),
        fill_parts: Vec::new(),
    };
    let outline: Vec<Vec<Point>> = in_units.iter().map(scale).collect();
    let (routed, _) = crate::route::route_with_splits_dir(&emb, DESIGN_CAP_MM, Some(&outline), false, 1);
    // Back to mm, in the letter frame.
    let k = cap / DESIGN_CAP_MM;
    let down = Transform::scale(k, k).then(Transform::translate(base.x, base.y));
    let mut columns = routed.parts;
    for p in &mut columns {
        p.transform(&down);
    }
    columns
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
