//! Offsets and arrangements (P6 Milestone 3).
//!
//! Offsets: outlines at a distance round the selected objects (outside)
//! or inside them. The areas of the objects are joined first, so one
//! outline goes round objects that touch. A line gets an outline round it
//! (an open offset). Several outlines at a spacing are outline offsets.
//! Each outline is a running line, a vector, or a border (a line with a
//! satin width). The border sits outside the outline (so that it does not
//! cover the object), centered on it, or inside it ([`BorderPlace`],
//! owner request of 2026-10-26).
//!
//! Arrangements: copies of the selected objects. Mirror-merge puts a mirror
//! copy next to the selection (right, below, or both and the corner). An
//! array puts copies in rows and columns. A wreath turns copies round a
//! center below the selection; a kaleidoscope also mirrors every second
//! copy.

use emb_geom::region::{self, Join, Region};
use emb_geom::{BBox, Path, Point, Transform, math};

use crate::shaping::{ShapeError, area_of, even_odd};
use serde::{Deserialize, Serialize};

use crate::{Design, LineBorder, ObjectId, ObjectKind, Rgb, RunningParams, VectorStyle};

/// Tolerance to flatten lines for open offsets, in mm.
const FLATTEN_TOL_MM: f64 = 0.05;
/// A part of a line beside another line that is not longer goes, in mm.
const CRUMB_MM: f64 = 1.0;

/// Where a border sits on the line that it follows (an outline of
/// Offsets, or the edge of the objects of a border trace). Outside and
/// inside are away from the middle of the shape and toward it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorderPlace {
    /// The inner edge of the border is on the line.
    #[default]
    Outside,
    /// The middle of the border is on the line.
    Center,
    /// The outer edge of the border is on the line.
    Inside,
}

impl BorderPlace {
    pub const ALL: [BorderPlace; 3] = [BorderPlace::Outside, BorderPlace::Center, BorderPlace::Inside];

    pub fn name(self) -> &'static str {
        match self {
            BorderPlace::Outside => "Outside the line",
            BorderPlace::Center => "Centered on the line",
            BorderPlace::Inside => "Inside the line",
        }
    }

    /// How far out from the line the middle of a border `width_mm` wide
    /// goes (negative: in).
    pub fn middle_mm(self, width_mm: f64) -> f64 {
        match self {
            BorderPlace::Outside => width_mm / 2.0,
            BorderPlace::Center => 0.0,
            BorderPlace::Inside => -width_mm / 2.0,
        }
    }

    pub fn is_outside(&self) -> bool {
        *self == BorderPlace::Outside
    }
}

/// What an offset outline becomes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OffsetMake {
    /// A running line with the current running settings.
    Line,
    /// A vector with a line in the thread color.
    Vector,
    /// A satin border of this width, at `place` on the outline.
    Border { width_mm: f64, place: BorderPlace },
}

/// How the outlines of more objects go together (P30 Milestone 5, ADR
/// 0317).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OffsetTogether {
    /// One outline round the objects that touch.
    #[default]
    Joined,
    /// Each object has its own outline, in its own thread.
    Apart,
    /// As `Apart`, and the outlines of an object stop at the outermost
    /// outline of an object that is over it, so no outlines cross.
    Trimmed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OffsetSpec {
    /// The distance of the first outline: outside if positive, inside if
    /// negative, on the outline if zero.
    pub distance_mm: f64,
    /// The number of outlines.
    pub count: u32,
    /// The distance between two outlines.
    pub spacing_mm: f64,
    pub corners: Join,
    pub make: OffsetMake,
    pub together: OffsetTogether,
}

impl Default for OffsetSpec {
    fn default() -> Self {
        OffsetSpec {
            distance_mm: 2.0,
            count: 1,
            spacing_mm: 2.0,
            corners: Join::Round,
            make: OffsetMake::Line,
            together: OffsetTogether::Joined,
        }
    }
}

impl OffsetSpec {
    /// `true` if the lengths are numbers that a design can hold. The window
    /// gives only such ones; a script or a damaged file can give others.
    fn is_right(&self) -> bool {
        const FARTHEST_MM: f64 = 2000.0;
        let width = match self.make {
            OffsetMake::Border { width_mm, .. } => width_mm,
            _ => 0.0,
        };
        self.count <= 100
            && [self.distance_mm, self.spacing_mm, width]
                .iter()
                .all(|v| v.is_finite() && v.abs() <= FARTHEST_MM)
    }
}

/// The sides of a line that get parallel lines, in the direction of the
/// line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineSides {
    Left,
    #[default]
    Right,
    Both,
}

/// A set of copies of the selection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Arrangement {
    /// A mirror copy to the right (`horizontal`), below (`vertical`), or
    /// both (and a copy turned 180° in the corner). `gap_mm` is the space
    /// between the selection and its mirror copy.
    MirrorMerge {
        horizontal: bool,
        vertical: bool,
        gap_mm: f64,
    },
    /// Copies in rows and columns with gaps between them.
    Array {
        rows: u32,
        columns: u32,
        gap_x_mm: f64,
        gap_y_mm: f64,
        ways: ArrayWays,
    },
    /// `count` objects in all round a center `radius_mm` below the middle
    /// of the selection.
    Wreath {
        count: u32,
        radius_mm: f64,
        ways: WreathWays,
    },
    /// As a wreath, with a mirror copy in each segment.
    Kaleidoscope { count: u32, radius_mm: f64 },
}

/// How the rows of an array go (P30 Milestone 4, ADR 0314).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ArrayWays {
    /// The gaps are the distances from center to center.
    pub by_centers: bool,
    /// Every second row starts this far to the right (negative: left).
    pub shift_mm: f64,
    /// Every second row has its copies mirrored left-right.
    pub mirror_h: bool,
    /// Every second row has its copies mirrored up-down.
    pub mirror_v: bool,
}

