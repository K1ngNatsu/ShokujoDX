//! The layout of a pattern in its object: where its center is, how large it
//! is and how it is turned (P31 Milestone 1, ADR 0320).
//!
//! Each pattern keeps its values where they belong: a radial fill has its
//! center in its type, a motif fill has the length of its motifs, a stamp
//! has its place. This module gives all of them one set of handles
//! ([`Handles`]): a center, a size (the distance of a point from the center)
//! and an angle. The tool on the canvas, the fields of the panel and the
//! tests use [`ObjectKind::handles`] and [`ObjectKind::set_handle`], so a new
//! pattern with a layout needs its arm here and nothing in the tool.

use emb_geom::region::ring_signed_area;
use emb_geom::{Point, Transform, math};
use serde::{Deserialize, Serialize};

use crate::{FillParams, FillPattern, ObjectKind};

/// The layout of the pattern of a fill. The standard layout gives the
/// stitches of a fill with no layout.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PatternLayout {
    /// The center of the pattern (design coordinates); `None`: the engine
    /// takes the middle of the shape. Radial and circular fills keep their
    /// center in their type ([`FillParams::center`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub center: Option<Point>,
    /// Offset, spiral and maze: the size of the ring that has the form of
    /// the shape, in percent of the shape.
    #[serde(skip_serializing_if = "is_hundred")]
    pub size_percent: f64,
    /// Offset, spiral and maze: the turn of that ring, in degrees.
    #[serde(skip_serializing_if = "is_zero")]
    pub turn_deg: f64,
    /// The width of the round hole in the middle of the pattern, mm; 0: none.
    #[serde(skip_serializing_if = "is_zero")]
    pub hole_mm: f64,
}

fn is_hundred(v: &f64) -> bool {
    *v == 100.0
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Default for PatternLayout {
    fn default() -> Self {
        PatternLayout {
            center: None,
            size_percent: 100.0,
            turn_deg: 0.0,
            hole_mm: 0.0,
        }
    }
}

impl PatternLayout {
    /// The sizes that the engine uses, in percent.
    pub const SIZES: std::ops::RangeInclusive<f64> = 5.0..=400.0;
    /// The widest hole that the panel gives, mm.
    pub const MAX_HOLE_MM: f64 = 100.0;

    pub fn is_standard(&self) -> bool {
        *self == PatternLayout::default()
    }
}

/// What the layout of a fill type can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LayoutKind {
    pub center: bool,
    /// The rings have a form: a size and a turn of their own.
    pub rings: bool,
    pub hole: bool,
    /// The size and the angle of the pattern are settings of the fill (the
    /// scale of a tile, the angle of the rows).
    pub tile: bool,
}

impl FillPattern {
    /// What a layout changes in a fill of this type.
    pub fn layout_kind(&self) -> LayoutKind {
        let all = |center, rings, hole| LayoutKind {
            center,
            rings,
            hole,
            tile: false,
        };
        match self {
            FillPattern::Offset | FillPattern::Spiral | FillPattern::Maze => all(true, true, true),
            FillPattern::Radial { .. } | FillPattern::Circular { .. } => all(true, false, true),
            FillPattern::ProgramSplit { .. } | FillPattern::Motif { .. } => LayoutKind {
                center: true,
                tile: true,
                ..LayoutKind::default()
            },
            _ => LayoutKind::default(),
        }
    }
}

impl FillParams {
    /// The layout with the parts that the fill type uses; the others are
    /// standard. A value that is no real number is standard too.
    pub fn active_layout(&self) -> PatternLayout {
        let kind = self.pattern.layout_kind();
        let or = |v: f64, on: bool, standard: f64| if on && v.is_finite() { v } else { standard };
        let l = &self.layout;
        PatternLayout {
            center: self.center(),
            size_percent: or(l.size_percent, kind.rings, 100.0)
                .clamp(*PatternLayout::SIZES.start(), *PatternLayout::SIZES.end()),
            turn_deg: or(l.turn_deg, kind.rings, 0.0),
            hole_mm: or(l.hole_mm, kind.hole, 0.0).max(0.0),
        }
    }

