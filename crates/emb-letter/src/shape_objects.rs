//! Lettering from shapes for the objects of a design (ADR 0182, 0195,
//! 0216): the shapes of the selected objects in parts by thread, the
//! lettering objects in their place, and the kept letters made again (ADR
//! 0215). The app (`shape_lettering.rs`: a background job with a progress
//! window) and `emb-cli mcp` (one call) use it.
//!
//! - [`parts`]: the selected fills and vector shapes, and the satin columns
//!   of a thread as one area with the runs in it (their travel), in parts by
//!   thread (or by the color of the vectors).
//! - [`make`]: the letters of the shapes of each part (`shape_letters`).
//! - [`lettering`] and [`place`]: the lettering objects, in the place of the
//!   first shape of each part in the sew order.
//! - [`found_again`], [`again`] and [`set_again`]: Make Letters Again.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use emb_geom::{Path, Point};
use emb_model::{Design, DesignObject, FabricChange, Lettering, ObjectId, ObjectKind, Rgb, ShapeLetters, ThreadId};

use crate::shape_letters::{self, FoundGroup};

/// The tolerance of the rings of the shapes, in mm.
const FLATTEN_TOL_MM: f64 = 0.02;

/// A selected run of a thread with satin columns goes with them if each
/// of its points is in their area or this near to it, mm.
const RIDER_MM: f64 = 0.3;

/// The thread of the new lettering of a part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Color {
    /// The thread of the fills.
    Thread(ThreadId),
    /// A thread for the color of the vectors (`Design::nearest_thread`).
    Rgb(Rgb),
    /// Vectors with no color: the thread of the first shape.
    None,
}

/// The shapes of one thread, in sew order.
#[derive(Debug, Clone)]
pub struct Part {
    pub color: Color,
    pub objects: Vec<Arc<DesignObject>>,
    /// The selected runs in the area of the satin columns of the part (the
    /// travel of their route): they go with the columns.
    pub riders: Vec<Arc<DesignObject>>,
    /// The shapes of the letters ([`make`] takes them): the rings of each
    /// fill and vector, and the area of all the satin columns as one, each
    /// region a shape.
    pub shapes: Vec<Vec<Vec<Point>>>,
}

/// What [`make`] gives: for each part, the origin and the letters of each
/// of its lettering objects. `None`: it was stopped.
pub type Made = Option<Vec<Vec<(Point, ShapeLetters)>>>;

/// The rings of a fill, of a vector with closed subpaths or of a satin
/// column (the ring between its rails), in mm. `None` for another object.
fn rings_of(kind: &ObjectKind) -> Option<Vec<Vec<Point>>> {
    let paths: Vec<Path> = match kind {
        ObjectKind::Satin { geometry, .. } => {
            let points =
                |p: &Path| -> Vec<Point> { p.flatten(FLATTEN_TOL_MM).into_iter().flat_map(|l| l.points).collect() };
            let mut ring = points(&geometry.rail_a);
            ring.extend(points(&geometry.rail_b).into_iter().rev());
            return (ring.len() >= 3).then(|| vec![ring]);
        }
        ObjectKind::Fill { outer, holes, .. } => std::iter::once(outer)
            .chain(holes)
            .flat_map(Path::subpaths)
            .map(Path::closed)
            .collect(),
        ObjectKind::Vector { path, .. } => path.subpaths().into_iter().map(Path::closed).collect(),
        _ => return None,
    };
    let rings: Vec<Vec<Point>> = paths
        .iter()
        .flat_map(|p| p.flatten(FLATTEN_TOL_MM))
        .map(|l| l.points)
        .filter(|r| r.len() >= 3)
        .collect();
    (!rings.is_empty()).then_some(rings)
}

/// The thread of the lettering made from `o`.
fn color_of(o: &DesignObject) -> Color {
    match &o.kind {
        ObjectKind::Vector { style, .. } => emb_model::ConvertTo::Fill.color(style).map_or(Color::None, Color::Rgb),
        _ => Color::Thread(o.thread),
    }
}

