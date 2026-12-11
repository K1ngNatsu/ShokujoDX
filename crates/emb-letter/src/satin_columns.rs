//! Convert to Satin with more than one column (P24 Milestone 4, ADR 0189).
//!
//! `emb_model::vector` makes one satin column of a closed shape when one
//! column sews it well (ADR 0041), else a fill with the satin stitch type,
//! which sews the shape at one angle. A shape that is more than one stroke
//! (a ribbon with a bow, a stroke with a hook) sews better as more columns.
//! [`columns_of`] gives such a shape the steps of lettering from shapes
//! (ADR 0182) as one letter: the split of its outline into strokes
//! (ADR 0152), the stroke finder, the ends of the columns (ADR 0154) and
//! the route (ADR 0144): the columns in an order with few trims, with
//! travel runs under the columns that sew later.

use emb_geom::{BBox, Point, Transform, region};
use emb_model::vector::{ConvertTo, from_vector, rebuild};
use emb_model::{ColumnPattern, CurrentProperties, FillPattern, ObjectKind};

use crate::shape_letters::{FoundLetter, LAST_GAP, MIN_AREA_MM2, convert_columns};

/// The stroke finder sees a shape as a letter whose capital height is the
/// typical width of its strokes (two times its area over the length of its
/// edges) over this part: the width of a stroke of a bold letter.
const STROKE_PART: f64 = 0.15;
/// The outlines of a fill are lines this near to their curves, mm.
const FLATTEN_MM: f64 = 0.05;
/// The columns must cover this part of the shape (the exit test of P24
/// Milestone 4: 95 %; lettering takes 85 %, `glyph::AUTO_MIN_COVERAGE`).
const MIN_COVER: f64 = 0.95;
/// A shape is at most this many capital heights across (its longer side
/// over the capital height of [`STROKE_PART`]), has at most this many
/// rings and this many columns; else it stays a satin fill. The grids of
/// the stroke finder and the route grow with the capital heights, and the
/// route keeps a map of its grid for each part (the audit of P24: line art
/// 20 capital heights across asked for gigabytes; a box with 196 holes
/// took 2.4 s). A letter is 1 to 2 capital heights across.
const MAX_CAPS: f64 = 8.0;
const MAX_RINGS: usize = 12;
const MAX_COLUMNS: usize = 24;

/// The columns of the area `rings` (outer rings and their holes, even-odd,
/// design coordinates): satin columns with the satin settings of
/// `current`, and travel runs, in the order and the directions of their
/// route. `None` if the stroke finder finds no columns, or if they do not
/// cover enough of the area (`GlyphShapes::columns_cover`).
pub fn columns_of(rings: &[Vec<Point>], current: &CurrentProperties) -> Option<Vec<ObjectKind>> {
    let rings: Vec<Vec<Point>> = rings
        .iter()
        .filter(|r| r.len() >= 3 && r.iter().all(|p| p.x.is_finite() && p.y.is_finite()))
        .cloned()
        .collect();
    // (The stroke finder turns holes that go the way of their outer ring:
    // `shape_letters::nonzero`.)
    let regions = crate::glyph::regions(&rings);
    if rings.is_empty() || rings.len() > MAX_RINGS {
        return None;
    }
    let bb = BBox::from_points(rings.iter().flatten().copied())?;
    let area: f64 = regions
        .iter()
        .map(|(outer, holes)| {
            region::ring_signed_area(outer).abs() - holes.iter().map(|h| region::ring_signed_area(h).abs()).sum::<f64>()
        })
        .sum();
    let edge: f64 = rings
        .iter()
        .map(|r| {
            (0..r.len())
                .map(|i| (r[(i + 1) % r.len()] - r[i]).length())
                .sum::<f64>()
        })
        .sum();
    let width = 2.0 * area / edge;
    if !(width.is_finite() && width > 0.0 && area >= MIN_AREA_MM2) {
        return None;
    }
    let cap = width / STROKE_PART;
    if bb.width().max(bb.height()) > MAX_CAPS * cap {
        return None;
    }
    // The letter frame: the origin at the bottom left corner of the box,
    // the baseline at the bottom. The advance has a gap after the shape, so
    // a column that ends at its right side is not a tail into a next letter.
    let corner = Point::new(bb.min.x, bb.max.y);
    let found = FoundLetter {
        at: Point::new(0.0, 0.0),
        rings: rings.iter().map(|r| r.iter().map(|&p| p - corner).collect()).collect(),
        baseline: 0.0,
        advance: bb.width() + LAST_GAP * cap,
    };
    let columns = convert_columns(&found, cap, MIN_COVER, MAX_COLUMNS)?;
    let back = Transform::translate(corner.x, corner.y);
    Some(
        columns
            .into_iter()
            .map(|mut k| {
                k.transform(&back);
                if let ObjectKind::Satin { params, .. } = &mut k {
                    *params = current.satin.clone();
                }
                k
            })
            .collect(),
    )
}