/// How the copies of a wreath stand (P30 Milestone 4, ADR 0314).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WreathWays {
    /// The radius across, for an oval wreath. `None`: a circle.
    pub across_mm: Option<f64>,
    /// The copies do not turn.
    pub upright: bool,
}

/// The largest number of objects that an arrangement makes.
pub const MAX_ARRANGED: usize = 20_000;

/// A mirror about the line through `c` at `angle_deg`.
pub fn mirror_about(c: Point, angle_deg: f64) -> Transform {
    Transform::translate(-c.x, -c.y)
        .then(Transform::rotate_deg(-angle_deg))
        .then(Transform::scale(1.0, -1.0))
        .then(Transform::rotate_deg(angle_deg))
        .then(Transform::translate(c.x, c.y))
}

fn rotate_about(c: Point, deg: f64) -> Transform {
    Transform::translate(-c.x, -c.y)
        .then(Transform::rotate_deg(deg))
        .then(Transform::translate(c.x, c.y))
}

/// The closed outlines of `regions` as one path.
pub(crate) fn outline_path(regions: &[Region]) -> Path {
    let rings: Vec<Path> = regions
        .iter()
        .flat_map(|r| std::iter::once(&r.outer).chain(&r.holes))
        .filter(|ring| ring.len() >= 3)
        .map(|ring| Path::polygon(ring))
        .collect();
    Path::joined(&rings)
}

/// A line through `pts`, closed when its ends are one point.
fn line_path(pts: &[Point]) -> Path {
    match pts {
        [first, .., last] if pts.len() > 3 && first.distance(*last) < 1e-6 => Path::polygon(&pts[..pts.len() - 1]),
        [first, rest @ ..] => rest
            .iter()
            .fold(Path::new().move_to(*first), |path, q| path.line_to(*q)),
        [] => Path::new(),
    }
}

/// The outlines of `regions` without their parts in `over`. An outline that
/// goes nowhere in `over` stays closed.
fn trimmed_outline(regions: &[Region], over: &[Region]) -> Path {
    /// Shorter pieces are only the noise of a common edge.
    const LEAST_MM: f64 = 0.05;
    let rings = regions.iter().flat_map(|r| std::iter::once(&r.outer).chain(&r.holes));
    let mut parts = Vec::new();
    for ring in rings.filter(|r| r.len() >= 3) {
        let line = emb_geom::Polyline {
            points: ring.clone(),
            closed: true,
        };
        let whole = line.length();
        let mut cut: Vec<Vec<Point>> = region::cut_lines(over, std::slice::from_ref(&line))
            .into_iter()
            .map(|l| l.points)
            .collect();
        // The piece over the first point of the ring comes in two parts.
        let next = |cut: &[Vec<Point>]| {
            (0..cut.len()).find_map(|i| {
                let end = cut[i].last()?;
                (0..cut.len())
                    .find(|j| *j != i && cut[*j].first().is_some_and(|p| p.distance(*end) < 1e-6))
                    .map(|j| (i, j))
            })
        };
        while let Some((i, j)) = next(&cut) {
            let more = std::mem::take(&mut cut[j]);
            cut[i].extend(more.into_iter().skip(1));
            cut.remove(j);
        }
        let length = |l: &[Point]| l.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
        if cut.len() == 1 && (length(&cut[0]) - whole).abs() < 1e-6 {
            parts.push(Path::polygon(ring));
            continue;
        }
        parts.extend(cut.iter().filter(|l| length(l) > LEAST_MM).map(|l| line_path(l)));
    }
    Path::joined(&parts)
}

impl Design {
    /// The areas of the objects (lettering by the area of its letters) and
    /// the lines of the running objects.
    pub(crate) fn outline_sources(&self, ids: &[ObjectId]) -> (Vec<Region>, Vec<emb_geom::Polyline>) {
        let mut area = Vec::new();
        let mut lines = Vec::new();
        for o in ids.iter().filter_map(|id| self.object(*id)) {
            match &o.kind {
                ObjectKind::Running { path, .. } => lines.extend(path.flatten(FLATTEN_TOL_MM)),
                ObjectKind::Lettering(_) => {
                    area = region::union(&area, &even_odd(&crate::vector::area_outline(&o.kind)));
                }
                k => {
                    if let Some(a) = area_of(k) {
                        area = region::union(&area, &a);
                    }
                }
            }
        }
        (area, lines)
    }

