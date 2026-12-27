//! Filled regions (polygons with holes) and boolean and offset operations.
//!
//! The operations use the `geo` crate with its `i_overlay` back end (pure Rust).
//! See ADR 0002. [`without_overlaps`] uses `i_overlay` itself, for the
//! nonzero fill rule of font outlines.

use geo::algorithm::buffer::{BufferStyle, LineJoin};
use geo::{BooleanOps, Buffer, Coord, LineString, MultiLineString, MultiPolygon, Polygon};

use crate::{BBox, DEFAULT_FLATTEN_TOLERANCE_MM, Path, Point, Polyline};

/// A filled area: one outer ring and zero or more holes.
///
/// Rings do not repeat the first point at the end.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Region {
    pub outer: Vec<Point>,
    pub holes: Vec<Vec<Point>>,
}

/// Groups closed subpaths into outer shapes with their holes, by even-odd
/// nesting: a subpath inside an odd number of others is a hole of the
/// smallest outer shape that contains it. Subpaths with no area are left
/// out. The outer shapes keep the order of `subs`.
pub fn nest(subs: &[Path]) -> Vec<(Path, Vec<Path>)> {
    let rings: Vec<Vec<Point>> = subs
        .iter()
        .map(|s| s.flatten(NEST_TOL_MM).into_iter().flat_map(|pl| pl.points).collect())
        .collect();
    let areas: Vec<f64> = rings.iter().map(|r| ring_signed_area(r).abs()).collect();
    let n = rings.len();
    let boxes: Vec<Option<BBox>> = rings.iter().map(|r| BBox::from_points(r.iter().copied())).collect();
    // The rings of each strip of the drawing, so a picture of thousands of
    // small parts does not test each pair.
    let all = boxes.iter().flatten().copied().reduce(BBox::union);
    let strips = n.clamp(1, 1024);
    let strip = |x: f64| -> usize {
        all.filter(|a| a.width() > 0.0).map_or(0, |a| {
            (((x - a.min.x) / a.width() * strips as f64) as usize).min(strips - 1)
        })
    };
    let mut in_strip: Vec<Vec<usize>> = vec![Vec::new(); strips];
    for (j, b) in boxes.iter().enumerate() {
        if let Some(b) = b {
            for s in &mut in_strip[strip(b.min.x)..=strip(b.max.x)] {
                s.push(j);
            }
        }
    }
    // `containers[i]`: rings that contain ring i (tested with its first point).
    let containers: Vec<Vec<usize>> = (0..n)
        .map(|i| {
            let Some(&p) = rings[i].first() else { return Vec::new() };
            (in_strip[strip(p.x)].iter().copied())
                .filter(|&j| {
                    j != i
                        && areas[j] > areas[i]
                        && boxes[j].is_some_and(|b| b.contains(p))
                        && ring_contains(&rings[j], p)
                })
                .collect()
        })
        .collect();
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    let mut group_of = vec![usize::MAX; n];
    for i in 0..n {
        if areas[i] > 0.0 && containers[i].len().is_multiple_of(2) {
            group_of[i] = groups.len();
            groups.push((i, Vec::new()));
        }
    }
    for i in 0..n {
        if areas[i] == 0.0 || containers[i].len().is_multiple_of(2) {
            continue;
        }
        // Smallest containing outer shape (even depth).
        let parent = containers[i]
            .iter()
            .copied()
            .filter(|&j| containers[j].len().is_multiple_of(2))
            .min_by(|&a, &b| areas[a].total_cmp(&areas[b]));
        if let Some(pj) = parent
            && let Some(g) = groups.get_mut(group_of[pj])
        {
            g.1.push(i);
        }
    }
    groups
        .into_iter()
        .map(|(o, hs)| (subs[o].clone(), hs.into_iter().map(|h| subs[h].clone()).collect()))
        .collect()
}

