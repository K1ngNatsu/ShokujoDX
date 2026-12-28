//! Native project file format (`.embproj`). See ADR 0005.
//!
//! The file is pretty-printed JSON:
//!
//! ```json
//! { "format": "emb-project", "version": 1, "design": { ... } }
//! ```
//!
//! The loader rejects a file with a different `format` or a newer `version`.
//! It migrates older versions step by step before it reads the design.
//!
//! A design that the loader rejects is not written (`save`, ADR 0139), and
//! a document does not make a change that puts its design out of the range
//! of a project file (`out_of_range`).

use emb_geom::text;
use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::Value;

use crate::{Design, ModelError};

pub const FORMAT: &str = "emb-project";
/// The newest file version. A design has version 2 only when it needs it
/// ([`version_of`], ADR 0281): older programs open the other designs.
pub const VERSION: u64 = 2;
pub const FILE_EXTENSION: &str = "embproj";

/// The largest distance from the origin that a project file can have (1 km).
/// A larger coordinate comes from a damaged file: the stitches to go there
/// would fill all the memory.
pub const MAX_COORD_MM: f64 = 1_000_000.0;

/// `true` if a project file can keep the point `p`: its numbers are real
/// numbers, and it is not farther than `MAX_COORD_MM` from the origin.
pub fn in_range(p: emb_geom::Point) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.x.abs() <= MAX_COORD_MM && p.y.abs() <= MAX_COORD_MM
}

/// The first part of `design` that is out of the range of a project file
/// (`in_range`): the hoop center, an object, a line or a point of the design
/// or of an object (a start point, a guide, a rung), the product or a place
/// on it. `None` if all is in range. `before` is the design before a change:
/// an object that the change did not touch is not checked again, and the
/// kept originals (of cuts and appliqués) are checked only in a file.
pub fn out_of_range(design: &Design, before: Option<&Design>) -> Option<String> {
    if !in_range(design.hoop.center) {
        return Some(text::tr("the hoop center is out of range").into());
    }
    if design
        .trim_gap_mm
        .is_some_and(|g| !(0.0..=crate::quicker::MAX_TRIM_GAP_MM).contains(&g))
    {
        return Some(text::tr("the trim distance of the design is out of range").into());
    }
    if design
        .travel_stitch_mm
        .is_some_and(|l| !Design::TRAVEL_STITCHES_MM.contains(&l))
    {
        return Some(text::tr("the length of the travel stitches is out of range").into());
    }
    if design.frame_out.is_some_and(|p| !in_range(p)) {
        return Some(text::tr("the place where the frame goes out to is out of range").into());
    }
    if !lines_in_range(design) {
        return Some(text::tr("a line or a point of the design is out of range").into());
    }
    if let Some(why) = design.wrong_pictures() {
        return Some(why.into());
    }
    if before.is_none()
        && let Some(o) = kept_originals(design).find(|o| !points_in_range(o))
    {
        return Some(text::fill("object {} is out of range", &[&o.id.0]));
    }
    let old = before.map(Design::objects).unwrap_or_default();
    for (i, o) in design.objects().iter().enumerate() {
        if old.get(i).is_some_and(|b| std::sync::Arc::ptr_eq(b, o)) {
            continue;
        }
        if !points_in_range(o) {
            return Some(text::fill("object {} is out of range", &[&o.id.0]));
        }
        // The shapes of lettering from shapes (ADR 0182): the layout makes
        // the letters from them, at the height of the lettering.
        if let crate::ObjectKind::Lettering(l) = &o.kind
            && let Some(s) = &l.shapes
            && !(s.height_mm > 0.0
                && s.height_mm <= MAX_COORD_MM
                && (0.0..=MAX_COORD_MM).contains(&s.stroke_mm)
                && s.points().all(in_range))
        {
            return Some(text::fill("the shapes of lettering {} are out of range", &[&o.id.0]));
        }
    }
    design.product.as_ref().and_then(product_out_of_range)
}

/// The objects that the records of the design keep to put back.
pub(crate) fn kept_originals(d: &Design) -> impl Iterator<Item = &crate::DesignObject> {
    let origins = d.applique_origins.iter();
    let cuts = (d.border_traces.iter())
        .chain(origins.clone().flat_map(|o| o.traces.iter()))
        .flat_map(|t| t.cuts.iter())
        .chain(d.shape_links.iter().flat_map(|l| l.cuts.iter()));
    cuts.map(|c| &c.original)
        .chain(origins.flat_map(|o| o.originals.iter()))
        .map(|o| o.as_ref())
}