    /// Adds offset outlines of the objects `ids` after the last of them
    /// (see the module notes). Returns the new objects.
    pub fn add_offsets(&mut self, ids: &[ObjectId], spec: &OffsetSpec) -> Result<Vec<ObjectId>, ShapeError> {
        if !spec.is_right() {
            return Err(ShapeError::NothingLeft);
        }
        let mut ids: Vec<ObjectId> = ids.iter().copied().filter(|id| self.object(*id).is_some()).collect();
        // The objects of each outline, with the thread of the first one.
        let groups: Vec<Vec<ObjectId>> = match spec.together {
            OffsetTogether::Joined => vec![ids.clone()],
            _ => {
                ids.sort_by_key(|id| self.index_of(*id));
                ids.iter().map(|id| vec![*id]).collect()
            }
        };
        let sources: Vec<_> = groups
            .iter()
            .map(|g| (g.first().copied(), self.outline_sources(g)))
            .collect();
        if sources
            .iter()
            .all(|(_, (area, lines))| area.is_empty() && lines.is_empty())
        {
            return Err(ShapeError::NoOutline);
        }
        let at = self.after_all(&ids);
        let sign = if spec.distance_mm < 0.0 { -1.0 } else { 1.0 };
        // The middle of a border, from its outline (out is positive, also
        // for outlines inside the objects).
        let border_middle = match spec.make {
            OffsetMake::Border { width_mm, place } => place.middle_mm(width_mm),
            _ => 0.0,
        };
        let around = |(area, lines): &(Vec<Region>, Vec<emb_geom::Polyline>), d: f64| {
            let mut regions = if d == 0.0 {
                area.clone()
            } else {
                region::offset(area, d, spec.corners)
            };
            if d > 0.0 {
                regions = region::union(&regions, &region::offset_lines(lines, d, spec.corners));
            }
            regions
        };
        let mut new = Vec::new();
        let at_mm = |k: u32| spec.distance_mm + sign * f64::from(k) * spec.spacing_mm + border_middle;
        let outermost = (0..spec.count.max(1)).map(at_mm).fold(f64::NEG_INFINITY, f64::max);
        // For each object, the areas in the outermost outlines of the
        // objects over it.
        let mut over_each: Vec<Vec<Region>> = vec![Vec::new(); sources.len()];
        if spec.together == OffsetTogether::Trimmed {
            for i in (1..sources.len()).rev() {
                over_each[i - 1] = region::union(&over_each[i], &around(&sources[i].1, outermost));
            }
        }
        for k in 0..spec.count.max(1) {
            let d = at_mm(k);
            let mut row = Vec::new();
            for ((first, source), over) in sources.iter().zip(&over_each) {
                let Some(thread) = first.and_then(|id| self.object(id)).map(|o| o.thread) else {
                    continue;
                };
                let area = around(source, d);
                let path = if over.is_empty() {
                    outline_path(&area)
                } else {
                    trimmed_outline(&area, over)
                };
                if !path.is_empty() {
                    row.push((thread, self.outline_kind(path, spec.make, thread)));
                }
            }
            new.extend(row);
        }
        self.insert_outlines(at, new)
    }

    /// Adds `count` lines beside each line of the objects `ids` (running
    /// lines and vectors; of a satin column, its middle line): at the
    /// distance of `spec` and then at its spacing, on the sides `sides`.
    /// They end where the line ends, and never turn inside out. Returns the
    /// new objects.
    pub fn add_lines_beside(
        &mut self,
        ids: &[ObjectId],
        spec: &OffsetSpec,
        sides: LineSides,
    ) -> Result<Vec<ObjectId>, ShapeError> {
        if !spec.is_right() {
            return Err(ShapeError::NothingLeft);
        }
        let mut ids: Vec<ObjectId> = ids.iter().copied().filter(|id| self.object(*id).is_some()).collect();
        ids.sort_by_key(|id| self.index_of(*id));
        let at = self.after_all(&ids);
        let mut new = Vec::new();
        let mut found = false;
        for id in &ids {
            let Some(o) = self.object(*id) else { continue };
            let thread = o.thread;
            let path = match &o.kind {
                ObjectKind::Running { path, .. } | ObjectKind::Vector { path, .. } => path.clone(),
                ObjectKind::Satin { geometry, .. } => line_path(&geometry.middle()),
                _ => continue,
            };
            let lines = path.flatten(FLATTEN_TOL_MM);
            found |= !lines.is_empty();
            for side in [-1.0, 1.0] {
                let on = match sides {
                    LineSides::Both => true,
                    LineSides::Left => side < 0.0,
                    LineSides::Right => side > 0.0,
                };
                if !on {
                    continue;
                }
                for k in 0..spec.count.max(1) {
                    let d = spec.distance_mm.abs() + f64::from(k) * spec.spacing_mm;
                    let parts: Vec<Path> = lines
                        .iter()
                        .flat_map(|l| {
                            let mut parts = emb_geom::parallel::beside(&l.points, l.closed, side * d, spec.corners);
                            // A crumb in a tight corner is no line.
                            let least = (l.length() / 2.0).min(CRUMB_MM);
                            parts.retain(|p| p.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>() > least);
                            parts
                        })
                        .map(|pts| emb_geom::parallel::fitted(&pts, FLATTEN_TOL_MM))
                        .collect();
                    if !parts.is_empty() {
                        let kind = self.outline_kind(Path::joined(&parts), spec.make, thread);
                        new.push((thread, kind));
                    }
                }
            }
        }
        if !found {
            return Err(ShapeError::NoOutline);
        }
        self.insert_outlines(at, new)
    }

    /// The place in the sew order after the last of `ids`.
    fn after_all(&self, ids: &[ObjectId]) -> usize {
        ids.iter()
            .filter_map(|id| self.index_of(*id))
            .max()
            .map_or(0, |i| i + 1)
    }

    /// The object of an outline or a line of Offsets.
    fn outline_kind(&self, path: Path, make: OffsetMake, thread: crate::ThreadId) -> ObjectKind {
        match make {
            OffsetMake::Line => ObjectKind::Running {
                path,
                params: self.current.running.clone(),
            },
            OffsetMake::Vector => ObjectKind::Vector {
                path,
                style: VectorStyle::stroked(self.thread(thread).map_or(Rgb(0, 0, 0), |t| t.color)),
            },
            OffsetMake::Border { width_mm, .. } => ObjectKind::Running {
                path,
                params: RunningParams {
                    border: Some(LineBorder {
                        width_mm,
                        column: self.current.satin.clone(),
                        corner: Default::default(),
                        corner_turn: LineBorder::DEFAULT_TURN,
                        limits: crate::CornerLimits::default(),
                    }),
                    ..self.current.running.clone()
                },
            },
        }
    }

