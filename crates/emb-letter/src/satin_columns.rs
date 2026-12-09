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

use crate::shape_letters::{FoundLetter, make_letter};

/// The stroke finder sees a shape as a letter whose capital height is the
/// typical width of its strokes (two times its area over the length of its
/// edges) over this part: the width of a stroke of a bold letter.
const STROKE_PART: f64 = 0.15;
/// The outlines of a fill are lines this near to their curves, mm.
const FLATTEN_MM: f64 = 0.05;

/// The columns of the area `rings` (outer rings and their holes, even-odd,
/// design coordinates): satin columns with the satin settings of
/// `current`, and travel runs, in the order and the directions of their
/// route. `None` if the stroke finder finds no columns, or if they do not
/// cover enough of the area (`GlyphShapes::columns_cover`).
pub fn columns_of(rings: &[Vec<Point>], current: &CurrentProperties) -> Option<Vec<ObjectKind>> {
    let rings: Vec<Vec<Point>> = rings.iter().filter(|r| r.len() >= 3).cloned().collect();
    let bb = BBox::from_points(rings.iter().flatten().copied())?;
    let area: f64 = crate::glyph::regions(&rings)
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
    if !(width.is_finite() && width > 0.0) {
        return None;
    }
    // The letter frame: the origin at the bottom left corner of the box,
    // the baseline at the bottom.
    let corner = Point::new(bb.min.x, bb.max.y);
    let found = FoundLetter {
        at: Point::new(0.0, 0.0),
        rings: rings.iter().map(|r| r.iter().map(|&p| p - corner).collect()).collect(),
        baseline: 0.0,
        advance: bb.width(),
    };
    let (letter, _) = make_letter(&found, width / STROKE_PART);
    if !letter.columns_cover || letter.columns.is_empty() {
        return None;
    }
    let back = Transform::translate(corner.x, corner.y);
    Some(
        letter
            .columns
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
        // A fill that no column sews well: its shape as a satin fill.
        (None, ObjectKind::Fill { outer, holes, .. }) => {
            let rings = rings_of(std::iter::once(outer).chain(holes));
            return columns_of(&rings, current);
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
mod tests {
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