/// Convert of `kind` to `to` as the program does it: a vector object
/// through `vector::from_vector` (its lines `width_mm` wide), another object
/// through `vector::rebuild`. For Satin, each closed shape that one column
/// does not sew well becomes the columns of its strokes ([`columns_of`]),
/// where they cover it; else it stays a fill with the satin stitch type (a
/// vector) or as it is (a fill). `None` if nothing is made.
pub fn convert(
    kind: &ObjectKind,
    to: ConvertTo,
    current: &CurrentProperties,
    width_mm: f64,
) -> Option<Vec<ObjectKind>> {
    let made = match kind {
        ObjectKind::Vector { path, .. } => Some(from_vector(path, to, current, width_mm)),
        k => rebuild(k, to, current),
    };
    if to != ConvertTo::Satin {
        return made.filter(|m| !m.is_empty());
    }
    let made = match (made, kind) {
        (Some(m), _) => m,
        // A fill that no column sews well: the columns of each of its
        // regions; a region that has none stays a fill (the audit of P24:
        // all regions were one shape, and the columns all or nothing).
        (None, ObjectKind::Fill { outer, holes, params }) => {
            let rings = rings_of(std::iter::once(outer).chain(holes));
            // A hole that goes out of its outer ring: the areas that the
            // fill sews, which do not overlap (ADR 0184).
            let regions = match emb_geom::region::even_odd_crossings(&rings) {
                Some(rs) => rs.into_iter().map(|r| (r.outer, r.holes)).collect(),
                None => crate::glyph::regions(&rings),
            };
            let mut out = Vec::new();
            let mut any = false;
            for (o, hs) in regions {
                let region: Vec<Vec<Point>> = std::iter::once(o.clone()).chain(hs.iter().cloned()).collect();
                match columns_of(&region, current) {
                    Some(columns) => {
                        any = true;
                        out.extend(columns);
                    }
                    None => out.push(ObjectKind::Fill {
                        outer: emb_geom::Path::polygon(&o),
                        holes: hs.iter().map(|h| emb_geom::Path::polygon(h)).collect(),
                        params: params.clone(),
                    }),
                }
            }
            return any.then_some(out);
        }
        (None, _) => return None,
    };
    let mut out = Vec::with_capacity(made.len());
    for k in made {
        match &k {
            ObjectKind::Fill { outer, holes, params }
                if matches!(
                    params.pattern,
                    FillPattern::Columns {
                        column: ColumnPattern::Satin
                    }
                ) =>
            {
                let rings = rings_of(std::iter::once(outer).chain(holes));
                match columns_of(&rings, current) {
                    Some(columns) => out.extend(columns),
                    None => out.push(k),
                }
            }
            _ => out.push(k),
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The start points that keep the route of the objects of [`columns_of`]
/// or [`convert`], in their order: for each satin column that the object
/// before it ends on (on the rung at the start of the column: a travel run
/// of the route, or a column that joins it), or that the object after it
/// starts on (on the rung at its end), the middle of that start rung;
/// `None` for the other objects. The stitch engine starts a satin column at
/// its end nearer to the needle (or at its start point), so with no start
/// point the first column of a route could sew the other way, and its
/// travel run then starts at the far end: a jump and a trim in the shape
/// (ADR 0194).
pub fn route_starts<'a>(kinds: impl IntoIterator<Item = &'a ObjectKind>) -> Vec<Option<Point>> {
    let kinds: Vec<&ObjectKind> = kinds.into_iter().collect();
    let first = |p: &emb_geom::Path| p.points().next();
    let last = |p: &emb_geom::Path| p.points().last();
    // The rungs at the start and at the end of a column.
    let rungs = |k: &ObjectKind| match k {
        ObjectKind::Satin { geometry, .. } => Some((
            (first(&geometry.rail_a)?, first(&geometry.rail_b)?),
            (last(&geometry.rail_a)?, last(&geometry.rail_b)?),
        )),
        _ => None,
    };
    // Where an object starts and ends: a run along its path, a column at
    // its rungs.
    let start_of = |k: &ObjectKind| -> Vec<Point> {
        match k {
            ObjectKind::Running { path, .. } => first(path).into_iter().collect(),
            k => rungs(k).map_or(Vec::new(), |(s, _)| vec![s.0, s.1]),
        }
    };
    let end_of = |k: &ObjectKind| -> Vec<Point> {
        match k {
            ObjectKind::Running { path, .. } => last(path).into_iter().collect(),
            k => rungs(k).map_or(Vec::new(), |(_, e)| vec![e.0, e.1]),
        }
    };
    let on = |points: Vec<Point>, rung: (Point, Point)| {
        points.iter().any(|p| p.distance_to_segment(rung.0, rung.1) < JOIN_MM)
    };
    kinds
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let (start, end) = rungs(k)?;
            let before = i
                .checked_sub(1)
                .and_then(|j| kinds.get(j))
                .is_some_and(|b| on(end_of(b), start));
            let after = kinds.get(i + 1).is_some_and(|a| on(start_of(a), end));
            (before || after).then(|| start.0.midpoint(start.1))
        })
        .collect()
}