    fn insert_outlines(
        &mut self,
        at: usize,
        new: Vec<(crate::ThreadId, ObjectKind)>,
    ) -> Result<Vec<ObjectId>, ShapeError> {
        if new.is_empty() {
            return Err(ShapeError::NothingLeft);
        }
        Ok(new
            .into_iter()
            .enumerate()
            .map(|(i, (thread, kind))| self.insert_object(at + i, thread, kind))
            .collect())
    }

    /// Adds the copies of an arrangement of the objects `ids` and returns
    /// them. The copies come at the end of the sew order. An arrangement of
    /// more than [`MAX_ARRANGED`] objects makes none.
    pub fn arrange(&mut self, ids: &[ObjectId], arrangement: &Arrangement) -> Vec<ObjectId> {
        self.arrange_copies(ids, arrangement).concat()
    }

    /// As [`Design::arrange`], the new objects of each copy apart.
    pub fn arrange_copies(&mut self, ids: &[ObjectId], arrangement: &Arrangement) -> Vec<Vec<ObjectId>> {
        let Some(b) = self.screen_bbox_of(ids) else {
            return Vec::new();
        };
        if arrangement.copies().saturating_mul(ids.len()) > MAX_ARRANGED {
            return Vec::new();
        }
        let mut ways = arrangement_transforms(&b, arrangement);
        // Right and down are those of the screen, also in a turned design.
        let turn = self.rotation_transform();
        if self.rotation.degrees() != 0
            && let Some(back) = turn.inverse()
        {
            for t in &mut ways {
                *t = turn.then(*t).then(back);
            }
        }
        self.copies_of(ids, &ways)
    }

    /// The box of the objects `ids` as the screen shows them, with the
    /// rotation of the design.
    pub fn screen_bbox_of(&self, ids: &[ObjectId]) -> Option<BBox> {
        let b = self.bbox_of(ids)?;
        if self.rotation.degrees() == 0 {
            return Some(b);
        }
        let t = self.rotation_transform();
        BBox::from_points([b.min, b.max].map(|p| t.apply(p)))
    }
}

impl Arrangement {
    /// The number of copies that it makes.
    pub fn copies(&self) -> usize {
        match *self {
            Arrangement::MirrorMerge {
                horizontal, vertical, ..
            } => match (horizontal, vertical) {
                (true, true) => 3,
                (false, false) => 0,
                _ => 1,
            },
            Arrangement::Array { rows, columns, .. } => {
                (rows.max(1) as usize).saturating_mul(columns.max(1) as usize) - 1
            }
            Arrangement::Wreath { count, .. } => count.max(1) as usize - 1,
            Arrangement::Kaleidoscope { count, .. } => (count.max(1) as usize).saturating_mul(2) - 1,
        }
    }
}

/// The places of `n` points at the same distance along an oval with the
/// half axes `rx` and `ry`, from its top, clockwise on the screen: each
/// place from the center, and the turn there in degrees (0 at the top).
fn oval_places(n: u32, rx: f64, ry: f64) -> Vec<(Point, f64)> {
    const STEPS: usize = 2880;
    let (rx, ry) = (rx.abs().max(0.01), ry.abs().max(0.01));
    let at = |a: f64| Point::new(rx * math::sin(a), -ry * math::cos(a));
    let angle = |i: usize| i as f64 / STEPS as f64 * std::f64::consts::TAU;
    let mut along = Vec::with_capacity(STEPS + 1);
    along.push(0.0);
    for i in 1..=STEPS {
        along.push(along[i - 1] + at(angle(i - 1)).distance(at(angle(i))));
    }
    let total = along[STEPS];
    (0..n)
        .map(|k| {
            let want = total * f64::from(k) / f64::from(n);
            let i = along.partition_point(|l| *l < want).clamp(1, STEPS);
            let part = (want - along[i - 1]) / (along[i] - along[i - 1]).max(1e-12);
            let a = angle(i - 1) + (angle(i) - angle(i - 1)) * part;
            // The normal of the oval, from the center out.
            let out = Point::new(math::sin(a) / rx, -math::cos(a) / ry);
            (at(a), math::to_degrees(math::atan2(out.x, -out.y)))
        })
        .collect()
}