    /// The center of the pattern that the user set, wherever the type keeps
    /// it.
    pub fn center(&self) -> Option<Point> {
        match &self.pattern {
            FillPattern::Radial { center } | FillPattern::Circular { center } => *center,
            p if p.layout_kind().center => self.layout.center,
            _ => None,
        }
    }

    /// Sets the center of the pattern (`None`: the middle of the shape).
    pub fn set_center(&mut self, to: Option<Point>) {
        match &mut self.pattern {
            FillPattern::Radial { center } | FillPattern::Circular { center } => *center = to,
            p if p.layout_kind().center => {
                // Motifs that fit the shape have no place of their own.
                if let FillPattern::Motif { more, globe, .. } = p
                    && to.is_some()
                    && more.warp.is_none()
                    && !*globe
                {
                    more.fit = false;
                }
                self.layout.center = to;
            }
            _ => {}
        }
    }
}

/// One thing with handles in an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutPart {
    /// The pattern of a fill, or the target of a ripple.
    Pattern,
    /// A carving stamp, by its place in the list.
    Stamp(usize),
}

/// The handles of a [`LayoutPart`], in design coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Handles {
    pub center: Point,
    /// The distance of the size handle from the center, mm. `None`: the
    /// part has no size of its own.
    pub size_mm: Option<f64>,
    /// The size is the hole in the middle: it can be 0.
    pub hole: bool,
    /// The direction of the size handle and of the turn handle, degrees.
    /// `None`: the part has no angle.
    pub angle_deg: Option<f64>,
    /// The part is the same after a half turn (the rows of a fill).
    pub half_turn: bool,
}

/// A handle with its new value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SetHandle {
    Center(Point),
    /// The new distance of the size handle from the center, mm.
    Size(f64),
    /// The new angle, degrees.
    Angle(f64),
}

/// The center of area of the outlines of a shape. It moves, turns, scales
/// and mirrors with the shape (the middle of its box does not turn with it).
pub fn middle_of(rings: &[Vec<Point>]) -> Option<Point> {
    let (mut area, mut sum) = (0.0, Point::ZERO);
    for ring in rings {
        let Some(&o) = ring.first() else { continue };
        // Holes and outlines have any direction here: each ring counts.
        let sign = ring_signed_area(ring).signum();
        for i in 0..ring.len() {
            let (a, b) = (ring[i] - o, ring[(i + 1) % ring.len()] - o);
            let c = a.cross(b) * sign;
            area += c;
            sum += (o * 3.0 + a + b) * c;
        }
    }
    let m = sum * (1.0 / (3.0 * area));
    if area > 1e-9 && m.x.is_finite() && m.y.is_finite() {
        return Some(m);
    }
    emb_geom::BBox::from_points(rings.iter().flatten().copied()).map(|b| b.center())
}

/// The outlines of a fill as points.
fn outlines(outer: &emb_geom::Path) -> Vec<Vec<Point>> {
    outer.flatten(0.1).into_iter().map(|l| l.points).collect()
}

impl ObjectKind {
    /// The parts of the object that have handles.
    pub fn layout_parts(&self) -> Vec<LayoutPart> {
        match self {
            ObjectKind::Fill { params, .. } => {
                let pattern = params.pattern.layout_kind() != LayoutKind::default();
                let stamps = params.sewn_stamps().len();
                (pattern.then_some(LayoutPart::Pattern).into_iter())
                    .chain((0..stamps).map(LayoutPart::Stamp))
                    .collect()
            }
            ObjectKind::Running { params, .. } if params.ripple.as_ref().is_some_and(|r| r.guide.is_empty()) => {
                vec![LayoutPart::Pattern]
            }
            kind => (0..kind.stamps().len()).map(LayoutPart::Stamp).collect(),
        }
    }