/// An object of a route ends on the rung at the start of the next column
/// (or starts on the rung at the end of the column before it) at this
/// distance or nearer, in mm.
const JOIN_MM: f64 = 1e-3;

/// The rings of the closed subpaths of `paths`.
fn rings_of<'a>(paths: impl IntoIterator<Item = &'a emb_geom::Path>) -> Vec<Vec<Point>> {
    paths
        .into_iter()
        .flat_map(|p| p.flatten(FLATTEN_MM))
        .map(|l| l.points)
        .filter(|r| r.len() >= 3)
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use emb_geom::Path;

    use super::*;

    /// The letters T, F and Y as shapes with strokes 4 mm wide, in mm.
    pub(crate) fn stroke_shapes() -> Vec<(&'static str, Vec<Point>)> {
        let pts = |v: &[(f64, f64)]| v.iter().map(|&(x, y)| Point::new(x, y)).collect();
        vec![
            (
                "T",
                pts(&[
                    (0.0, 0.0),
                    (24.0, 0.0),
                    (24.0, 4.0),
                    (14.0, 4.0),
                    (14.0, 24.0),
                    (10.0, 24.0),
                    (10.0, 4.0),
                    (0.0, 4.0),
                ]),
            ),
            (
                "F",
                pts(&[
                    (0.0, 0.0),
                    (16.0, 0.0),
                    (16.0, 4.0),
                    (4.0, 4.0),
                    (4.0, 10.0),
                    (12.0, 10.0),
                    (12.0, 14.0),
                    (4.0, 14.0),
                    (4.0, 24.0),
                    (0.0, 24.0),
                ]),
            ),
            (
                "Y",
                pts(&[
                    (0.0, 0.0),
                    (4.6, 0.0),
                    (10.0, 8.0),
                    (15.4, 0.0),
                    (20.0, 0.0),
                    (12.0, 12.0),
                    (12.0, 24.0),
                    (8.0, 24.0),
                    (8.0, 12.0),
                ]),
            ),
        ]
    }

    fn fill(points: &[Point]) -> ObjectKind {
        ObjectKind::Fill {
            outer: Path::polygon(points),
            holes: Vec::new(),
            params: Default::default(),
        }
    }

    #[test]
    fn a_shape_of_more_strokes_becomes_more_columns() {
        let current = CurrentProperties::default();
        for (name, points) in stroke_shapes() {
            let kind = fill(&points);
            // One column does not sew it well: the fill stayed a fill.
            assert!(rebuild(&kind, ConvertTo::Satin, &current).is_none(), "{name}");
            let made = convert(&kind, ConvertTo::Satin, &current, 0.0).expect(name);
            let satins: Vec<&ObjectKind> = made.iter().filter(|k| matches!(k, ObjectKind::Satin { .. })).collect();
            assert!(satins.len() >= 2, "{name}: {} columns", satins.len());
            // The columns have the satin settings of the design, and they
            // lie in the shape (its box, with the pull compensation).
            let bb = BBox::from_points(points.iter().copied()).unwrap().expand(0.5);
            for k in &satins {
                let ObjectKind::Satin { geometry, params } = k else {
                    unreachable!()
                };
                assert_eq!(*params, current.satin, "{name}");
                for p in geometry
                    .rail_a
                    .flatten(0.1)
                    .into_iter()
                    .chain(geometry.rail_b.flatten(0.1))
                    .flat_map(|l| l.points)
                {
                    assert!(bb.contains(p), "{name}: {p:?}");
                }
            }
        }
    }

    /// The longest move from a needle point to the next in the plan of
    /// `kinds` (one thread, in this order) with the start points `starts`,
    /// in mm: a stitch, or a jump between two objects.
    fn longest_move(kinds: &[ObjectKind], starts: &[Option<Point>]) -> f64 {
        let mut d = emb_model::Design::new("");
        let t = d.add_thread("t", emb_model::Rgb(0, 0, 0));
        for (k, s) in kinds.iter().zip(starts) {
            let id = d.add_object(t, k.clone());
            d.object_mut(id).unwrap().start = *s;
        }
        let plan = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
        let needle: Vec<Point> = plan
            .stitches
            .records
            .iter()
            .filter(|r| r.kind == emb_model::StitchKind::Stitch)
            .map(|r| r.pos)
            .collect();
        needle.windows(2).map(|w| w[0].distance(w[1])).fold(0.0, f64::max)
    }

    #[test]
    fn routed_columns_keep_the_direction_of_their_route() {
        // The owner's request of 2026-12-10 (ADR 0194): the first column of
        // a route sewed from the end nearer to the needle, and its travel
        // run then started at the far end of it: a jump across the shape.
        // With the start points, no move is longer than one and a half
        // strokes (the strokes are 4 mm wide; the corner of the F is 5.3 mm).
        // With none, the T jumped 20 mm.
        let current = CurrentProperties::default();
        let mut longest_with_none: f64 = 0.0;
        for (name, points) in stroke_shapes() {
            let made = convert(&fill(&points), ConvertTo::Satin, &current, 0.0).expect(name);
            let starts = route_starts(&made);
            assert_eq!(starts.len(), made.len());
            for (k, s) in made.iter().zip(&starts) {
                assert_eq!(s.is_some(), matches!(k, ObjectKind::Satin { .. }), "{name}: {k:?}");
            }
            let longest = longest_move(&made, &starts);
            assert!(longest < 6.0, "{name}: {longest}");
            longest_with_none = longest_with_none.max(longest_move(&made, &vec![None; made.len()]));
        }
        assert!(
            longest_with_none > 10.0,
            "the shapes show the fault with no start points"
        );
        // A single column is not a route: no start point.
        let bar = fill(&[
            Point::new(0.0, 0.0),
            Point::new(20.0, 0.0),
            Point::new(20.0, 3.0),
            Point::new(0.0, 3.0),
        ]);
        let one = convert(&bar, ConvertTo::Satin, &current, 0.0).unwrap();
        assert_eq!(route_starts(&one), vec![None; one.len()]);
    }

    /// The audit of P24: a hole drawn in the direction of its outer ring is
    /// a hole (the stroke finder reads the nonzero rule), each region of a
    /// fill gets its own columns, and line art that is many strokes across
    /// stays a fill at once.
    /// The finial of a tester's umbrella (the audit of P24), in mm: a cone
    /// with a base 3.6 mm wide and round corners, on an arc 1.2 mm wide
    /// (radius 36.5 mm, from 10° to 170°).
    pub(crate) fn finial() -> Vec<Point> {
        use emb_geom::math::{cos, sin, to_radians};
        let (r_out, r_in, half) = (36.5, 35.3, 1.78);
        let on = |deg: f64, r: f64| Point::new(r * cos(to_radians(deg)), -r * sin(to_radians(deg)));
        let t0 = to_radians(60.0);
        let (u, v) = (Point::new(sin(t0), cos(t0)), Point::new(cos(t0), -sin(t0)));
        let base = on(60.0, r_out) - u * half + v * 0.1;
        let cone = [
            (-0.22, -0.10),
            (-0.06, -0.08),
            (0.0, 0.0),
            (-0.03, 0.155),
            (-0.17, 0.41),
            (-1.72, 2.98),
            (-1.24, 5.01),
            (0.16, 8.71),
            (1.75, 11.94),
            (2.32, 11.64),
            (3.89, 7.54),
            (5.37, 3.55),
            (4.94, 2.32),
            (3.97, 0.73),
            (3.57, 0.05),
            (3.566, 0.0),
            (3.598, -0.038),
            (3.785, -0.103),
        ];
        let side = (half + 0.4) / r_out * 180.0 / std::f64::consts::PI;
        let arc = |from: f64, to: f64, r: f64| (0..=40).map(move |k| on(from + (to - from) * k as f64 / 40.0, r));
        let mut ring: Vec<Point> = arc(170.0, 60.0 + side, r_out).collect();
        ring.extend(cone.iter().map(|&(x, y)| base + u * x + v * y));
        ring.extend(arc(60.0 - side, 10.0, r_out));
        ring.extend(arc(10.0, 170.0, r_in));
        ring
    }

    /// The finial of a tester's umbrella (the audit of P24): the cone became
    /// a column with its last stitches in a fan to one corner, and the arc
    /// under it two columns that went into the cone. Now the arc is one
    /// column under the cone, and the stitches of the cone do not fan.
    #[test]
    fn a_cone_on_a_thin_arc_is_a_column_on_a_column() {
        let kind = ObjectKind::Fill {
            outer: Path::polygon(&finial()),
            holes: Vec::new(),
            params: Default::default(),
        };
        let made = convert(&kind, ConvertTo::Satin, &CurrentProperties::default(), 0.0).expect("columns");
        let satins: Vec<&emb_model::SatinGeometry> = made
            .iter()
            .filter_map(|k| match k {
                ObjectKind::Satin { geometry, .. } => Some(geometry),
                _ => None,
            })
            .collect();
        assert_eq!(satins.len(), 2, "{made:?}");
        // One column goes the length of the arc (72 mm).
        let long = satins
            .iter()
            .filter_map(|g| g.rail_a.control_bbox().zip(g.rail_b.control_bbox()))
            .map(|(a, b)| a.union(b).width())
            .fold(0.0, f64::max);
        assert!(long > 70.0, "{long}");
        // No pairs across a column cross.
        for g in &satins {
            let c = emb_stitch::satin::Column::new(g).unwrap();
            let pairs = c.pairs(0.3);
            let crossing = pairs
                .windows(2)
                .filter(|w| emb_stitch::satin::pairs_cross(w[0], w[1]))
                .count();
            assert_eq!(crossing, 0);
        }
    }

    #[test]
    fn holes_regions_and_line_art() {
        let current = CurrentProperties::default();
        // A "P": a stem and a bowl with a hole.
        let p: Vec<Point> = [
            (0.0, 0.0),
            (14.0, 0.0),
            (14.0, 12.0),
            (4.0, 12.0),
            (4.0, 24.0),
            (0.0, 24.0),
        ]
        .map(|(x, y)| Point::new(x, y))
        .to_vec();
        let hole: Vec<Point> = [(4.0, 4.0), (10.0, 4.0), (10.0, 8.0), (4.0, 8.0)]
            .map(|(x, y)| Point::new(x, y))
            .to_vec();
        let same = |h: &[Point]| region::ring_signed_area(h).signum() == region::ring_signed_area(&p).signum();
        let (mut with, mut against) = (hole.clone(), hole.clone());
        if !same(&with) {
            with.reverse();
        } else {
            against.reverse();
        }
        let a = columns_of(&[p.clone(), with], &current);
        let b = columns_of(&[p.clone(), against], &current);
        assert!(a.is_some());
        assert_eq!(a, b, "a hole is a hole in each direction");
        // Two shapes far apart in one fill: each region gets its columns.
        let shapes = stroke_shapes();
        let t = &shapes[0].1;
        let f: Vec<Point> = shapes[1].1.iter().map(|&q| q + Point::new(200.0, 0.0)).collect();
        let both = ObjectKind::Fill {
            outer: Path::joined([&Path::polygon(t), &Path::polygon(&f)]),
            holes: Vec::new(),
            params: Default::default(),
        };
        assert!(rebuild(&both, ConvertTo::Satin, &current).is_none());
        let made = convert(&both, ConvertTo::Satin, &current, 0.0).expect("columns");
        let satins: Vec<&ObjectKind> = made.iter().filter(|k| matches!(k, ObjectKind::Satin { .. })).collect();
        let left = satins
            .iter()
            .filter(|k| k.control_bbox().is_some_and(|b| b.max.x < 100.0))
            .count();
        assert!(left >= 2 && satins.len() - left >= 2, "{left} of {}", satins.len());
        // A zigzag line 1 mm wide and 150 mm across: about 22 capital
        // heights. No stroke finder: a satin fill at once.
        let line: Vec<Point> = (0..=60)
            .map(|k| Point::new(k as f64 * 2.5, if k % 2 == 0 { 0.0 } else { 6.0 }))
            .collect();
        let mut band: Vec<Point> = line.clone();
        band.extend(line.iter().rev().map(|&q| q + Point::new(0.0, 1.0)));
        let t = std::time::Instant::now();
        assert!(columns_of(&[band], &current).is_none());
        assert!(t.elapsed() < std::time::Duration::from_millis(500), "{:?}", t.elapsed());
    }

    /// A fill whose hole goes out of its outer ring (ADR 0184): the objects
    /// of Convert to Satin do not overlap, and the part of the hole out of
    /// the ring is sewn, as the fill sews it.
    #[test]
    fn a_hole_out_of_its_ring_converts_with_no_overlap() {
        let current = CurrentProperties::default();
        let shapes = stroke_shapes();
        let f = &shapes[1].1;
        // A box across the right side of the stem of the F, half out of it.
        let hole = [(2.0, 18.0), (8.0, 18.0), (8.0, 22.0), (2.0, 22.0)].map(|(x, y)| Point::new(x, y));
        let kind = ObjectKind::Fill {
            outer: Path::polygon(f),
            holes: vec![Path::polygon(&hole)],
            params: Default::default(),
        };
        let made = convert(&kind, ConvertTo::Satin, &current, 0.0).expect("columns");
        let first = |p: &Path| p.flatten(0.05).into_iter().next().map(|l| l.points).unwrap_or_default();
        let area_of = |k: &ObjectKind| -> Vec<region::Region> {
            match k {
                ObjectKind::Satin { geometry, .. } => {
                    let (a, b) = (first(&geometry.rail_a), first(&geometry.rail_b));
                    if geometry.rail_a.is_closed() && geometry.rail_b.is_closed() {
                        region::fill_nonzero(&[a, b.into_iter().rev().collect()])
                    } else {
                        region::fill_nonzero(&[a.into_iter().chain(b.into_iter().rev()).collect()])
                    }
                }
                ObjectKind::Fill { outer, holes, .. } => {
                    vec![region::Region::new(first(outer), holes.iter().map(first).collect())]
                }
                _ => Vec::new(),
            }
        };
        let size = |rs: &[region::Region]| -> f64 {
            rs.iter()
                .map(|r| {
                    region::ring_signed_area(&r.outer).abs()
                        - r.holes.iter().map(|h| region::ring_signed_area(h).abs()).sum::<f64>()
                })
                .sum()
        };
        let areas: Vec<Vec<region::Region>> = made.iter().map(area_of).collect();
        // The part of the box out of the stem (x 4 to 8) is sewn, by an
        // object of its own that no other object covers (the columns of the
        // strokes of the F lie into each other at the joints, by design).
        let out = made
            .iter()
            .position(|k| {
                k.control_bbox()
                    .is_some_and(|b| b.min.x > 3.9 && b.max.x > 7.0 && b.min.y > 15.0)
            })
            .unwrap_or_else(|| panic!("the part out of the stem is not sewn: {made:?}"));
        assert!(size(&areas[out]) > 12.0, "{}", size(&areas[out]));
        for (i, other) in areas.iter().enumerate().filter(|(i, _)| *i != out) {
            let both = size(&region::intersection(&areas[out], other));
            assert!(both < 0.5, "{both} mm² of objects {out} and {i} overlap");
        }
    }

    #[test]
    fn a_shape_that_one_column_sews_stays_one_column() {
        let current = CurrentProperties::default();
        let bar = fill(&[
            Point::new(0.0, 0.0),
            Point::new(30.0, 0.0),
            Point::new(30.0, 4.0),
            Point::new(0.0, 4.0),
        ]);
        let one = rebuild(&bar, ConvertTo::Satin, &current).unwrap();
        assert_eq!(convert(&bar, ConvertTo::Satin, &current, 0.0).unwrap(), one);
        // Other kinds of Convert do not change.
        assert_eq!(
            convert(&bar, ConvertTo::Outline, &current, 0.0),
            rebuild(&bar, ConvertTo::Outline, &current)
        );
    }
}