/// The transform of each copy of an arrangement of objects in box `b`.
pub fn arrangement_transforms(b: &BBox, arrangement: &Arrangement) -> Vec<Transform> {
    match *arrangement {
        Arrangement::MirrorMerge {
            horizontal,
            vertical,
            gap_mm,
        } => {
            let x = b.max.x + gap_mm / 2.0;
            let y = b.max.y + gap_mm / 2.0;
            let h = mirror_about(Point::new(x, 0.0), 90.0);
            let v = mirror_about(Point::new(0.0, y), 0.0);
            match (horizontal, vertical) {
                (true, true) => vec![h, v, h.then(v)],
                (true, false) => vec![h],
                (false, true) => vec![v],
                (false, false) => Vec::new(),
            }
        }
        Arrangement::Array {
            rows,
            columns,
            gap_x_mm,
            gap_y_mm,
            ways,
        } => {
            let (dx, dy) = if ways.by_centers {
                (gap_x_mm, gap_y_mm)
            } else {
                (b.width() + gap_x_mm, b.height() + gap_y_mm)
            };
            (0..rows.max(1))
                .flat_map(|r| (0..columns.max(1)).map(move |c| (r, c)))
                .filter(|&(r, c)| (r, c) != (0, 0))
                .map(|(r, c)| {
                    let (x, y) = (f64::from(c) * dx, f64::from(r) * dy);
                    if r % 2 == 0 {
                        return Transform::translate(x, y);
                    }
                    let to = Transform::translate(x + ways.shift_mm, y);
                    let c = b.center();
                    match (ways.mirror_h, ways.mirror_v) {
                        (true, true) => rotate_about(c, 180.0).then(to),
                        (true, false) => mirror_about(c, 90.0).then(to),
                        (false, true) => mirror_about(c, 0.0).then(to),
                        (false, false) => to,
                    }
                })
                .collect()
        }
        Arrangement::Wreath { count, radius_mm, ways } => {
            let n = count.max(1);
            let turn = |v: f64| if ways.upright { 0.0 } else { v };
            match ways.across_mm {
                None if !ways.upright => {
                    let c = b.center() + Point::new(0.0, radius_mm);
                    (1..n)
                        .map(|k| rotate_about(c, 360.0 * f64::from(k) / f64::from(n)))
                        .collect()
                }
                across => oval_places(n, across.unwrap_or(radius_mm), radius_mm)
                    .into_iter()
                    .skip(1)
                    .map(|(p, deg)| {
                        rotate_about(b.center(), turn(deg))
                            .then(Transform::translate(p.x, p.y + radius_mm.abs().max(0.01)))
                    })
                    .collect(),
            }
        }
        Arrangement::Kaleidoscope { count, radius_mm } => {
            let c = b.center() + Point::new(0.0, radius_mm);
            let n = count.max(1);
            let step = 360.0 / f64::from(n);
            // The selection is above the center (at -90°); the mirror line
            // is half a segment from it.
            let m = mirror_about(c, -90.0 + step / 2.0);
            let mut out: Vec<Transform> = (1..n).map(|k| rotate_about(c, step * f64::from(k))).collect();
            out.extend((0..n).map(|k| m.then(rotate_about(c, step * f64::from(k)))));
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FillParams;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn design() -> (Design, ObjectId, ObjectId) {
        let mut d = Design::new("a");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let fill = d.add_object(
            t,
            ObjectKind::Fill {
                outer: Path::rect(BBox::new(p(0.0, 0.0), p(20.0, 10.0))),
                holes: Vec::new(),
                params: FillParams::default(),
            },
        );
        let line = d.add_object(
            t,
            ObjectKind::Running {
                path: Path::new().move_to(p(0.0, 30.0)).line_to(p(20.0, 30.0)),
                params: RunningParams::default(),
            },
        );
        (d, fill, line)
    }

    fn bbox(d: &Design, id: ObjectId) -> BBox {
        d.object(id).unwrap().control_bbox().unwrap()
    }

    /// The window shows the number of copies before they are made.
    #[test]
    fn an_arrangement_makes_as_many_copies_as_it_says() {
        let merge = |horizontal, vertical| Arrangement::MirrorMerge {
            horizontal,
            vertical,
            gap_mm: 2.0,
        };
        let array = |rows, columns| Arrangement::Array {
            rows,
            columns,
            gap_x_mm: 1.0,
            gap_y_mm: 1.0,
            ways: ArrayWays::default(),
        };
        let wreath = |count| Arrangement::Wreath {
            count,
            radius_mm: 40.0,
            ways: WreathWays::default(),
        };
        let kaleidoscope = |count| Arrangement::Kaleidoscope { count, radius_mm: 40.0 };
        for (a, n) in [
            (merge(false, false), 0),
            (merge(true, false), 1),
            (merge(false, true), 1),
            (merge(true, true), 3),
            (array(1, 1), 0),
            (array(3, 4), 11),
            (wreath(1), 0),
            (wreath(6), 5),
            (kaleidoscope(5), 9),
        ] {
            let (mut d, fill, line) = design();
            assert_eq!(a.copies(), n, "{a:?}");
            assert_eq!(d.arrange_copies(&[fill, line], &a).len(), n, "{a:?}");
        }
    }

    #[test]
    fn outside_inside_and_several_outlines() {
        let (mut d, fill, _) = design();
        let spec = OffsetSpec {
            distance_mm: 2.0,
            corners: Join::Miter,
            ..OffsetSpec::default()
        };
        let new = d.add_offsets(&[fill], &spec).unwrap();
        assert_eq!(new.len(), 1);
        let b = bbox(&d, new[0]);
        assert!(
            (b.width() - 24.0).abs() < 1e-6 && (b.height() - 14.0).abs() < 1e-6,
            "{b:?}"
        );
        assert_eq!(d.index_of(new[0]), Some(1), "after the object");

        let spec = OffsetSpec {
            distance_mm: -1.0,
            count: 3,
            spacing_mm: 1.5,
            corners: Join::Miter,
            ..OffsetSpec::default()
        };
        let new = d.add_offsets(&[fill], &spec).unwrap();
        assert_eq!(new.len(), 3);
        let widths: Vec<f64> = new.iter().map(|id| bbox(&d, *id).width()).collect();
        for (w, want) in widths.iter().zip([18.0, 15.0, 12.0]) {
            assert!((w - want).abs() < 1e-6, "{widths:?}");
        }
        // Inside a 10 mm high shape, an outline 6 mm in has nothing left.
        let spec = OffsetSpec {
            distance_mm: -6.0,
            ..OffsetSpec::default()
        };
        assert_eq!(d.add_offsets(&[fill], &spec), Err(ShapeError::NothingLeft));
    }

    /// The owner request of 2026-10-26: a border outside its outline,
    /// centered on it, or inside it; outside and inside do not turn round
    /// for an outline inside the objects.
    #[test]
    fn a_border_sits_outside_centered_or_inside_its_outline() {
        // (distance, place, the width of the line in the middle of the
        // border round the 20 × 10 mm fill)
        for (distance, place, width) in [
            (1.0, BorderPlace::Outside, 26.0),
            (1.0, BorderPlace::Center, 22.0),
            (1.0, BorderPlace::Inside, 18.0),
            (0.0, BorderPlace::Center, 20.0),
            (-2.0, BorderPlace::Outside, 20.0),
            (-2.0, BorderPlace::Inside, 12.0),
        ] {
            let (mut d, fill, _) = design();
            let spec = OffsetSpec {
                distance_mm: distance,
                make: OffsetMake::Border { width_mm: 4.0, place },
                corners: Join::Miter,
                ..OffsetSpec::default()
            };
            let new = d.add_offsets(&[fill], &spec).unwrap();
            let b = bbox(&d, new[0]);
            assert!((b.width() - width).abs() < 1e-6, "{distance} {place:?}: {b:?}");
        }
    }

    /// Two and three outlines round objects that overlap: no outline of one
    /// object crosses an outline of the other (the review of P30).
    #[test]
    fn trimmed_outlines_never_cross() {
        let mut d = Design::new("a");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let ids: Vec<ObjectId> = [(0.0, 0.0), (20.0, 12.0)]
            .map(|(x, y)| {
                d.add_object(
                    t,
                    ObjectKind::Fill {
                        outer: Path::rect(BBox::new(p(x, y), p(x + 20.0, y + 20.0))),
                        holes: Vec::new(),
                        params: FillParams::default(),
                    },
                )
            })
            .to_vec();
        for (distance_mm, count) in [(2.0, 1), (2.0, 2), (2.0, 3), (-2.0, 3)] {
            let mut d = d.clone();
            let spec = OffsetSpec {
                distance_mm,
                count,
                together: OffsetTogether::Trimmed,
                ..OffsetSpec::default()
            };
            let new = d.add_offsets(&ids, &spec).unwrap();
            assert_eq!(new.len(), 2 * count as usize);
            let sides: Vec<Vec<(Point, Point)>> = new
                .iter()
                .map(|id| {
                    let paths = d.object(*id).unwrap().kind.paths();
                    let lines = paths.flat_map(|p| p.flatten(0.01)).map(|mut l| {
                        if l.closed {
                            l.points.push(l.points[0]);
                        }
                        l.points
                    });
                    lines
                        .flat_map(|l| l.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>())
                        .collect()
                })
                .collect();
            for i in 0..sides.len() {
                for (a, b) in sides[i + 1..]
                    .iter()
                    .flatten()
                    .flat_map(|b| sides[i].iter().map(move |a| (a, b)))
                {
                    if let Some((s, t)) = Point::crossing(a.0, a.1, b.0, b.1) {
                        let inside = |v: f64| (0.01..0.99).contains(&v);
                        assert!(!(inside(s) && inside(t)), "{distance_mm} × {count}: {a:?} {b:?}");
                    }
                }
            }
        }
    }

    /// A closed line that crosses itself, at the distance where nearly
    /// nothing is left in a corner: no crumbs.
    #[test]
    fn no_crumbs_beside_a_line() {
        let pts = [p(-10.0, -10.0), p(-15.0, -5.0), p(10.0, -5.0), p(-15.0, -15.0)];
        for distance_mm in [6.0, 7.0, 7.05, 7.08, 7.2] {
            let mut d = Design::new("a");
            let t = d.add_thread("Red", Rgb(200, 0, 0));
            let id = d.add_object(
                t,
                ObjectKind::Running {
                    path: Path::polygon(&pts),
                    params: RunningParams::default(),
                },
            );
            let spec = OffsetSpec {
                distance_mm,
                ..OffsetSpec::default()
            };
            let Ok(new) = d.add_lines_beside(&[id], &spec, LineSides::Right) else {
                continue;
            };
            for l in new.iter().flat_map(|id| d.object(*id).unwrap().kind.paths()) {
                for l in l.flatten(0.01) {
                    assert!(l.length() > 0.9, "{distance_mm}: {}", l.length());
                }
            }
        }
    }

    #[test]
    fn open_offset_border_and_vector() {
        let (mut d, fill, line) = design();
        let new = d
            .add_offsets(
                &[line],
                &OffsetSpec {
                    distance_mm: 1.0,
                    ..OffsetSpec::default()
                },
            )
            .unwrap();
        let b = bbox(&d, new[0]);
        assert!(
            (b.width() - 22.0).abs() < 0.05 && (b.height() - 2.0).abs() < 0.05,
            "{b:?}"
        );

        let spec = OffsetSpec {
            distance_mm: 0.5,
            make: OffsetMake::Border {
                width_mm: 3.0,
                place: BorderPlace::Outside,
            },
            corners: Join::Miter,
            ..OffsetSpec::default()
        };
        let new = d.add_offsets(&[fill], &spec).unwrap();
        let o = d.object(new[0]).unwrap();
        let ObjectKind::Running { params, .. } = &o.kind else {
            panic!()
        };
        assert_eq!(params.border.as_ref().map(|b| b.width_mm), Some(3.0));
        // The middle of the border is 0.5 + 1.5 mm out, so its inner edge
        // is 0.5 mm from the fill.
        let b = bbox(&d, new[0]);
        assert!((b.width() - 24.0).abs() < 1e-6, "{b:?}");

        let spec = OffsetSpec {
            make: OffsetMake::Vector,
            ..OffsetSpec::default()
        };
        let new = d.add_offsets(&[fill, line], &spec).unwrap();
        assert!(
            matches!(d.object(new[0]).unwrap().kind, ObjectKind::Vector { ref style, .. } if style.stroke == Some(Rgb(200, 0, 0)))
        );
    }

    #[test]
    fn mirror_merge_array_wreath_kaleidoscope() {
        let count = |a: Arrangement| {
            let (mut d, fill, _) = design();
            let new = d.arrange(&[fill], &a);
            (d, new)
        };
        let (d, new) = count(Arrangement::MirrorMerge {
            horizontal: true,
            vertical: false,
            gap_mm: 2.0,
        });
        assert_eq!(new.len(), 1);
        let b = bbox(&d, new[0]);
        assert!((b.min.x - 22.0).abs() < 1e-9 && (b.max.x - 42.0).abs() < 1e-9, "{b:?}");
        let (_, new) = count(Arrangement::MirrorMerge {
            horizontal: true,
            vertical: true,
            gap_mm: 0.0,
        });
        assert_eq!(new.len(), 3);

        let (d, new) = count(Arrangement::Array {
            rows: 2,
            columns: 3,
            gap_x_mm: 5.0,
            gap_y_mm: 1.0,
            ways: Default::default(),
        });
        assert_eq!(new.len(), 5);
        let last = bbox(&d, *new.last().unwrap());
        assert!(
            (last.min.x - 50.0).abs() < 1e-9 && (last.min.y - 11.0).abs() < 1e-9,
            "{last:?}"
        );

        let (d, new) = count(Arrangement::Wreath {
            count: 4,
            radius_mm: 30.0,
            ways: Default::default(),
        });
        assert_eq!(new.len(), 3);
        // The copy opposite the selection is below the center (10, 35).
        let opposite = bbox(&d, new[1]).center();
        assert!(opposite.distance(p(10.0, 65.0)) < 1e-9, "{opposite:?}");

        let (_, new) = count(Arrangement::Kaleidoscope {
            count: 6,
            radius_mm: 30.0,
        });
        assert_eq!(new.len(), 11, "5 turned copies and 6 mirror copies");
    }

    #[test]
    fn rows_by_centers_moved_and_mirrored() {
        let (_, _, _) = design();
        let b = BBox::new(p(0.0, 0.0), p(20.0, 10.0));
        let make = |ways: ArrayWays| {
            arrangement_transforms(
                &b,
                &Arrangement::Array {
                    rows: 3,
                    columns: 2,
                    gap_x_mm: 30.0,
                    gap_y_mm: 12.0,
                    ways,
                },
            )
        };
        let t = make(ArrayWays {
            by_centers: true,
            shift_mm: 15.0,
            mirror_h: true,
            ..Default::default()
        });
        assert_eq!(t.len(), 5);
        let c = b.center();
        let near = |a: Point, b: Point| assert!(a.distance(b) < 1e-9, "{a:?} {b:?}");
        near(t[0].apply(c), c + p(30.0, 0.0));
        // The second row is moved and mirrored, the third one is not.
        near(t[1].apply(c), c + p(15.0, 12.0));
        near(t[1].apply(p(0.0, 0.0)), p(20.0 + 15.0, 12.0));
        near(t[3].apply(p(0.0, 0.0)), p(0.0, 24.0));
        // From edge to edge, as before.
        near(make(ArrayWays::default())[0].apply(c), c + p(50.0, 0.0));
        let half = make(ArrayWays {
            mirror_h: true,
            mirror_v: true,
            ..Default::default()
        });
        near(half[1].apply(p(0.0, 0.0)), p(20.0, 10.0 + 22.0));
    }

    /// The copies of an oval wreath have the same distance along the oval,
    /// and an oval with two same radii is the circle.
    #[test]
    fn an_oval_wreath() {
        let b = BBox::new(p(-2.0, -2.0), p(2.0, 2.0));
        let make = |across: Option<f64>, upright: bool, n: u32| {
            arrangement_transforms(
                &b,
                &Arrangement::Wreath {
                    count: n,
                    radius_mm: 20.0,
                    ways: WreathWays {
                        across_mm: across,
                        upright,
                    },
                },
            )
        };
        for (a, b) in make(None, false, 7).iter().zip(make(Some(20.0), false, 7)) {
            for q in [p(0.0, 0.0), p(1.0, -2.0)] {
                assert!(a.apply(q).distance(b.apply(q)) < 1e-3);
            }
        }
        let t = make(Some(50.0), false, 4);
        let at = |t: &Transform| t.apply(b.center());
        assert!(at(&t[0]).distance(p(50.0, 20.0)) < 0.05, "{:?}", at(&t[0]));
        assert!(at(&t[1]).distance(p(0.0, 40.0)) < 0.05);
        // The top of the copy at the right shows to the right.
        assert!(t[0].apply_vector(p(0.0, -1.0)).distance(p(1.0, 0.0)) < 1e-2);
        let up = make(Some(50.0), true, 4);
        assert!(up[0].apply_vector(p(0.0, -1.0)).distance(p(0.0, -1.0)) < 1e-9);
        for (n, across, radius) in [(1, 0.0, 0.0), (72, 0.0, 30.0), (3, -5.0, -5.0)] {
            let all = arrangement_transforms(
                &b,
                &Arrangement::Wreath {
                    count: n,
                    radius_mm: radius,
                    ways: WreathWays {
                        across_mm: Some(across),
                        upright: false,
                    },
                },
            );
            assert!(all.iter().all(|t| at(t).x.is_finite() && at(t).y.is_finite()));
        }
    }

    #[test]
    fn five_hundred_copies_and_the_limit() {
        let (mut d, fill, line) = design();
        let grid = |rows, columns| Arrangement::Array {
            rows,
            columns,
            gap_x_mm: 1.0,
            gap_y_mm: 1.0,
            ways: ArrayWays::default(),
        };
        let new = d.arrange_copies(&[fill, line], &grid(20, 25));
        assert_eq!((new.len(), new[0].len()), (499, 2));
        let ids: std::collections::HashSet<_> = d.objects().iter().map(|o| o.id).collect();
        assert_eq!(ids.len(), 1000);
        assert!(d.arrange(&[fill], &grid(u32::MAX, u32::MAX)).is_empty(), "too many");
    }

    /// Two fills that overlap: apart, each has its own closed outline and
    /// thread; trimmed, the outline of the lower one stops at the upper one.
    #[test]
    fn outlines_apart_and_trimmed() {
        let mut d = Design::new("t");
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        let blue = d.add_thread("Blue", Rgb(0, 0, 200));
        let mut add = |t, x: f64| {
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: Path::rect(BBox::new(p(x, 0.0), p(x + 20.0, 20.0))),
                    holes: Vec::new(),
                    params: FillParams::default(),
                },
            )
        };
        let (a, b) = (add(red, 0.0), add(blue, 15.0));
        let make = |d: &Design, together| {
            let mut d = d.clone();
            let spec = OffsetSpec {
                together,
                corners: Join::Miter,
                ..Default::default()
            };
            let new = d.add_offsets(&[b, a], &spec).unwrap();
            let lines: Vec<_> = new
                .iter()
                .map(|id| {
                    let o = d.object(*id).unwrap();
                    let ObjectKind::Running { path, .. } = &o.kind else {
                        panic!()
                    };
                    (o.thread, path.flatten(0.01))
                })
                .collect();
            lines
        };
        assert_eq!(make(&d, OffsetTogether::Joined).len(), 1);
        let apart = make(&d, OffsetTogether::Apart);
        assert_eq!((apart[0].0, apart[1].0), (red, blue));
        assert!(apart.iter().all(|(_, l)| l.len() == 1 && l[0].closed));
        assert!((apart[0].1[0].length() - 96.0).abs() < 1e-6);
        let trimmed = make(&d, OffsetTogether::Trimmed);
        let (low, up) = (&trimmed[0].1, &trimmed[1].1);
        assert!(up[0].closed && (up[0].length() - 96.0).abs() < 1e-6);
        assert!(!low[0].closed && low.len() == 1, "{low:?}");
        // From x = -2 to 13, two times, and the left side.
        assert!(
            (low[0].length() - (2.0 * 15.0 + 24.0)).abs() < 1e-6,
            "{}",
            low[0].length()
        );
    }

    /// The area over the objects grows by one object at a time: 400 objects
    /// that lie over each other do not take minutes.
    #[test]
    fn trimmed_offsets_of_many_objects() {
        let mut d = Design::new("many");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let ids: Vec<ObjectId> = (0..400)
            .map(|k| {
                let at = p(f64::from(k % 20) * 8.0, f64::from(k / 20) * 8.0);
                let kind = ObjectKind::Fill {
                    outer: Path::ellipse(at, 6.0, 6.0),
                    holes: Vec::new(),
                    params: FillParams::default(),
                };
                d.add_object(t, kind)
            })
            .collect();
        let spec = OffsetSpec {
            distance_mm: 1.0,
            count: 1,
            together: OffsetTogether::Trimmed,
            ..Default::default()
        };
        let start = std::time::Instant::now();
        let new = d.add_offsets(&ids, &spec).unwrap();
        let time = start.elapsed();
        println!("400 trimmed offsets: {time:?}");
        // The top object keeps all of its outline; the first one has only a
        // part of it.
        let length = |id: ObjectId| match &d.object(id).unwrap().kind {
            ObjectKind::Running { path, .. } => path.flatten(0.01).iter().map(|l| l.length()).sum::<f64>(),
            _ => panic!(),
        };
        let whole = 2.0 * std::f64::consts::PI * 7.0;
        assert_eq!(new.len(), 400);
        assert!((length(*new.last().unwrap()) - whole).abs() < 0.2);
        assert!(length(new[0]) < 0.8 * whole);
        // Much room for a debug program on a slow computer.
        assert!(time.as_secs() < 60, "{time:?}");
    }

    #[test]
    fn lines_beside_a_line() {
        let (mut d, fill, line) = design();
        let spec = OffsetSpec {
            distance_mm: 3.0,
            count: 2,
            spacing_mm: 1.0,
            ..Default::default()
        };
        let y = |d: &Design, id| bbox(d, id).min.y;
        let new = d.add_lines_beside(&[line], &spec, LineSides::Both).unwrap();
        let ys: Vec<f64> = new.iter().map(|id| y(&d, *id)).collect();
        assert_eq!(ys, [27.0, 26.0, 33.0, 34.0]);
        assert_eq!(d.index_of(new[0]), Some(2));
        let one = d.add_lines_beside(&[line], &spec, LineSides::Left).unwrap();
        assert_eq!(y(&d, one[0]), 27.0);
        assert_eq!(
            d.add_lines_beside(&[fill], &spec, LineSides::Both),
            Err(ShapeError::NoOutline)
        );
    }

    /// Lengths that are not numbers or are out of the range of a design make
    /// nothing (the geometry stopped the program with them).
    #[test]
    fn wrong_lengths_make_no_outlines() {
        let (mut d, fill, line) = design();
        for wrong in [f64::NAN, f64::INFINITY, 1e300, -1e9] {
            for spec in [
                OffsetSpec {
                    distance_mm: wrong,
                    ..Default::default()
                },
                OffsetSpec {
                    spacing_mm: wrong,
                    count: 2,
                    ..Default::default()
                },
            ] {
                assert_eq!(d.add_offsets(&[fill, line], &spec), Err(ShapeError::NothingLeft));
                let beside = d.add_lines_beside(&[line], &spec, LineSides::Both);
                assert_eq!(beside, Err(ShapeError::NothingLeft));
            }
        }
        assert_eq!(d.objects().len(), 2);
    }
}