    /// The carving stamps that sew: of a fill, a column or a line with a
    /// width.
    pub fn stamps(&self) -> &[crate::StampPlacement] {
        let column = |c: &crate::SatinParams| c.pattern.takes_stamps();
        match self {
            ObjectKind::Fill { params, .. } => params.sewn_stamps(),
            ObjectKind::Satin { params, .. } if column(params) => &params.stamps,
            ObjectKind::Running { params, .. } => match &params.border {
                Some(b) if column(&b.column) => &b.column.stamps,
                _ => &[],
            },
            _ => &[],
        }
    }

    /// The list of the stamps, if the object can have stamps. A fill of
    /// satin gets the setting that makes them sew.
    pub fn stamps_mut(&mut self) -> Option<&mut Vec<crate::StampPlacement>> {
        match self {
            ObjectKind::Fill { params, .. } => {
                let satin = params.pattern.is_satin_for_stamps();
                if satin && !params.stamps_on_satin {
                    // Stamps of a file of before never sewed here.
                    params.stamps.clear();
                    params.stamps_on_satin = true;
                }
                (satin || params.pattern.takes_stamps()).then_some(&mut params.stamps)
            }
            ObjectKind::Satin { params, .. } => params.pattern.takes_stamps().then_some(&mut params.stamps),
            ObjectKind::Running { params, .. } => {
                let c = &mut params.border.as_mut()?.column;
                c.pattern.takes_stamps().then_some(&mut c.stamps)
            }
            _ => None,
        }
    }

    /// Returns `true` if the object can have carving stamps.
    pub fn takes_stamps(&self) -> bool {
        match self {
            ObjectKind::Fill { params, .. } => params.pattern.takes_stamps() || params.pattern.is_satin_for_stamps(),
            ObjectKind::Satin { params, .. } => params.pattern.takes_stamps(),
            ObjectKind::Running { params, .. } => {
                params.border.as_ref().is_some_and(|b| b.column.pattern.takes_stamps())
            }
            _ => false,
        }
    }

    /// The handles of a part. `None` if the object does not have it.
    pub fn handles(&self, part: LayoutPart) -> Option<Handles> {
        let only_center = |center| Handles {
            center,
            size_mm: None,
            hole: false,
            angle_deg: None,
            half_turn: false,
        };
        match (self, part) {
            (ObjectKind::Fill { outer, params, .. }, LayoutPart::Pattern) => {
                let kind = params.pattern.layout_kind();
                if !kind.center {
                    return None;
                }
                let l = params.active_layout();
                let rings = outlines(outer);
                let center = match (l.center, &params.pattern) {
                    (Some(c), _) => c,
                    // As the engine: the middle of the box.
                    (None, FillPattern::Radial { .. } | FillPattern::Circular { .. }) => {
                        emb_geom::BBox::from_points(rings.iter().flatten().copied())?.center()
                    }
                    (None, _) => middle_of(&rings)?,
                };
                if kind.tile {
                    let (tile_mm, near) = tile_of(params, &rings, center)?;
                    let center = l.center.unwrap_or(near);
                    return Some(Handles {
                        size_mm: Some(tile_mm),
                        angle_deg: Some(params.angle_deg),
                        half_turn: true,
                        ..only_center(center)
                    });
                }
                Some(if kind.rings {
                    Handles {
                        size_mm: Some(ring_radius(&rings) * l.size_percent / 100.0),
                        angle_deg: Some(l.turn_deg),
                        ..only_center(center)
                    }
                } else {
                    Handles {
                        size_mm: kind.hole.then_some(l.hole_mm / 2.0),
                        hole: kind.hole,
                        ..only_center(center)
                    }
                })
            }
            (kind, LayoutPart::Stamp(i)) => {
                let s = kind.stamps().get(i)?;
                Some(Handles {
                    size_mm: Some(s.size_mm / 2.0),
                    angle_deg: Some(s.angle_deg),
                    ..only_center(s.center)
                })
            }
            (ObjectKind::Running { path, params }, LayoutPart::Pattern) => {
                let r = params.ripple.as_ref().filter(|r| r.guide.is_empty())?;
                let middle = || path.control_bbox().map(|b| b.center());
                r.target.or_else(middle).map(only_center)
            }
            _ => None,
        }
    }