/// `true` if the lines and points of the design that are not in an object
/// are in range: the start and the end, the guides, the construction marks,
/// the backdrop, the hoopings, the steps of the repeats, the monograms.
fn lines_in_range(d: &Design) -> bool {
    use crate::{Anchor, MarkShape};
    let size = |v: f64| v.is_finite() && v.abs() <= MAX_COORD_MM;
    let anchor = |a: &Option<Anchor>| match a {
        Some(Anchor::Point { point }) => in_range(*point),
        Some(Anchor::DesignBox { x, y }) => size(*x) && size(*y),
        _ => true,
    };
    size(d.hoop.angle_deg)
        && anchor(&d.start_end.start)
        && anchor(&d.start_end.end)
        && d.guides.iter().all(|g| size(g.pos))
        && d.ruler_zero.is_none_or(in_range)
        && d.marks.iter().all(|m| match m.shape {
            MarkShape::Line { through, angle_deg } => in_range(through) && size(angle_deg),
            MarkShape::Point { at } => in_range(at),
        })
        && d.backdrop
            .iter()
            .chain(&d.pictures)
            .all(|b| in_range(b.origin) && size(b.width_mm))
        && d.hooping.as_ref().is_none_or(|h| {
            h.hoopings.iter().all(|x| in_range(x.center))
                && h.splits.iter().flatten().all(|p| in_range(*p))
                && size(h.overlap_mm)
                && size(h.join_mm)
                && size(h.margin_mm)
        })
        && d.repeat
            .as_ref()
            .is_none_or(|r| in_range(r.step_x) && in_range(r.step_y))
        && d.monograms.iter().all(|m| in_range(m.center) && m.spec.is_right())
}

/// `true` if the place of a function at a stitch can be a place of a design.
pub fn place_is_right(p: &crate::StitchPlace) -> bool {
    in_range(p.at) && p.along.is_finite() && p.along.abs() <= MAX_COORD_MM
}

/// Carving stamps in range.
fn stamps_are_right(stamps: &[crate::StampPlacement]) -> bool {
    stamps
        .iter()
        .all(|s| in_range(s.center) && s.size_mm.is_finite() && s.size_mm.abs() <= MAX_COORD_MM)
}

/// The tile of a pattern from artwork, and the second motif and the warp of
/// a motif fill, have numbers in their limits.
fn split_is_right(p: &crate::FillPattern) -> bool {
    match p {
        crate::FillPattern::ProgramSplit { pattern, .. } | crate::FillPattern::FlexiSplit { pattern, .. } => {
            !pattern.has_plain_fill() || pattern.is_sound()
        }
        crate::FillPattern::Motif { more, .. } => {
            more.second.as_ref().is_none_or(crate::Motif::is_sound)
                && more.warp.is_none_or(|w| w.percent.abs() <= MAX_COORD_MM)
        }
        _ => true,
    }
}

/// `true` if each point of the object is in range: its paths, its start and
/// end, and the points of its settings (rungs, the lines of a pattern, the
/// changes of a letter).
fn points_in_range(o: &crate::DesignObject) -> bool {
    use crate::ObjectKind;
    let size = |v: f64| v.is_finite() && v.abs() <= MAX_COORD_MM;
    if ![o.start, o.end].into_iter().flatten().all(in_range)
        || !o.stitch_functions.iter().all(|f| place_is_right(&f.place))
        || !o.kind.paths().flat_map(emb_geom::Path::points).all(in_range)
    {
        return false;
    }
    match &o.kind {
        ObjectKind::Satin { geometry, params } => {
            geometry.rungs.iter().all(|r| in_range(r.0) && in_range(r.1))
                && stamps_are_right(&params.stamps)
                && (params.split_pattern.as_ref()).is_none_or(|p| !p.has_plain_fill() || p.is_sound())
        }
        ObjectKind::Fill { params, .. } => {
            let pattern = match &params.pattern {
                crate::FillPattern::Radial { center } | crate::FillPattern::Circular { center } => {
                    center.is_none_or(in_range)
                }
                crate::FillPattern::Guided { guides } => guides.iter().flatten().all(|p| in_range(*p)),
                crate::FillPattern::Gradient { line, .. } => line.is_none_or(|(a, b)| in_range(a) && in_range(b)),
                crate::FillPattern::Florentine { guide } => guide.iter().all(|p| in_range(*p)),
                crate::FillPattern::UserSplit { lines } => lines.iter().flatten().all(|p| in_range(*p)),
                _ => true,
            };
            pattern
                && split_is_right(&params.pattern)
                && params.layout.center.is_none_or(in_range)
                && (params.whole.as_deref()).is_none_or(|(outer, holes)| {
                    let mut paths = std::iter::once(outer).chain(holes);
                    paths.all(|p| p.points().all(in_range))
                })
                && size(params.layout.hole_mm)
                && size(params.layout.size_percent)
                && size(params.layout.turn_deg)
                && stamps_are_right(&params.stamps)
                && params
                    .direction
                    .as_ref()
                    .is_none_or(|l| l.points.iter().all(|p| in_range(*p)))
        }
        ObjectKind::Running { params, .. } => {
            (params.border.as_ref()).is_none_or(|b| stamps_are_right(&b.column.stamps))
                && (params.ripple.as_ref())
                    .is_none_or(|r| r.target.is_none_or(in_range) && r.guide.iter().all(|p| in_range(*p)))
        }
        ObjectKind::Lettering(l) => {
            l.edits.iter().all(|e| {
                in_range(e.offset)
                    && size(e.kern_mm)
                    && size(e.scale)
                    && e.shape.as_ref().is_none_or(|s| size(s.height_mm))
            }) && size(l.height_mm)
                && size(l.letter_spacing_mm)
                && l.spacing_table.iter().all(|s| size(s.spacing_mm))
                && size(l.slant_deg)
                && l.flourish.is_none_or(|f| size(f.size_percent))
                && l.fit.is_none_or(|f| size(f.length_mm))
                && l.lines
                    .iter()
                    .all(|x| size(x.height_mm) && size(x.width_percent) && size(x.spacing_mm))
                && size(l.width_percent)
                && match &l.baseline {
                    crate::Baseline::Straight => true,
                    crate::Baseline::Arc { radius_mm, .. } | crate::Baseline::Circle { radius_mm, .. } => {
                        size(*radius_mm)
                    }
                    crate::Baseline::Path { path } => path.points().all(in_range),
                    crate::Baseline::Oval {
                        rx_mm, ry_mm, tilt_deg, ..
                    } => size(*rx_mm) && size(*ry_mm) && size(*tilt_deg),
                    crate::Baseline::Badge {
                        rx_mm,
                        ry_mm,
                        middle_percent,
                    } => size(*rx_mm) && size(*ry_mm) && size(*middle_percent),
                }
        }
        ObjectKind::Sketch(s) => s.sketch().points.iter().all(|p| in_range(p.pos)),
        ObjectKind::Applique { pieces, .. } => pieces
            .iter()
            .filter_map(|p| p.picture)
            .all(|f| in_range(f.offset) && size(f.angle_deg)),
        ObjectKind::Vector { style, .. } => (style.gradient.as_ref())
            .is_none_or(|g| g.stops.len() <= crate::gradient::MAX_STOPS && g.points().into_iter().all(in_range)),
        ObjectKind::CrossStitch(_) => o.control_bbox().is_none_or(|b| in_range(b.min) && in_range(b.max)),
        ObjectKind::Bling(b) => {
            let points = match &b.layout {
                crate::BlingLayout::Stones { points } => points.as_slice(),
                _ => &[],
            };
            let text = match &b.layout {
                crate::BlingLayout::Text(t) => {
                    in_range(t.at)
                        && [t.width_percent, t.slant_deg, t.space, t.angle_deg]
                            .into_iter()
                            .all(size)
                }
                _ => true,
            };
            text && points.iter().all(|p| in_range(*p))
                && size(b.gap_mm)
                && size(b.turn_deg)
                && in_range(b.rows_at)
                && size(b.rings_turn.deg)
                && (b.edits.iter()).all(|e| in_range(e.at) && in_range(e.by) && size(e.turn_deg))
        }
        _ => true,
    }
}