/// Tolerance to flatten subpaths for the nesting test of [`nest`].
const NEST_TOL_MM: f64 = 0.05;

/// The corner style for [`offset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// Sharp corners. Corners sharper than about 10° are cut off.
    Miter,
    /// Sharp corners, but corners sharper than 45° are cut off, so no
    /// corner goes more than about 2.6 times the distance out.
    ShortMiter,
    /// Rounded corners, approximated within the default flatten tolerance.
    Round,
    /// Corners cut off with a straight line.
    Bevel,
}

impl Region {
    pub fn new(outer: Vec<Point>, holes: Vec<Vec<Point>>) -> Self {
        Self { outer, holes }
    }

    /// Makes a region from closed polylines. Open polylines are treated as closed.
    pub fn from_polylines(outer: &Polyline, holes: &[Polyline]) -> Self {
        Self {
            outer: outer.points.clone(),
            holes: holes.iter().map(|h| h.points.clone()).collect(),
        }
    }

    /// Area in mm². Holes are subtracted.
    pub fn area(&self) -> f64 {
        let holes: f64 = self.holes.iter().map(|h| ring_signed_area(h).abs()).sum();
        ring_signed_area(&self.outer).abs() - holes
    }

    pub fn bbox(&self) -> Option<BBox> {
        BBox::from_points(self.outer.iter().copied())
    }

    /// Returns `true` if the point is inside the outer ring and not inside a hole.
    pub fn contains(&self, p: Point) -> bool {
        ring_contains(&self.outer, p) && !self.holes.iter().any(|h| ring_contains(h, p))
    }

    pub fn to_geo(&self) -> Polygon<f64> {
        Polygon::new(
            ring_to_geo(&self.outer),
            self.holes.iter().map(|h| ring_to_geo(h)).collect(),
        )
    }

    pub fn from_geo(p: &Polygon<f64>) -> Self {
        Self {
            outer: ring_from_geo(p.exterior()),
            holes: p.interiors().iter().map(ring_from_geo).collect(),
        }
    }
}

/// Signed area of a ring. With the Y axis down, a positive value means the
/// ring goes clockwise on screen.
pub fn ring_signed_area(ring: &[Point]) -> f64 {
    let n = ring.len();
    if n < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        sum += a.cross(b);
    }
    sum / 2.0
}

/// `true` if `p` is in an odd number of `rings`: in the area of rings that
/// do not overlap (an outer ring and not a hole of it).
pub fn rings_contain(rings: &[Vec<Point>], p: Point) -> bool {
    rings.iter().filter(|r| ring_contains(r, p)).count() % 2 == 1
}