/// The parts of the objects of `d` that `selected` takes, in sew order:
/// the fills, satin columns and vector shapes with an area (a shape with no
/// area stays as it is), in parts by thread (vectors by color), with their
/// shapes; the selected runs of a thread in the area of its satin columns
/// go with them. Empty if none of the objects is a shape.
pub fn parts(d: &Design, selected: impl Fn(ObjectId) -> bool) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    for o in d.objects() {
        if !selected(o.id) || !rings_of(&o.kind).is_some_and(|r| shape_letters::usable(&r)) {
            continue;
        }
        let color = color_of(o);
        match parts.iter_mut().find(|p| p.color == color) {
            Some(p) => p.objects.push(o.clone()),
            None => parts.push(Part {
                color,
                objects: vec![o.clone()],
                riders: Vec::new(),
                shapes: Vec::new(),
            }),
        }
    }
    for part in &mut parts {
        part.shapes = shapes_of(&part.objects);
        // The runs in the area of the columns of a part go with them.
        let Color::Thread(thread) = part.color else { continue };
        if !part.objects.iter().any(|o| matches!(o.kind, ObjectKind::Satin { .. })) {
            continue;
        }
        for o in d.objects() {
            if selected(o.id) && o.thread == thread && is_rider(&o.kind, &part.shapes) {
                part.riders.push(o.clone());
            }
        }
    }
    parts
}

/// The shapes of the letters of `objects`: the rings of each fill and
/// vector, and the area of all its satin columns as one (the columns of a
/// letter overlap at its joints), each region a shape.
fn shapes_of(objects: &[Arc<DesignObject>]) -> Vec<Vec<Vec<Point>>> {
    let mut shapes = Vec::new();
    let mut columns = Vec::new();
    for o in objects {
        let Some(mut rings) = rings_of(&o.kind) else { continue };
        if matches!(o.kind, ObjectKind::Satin { .. }) {
            // All the same way round, so the nonzero rule joins them.
            for r in &mut rings {
                if emb_geom::region::ring_signed_area(r) < 0.0 {
                    r.reverse();
                }
            }
            columns.extend(rings);
        } else {
            shapes.push(rings);
        }
    }
    shapes.extend(
        emb_geom::region::fill_nonzero(&columns)
            .into_iter()
            .map(|r| std::iter::once(r.outer).chain(r.holes).collect()),
    );
    shapes
}

/// `true` if `kind` is a run whose points are all in the `shapes` (each
/// its rings, even-odd) or within [`RIDER_MM`] of them.
fn is_rider(kind: &ObjectKind, shapes: &[Vec<Vec<Point>>]) -> bool {
    let ObjectKind::Running { path, .. } = kind else {
        return false;
    };
    let near = |q: Point| {
        shapes.iter().any(|rings| {
            emb_geom::region::rings_contain(rings, q)
                || rings
                    .iter()
                    .any(|r| (0..r.len()).any(|i| q.distance_to_segment(r[i], r[(i + 1) % r.len()]) < RIDER_MM))
        })
    };
    let points: Vec<Point> = path
        .flatten(FLATTEN_TOL_MM)
        .into_iter()
        .flat_map(|l| l.points)
        .collect();
    !points.is_empty() && points.into_iter().all(near)
}

/// The letters of the shapes of each part (the [`Part::shapes`]), of
/// `japanese` text or not (ADR 0218): `total` when they are found, `done`
/// for each letter that is made. `None` if `stop` is set before all are
/// made.
pub fn make(
    shapes: &[Vec<Vec<Vec<Point>>>],
    japanese: bool,
    total: &AtomicUsize,
    done: &AtomicUsize,
    stop: &AtomicBool,
) -> Made {
    let mut found: Vec<Vec<FoundGroup>> = shapes.iter().map(|s| shape_letters::find_letters(s)).collect();
    for g in found.iter_mut().flatten() {
        g.japanese = japanese;
    }
    let all: Vec<FoundGroup> = found.iter().flatten().cloned().collect();
    total.store(shape_letters::letters_to_make(&all).max(1), Ordering::Relaxed);
    let mut made = shape_letters::make_letters(&all, stop, done)?.into_iter();
    Some(
        found
            .iter()
            .map(|groups| groups.iter().zip(made.by_ref()).map(|(g, s)| (g.origin, s)).collect())
            .collect(),
    )
}

/// The lettering objects of each part of `made`, with the settings of the
/// fabric change `change` (new lettering suits the fabric of the design,
/// ADR 0163).
pub fn lettering(made: Vec<Vec<(Point, ShapeLetters)>>, change: &FabricChange) -> Vec<Vec<ObjectKind>> {
    made.into_iter()
        .map(|groups| {
            groups
                .into_iter()
                .map(|(origin, letters)| {
                    let mut l = Lettering::of_shapes(letters, origin);
                    change.satin(&mut l.satin);
                    change.fill(&mut l.fill);
                    crate::relayout_shapes(&mut l);
                    ObjectKind::Lettering(Box::new(l))
                })
                .collect()
        })
        .collect()
}