/// `true` if each point of `kind` is in range (an object that is not in the
/// design itself: a part of an ornament).
pub fn kind_in_range(kind: &crate::ObjectKind) -> bool {
    let mut d = Design::new("");
    let t = d.add_thread("", crate::Rgb(0, 0, 0));
    let id = d.add_object(t, kind.clone());
    d.object(id).is_some_and(points_in_range)
}

/// The first place of a product view that is out of range, or a photo that
/// is too large (a product template with such a photo made a design that
/// could not be saved).
fn product_out_of_range(v: &crate::ProductView) -> Option<String> {
    if let Some(p) = &v.picture {
        if !(p.width_mm.is_finite()
            && p.width_mm >= 1.0
            && p.width_mm <= MAX_PRODUCT_MM
            && p.height_mm() <= MAX_PRODUCT_MM)
        {
            return Some(text::tr("the photo of the product has no real width").into());
        }
        if let Some(m) = &p.mask
            && (!(1..=crate::PhotoMask::MAX_SIDE).contains(&m.width)
                || !(1..=crate::PhotoMask::MAX_SIDE).contains(&m.height))
        {
            return Some(text::tr("the mask of the photo is too large").into());
        }
    }
    if let Some(s) = &v.size
        && !(crate::garment_size::WIDTH_MM.contains(&s.width_mm)
            && crate::garment_size::LENGTH_MM.contains(&s.length_mm))
    {
        return Some(text::tr("the size of the product is out of range").into());
    }
    if !in_range(v.origin) {
        return Some(text::tr("the product is out of range").into());
    }
    if let Some(p) = &v.picture
        && p.placements.iter().any(|q| !in_range(q.at))
    {
        return Some(text::tr("a place on the photo is out of range").into());
    }
    v.extras
        .iter()
        .find(|e| !in_range(e.at))
        .map(|e| text::fill("the design {} on the product is out of range", &[&e.name]))
}

#[derive(Serialize)]
struct ProjectOut<'a> {
    format: &'static str,
    version: u64,
    design: &'a Design,
}

/// The file version that `design` needs. An older program leaves out what
/// it does not know, with no message. A design has version 2, which such a
/// program refuses, when it has a setting that version 0.9.0 cannot read or
/// would sew in another way with no word (ADR 0281): one of an object
/// or of the design (`new_settings`). Pictures do not change what sews.
pub fn version_of(design: &Design) -> u64 {
    let needs = crate::new_settings::in_object;
    let new = crate::new_settings::in_design(design)
        || design.objects().iter().any(|o| needs(o))
        || kept_originals(design).any(needs)
        || (design.product.iter().flat_map(|p| &p.extras)).any(|e| version_of(&e.design) > 1);
    if new { 2 } else { 1 }
}

/// Writes a design as a project file string.
pub fn to_string(design: &Design) -> String {
    let out = ProjectOut {
        format: FORMAT,
        version: version_of(design),
        design,
    };
    let mut s = serde_json::to_string_pretty(&out).expect("a design always serializes");
    s.push('\n');
    s
}