    /// Changes a handle of a part. Returns `false` if the part does not have
    /// it, or if the value is no real number.
    pub fn set_handle(&mut self, part: LayoutPart, to: SetHandle) -> bool {
        let real = match to {
            SetHandle::Center(p) => p.x.is_finite() && p.y.is_finite(),
            SetHandle::Size(v) | SetHandle::Angle(v) => v.is_finite(),
        };
        if !real || self.handles(part).is_none() {
            return false;
        }
        match (self, part) {
            (ObjectKind::Fill { outer, params, .. }, LayoutPart::Pattern) => {
                let kind = params.pattern.layout_kind();
                match to {
                    SetHandle::Center(p) => params.set_center(Some(p)),
                    SetHandle::Size(r) if kind.rings => {
                        let whole = ring_radius(&outlines(outer)).max(1e-6);
                        let (lo, hi) = (*PatternLayout::SIZES.start(), *PatternLayout::SIZES.end());
                        params.layout.size_percent = (r / whole * 100.0).clamp(lo, hi);
                    }
                    SetHandle::Size(r) if kind.hole => {
                        params.layout.hole_mm = (2.0 * r).clamp(0.0, PatternLayout::MAX_HOLE_MM);
                    }
                    SetHandle::Size(r) if kind.tile => set_tile(params, r),
                    SetHandle::Angle(a) if kind.tile => params.angle_deg = half_circle(a),
                    SetHandle::Angle(a) if kind.rings => params.layout.turn_deg = half_circle(a),
                    _ => return false,
                }
            }
            (kind, LayoutPart::Stamp(i)) => {
                let Some(s) = kind.stamps_mut().and_then(|s| s.get_mut(i)) else {
                    return false;
                };
                match to {
                    SetHandle::Center(p) => s.center = p,
                    SetHandle::Size(r) => s.size_mm = (2.0 * r).max(MIN_STAMP_MM),
                    SetHandle::Angle(a) => s.angle_deg = half_circle(a),
                }
            }
            (ObjectKind::Running { params, .. }, LayoutPart::Pattern) => match (&mut params.ripple, to) {
                (Some(r), SetHandle::Center(p)) => r.target = Some(p),
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    /// Puts the pattern back in the middle of its shape, at its own size,
    /// with no turn and no hole. Returns `false` if it is there.
    pub fn reset_layout(&mut self) -> bool {
        match self {
            ObjectKind::Fill { params, .. } if params.pattern.layout_kind().center => {
                let before = params.clone();
                params.set_center(None);
                params.layout = PatternLayout::default();
                *params != before
            }
            ObjectKind::Running { params, .. } => params.ripple.as_mut().is_some_and(|r| r.target.take().is_some()),
            _ => false,
        }
    }
}

/// The width of a tile of the pattern (or the length of a motif), and the
/// middle of the one that is nearest to `middle`, in a pattern with no place
/// of its own.
fn tile_of(p: &FillParams, rings: &[Vec<Point>], middle: Point) -> Option<(f64, Point)> {
    match &p.pattern {
        FillPattern::ProgramSplit { pattern, scale } => {
            let step = crate::split::Tiles::new(pattern, *scale).pitch(p.spacing_mm.max(0.1));
            // The grid of tiles starts at the origin of the design.
            let m = Transform::rotate_deg(-p.angle_deg).apply(middle);
            let (x, y) = (step.0, 2.0 * step.1);
            let near = Point::new((m.x / x).round() * x, (m.y / y).round() * y);
            Some((pattern.width_mm * scale, Transform::rotate_deg(p.angle_deg).apply(near)))
        }
        FillPattern::Motif { length_mm, .. } => {
            let pts: Vec<Point> = rings.iter().flatten().copied().collect();
            let grid = crate::MotifGrid::new(&pts, &p.motif_sizes()?)?;
            Some((*length_mm, grid.motif_near(middle)?))
        }
        _ => None,
    }
}

/// Gives the tiles the width `mm`, or the motifs this length. The height and
/// the rows of motifs change with it.
fn set_tile(p: &mut FillParams, mm: f64) {
    match &mut p.pattern {
        FillPattern::ProgramSplit { pattern, scale } if pattern.width_mm > 0.0 => {
            *scale = (mm / pattern.width_mm).clamp(0.1, 20.0);
        }
        FillPattern::Motif {
            length_mm, height_mm, ..
        } if *length_mm > 0.0 => {
            let f = mm.clamp(1.0, 200.0) / *length_mm;
            *length_mm *= f;
            *height_mm *= f;
            p.spacing_mm *= f;
        }
        _ => {}
    }
}

/// The smallest stamp, mm.
const MIN_STAMP_MM: f64 = 1.0;

/// The radius of a circle with the area of the outlines, mm: the size handle
/// of the rings is there.
fn ring_radius(rings: &[Vec<Point>]) -> f64 {
    let area: f64 = rings.iter().map(|r| ring_signed_area(r).abs()).sum();
    (area / std::f64::consts::PI).sqrt()
}

/// An angle from -180° to 180°, with no rounding noise at whole degrees.
fn half_circle(deg: f64) -> f64 {
    let a = (deg + 180.0).rem_euclid(360.0) - 180.0;
    let r = a.round();
    if (a - r).abs() < 1e-9 { r } else { a }
}

/// Moves, turns, scales and mirrors the layout with its object.
pub(crate) fn transform(l: &mut PatternLayout, t: &Transform) {
    l.center = l.center.map(|c| t.apply(c));
    let (x, y) = (
        t.apply_vector(Point::new(1.0, 0.0)),
        t.apply_vector(Point::new(0.0, 1.0)),
    );
    let area = x.cross(y);
    // The ring turns with the shape; a mirror turns it the other way.
    if area < 0.0 {
        l.turn_deg = half_circle(-l.turn_deg);
    }
    if l.hole_mm != 0.0 {
        let s = area.abs().sqrt();
        if (s - 1.0).abs() > 1e-9 {
            l.hole_mm *= s;
        }
    }
}

impl Handles {
    /// The point at `r` mm from the center in the direction of the angle (0°
    /// with no angle).
    pub fn at(&self, r: f64) -> Point {
        let (s, c) = math::sin_cos_deg(self.angle_deg.unwrap_or(0.0));
        self.center + Point::new(c, s) * r
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path};

    use super::*;

    fn fill(pattern: FillPattern) -> ObjectKind {
        ObjectKind::Fill {
            outer: Path::rect(BBox::new(Point::ZERO, Point::new(40.0, 20.0))),
            holes: Vec::new(),
            params: FillParams::default().with_pattern(pattern),
        }
    }

    /// Each fill type with a layout, a stamp and a ripple have a center that
    /// a drag moves, and the other handles that they say they have.
    #[test]
    fn each_part_takes_the_values_of_its_handles() {
        let mut all: Vec<ObjectKind> = FillPattern::all().into_iter().map(fill).collect();
        if let ObjectKind::Fill { params, .. } = &mut all[0] {
            params.stamps.push(crate::StampPlacement {
                stamp: crate::split::stamps().swap_remove(0),
                center: Point::new(5.0, 5.0),
                size_mm: 10.0,
                angle_deg: 0.0,
            });
        }
        all.push(ObjectKind::Running {
            path: Path::rect(BBox::new(Point::ZERO, Point::new(40.0, 20.0))),
            params: crate::RunningParams {
                ripple: Some(Default::default()),
                ..Default::default()
            },
        });
        let mut parts = 0;
        for k in &all {
            for part in k.layout_parts() {
                parts += 1;
                let h = k.handles(part).expect("handles");
                let mut k = k.clone();
                let to = Point::new(12.0, 7.0);
                assert!(k.set_handle(part, SetHandle::Center(to)));
                assert_eq!(k.handles(part).unwrap().center, to);
                assert_eq!(k.set_handle(part, SetHandle::Size(6.0)), h.size_mm.is_some());
                if h.size_mm.is_some() {
                    assert!((k.handles(part).unwrap().size_mm.unwrap() - 6.0).abs() < 1e-9);
                }
                assert_eq!(k.set_handle(part, SetHandle::Angle(30.0)), h.angle_deg.is_some());
                if h.angle_deg.is_some() {
                    assert_eq!(k.handles(part).unwrap().angle_deg, Some(30.0));
                }
                let before = k.clone();
                assert!(!k.set_handle(part, SetHandle::Center(Point::new(f64::NAN, 0.0))));
                assert!(!k.set_handle(part, SetHandle::Size(f64::INFINITY)));
                assert_eq!(k, before);
            }
        }
        assert!(parts >= 7, "{parts}");
    }

    /// The handles go with the object: a handle of the moved object is at
    /// the moved place of the handle.
    #[test]
    fn the_layout_moves_turns_scales_and_mirrors_with_its_object() {
        for pattern in FillPattern::all() {
            let mut k = fill(pattern);
            for part in k.layout_parts() {
                k.set_handle(part, SetHandle::Center(Point::new(10.0, 6.0)));
                k.set_handle(part, SetHandle::Size(5.0));
                k.set_handle(part, SetHandle::Angle(25.0));
            }
            for t in [
                Transform::translate(7.0, -3.0),
                Transform::rotate_deg(40.0),
                Transform::scale(2.0, 2.0),
                Transform::scale(-1.0, 1.0),
                Transform::scale(1.0, -1.0).then(Transform::rotate_deg(100.0)),
            ] {
                let mut moved = k.clone();
                moved.transform(&t);
                for part in k.layout_parts() {
                    let (a, b) = (k.handles(part).unwrap(), moved.handles(part).unwrap());
                    assert!(b.center.distance(t.apply(a.center)) < 1e-9);
                    let scale = t.apply_vector(Point::new(1.0, 0.0)).length();
                    // The tiles of a pattern keep their size, as the rows.
                    let tile = matches!(&k, ObjectKind::Fill { params, .. } if params.pattern.layout_kind().tile);
                    if !tile && let (Some(x), Some(y)) = (a.size_mm, b.size_mm) {
                        assert!((x * scale - y).abs() < 1e-6, "{x} {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_middle_of_a_shape_turns_with_it() {
        let l = vec![vec![
            Point::new(0.0, 0.0),
            Point::new(30.0, 0.0),
            Point::new(30.0, 10.0),
            Point::new(10.0, 10.0),
            Point::new(10.0, 40.0),
            Point::new(0.0, 40.0),
        ]];
        let m = middle_of(&l).unwrap();
        // Two boxes: 30 x 10 with its middle at (15, 5), 10 x 30 at (5, 25).
        assert!(m.distance(Point::new(10.0, 15.0)) < 1e-9, "{m:?}");
        let t = Transform::rotate_deg(33.0);
        let turned: Vec<Vec<Point>> = l.iter().map(|r| r.iter().map(|p| t.apply(*p)).collect()).collect();
        assert!(middle_of(&turned).unwrap().distance(t.apply(m)) < 1e-9);
        assert_eq!(middle_of(&[]), None);
    }
}