/// `true` if the objects of `parts` are in `d` as they were when the parts
/// were found.
pub fn same(d: &Design, parts: &[Part]) -> bool {
    parts
        .iter()
        .flat_map(|p| p.objects.iter().chain(&p.riders))
        .all(|o| d.objects().iter().any(|x| Arc::ptr_eq(x, o)))
}

/// Puts the lettering objects `kinds` of each part in the place of the
/// first object of the part, and takes away the other objects and the runs
/// of the part. A part with no lettering stays as it is. The lettering of
/// vectors gets the thread of their color. Returns the ids of the lettering
/// objects.
pub fn place(d: &mut Design, parts: &[Part], kinds: Vec<Vec<ObjectKind>>) -> Vec<ObjectId> {
    let mut new = Vec::new();
    for (part, kinds) in parts.iter().zip(kinds) {
        if kinds.is_empty() {
            continue;
        }
        let thread = match part.color {
            Color::Rgb(c) => Some(d.nearest_thread(c)),
            Color::Thread(_) | Color::None => None,
        };
        let first = part.objects[0].id;
        let gone: Vec<ObjectId> = part.objects[1..].iter().chain(&part.riders).map(|o| o.id).collect();
        // The functions at stitches of all go to the lettering (ADR 0280).
        if !gone.is_empty() {
            d.join_functions(first, &gone);
        }
        for id in &gone {
            d.remove_object(*id);
        }
        let ids = d.replace_with(first, kinds);
        for id in &ids {
            if let (Some(t), Some(o)) = (thread, d.object_mut(*id)) {
                o.thread = t;
            }
        }
        new.extend(ids);
    }
    new
}

/// The kept letters of lettering from shapes.
pub fn kept_shapes(kind: &ObjectKind) -> Option<&ShapeLetters> {
    match kind {
        ObjectKind::Lettering(l) => l.shapes.as_deref(),
        _ => None,
    }
}

/// The kept letters of each lettering from shapes of `objects` as found
/// groups (`shape_letters::found_again`), for `shape_letters::make_letters`:
/// of Japanese text as they were, or as `japanese` says (ADR 0218).
pub fn found_again(objects: &[Arc<DesignObject>], japanese: Option<bool>) -> Vec<FoundGroup> {
    objects
        .iter()
        .filter_map(|o| kept_shapes(&o.kind))
        .map(|k| {
            let mut g = shape_letters::found_again(k);
            g.japanese = japanese.unwrap_or(g.japanese);
            g
        })
        .collect()
}

/// The letters made again of lettering from shapes (Make Letters Again).
#[derive(Debug, Clone, Default)]
pub struct Again {
    /// Each lettering whose letters change, with its new letters.
    pub new: Vec<(ObjectId, ShapeLetters)>,
    /// The letters that change, and all the letters.
    pub changed: usize,
    pub letters: usize,
    /// The order in which the letters sew changes (ADR 0221): with no
    /// change of a letter, the lines can sew in a new order.
    pub order_changed: bool,
}

/// The changes of the letters `made` (from [`found_again`] of `objects`)
/// against the kept letters of `objects`.
pub fn again(objects: &[Arc<DesignObject>], made: Vec<ShapeLetters>) -> Again {
    let mut out = Again::default();
    let kept = objects.iter().filter_map(|o| Some((o.id, kept_shapes(&o.kind)?)));
    for ((id, old), m) in kept.zip(made) {
        out.letters += m.letters.len();
        out.changed += old.letters.iter().zip(&m.letters).filter(|(a, b)| a != b).count();
        out.order_changed |= old.sewing_order() != m.sewing_order();
        if *old != m {
            out.new.push((id, m));
        }
    }
    out
}

/// Gives each lettering of `new` its new letters, and lays it out again.
pub fn set_again(d: &mut Design, new: Vec<(ObjectId, ShapeLetters)>) {
    for (id, m) in new {
        if let Some(o) = d.object_mut(id)
            && let ObjectKind::Lettering(l) = &mut o.kind
        {
            l.shapes = Some(Box::new(m));
            crate::relayout_shapes(l);
        }
    }
}