/// Reads a design from a project file string.
pub fn from_str(s: &str) -> Result<Design, ModelError> {
    let mut root: Value = serde_json::from_str(s)?;
    let format = root.get("format").and_then(Value::as_str);
    if format != Some(FORMAT) {
        return Err(ModelError::UnsupportedProject(format!(
            "expected format {FORMAT:?}, found {format:?}"
        )));
    }
    let version = root
        .get("version")
        .and_then(Value::as_u64)
        .ok_or_else(|| ModelError::UnsupportedProject(text::tr("version is missing").into()))?;
    if version > VERSION {
        return Err(ModelError::UnsupportedProject(text::fill(
            "file version {} is newer than this program (version {}). Update the program",
            &[&version, &VERSION],
        )));
    }
    if version == 0 {
        return Err(ModelError::UnsupportedProject(
            text::tr("version 0 is not valid").into(),
        ));
    }
    migrate(&mut root, version)?;
    let design_value = root
        .get_mut("design")
        .map(Value::take)
        .ok_or_else(|| ModelError::UnsupportedProject(text::tr("design is missing").into()))?;
    let mut design: Design = serde_json::from_value(design_value)?;
    validate(&design)?;
    design.settle_inserted();
    design.settle_blends();
    Ok(design)
}

/// The project file string of a design that the program can read again.
/// A design that the loader rejects (an object out of range, a number that
/// is not a real number) gives `ModelError::CannotKeep` (ADR 0139).
pub fn checked_string(design: &Design) -> Result<String, ModelError> {
    let s = to_string(design);
    match from_str(&s) {
        Ok(_) => Ok(s),
        Err(ModelError::Invalid { message, .. }) => Err(ModelError::CannotKeep(message)),
        // The file has `null` where a number that is not a real number was.
        Err(ModelError::Json(e)) if e.to_string().contains("null") => Err(ModelError::CannotKeep(
            text::tr("a number of the design is not a real number").into(),
        )),
        Err(e) => Err(ModelError::CannotKeep(e.to_string())),
    }
}

/// Writes a project file. A design that the program cannot open again is
/// not written (`checked_string`), and a write that fails leaves the file
/// that is there (`emb_geom::file::write`).
pub fn save(design: &Design, path: &std::path::Path) -> Result<(), ModelError> {
    emb_geom::file::write(path, checked_string(design)?).map_err(|source| ModelError::Io {
        path: path.display().to_string(),
        source,
    })
}

pub fn load(path: &std::path::Path) -> Result<Design, ModelError> {
    let s = emb_geom::fs::read_to_string(path).map_err(|source| ModelError::Io {
        path: path.display().to_string(),
        source,
    })?;
    from_str(&s)
}

/// Changes the JSON from `version` to the current version, one step at a time.
/// Add one step for each new version.
fn migrate(_root: &mut Value, version: u64) -> Result<(), ModelError> {
    match version {
        // Version 2 only has more fields.
        1..=VERSION => Ok(()),
        v => Err(ModelError::UnsupportedProject(text::fill(
            "no migration from version {}",
            &[&v],
        ))),
    }
}

/// Checks references in a design that serde cannot check.
fn validate(design: &Design) -> Result<(), ModelError> {
    let invalid = |message| ModelError::Invalid {
        what: text::tr("project file"),
        message,
    };
    let mut picture_ids = BTreeSet::new();
    if let Some(p) = design.fabric_pictures.iter().find(|p| !picture_ids.insert(p.id)) {
        return Err(invalid(text::fill(
            "the picture number {} is used more than once",
            &[&p.id],
        )));
    }
    let mut thread_ids = BTreeSet::new();
    for t in &design.threads {
        if !thread_ids.insert(t.id) {
            return Err(invalid(text::fill("thread id {} is used more than once", &[&t.id.0])));
        }
        if !crate::thread::WEIGHTS.contains(&t.weight) {
            return Err(invalid(text::fill(
                "thread {}: the weight {} is not from {} to {}",
                &[
                    &t.id.0,
                    &t.weight,
                    crate::thread::WEIGHTS.start(),
                    crate::thread::WEIGHTS.end(),
                ],
            )));
        }
    }
    let mut object_ids = BTreeSet::new();
    for o in design.objects() {
        if !object_ids.insert(o.id) {
            return Err(invalid(text::fill("object id {} is used more than once", &[&o.id.0])));
        }
        if let Some(t) = o.threads().into_iter().find(|t| !thread_ids.contains(t)) {
            return Err(invalid(text::fill(
                "object {} uses thread {}, which is not in the palette",
                &[&o.id.0, &t.0],
            )));
        }
    }
    if let Some(why) = out_of_range(design, None) {
        return Err(invalid(why));
    }
    if let Some(v) = &design.product {
        validate_product(v).map_err(invalid)?;
    }
    if !design.colorways.is_empty() && design.colorway >= design.colorways.len() {
        return Err(invalid(text::fill(
            "colorway {} does not exist (the design has {})",
            &[&design.colorway, &design.colorways.len()],
        )));
    }
    Ok(())
}