/// Even-odd point-in-ring test.
pub fn ring_contains(ring: &[Point], p: Point) -> bool {
    let n = ring.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (ring[i], ring[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn ring_to_geo(ring: &[Point]) -> LineString<f64> {
    // `Polygon::new` closes the ring.
    LineString::new(ring.iter().map(|p| Coord { x: p.x, y: p.y }).collect())
}

fn ring_from_geo(ls: &LineString<f64>) -> Vec<Point> {
    let mut pts: Vec<Point> = ls.coords().map(|c| Point::new(c.x, c.y)).collect();
    if pts.len() > 1 && pts.first() == pts.last() {
        pts.pop();
    }
    pts
}

fn to_multi(regions: &[Region]) -> MultiPolygon<f64> {
    MultiPolygon::new(regions.iter().map(Region::to_geo).collect())
}

fn from_multi(mp: &MultiPolygon<f64>) -> Vec<Region> {
    mp.0.iter().map(Region::from_geo).collect()
}

/// Area that is in `a` or in `b`.
pub fn union(a: &[Region], b: &[Region]) -> Vec<Region> {
    from_multi(&to_multi(a).union(&to_multi(b)))
}

/// Area that is in `a` and not in `b`.
pub fn difference(a: &[Region], b: &[Region]) -> Vec<Region> {
    from_multi(&to_multi(a).difference(&to_multi(b)))
}

/// Area that is in `a` and in `b`.
pub fn intersection(a: &[Region], b: &[Region]) -> Vec<Region> {
    from_multi(&to_multi(a).intersection(&to_multi(b)))
}

/// The areas that are in `a` or in `b`, but not in both.
pub fn xor(a: &[Region], b: &[Region]) -> Vec<Region> {
    from_multi(&to_multi(a).xor(&to_multi(b)))
}

/// Moves the boundary of each region outward by `distance` mm.
/// A negative distance moves the boundary inward. Regions that become empty are removed.
pub fn offset(regions: &[Region], distance: f64, join: Join) -> Vec<Region> {
    if distance == 0.0 {
        return regions.to_vec();
    }
    let style = BufferStyle::new(distance).line_join(line_join(join, distance));
    from_multi(&to_multi(regions).buffer_with_style(style))
}

/// The area within `distance` mm of the lines (round ends). Empty if
/// `distance` is not positive.
pub fn offset_lines(lines: &[Polyline], distance: f64, join: Join) -> Vec<Region> {
    if distance <= 0.0 {
        return Vec::new();
    }
    let ls: Vec<LineString<f64>> = lines
        .iter()
        .map(|pl| {
            let mut pts = pl.points.clone();
            if pl.closed
                && let Some(&first) = pts.first()
            {
                pts.push(first);
            }
            ring_to_geo(&pts)
        })
        .collect();
    let style = BufferStyle::new(distance).line_join(line_join(join, distance));
    from_multi(&MultiLineString::new(ls).buffer_with_style(style))
}

/// The parts of the lines that are inside the regions, as open lines.
pub fn clip_lines(regions: &[Region], lines: &[Polyline]) -> Vec<Polyline> {
    parts_of_lines(regions, lines, false)
}

/// The parts of the lines that are outside the regions, as open lines.
pub fn cut_lines(regions: &[Region], lines: &[Polyline]) -> Vec<Polyline> {
    parts_of_lines(regions, lines, true)
}

fn parts_of_lines(regions: &[Region], lines: &[Polyline], outside: bool) -> Vec<Polyline> {
    let ls: Vec<LineString<f64>> = lines
        .iter()
        .map(|pl| {
            let mut pts = pl.points.clone();
            if pl.closed
                && let Some(&first) = pts.first()
            {
                pts.push(first);
            }
            ring_to_geo(&pts)
        })
        .collect();
    to_multi(regions)
        .clip(&MultiLineString::new(ls), outside)
        .0
        .iter()
        .map(|l| Polyline {
            points: l.coords().map(|c| Point::new(c.x, c.y)).collect(),
            closed: false,
        })
        .filter(|pl| pl.points.len() >= 2)
        .collect()
}

fn line_join(join: Join, distance: f64) -> LineJoin<f64> {
    match join {
        Join::Miter => LineJoin::Miter(crate::math::to_radians(10.0)),
        Join::ShortMiter => LineJoin::Miter(crate::math::to_radians(45.0)),
        Join::Bevel => LineJoin::Bevel,
        Join::Round => {
            // i_overlay takes segment length / radius. The sagitta of a chord
            // of length L on radius R is about L² / 8R, so L / R = sqrt(8 tol / R).
            // i_overlay rounds the segment count down, so use half of that step
            // to stay inside the tolerance.
            let r = distance.abs();
            LineJoin::Round(0.5 * (8.0 * DEFAULT_FLATTEN_TOLERANCE_MM / r).sqrt().min(1.0))
        }
    }
}

/// The area that the rings `rings` cover with the nonzero rule, as valid
/// regions: rings that cross themselves (the outline of a satin column
/// whose rails cross) or each other become simple outer rings and holes.
/// The boolean operations need valid regions: with a ring that crosses
/// itself, a difference did not end (P21 Milestone 12).
pub fn fill_nonzero(rings: &[Vec<Point>]) -> Vec<Region> {
    use i_overlay::core::fill_rule::FillRule;
    use i_overlay::float::simplify::SimplifyShape;
    let paths: Vec<Vec<[f64; 2]>> = rings
        .iter()
        .filter(|r| r.len() >= 3 && r.iter().all(|p| p.x.is_finite() && p.y.is_finite()))
        .map(|r| r.iter().map(|p| [p.x, p.y]).collect())
        .collect();
    if paths.is_empty() {
        return Vec::new();
    }
    // Where two sides of a ring are nearly on one line (the rails of a
    // column that lie on each other), the overlay gives rings with no area
    // and rings with thousands of sides of almost no length. `offset` did
    // not come back from such a region (the audit of P21: a picture of the
    // font Webdings stopped the program). A ring with no area is left out,
    // and a ring with such a side loses the points that are nearer than a
    // millionth of the size of the rings to the line between the points
    // that stay.
    let (size, tiny) = BBox::from_points(rings.iter().flatten().copied()).map_or((0.0, 0.0), |b| {
        (b.width().max(b.height()), 1e-9 * b.width() * b.height())
    });
    let tol = 1e-6 * size;
    let clean = |r: Vec<Point>| -> Option<Vec<Point>> {
        let short = (0..r.len()).any(|k| r[k].distance(r[(k + 1) % r.len()]) < tol);
        let r = if short { thin_ring(&r, tol) } else { r };
        (r.len() >= 3 && ring_signed_area(&r).abs() > tiny).then_some(r)
    };
    paths
        .simplify_shape(FillRule::NonZero)
        .into_iter()
        .filter_map(|shape| {
            let mut contours = shape
                .into_iter()
                .map(|c| c.into_iter().map(|q| Point::new(q[0], q[1])).collect::<Vec<Point>>());
            let outer = clean(contours.next()?)?;
            Some(Region::new(outer, contours.filter_map(clean).collect()))
        })
        .collect()
}

/// The area that the rings `rings` fill with the even-odd rule (the rule of
/// the fills of the program), as regions that do not overlap, if a ring
/// crosses another ring: a hole that goes out of its outer ring (a
/// crescent drawn as a circle with a hole) gives the parts that only one of
/// the two covers. `None` if no ring crosses another: then the nesting of
/// [`nest`] gives the same area, with the points as they are.
pub fn even_odd_crossings(rings: &[Vec<Point>]) -> Option<Vec<Region>> {
    use i_overlay::core::fill_rule::FillRule;
    use i_overlay::float::simplify::SimplifyShape;
    let rings: Vec<&Vec<Point>> = rings
        .iter()
        .filter(|r| r.len() >= 3 && r.iter().all(|p| p.x.is_finite() && p.y.is_finite()))
        .collect();
    if rings.len() < 2 {
        return None;
    }
    // The area by nesting: a ring inside an odd number of larger rings is a
    // hole (as `nest` finds it, with its first point).
    let areas: Vec<f64> = rings.iter().map(|r| ring_signed_area(r).abs()).collect();
    let nested: f64 = (0..rings.len())
        .map(|i| {
            let depth = (0..rings.len())
                .filter(|&j| j != i && areas[j] > areas[i] && ring_contains(rings[j], rings[i][0]))
                .count();
            if depth.is_multiple_of(2) { areas[i] } else { -areas[i] }
        })
        .sum();
    let paths: Vec<Vec<[f64; 2]>> = rings.iter().map(|r| r.iter().map(|p| [p.x, p.y]).collect()).collect();
    let shapes = paths.simplify_shape(FillRule::EvenOdd);
    let regions: Vec<Region> = shapes
        .into_iter()
        .filter_map(|shape| {
            let mut contours = shape
                .into_iter()
                .map(|c| c.into_iter().map(|q| Point::new(q[0], q[1])).collect::<Vec<Point>>())
                .filter(|c| c.len() >= 3);
            let outer = contours.next()?;
            Some(Region::new(outer, contours.collect()))
        })
        .collect();
    let even_odd: f64 = regions
        .iter()
        .map(|r| ring_signed_area(&r.outer).abs() - r.holes.iter().map(|h| ring_signed_area(h).abs()).sum::<f64>())
        .sum();
    // With no crossing both give the same area (the numbers of the overlay
    // library are snapped to a grid: a small difference is noise).
    ((nested - even_odd).abs() > 1e-6 * even_odd.abs().max(1e-12)).then_some(regions)
}

/// The closed ring `ring` with no point that is nearer than `tol` to the
/// line between the points that stay (`path::simplify` from its first point
/// to the point farthest from it, and back).
fn thin_ring(ring: &[Point], tol: f64) -> Vec<Point> {
    let n = ring.len();
    let Some(far) = (1..n).max_by(|&i, &j| ring[i].distance(ring[0]).total_cmp(&ring[j].distance(ring[0]))) else {
        return ring.to_vec();
    };
    let mut out = crate::path::simplify(&ring[..=far], tol);
    let mut back: Vec<Point> = ring[far..].to_vec();
    back.push(ring[0]);
    let back = crate::path::simplify(&back, tol);
    out.extend_from_slice(&back[1..back.len() - 1]);
    out
}

/// The rings of the area that `rings` fill with the nonzero rule (the rule
/// of TrueType and OpenType outlines: a point is inside if the rings wind
/// round it a number of times that is not 0), with no ring over another:
/// each outer ring, then its holes.
///
/// Many fonts draw a letter as strokes that overlap (all variable fonts,
/// and the static fonts made from them). Code that reads rings by even-odd
/// nesting makes a hole of a part where two strokes overlap. If the rings
/// do not overlap, they come back as they are (the same points), so a font
/// with clean outlines gives the same shapes as before.
pub fn without_overlaps(rings: &[Vec<Point>]) -> Vec<Vec<Point>> {
    use i_overlay::core::fill_rule::FillRule;
    use i_overlay::float::simplify::SimplifyShape;
    if rings.len() < 2 {
        return rings.to_vec();
    }
    let paths: Vec<Vec<[f64; 2]>> = rings.iter().map(|r| r.iter().map(|p| [p.x, p.y]).collect()).collect();
    let area = |shapes: &[Vec<Vec<[f64; 2]>>]| -> f64 {
        shapes
            .iter()
            .flat_map(|s| s.iter().enumerate())
            .map(|(i, c)| {
                let ring: Vec<Point> = c.iter().map(|q| Point::new(q[0], q[1])).collect();
                let a = ring_signed_area(&ring).abs();
                if i == 0 { a } else { -a }
            })
            .sum()
    };
    let nonzero = paths.simplify_shape(FillRule::NonZero);
    let even_odd = paths.simplify_shape(FillRule::EvenOdd);
    let (a, b) = (area(&nonzero), area(&even_odd));
    // With no overlap both rules fill the same area (the numbers of the
    // overlay library are snapped to a grid: a small difference is noise).
    if (a - b).abs() <= 1e-6 * a.abs().max(1e-12) {
        return rings.to_vec();
    }
    nonzero
        .iter()
        .flat_map(|s| s.iter())
        .map(|c| c.iter().map(|q| Point::new(q[0], q[1])).collect::<Vec<Point>>())
        .filter(|r| r.len() >= 3)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_miter_cuts_a_sharp_inner_corner() {
        // A square with a notch of 20° from the top: a sharp inner corner.
        let r = Region::new(
            vec![
                Point::new(0.0, 0.0),
                Point::new(8.24, 0.0),
                Point::new(10.0, 10.0),
                Point::new(11.76, 0.0),
                Point::new(20.0, 0.0),
                Point::new(20.0, 20.0),
                Point::new(0.0, 20.0),
            ],
            Vec::new(),
        );
        let deepest = |join: Join| {
            offset(std::slice::from_ref(&r), -0.3, join)
                .iter()
                .flat_map(|x| x.outer.iter())
                .filter(|p| (p.x - 10.0).abs() < 2.0)
                .map(|p| p.y)
                .fold(0.0, f64::max)
        };
        // The long miter goes 0.3 / sin 10° below the tip of the notch
        // (y = 10); the short one is cut off near it.
        assert!(deepest(Join::Miter) > 11.5, "{}", deepest(Join::Miter));
        assert!(deepest(Join::ShortMiter) < 10.0 + 0.8, "{}", deepest(Join::ShortMiter));
    }

    #[test]
    fn clip_lines_keeps_the_inside_parts() {
        let square = Region::new(
            vec![
                Point::new(0.0, 0.0),
                Point::new(10.0, 0.0),
                Point::new(10.0, 10.0),
                Point::new(0.0, 10.0),
            ],
            Vec::new(),
        );
        let line = Polyline {
            points: vec![Point::new(-5.0, 5.0), Point::new(15.0, 5.0)],
            closed: false,
        };
        let parts = clip_lines(&[square], &[line]);
        assert_eq!(parts.len(), 1);
        let len: f64 = parts[0].points.windows(2).map(|w| w[0].distance(w[1])).sum();
        assert!((len - 10.0).abs() < 1e-6, "{len}");
    }

    #[test]
    fn offset_lines_makes_a_band_round_a_line() {
        let line = Polyline {
            points: vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0)],
            closed: false,
        };
        let band = offset_lines(&[line], 1.0, Join::Round);
        assert_eq!(band.len(), 1);
        // A 10 x 2 mm band with round ends: 20 + pi mm².
        let a: f64 = band.iter().map(Region::area).sum();
        assert!((a - (20.0 + std::f64::consts::PI)).abs() < 0.1, "{a}");
        assert!(offset_lines(&[], 1.0, Join::Round).is_empty());
    }

    fn square(x: f64, y: f64, s: f64) -> Region {
        Region::new(
            vec![
                Point::new(x, y),
                Point::new(x + s, y),
                Point::new(x + s, y + s),
                Point::new(x, y + s),
            ],
            vec![],
        )
    }

    #[test]
    fn area_with_hole() {
        let mut r = square(0.0, 0.0, 10.0);
        r.holes.push(square(2.0, 2.0, 2.0).outer);
        assert_eq!(r.area(), 96.0);
        assert!(r.contains(Point::new(1.0, 1.0)));
        assert!(!r.contains(Point::new(3.0, 3.0)));
        assert!(!r.contains(Point::new(11.0, 1.0)));
    }

    /// A ring that crosses itself (a bow tie) becomes two valid regions.
    #[test]
    fn fill_nonzero_makes_a_bow_tie_valid() {
        let tie = vec![
            Point::new(0.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(10.0, 0.0),
            Point::new(0.0, 10.0),
        ];
        let r = fill_nonzero(&[tie]);
        assert_eq!(r.len(), 2, "{r:?}");
        let area: f64 = r.iter().map(Region::area).sum();
        assert!((area - 50.0).abs() < 1e-3, "{area}");
        assert!(fill_nonzero(&[]).is_empty());
    }

    #[test]
    fn boolean_ops() {
        let a = [square(0.0, 0.0, 10.0)];
        let b = [square(5.0, 0.0, 10.0)];
        let u: f64 = union(&a, &b).iter().map(Region::area).sum();
        let d: f64 = difference(&a, &b).iter().map(Region::area).sum();
        let i: f64 = intersection(&a, &b).iter().map(Region::area).sum();
        assert!((u - 150.0).abs() < 1e-6, "{u}");
        assert!((d - 50.0).abs() < 1e-6, "{d}");
        assert!((i - 50.0).abs() < 1e-6, "{i}");
    }

    #[test]
    fn offset_grows_and_shrinks() {
        let a = [square(0.0, 0.0, 10.0)];
        let grown: f64 = offset(&a, 1.0, Join::Miter).iter().map(Region::area).sum();
        assert!((grown - 144.0).abs() < 1e-6, "{grown}");
        let shrunk: f64 = offset(&a, -1.0, Join::Miter).iter().map(Region::area).sum();
        assert!((shrunk - 64.0).abs() < 1e-6, "{shrunk}");
        assert!(offset(&a, -6.0, Join::Miter).is_empty());
    }

    #[test]
    fn round_offset_is_within_tolerance() {
        let sq = square(0.0, 0.0, 10.0);
        let d = 1.0;
        let out = offset(std::slice::from_ref(&sq), d, Join::Round);
        assert_eq!(out.len(), 1);
        let dist_to_square = |p: Point| {
            let n = sq.outer.len();
            (0..n)
                .map(|i| p.distance_to_segment(sq.outer[i], sq.outer[(i + 1) % n]))
                .fold(f64::INFINITY, f64::min)
        };
        let ring = &out[0].outer;
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            // Vertices are on the true offset curve. Chord midpoints are inside
            // it by not more than the flatten tolerance.
            assert!((dist_to_square(a) - d).abs() < 1e-6, "{a:?}");
            let m = dist_to_square(a.midpoint(b));
            assert!(m >= d - DEFAULT_FLATTEN_TOLERANCE_MM && m <= d + 1e-6, "{m}");
        }
    }

    /// Two sides of a ring that lie nearly on each other (the rails of a
    /// column with no width, the audit of P21): the filled area has no
    /// ring with no area and no sides of almost no length, and `offset`
    /// comes back.
    #[test]
    fn a_ring_with_two_sides_on_one_line_gives_a_clean_area() {
        // A square with a tail of no width: out along a line and back
        // along it, with each point a millionth of a unit off the line.
        let off = |k: usize| 2e-7 * (((k * 7919) % 13) as f64 - 6.0);
        let mut ring = vec![Point::new(0.0, 0.0), Point::new(100.0, 0.0)];
        let n = 300;
        for k in 0..=n {
            ring.push(Point::new(100.0 + 300.0 * k as f64 / n as f64, 50.0 + off(k)));
        }
        for k in (0..n).rev() {
            ring.push(Point::new(
                100.0 + 300.0 * (k as f64 + 0.5) / n as f64,
                50.0 + off(k + 5),
            ));
        }
        ring.extend([Point::new(100.0, 100.0), Point::new(0.0, 100.0)]);
        let area = fill_nonzero(&[ring]);
        assert_eq!(area.len(), 1, "{} regions", area.len());
        assert!(area[0].holes.is_empty());
        // The square, and the small corner where the tail comes back.
        assert!((area[0].area() - 10_012.5).abs() < 1.0, "{}", area[0].area());
        let short = (0..area[0].outer.len())
            .filter(|&k| area[0].outer[k].distance(area[0].outer[(k + 1) % area[0].outer.len()]) < 1e-3)
            .count();
        assert_eq!(short, 0, "{} points", area[0].outer.len());
        let grown = offset(&area, 1.0, Join::Miter);
        assert_eq!(grown.len(), 1);
    }

    #[test]
    fn offset_is_deterministic() {
        let a = [square(0.0, 0.0, 10.0), square(20.0, 3.0, 4.0)];
        assert_eq!(offset(&a, 0.7, Join::Round), offset(&a, 0.7, Join::Round));
    }

    fn ring(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point> {
        vec![
            Point::new(x0, y0),
            Point::new(x1, y0),
            Point::new(x1, y1),
            Point::new(x0, y1),
        ]
    }

    /// A hole that goes out of its outer ring: the even-odd areas, which do
    /// not overlap. Rings that nest give `None` (their points stay).
    #[test]
    fn crossing_rings_give_their_even_odd_areas() {
        let area = |rs: &[Region]| -> f64 {
            rs.iter()
                .map(|r| {
                    ring_signed_area(&r.outer).abs() - r.holes.iter().map(|h| ring_signed_area(h).abs()).sum::<f64>()
                })
                .sum()
        };
        // A square 10 × 10 with a "hole" 6 × 6 of which 2 × 6 is out of it.
        let rings = [ring(0.0, 0.0, 10.0, 10.0), ring(6.0, 2.0, 12.0, 8.0)];
        let out = even_odd_crossings(&rings).expect("the rings cross");
        // 100 - 24 inside, and 12 out of the square.
        assert!((area(&out) - (76.0 + 12.0)).abs() < 1e-6, "{}", area(&out));
        assert_eq!(out.len(), 2, "{out:?}");
        for (i, a) in out.iter().enumerate() {
            for b in &out[i + 1..] {
                let both = intersection(std::slice::from_ref(a), std::slice::from_ref(b));
                assert!(area(&both) < 1e-6, "no overlap");
            }
        }
        // A hole inside its ring, and two rings apart: no crossing.
        assert!(even_odd_crossings(&[ring(0.0, 0.0, 10.0, 10.0), ring(2.0, 2.0, 8.0, 8.0)]).is_none());
        assert!(even_odd_crossings(&[ring(0.0, 0.0, 4.0, 4.0), ring(6.0, 0.0, 9.0, 4.0)]).is_none());
        assert!(even_odd_crossings(&[ring(0.0, 0.0, 4.0, 4.0)]).is_none());
    }

    #[test]
    fn overlapping_rings_become_one_area() {
        // Two strokes of a cross, drawn as two rings in the same direction.
        let rings = [ring(0.0, 4.0, 10.0, 6.0), ring(4.0, 0.0, 6.0, 10.0)];
        let out = without_overlaps(&rings);
        assert_eq!(out.len(), 1, "one ring round the cross: {out:?}");
        assert!((ring_signed_area(&out[0]).abs() - 36.0).abs() < 1e-6);
        // A ring with a hole (the other direction) and no overlap stays as
        // it is.
        let mut hole = ring(2.0, 2.0, 8.0, 8.0);
        hole.reverse();
        let clean = vec![ring(0.0, 0.0, 10.0, 10.0), hole];
        assert_eq!(without_overlaps(&clean), clean);
        // A stroke over the hole of another ring fills it there (nonzero).
        let rings = [clean[0].clone(), clean[1].clone(), ring(4.0, 0.0, 6.0, 10.0)];
        let area: f64 = without_overlaps(&rings)
            .iter()
            .map(|r| ring_signed_area(r))
            .sum::<f64>()
            .abs();
        assert!((area - (100.0 - 36.0 + 12.0)).abs() < 1e-6, "{area}");
    }

    /// Thousands of small parts, each with a hole, in one large outline (a
    /// stipple of a picture): each pair was tested.
    #[test]
    fn nest_of_many_parts_is_fast() {
        let sq = |x: f64, y: f64, s: f64| {
            Path::new()
                .move_to(Point::new(x, y))
                .line_to(Point::new(x + s, y))
                .line_to(Point::new(x + s, y + s))
                .line_to(Point::new(x, y + s))
                .close()
        };
        let mut subs = Vec::new();
        for i in 0..60 {
            for j in 0..60 {
                let (x, y) = (f64::from(i) * 2.0, f64::from(j) * 2.0);
                subs.push(sq(x, y, 1.5));
                subs.push(sq(x + 0.5, y + 0.5, 0.5));
            }
        }
        let start = std::time::Instant::now();
        let n = nest(&subs);
        assert_eq!(n.len(), 3600);
        assert!(n.iter().all(|(_, holes)| holes.len() == 1));
        assert!(start.elapsed().as_secs_f64() < 5.0, "{:?}", start.elapsed());
    }
}