/// Checks the product of a design (P16): the places in range, a photo of
/// a real width with a mask of at most `PhotoMask::MAX_SIDE` cells on a
/// side, and each other design.
fn validate_product(v: &crate::ProductView) -> Result<(), String> {
    let size = |s: (f64, f64)| {
        s.0.is_finite() && s.1.is_finite() && s.0 >= 0.0 && s.1 >= 0.0 && s.0.max(s.1) <= MAX_PRODUCT_MM
    };
    if let Some(why) = product_out_of_range(v) {
        return Err(why);
    }
    if let Some(p) = &v.picture
        && p.placements.iter().any(|q| !size(q.max))
    {
        return Err(text::tr("a place on the photo is out of range").into());
    }
    for e in &v.extras {
        validate(&e.design).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The largest product or photo of a product (mm).
const MAX_PRODUCT_MM: f64 = 10_000.0;

#[cfg(test)]
mod tests {
    use emb_geom::{Path, Point};

    use super::*;
    use crate::{
        FillParams, HoopSelection, ObjectKind, Rgb, Rotation, SatinGeometry, SatinParams, Underlay, UnderlayLayer,
    };

    fn sample() -> Design {
        let mut d = Design::new("Patch");
        let red = d.add_thread("Red", Rgb(200, 20, 30));
        let white = d.add_thread("White", Rgb(255, 255, 255));
        d.hoop.selection = HoopSelection::Preset {
            id: "topaz20_crown".into(),
        };
        d.machine = Some("husqvarna_topaz20".into());
        d.rotation = Rotation::Deg90;
        d.add_object(
            red,
            ObjectKind::Fill {
                outer: Path::ellipse(Point::ZERO, 25.0, 25.0),
                holes: vec![Path::ellipse(Point::ZERO, 5.0, 5.0)],
                params: FillParams {
                    angle_deg: 30.0,
                    underlay: Underlay::Custom(vec![UnderlayLayer::Tatami {
                        inset_mm: 1.0,
                        spacing_mm: 2.0,
                        angle_deg: 120.0,
                        stitch_mm: 0.0,
                    }]),
                    ..FillParams::default()
                },
            },
        );
        let id = d.add_object(
            white,
            ObjectKind::Satin {
                geometry: SatinGeometry {
                    rail_a: Path::ellipse(Point::ZERO, 27.0, 27.0),
                    rail_b: Path::ellipse(Point::ZERO, 24.0, 24.0),
                    rungs: vec![(Point::new(27.0, 0.0), Point::new(24.0, 0.0))],
                },
                params: SatinParams::default(),
            },
        );
        d.object_mut(id).unwrap().start = Some(Point::new(27.0, 0.0));
        d
    }

    /// The P7 settings: hoop angle and placement, auto start and end,
    /// hoopings, product (with a picture) and repeats.
    #[test]
    fn round_trip_keeps_the_hooping_product_and_repeats() {
        let mut d = sample();
        d.hoop.angle_deg = 15.0;
        d.hoop.auto_center = true;
        d.start_end = crate::StartEnd {
            start: Some(crate::Anchor::DesignBox { x: 0.0, y: 0.5 }),
            end: Some(crate::Anchor::Point {
                point: Point::new(3.0, 4.0),
            }),
        };
        let crown = crate::HoopCatalog::builtin().get("topaz20_crown").unwrap().clone();
        d.hooping = crate::HoopingLayout::auto(&d, &crown, 20.0, 5.0);
        d.hooping
            .as_mut()
            .unwrap()
            .splits
            .push(vec![Point::new(0.0, -10.0), Point::new(1.0, 10.0)]);
        let mut v = crate::ProductView::new(crate::ProductKind::Polo, Rgb(10, 20, 30));
        v.picture = Some(crate::ProductPicture {
            name: "shirt.png".into(),
            data: std::sync::Arc::new(vec![1, 2, 3, 250]),
            pixels: (2, 1),
            width_mm: 500.0,
            mask: None,
            placements: Vec::new(),
        });
        d.product = Some(v);
        d.repeat = Some(crate::RepeatSpec::side_by_side(&d, 2.0));
        let back = from_str(&to_string(&d)).unwrap();
        assert!(back.same_content(&d));
        assert_eq!(
            back.product.as_ref().unwrap().picture.as_ref().unwrap().data.as_slice(),
            &[1, 2, 3, 250]
        );
        // A file of P6 (no P7 fields) reads with the defaults.
        let old = from_str(&to_string(&sample())).unwrap();
        assert!(old.hooping.is_none() && old.product.is_none() && old.repeat.is_none());
        assert_eq!(old.hoop.angle_deg, 0.0);
    }

    #[test]
    fn round_trip_keeps_content() {
        let d = sample();
        let s = to_string(&d);
        let back = from_str(&s).unwrap();
        assert!(back.same_content(&d));
        // Revisions are fresh after a load.
        assert_ne!(back.objects()[0].revision, d.objects()[0].revision);
        // Writing again gives the same text.
        assert_eq!(to_string(&back), s);
    }

    #[test]
    fn colorways_and_background_round_trip() {
        let mut d = sample();
        d.background = Some(Rgb(250, 240, 220));
        d.add_colorway("Night");
        d.threads[0].color = Rgb(1, 2, 3);
        d.background = Some(Rgb(0, 0, 0));
        let back = from_str(&to_string(&d)).unwrap();
        assert!(back.same_content(&d));
        let mut back = back;
        back.switch_colorway(0);
        assert_eq!(back.background, Some(Rgb(250, 240, 220)));

        d.colorway = 7;
        assert!(from_str(&to_string(&d)).is_err());
    }

    #[test]
    fn machine_functions_round_trip() {
        let mut d = sample();
        let id = d.objects()[0].id;
        let f = &mut d.object_mut(id).unwrap().functions;
        f.stop = true;
        f.tie_in = false;
        f.trim = crate::TrimMode::Never;
        let s = to_string(&d);
        assert!(s.contains("\"trim\": \"never\""), "{s}");
        let back = from_str(&s).unwrap();
        assert!(back.same_content(&d));
        // Default functions are not written.
        assert_eq!(s.matches("\"functions\"").count(), 1);
    }

    #[test]
    fn monogram_team_name_and_blend_records_round_trip() {
        let mut d = sample();
        d.monograms.push(crate::MonogramRecord {
            group: 1,
            initials: "ABC".into(),
            spec: crate::MonogramSpec::new(crate::FontRef::default()),
            center: Point::new(1.0, 2.0),
        });
        let mut names = crate::TeamNames::default();
        names.import_text("Ann\t7\nBea\t9", false);
        d.team_names = Some(names);
        d.blends.push(crate::BlendRecord { group: 2 });
        let back = from_str(&to_string(&d)).unwrap();
        assert!(back.same_content(&d));
        // The comparison sees a change in each record.
        let mut other = back.clone();
        other.monograms[0].initials = "ABD".into();
        assert!(!other.same_content(&d));
        let mut other = back.clone();
        other.team_names = None;
        assert!(!other.same_content(&d));
        let mut other = back;
        other.blends[0].group = 3;
        assert!(!other.same_content(&d));
    }

    #[test]
    fn stitch_objects_round_trip() {
        let mut d = Design::new("s");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        d.add_object(
            t,
            ObjectKind::Stitches {
                path: Path::new()
                    .move_to(Point::new(0.0, 0.0))
                    .line_to(Point::new(1.0, 0.0))
                    .move_to(Point::new(5.0, 0.0))
                    .line_to(Point::new(5.0, 0.0)),
                trims: vec![1],
            },
        );
        let s = to_string(&d);
        assert!(s.contains("\"type\": \"stitches\""), "{s}");
        assert!(from_str(&s).unwrap().same_content(&d));
    }

    #[test]
    fn a_product_with_wrong_values_is_refused() {
        // From the probe of the P16 audit: each of these made a picture of
        // gigabytes or a mask of a billion cells.
        let photo = |d: &mut Design, f: &dyn Fn(&mut crate::ProductPicture)| {
            let mut v = crate::ProductView::new(crate::ProductKind::TShirt, Rgb(250, 250, 250));
            let mut p = crate::ProductPicture {
                name: "shirt.png".into(),
                data: std::sync::Arc::new(vec![1, 2, 3]),
                pixels: (400, 300),
                width_mm: 500.0,
                mask: Some(crate::PhotoMask::from_cells(4, 3, &[true; 12])),
                placements: Vec::new(),
            };
            f(&mut p);
            v.picture = Some(p);
            d.product = Some(v);
        };
        let mut d = Design::new("p");
        photo(&mut d, &|_| {});
        assert!(from_str(&to_string(&d)).is_ok());
        for bad in [
            &(|p: &mut crate::ProductPicture| p.width_mm = 1e9) as &dyn Fn(&mut crate::ProductPicture),
            &|p| p.width_mm = 0.0,
            &|p| p.mask = Some(crate::PhotoMask::from_cells(100_000, 1, &[])),
            &|p| {
                p.placements.push(crate::PhotoPlacement {
                    name: "x".into(),
                    at: Point::new(0.0, 0.0),
                    max: (-1.0, 5.0),
                })
            },
        ] {
            photo(&mut d, bad);
            assert!(from_str(&to_string(&d)).is_err());
        }
        let mut v = crate::ProductView::new(crate::ProductKind::TShirt, Rgb(250, 250, 250));
        v.origin = Point::new(f64::NAN, 0.0);
        d.product = Some(v);
        assert!(from_str(&to_string(&d).replace("NaN", "1e300")).is_err());
    }

    #[test]
    fn floats_round_trip_exactly() {
        let mut d = Design::new("f");
        let t = d.add_thread("t", Rgb(0, 0, 0));
        let p = Point::new(0.1 + 0.2, 1.0 / 3.0);
        d.add_object(
            t,
            ObjectKind::Running {
                path: Path::new().move_to(p).line_to(Point::new(-1e-9, 123456.789)),
                params: Default::default(),
            },
        );
        let back = from_str(&to_string(&d)).unwrap();
        assert!(back.same_content(&d));
    }

    #[test]
    fn rejects_wrong_format_and_newer_version() {
        let s = to_string(&sample());
        assert!(matches!(
            from_str(&s.replace("emb-project", "other")),
            Err(ModelError::UnsupportedProject(_))
        ));
        assert!(matches!(
            from_str(&s.replace("\"version\": 1", "\"version\": 99")),
            Err(ModelError::UnsupportedProject(_))
        ));
    }

    #[test]
    fn rejects_missing_thread() {
        let mut d = sample();
        d.threads.pop();
        assert!(matches!(from_str(&to_string(&d)), Err(ModelError::Invalid { .. })));
    }

    /// P25 Milestone 6: the length of the travel stitches of a file.
    #[test]
    fn the_travel_stitches_are_in_range() {
        let mut d = Design::new("t");
        for (v, ok) in [
            (None, true),
            (Some(3.0), true),
            (Some(0.0), false),
            (Some(f64::NAN), false),
        ] {
            d.travel_stitch_mm = v;
            assert_eq!(out_of_range(&d, None).is_none(), ok, "{v:?}");
        }
    }

    #[test]
    fn the_place_of_the_frame_is_in_range() {
        let mut d = sample();
        for (p, ok) in [(Point::new(3.0, -90.0), true), (Point::new(2e6, 0.0), false)] {
            d.frame_out = Some(p);
            assert_eq!(from_str(&to_string(&d)).is_ok(), ok, "{p:?}");
        }
        d.frame_out = Some(Point::new(f64::NAN, 0.0));
        assert!(out_of_range(&d, None).is_some());
    }

    #[test]
    fn rejects_coordinates_out_of_range() {
        let mut d = sample();
        d.hoop.center = Point::new(1e9, 0.0);
        assert!(
            matches!(from_str(&to_string(&d)), Err(ModelError::Invalid { .. })),
            "the hoop"
        );
        let mut d = sample();
        let id = d.objects()[0].id;
        d.transform_objects(&[id], &emb_geom::Transform::translate(0.0, 2.0 * MAX_COORD_MM));
        assert!(
            matches!(from_str(&to_string(&d)), Err(ModelError::Invalid { .. })),
            "an object"
        );
        assert!(from_str(&to_string(&sample())).is_ok());
    }

    #[test]
    fn a_design_that_cannot_be_read_again_is_not_written() {
        let dir = std::env::temp_dir().join(format!("emb-project-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("patch.embproj");
        save(&sample(), &path).unwrap();
        let good = std::fs::read(&path).unwrap();
        // An object 2 km away: the loader rejects it, so `save` does too,
        // and the file of before stays.
        let mut far = sample();
        let id = far.objects()[0].id;
        far.transform_objects(&[id], &emb_geom::Transform::translate(2.0 * MAX_COORD_MM, 0.0));
        let e = save(&far, &path).unwrap_err();
        assert!(matches!(e, ModelError::CannotKeep(_)), "{e}");
        assert!(e.to_string().contains("out of range"), "{e}");
        assert_eq!(std::fs::read(&path).unwrap(), good);
        // A number that is not a real number.
        let mut nan = sample();
        nan.transform_objects(&[id], &emb_geom::Transform::translate(f64::NAN, 0.0));
        let e = save(&nan, &path).unwrap_err();
        assert!(matches!(e, ModelError::CannotKeep(_)), "{e}");
        assert_eq!(std::fs::read(&path).unwrap(), good);
        assert!(checked_string(&sample()).is_ok());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn out_of_range_skips_the_objects_that_did_not_change() {
        let d = sample();
        assert_eq!(out_of_range(&d, None), None);
        let mut far = d.clone();
        let id = far.objects()[1].id;
        far.transform_objects(&[id], &emb_geom::Transform::translate(0.0, -3.0 * MAX_COORD_MM));
        assert!(out_of_range(&far, None).is_some());
        assert!(out_of_range(&far, Some(&d)).is_some(), "the object changed");
        // Compared with itself, no object changed, so none is checked.
        assert_eq!(out_of_range(&far, Some(&far.clone())), None);
        let mut hoop = d.clone();
        hoop.hoop.center = Point::new(f64::INFINITY, 0.0);
        assert!(out_of_range(&hoop, Some(&d)).is_some());
    }

    /// The points in the settings of a fill or a line are in range too: the
    /// middle, the guides, the line of a gradient, the ripple (ADR 0251).
    #[test]
    fn the_points_of_fills_and_ripples_are_in_range() {
        use crate::FillPattern as P;
        let near = Point::new(3.0, 4.0);
        let far = Point::new(3.0 * MAX_COORD_MM, 4.0);
        let fill = |pattern: P| {
            let mut d = Design::new("Range");
            let t = d.add_thread("Red", Rgb(200, 20, 30));
            let params = FillParams {
                pattern,
                ..FillParams::default()
            };
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: Path::ellipse(Point::ZERO, 25.0, 25.0),
                    holes: vec![],
                    params,
                },
            );
            out_of_range(&d, None).is_none()
        };
        let line = |ripple: crate::Ripple| {
            let mut d = Design::new("Range");
            let t = d.add_thread("Red", Rgb(200, 20, 30));
            let params = crate::RunningParams {
                ripple: Some(ripple),
                ..Default::default()
            };
            d.add_object(
                t,
                ObjectKind::Running {
                    path: Path::ellipse(Point::ZERO, 9.0, 9.0),
                    params,
                },
            );
            out_of_range(&d, None).is_none()
        };
        for (p, good) in [(near, true), (far, false)] {
            assert_eq!(fill(P::Circular { center: Some(p) }), good);
            assert_eq!(fill(P::Radial { center: Some(p) }), good);
            let guides = vec![vec![Point::ZERO, p]];
            assert_eq!(fill(P::Guided { guides }), good);
            let target = crate::Ripple {
                target: Some(p),
                ..Default::default()
            };
            assert_eq!(line(target), good);
            let guide = crate::Ripple {
                guide: vec![Point::ZERO, p],
                ..Default::default()
            };
            assert_eq!(line(guide), good);
        }
    }

    /// The kept shapes of lettering from shapes are in range (ADR 0182).
    #[test]
    fn the_shapes_of_lettering_are_in_range() {
        use crate::{FontRef, Lettering, ShapeLetter, ShapeLetters, ThreadId};
        let shapes = |at: Point, height_mm: f64| ShapeLetters {
            height_mm,
            stroke_mm: 2.0,
            japanese: false,
            letters: vec![ShapeLetter {
                at,
                outline: vec![vec![Point::ZERO, Point::new(5.0, 0.0), Point::new(5.0, -10.0)]],
                baseline: 0.0,
                columns: Vec::new(),
                routed: false,
                columns_cover: false,
            }],
            sew_order: Vec::new(),
        };
        let with = |s: ShapeLetters| {
            let mut d = Design::new("t");
            let mut l = Lettering::new("", FontRef::new("", ""), 10.0, Point::ZERO);
            l.shapes = Some(Box::new(s));
            d.add_object(ThreadId(0), crate::ObjectKind::Lettering(Box::new(l)));
            d
        };
        assert_eq!(out_of_range(&with(shapes(Point::new(3.0, 4.0), 10.0)), None), None);
        assert!(out_of_range(&with(shapes(Point::new(3.0 * MAX_COORD_MM, 4.0), 10.0)), None).is_some());
        assert!(out_of_range(&with(shapes(Point::ZERO, 0.0)), None).is_some());
        assert!(out_of_range(&with(shapes(Point::ZERO, f64::NAN)), None).is_some());
    }

    #[test]
    fn a_wrong_place_of_a_function_is_out_of_range() {
        let with = |at: Point, along: f64| {
            let mut d = Design::new("t");
            let t = d.add_thread("Red", crate::Rgb(200, 0, 0));
            let path = emb_geom::Path::new()
                .move_to(Point::ZERO)
                .line_to(Point::new(10.0, 0.0));
            let params = crate::RunningParams::default();
            let id = d.add_object(t, crate::ObjectKind::Running { path, params });
            let mut place = crate::StitchPlace::at(at);
            place.along = along;
            let f = crate::StitchFunction::new(place, crate::FunctionKind::Trim);
            d.object_mut(id).unwrap().stitch_functions = vec![f];
            d
        };
        let good = with(Point::new(5.0, 0.0), 0.5);
        assert!(out_of_range(&good, None).is_none());
        assert!(from_str(&to_string(&good)).is_ok());
        for (at, along) in [
            (Point::new(f64::NAN, 0.0), 0.5),
            (Point::new(0.0, f64::INFINITY), 0.5),
            (Point::new(1e9, 0.0), 0.5),
            (Point::new(5.0, 0.0), f64::NAN),
            (Point::new(5.0, 0.0), 1e300),
        ] {
            assert!(out_of_range(&with(at, along), None).is_some(), "{at:?} {along}");
        }
        assert!(from_str(&to_string(&with(Point::new(1e9, 0.0), 0.5))).is_err());
    }

    #[test]
    fn a_far_start_point_is_out_of_range() {
        let mut d = crate::Design::new("t");
        d.start_end.start = Some(crate::Anchor::Point {
            point: emb_geom::Point::new(1e12, 0.0),
        });
        assert!(out_of_range(&d, None).is_some());
    }

    #[test]
    fn the_points_of_the_settings_are_in_range() {
        let far = Point::new(1e12, 0.0);
        let t = crate::ThreadId(0);
        let line = |x: f64, y: f64| Path::new().move_to(Point::new(0.0, y)).line_to(Point::new(x, y));
        let mut d = Design::new("t");
        d.add_thread("Red", Rgb(1, 2, 3));
        let ok = d.clone();
        let id = d.add_object(
            t,
            ObjectKind::Satin {
                geometry: SatinGeometry {
                    rail_a: line(10.0, 0.0),
                    rail_b: line(10.0, 4.0),
                    rungs: vec![(Point::ZERO, far)],
                },
                params: Default::default(),
            },
        );
        assert!(out_of_range(&d, Some(&ok)).is_some());
        let mut one = d.object(id).unwrap().clone();
        one.kind = ObjectKind::Running {
            path: line(10.0, f64::NAN),
            params: Default::default(),
        };
        assert!(!points_in_range(&one), "a number that is no number");
        // The gap of rhinestones, and the settings of their letters (P34).
        let mut text = crate::stone_font::StoneText::new("A", Point::ZERO);
        let stones = |t: &crate::stone_font::StoneText| {
            crate::Bling::new(Default::default(), crate::BlingLayout::Text(t.clone()))
        };
        assert!(kind_in_range(&ObjectKind::Bling(Box::new(stones(&text)))));
        let mut b = stones(&text);
        b.gap_mm = 1e300;
        assert!(!kind_in_range(&ObjectKind::Bling(Box::new(b))));
        text.space = 1e300;
        assert!(!kind_in_range(&ObjectKind::Bling(Box::new(stones(&text)))));
        let mut g = ok.clone();
        g.guides.push(crate::Guide {
            vertical: true,
            pos: 1e12,
            style: Default::default(),
        });
        assert!(out_of_range(&g, Some(&ok)).is_some());
    }
}
