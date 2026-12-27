//! Monograms (P4 Milestone 5, ADR 0019): the objects of a monogram from its
//! initials and a [`MonogramSpec`].
//!
//! The initials are one lettering object. The styles use the tools of
//! lettering: letter edits (size and position of single letters) and
//! envelopes. The ornaments are small fill shapes (a scroll is a triple
//! run) of our own design, at the sides or above and below the initials.
//! The border goes round the initials and the ornaments.

use emb_geom::{BBox, Path, Point, Transform, math};
use emb_model::{
    Border, BorderShape, BorderStitch, ColumnPattern, Design, Envelope, EnvelopeShape, FillParams, FillPattern,
    Justify, Lettering, LineBorder, MonogramRecord, MonogramSpec, MonogramStyle, ObjectId, ObjectKind, Ornament,
    OrnamentPart, OrnamentPlace, OrnamentShape, OrnamentStitch, Rgb, RunningParams, SatinGeometry, SatinParams,
};

use crate::layout::relayout;
use crate::source::LetterSource;
use crate::special::{RIGHT_FORMS, Special};

/// The objects of a monogram, in design coordinates.
#[derive(Debug, Clone)]
pub struct MonogramObjects {
    pub letters: Lettering,
    /// The ornaments of [`MonogramSpec::ornaments`].
    pub ornaments: Vec<ObjectKind>,
    /// The borders of [`MonogramSpec::border`].
    pub borders: Vec<ObjectKind>,
    /// The other ornaments and the other borders with their colors (P32, ADR
    /// 0344).
    pub more_ornaments: Vec<OrnamentPart>,
    pub more_borders: Vec<(Rgb, ObjectKind)>,
}

impl MonogramObjects {
    /// The objects with their colors in sew order: the initials, the
    /// ornaments, the borders from the inner to the outer one.
    pub fn in_order(self, spec: &MonogramSpec) -> Vec<OrnamentPart> {
        let made = |(color, kind)| OrnamentPart::new(color, kind);
        std::iter::once((spec.letter_color, ObjectKind::Lettering(Box::new(self.letters))))
            .chain(self.ornaments.into_iter().map(|k| (spec.ornament_color, k)))
            .map(made)
            .chain(self.more_ornaments)
            .chain(
                (self.borders.into_iter().map(|k| (spec.border_color, k)))
                    .chain(self.more_borders)
                    .map(made),
            )
            .collect()
    }

    /// The ornaments and borders, to change their settings.
    pub fn shapes_mut(&mut self) -> impl Iterator<Item = &mut ObjectKind> {
        (self.ornaments.iter_mut())
            .chain(self.borders.iter_mut())
            .chain(self.more_ornaments.iter_mut().map(|p| &mut p.kind))
            .chain(self.more_borders.iter_mut().map(|(_, k)| k))
    }
}

/// The text of the lettering for the initials `text` in the font `src`: a
/// monogram font (P32, ADR 0342) has the letters for the left, the middle and
/// the right place at characters of their own.
pub(crate) fn forms(text: &str, src: &(impl LetterSource + ?Sized)) -> Option<String> {
    if src.special() != Some(Special::Monogram) {
        return None;
    }
    let caps: Vec<char> = text.chars().map(|c| c.to_ascii_uppercase()).collect();
    let right = |c: char| {
        let k = (c as u32).checked_sub('A' as u32).filter(|k| *k < 26)?;
        char::from_u32(RIGHT_FORMS + k)
    };
    Some(match caps[..] {
        [a, b, c] => [a.to_ascii_lowercase(), b, right(c)?].iter().collect(),
        [a, b] => [a.to_ascii_lowercase(), right(b)?].iter().collect(),
        _ => caps.iter().collect(),
    })
}

/// The initials that a monogram uses: up to three characters that are not
/// spaces (one for the single style).
pub fn initials(text: &str, style: MonogramStyle) -> String {
    letters_of(text).take(most_letters(style)).collect()
}

/// The letters of a text for a monogram: a letter with its mark is one.
pub fn letters_of(text: &str) -> impl Iterator<Item = char> + '_ {
    use unicode_normalization::UnicodeNormalization;
    text.nfc().filter(|c| !c.is_whitespace())
}

/// How many letters a monogram in `style` has.
pub fn most_letters(style: MonogramStyle) -> usize {
    if style == MonogramStyle::Single { 1 } else { 3 }
}

/// The letters of `text` that a monogram in `style` does not have.
pub fn left_out(text: &str, style: MonogramStyle) -> String {
    letters_of(text).skip(most_letters(style)).collect()
}

/// Size of the side initials of the classic style, as a part of the middle one.
const CLASSIC_SIDE: f64 = 0.65;
/// Size of the small initials of the stacked style.
const STACKED_SMALL: f64 = 0.45;

/// The envelope amount of the diamond style.
const DIAMOND_AMOUNT: f64 = 0.6;
/// The envelope amount of the oval style.
const OVAL_AMOUNT: f64 = 0.45;

/// Gives `l` an envelope that makes the middle of the text `1 + amount`
/// times as high as the text, and makes the text smaller by the same
/// factor: the middle initial is the height of the spec
/// (`MonogramSpec::height_mm`, the height of the largest initial), as in
/// the other styles (ADR 0164).
fn fit_envelope(l: &mut Lettering, shape: EnvelopeShape, amount: f64) {
    l.envelope = Envelope { shape, amount };
    let s = 1.0 / (1.0 + amount);
    l.height_mm *= s;
    l.letter_spacing_mm *= s;
}

/// Makes the objects of the monogram of `text` with its middle at `center`.
/// `None` if the font has none of the initials.
pub fn build(
    text: &str,
    spec: &MonogramSpec,
    src: &(impl LetterSource + ?Sized),
    center: Point,
) -> Option<MonogramObjects> {
    let text = initials(text, spec.style);
    let h = spec.height_mm.max(1.0);
    let forms = forms(&text, src);
    let mut l = Lettering::new(forms.as_ref().unwrap_or(&text), src.font_ref(), h, Point::ZERO);
    l.justify = Justify::Center;
    l.letter_spacing_mm = if forms.is_some() { 0.0 } else { 0.05 * h };
    l.stitch = spec.letters.stitch;
    if spec.letters.column != ColumnPattern::Satin {
        l.satin.pattern = spec.letters.column;
    }
    if spec.letters.pattern != FillPattern::Tatami {
        l.fill.pattern = spec.letters.pattern.clone();
    }
    let n = text.chars().count();
    match spec.style {
        // The letters of a monogram font have their form.
        _ if forms.is_some() => {}
        MonogramStyle::Single | MonogramStyle::Block => {}
        MonogramStyle::Classic if n == 3 => {
            l.height_mm = h * CLASSIC_SIDE;
            relayout(&mut l, src);
            let s = 1.0 / CLASSIC_SIDE;
            let adv = 2.0 * l.letters.get(1)?.center.x;
            let room = (s - 1.0) * adv / 2.0;
            l.edit_mut(1).scale = s;
            l.edit_mut(1).kern_mm = room;
            l.edit_mut(2).kern_mm = room;
        }
        MonogramStyle::Classic => {}
        MonogramStyle::Stacked if n >= 2 => {
            relayout(&mut l, src);
            let first = l.letters.first()?;
            let x0 = first.frame.apply(Point::new(2.0 * first.center.x, 0.0)).x + 0.08 * h;
            let col = l.letters[1..]
                .iter()
                .map(|x| 2.0 * x.center.x * STACKED_SMALL)
                .fold(0.0, f64::max);
            let half = STACKED_SMALL * h / 2.0;
            let targets = if n == 2 { vec![-h / 2.0] } else { vec![-h + half, -half] };
            let moves: Vec<(usize, Point)> = l.letters[1..]
                .iter()
                .zip(targets)
                .map(|(x, ty)| {
                    let now = x.frame.apply(x.center);
                    (x.index, Point::new(x0 + col / 2.0 - now.x, ty - now.y))
                })
                .collect();
            for (index, offset) in moves {
                let e = l.edit_mut(index);
                e.scale = STACKED_SMALL;
                e.offset = offset;
            }
        }
        MonogramStyle::Stacked => {}
        MonogramStyle::Diamond => fit_envelope(&mut l, EnvelopeShape::Diamond, DIAMOND_AMOUNT),
        MonogramStyle::Oval => fit_envelope(&mut l, EnvelopeShape::Oval, OVAL_AMOUNT),
    }
    relayout(&mut l, src);
    if l.letters.is_empty() {
        return None;
    }
    // The initials: their middle at `center`.
    let b = parts_box(l.parts())?;
    let mut kind = ObjectKind::Lettering(Box::new(l));
    kind.transform(&Transform::translate(center.x - b.center().x, center.y - b.center().y));
    let ObjectKind::Lettering(l) = kind else { unreachable!() };
    let letters_box = parts_box(l.parts())?;

    let ornaments = ornaments(spec, &letters_box);
    let room = emb_model::monogram::MAX_ORNAMENTS.saturating_sub(ornaments.len());
    let more_ornaments: Vec<OrnamentPart> = (spec.more_ornaments.iter().take(room))
        .flat_map(|o| more_ornament(o, spec, &letters_box))
        .collect();
    let content = (ornaments.iter())
        .chain(more_ornaments.iter().map(|p| &p.kind))
        .filter_map(|k| k.control_bbox())
        .fold(letters_box, BBox::union);
    let mut borders = borders(spec, &content);
    if spec.border_column != ColumnPattern::Satin {
        for b in &mut borders {
            if let ObjectKind::Satin { params, .. } = b {
                params.pattern = spec.border_column;
            }
        }
    }
    let more_borders = more_borders(spec, &content);
    Some(MonogramObjects {
        letters: *l,
        ornaments,
        borders,
        more_ornaments,
        more_borders,
    })
}

/// Adds a monogram to `d` as one group: the initials, the ornaments and the
/// border, in this sew order, each in the color of the spec. It goes at the
/// end of the sew order, or (with `replace`) where the objects of that
/// monogram group were. The design keeps its record. Returns the new objects.
pub fn add_to_design(
    d: &mut Design,
    text: &str,
    spec: &MonogramSpec,
    m: MonogramObjects,
    center: Point,
    replace: Option<u32>,
) -> Vec<ObjectId> {
    let mut at = d.objects().len();
    let group = match replace {
        Some(g) => {
            let old: Vec<ObjectId> = d
                .objects()
                .iter()
                .filter(|o| o.group == Some(g))
                .map(|o| o.id)
                .collect();
            if let Some(i) = old.first().and_then(|id| d.objects().iter().position(|o| o.id == *id)) {
                at = i;
            }
            for id in old {
                d.remove_object(id);
            }
            d.monograms.retain(|r| r.group != g);
            g
        }
        None => d
            .new_group_id()
            .max(d.monograms.iter().map(|r| r.group + 1).max().unwrap_or(1)),
    };
    let kinds = m.in_order(spec);
    let count = kinds.len();
    let mut ids = Vec::with_capacity(count);
    for (k, OrnamentPart { color, kind, loose }) in kinds.into_iter().enumerate() {
        // Each object but the last trims: a travel stitch between them
        // (an ornament and the border, two rings) would show.
        let trim = k + 1 < count;
        let t = d.thread_for_color(color);
        let id = d.insert_object(at, t, kind);
        at += 1;
        // An object of the user keeps its functions.
        if let Some(l) = &loose {
            l.put(d, id);
        }
        if let Some(o) = d.object_mut(id) {
            o.group = Some(group);
            if trim && loose.is_none() {
                o.functions.trim = emb_model::TrimMode::Always;
            }
        }
        ids.push(id);
    }
    d.monograms.push(MonogramRecord {
        group,
        initials: initials(text, spec.style),
        spec: spec.clone(),
        center,
    });
    ids
}

fn parts_box<'a>(parts: impl Iterator<Item = &'a ObjectKind>) -> Option<BBox> {
    parts.filter_map(|p| p.control_bbox()).reduce(BBox::union)
}

/// An ornament of size 1 at the origin, pointing to the right.
fn ornament(shape: OrnamentShape) -> Option<ObjectKind> {
    let p = Point::new;
    let fill = |outer: Path| ObjectKind::Fill {
        outer,
        holes: vec![],
        params: FillParams::default(),
    };
    Some(match shape {
        OrnamentShape::None => return None,
        OrnamentShape::Dot => fill(Path::ellipse(Point::ZERO, 0.5, 0.5)),
        OrnamentShape::Diamond => fill(Path::polygon(&[p(-0.5, 0.0), p(0.0, -0.35), p(0.5, 0.0), p(0.0, 0.35)])),
        OrnamentShape::Star => {
            let pts: Vec<Point> = (0..10)
                .map(|i| {
                    let r = if i % 2 == 0 { 0.5 } else { 0.21 };
                    let (s, c) = emb_geom::math::sin_cos_deg(-90.0 + 36.0 * f64::from(i));
                    p(r * c, r * s + 0.05)
                })
                .collect();
            fill(Path::polygon(&pts))
        }
        OrnamentShape::Heart => fill(
            Path::new()
                .move_to(p(0.0, 0.45))
                .cubic_to(p(-0.6, 0.0), p(-0.45, -0.55), p(0.0, -0.22))
                .cubic_to(p(0.45, -0.55), p(0.6, 0.0), p(0.0, 0.45))
                .close(),
        ),
        OrnamentShape::Leaf => fill(
            Path::new()
                .move_to(p(-0.5, 0.0))
                .cubic_to(p(-0.2, -0.32), p(0.2, -0.3), p(0.5, 0.0))
                .cubic_to(p(0.2, 0.3), p(-0.2, 0.32), p(-0.5, 0.0))
                .close(),
        ),
        OrnamentShape::Scroll => ObjectKind::Running {
            path: Path::new()
                .move_to(p(-0.5, 0.05))
                .cubic_to(p(-0.25, -0.3), p(0.05, 0.3), p(0.3, 0.0))
                .cubic_to(p(0.48, -0.2), p(0.3, -0.42), p(0.14, -0.27))
                .cubic_to(p(0.04, -0.17), p(0.14, -0.06), p(0.24, -0.13)),
            params: RunningParams {
                repeats: 3,
                ..RunningParams::default()
            },
        },
    })
}

/// The ornaments of `spec` round the box of the initials.
fn ornaments(spec: &MonogramSpec, b: &BBox) -> Vec<ObjectKind> {
    let Some(unit) = ornament(spec.ornaments.shape) else {
        return Vec::new();
    };
    let s = spec.ornaments.size_mm.max(1.0);
    let gap = 0.12 * spec.height_mm + 0.5;
    let c = b.center();
    let mut places: Vec<(Point, bool)> = Vec::new();
    if matches!(spec.ornaments.place, OrnamentPlace::Sides | OrnamentPlace::All) {
        places.push((Point::new(b.min.x - gap - s / 2.0, c.y), true));
        places.push((Point::new(b.max.x + gap + s / 2.0, c.y), false));
    }
    if matches!(spec.ornaments.place, OrnamentPlace::TopBottom | OrnamentPlace::All) {
        places.push((Point::new(c.x, b.min.y - gap - s / 2.0), false));
        places.push((Point::new(c.x, b.max.y + gap + s / 2.0), true));
    }
    places
        .into_iter()
        .map(|(at, mirror)| {
            let mut k = unit.clone();
            let sx = if mirror { -s } else { s };
            k.transform(&Transform::scale(sx, s).then(Transform::translate(at.x, at.y)));
            k
        })
        .collect()
}

/// The objects of one ornament of its own place, size and color (P32, ADR
/// 0344), beside the box `b` of the initials.
fn more_ornament(o: &Ornament, spec: &MonogramSpec, b: &BBox) -> Vec<OrnamentPart> {
    let s = o.size_mm.max(1.0);
    let gap = 0.12 * spec.height_mm + 0.5;
    let (dx, dy) = o.spot.direction();
    let c = b.center();
    // An ornament at the left points to the left.
    let mirror = dx < 0.0;
    if !o.design.is_empty() {
        let mut parts = o.design.clone();
        let Some(own) = parts.iter().filter_map(|p| p.kind.control_bbox()).reduce(BBox::union) else {
            return Vec::new();
        };
        let size = own.width().max(own.height());
        if size <= 1e-6 {
            return Vec::new();
        }
        let f = s / size;
        // Its box touches the gap: a flat design is not far from the letters.
        let at = Point::new(
            c.x + dx * (b.width() / 2.0 + gap + own.width() * f / 2.0),
            c.y + dy * (b.height() / 2.0 + gap + own.height() * f / 2.0),
        );
        let to = Transform::translate(-own.center().x, -own.center().y)
            .then(Transform::scale(f, f))
            .then(Transform::translate(at.x, at.y));
        for p in &mut parts {
            p.transform(&to);
            if let Some(l) = &mut p.loose {
                l.fabrics.clone_from(&o.fabrics);
            }
        }
        // The way to the next ornament would show.
        if let Some(l) = parts.last_mut().and_then(|p| p.loose.as_mut())
            && l.functions.trim == emb_model::TrimMode::Auto
        {
            l.functions.trim = emb_model::TrimMode::Always;
        }
        return parts;
    }
    let Some(mut k) = ornament(o.shape) else {
        return Vec::new();
    };
    let at = Point::new(
        c.x + dx * (b.width() / 2.0 + gap + s / 2.0),
        c.y + dy * (b.height() / 2.0 + gap + s / 2.0),
    );
    let sx = if mirror { -s } else { s };
    k.transform(&Transform::scale(sx, s).then(Transform::translate(at.x, at.y)));
    match (&mut k, o.stitch) {
        (ObjectKind::Fill { params, .. }, OrnamentStitch::Fill) => params.pattern = o.pattern.clone(),
        (ObjectKind::Fill { outer, .. }, stitch) => {
            let line = std::mem::take(outer);
            k = line_of(line, stitch, s);
        }
        (ObjectKind::Running { path, .. }, OrnamentStitch::SatinLine) => {
            let line = std::mem::take(path);
            k = line_of(line, OrnamentStitch::SatinLine, s);
        }
        _ => {}
    }
    vec![OrnamentPart::new(o.color, k)]
}

/// The line of an ornament of the size `size_mm`: a satin column or a triple
/// run.
fn line_of(path: Path, stitch: OrnamentStitch, size_mm: f64) -> ObjectKind {
    let params = if stitch == OrnamentStitch::SatinLine {
        RunningParams {
            border: Some(LineBorder::new((0.14 * size_mm).clamp(1.0, 2.5), ColumnPattern::Satin)),
            ..RunningParams::default()
        }
    } else {
        RunningParams {
            repeats: 3,
            ..RunningParams::default()
        }
    };
    ObjectKind::Running { path, params }
}

/// The borders of [`MonogramSpec::more_borders`]: each one goes round the one
/// before it, with its own space.
fn more_borders(spec: &MonogramSpec, content: &BBox) -> Vec<(Rgb, ObjectKind)> {
    let family = |s: BorderShape| {
        if s == BorderShape::DoubleCircle {
            BorderShape::Circle
        } else {
            s
        }
    };
    let half = |b: &Border| match b.stitch {
        BorderStitch::Satin => b.width_mm.clamp(0.8, 10.0) / 2.0,
        _ => 0.0,
    };
    // How far the outer edge of the last border is from the box `inner` that
    // it goes round.
    let edge = |b: &Border| match b.shape {
        BorderShape::DoubleCircle => b.margin_mm + half(b) + b.width_mm.clamp(0.8, 10.0) / 2.0 + 2.0,
        _ => b.margin_mm + 2.0 * half(b),
    };
    let (mut inner, mut shape, mut out_to) = (*content, spec.border.shape, 0.0);
    if shape != BorderShape::None {
        out_to = edge(&spec.border);
    }
    let mut out = Vec::new();
    for m in spec.more_borders.iter().take(emb_model::monogram::MAX_BORDERS - 1) {
        let mut b = m.border;
        if b.shape == BorderShape::None {
            continue;
        }
        if shape != BorderShape::None && family(shape) != family(b.shape) {
            // Another shape goes round the box of the border before it.
            if let Some(line) = border_line(shape, &inner, out_to).and_then(|p| p.control_bbox()) {
                inner = line;
            }
            out_to = 0.0;
        }
        b.margin_mm += out_to;
        let one = MonogramSpec {
            border: b,
            more_borders: Vec::new(),
            more_ornaments: Vec::new(),
            ..spec.clone()
        };
        for mut k in borders(&one, &inner) {
            if let ObjectKind::Satin { params, .. } = &mut k {
                params.pattern = m.column;
            }
            out.push((m.color, k));
        }
        out_to = edge(&b);
        shape = b.shape;
    }
    out
}

/// The closed line of a border shape round box `b` at distance `d`.
fn border_line(shape: BorderShape, b: &BBox, d: f64) -> Option<Path> {
    let c = b.center();
    let (w, h) = (b.width() / 2.0, b.height() / 2.0);
    Some(match shape {
        BorderShape::None => return None,
        BorderShape::Circle | BorderShape::DoubleCircle => {
            let r = math::hypot(w, h) + d;
            Path::ellipse(c, r, r)
        }
        BorderShape::Oval => Path::ellipse(c, w * std::f64::consts::SQRT_2 + d, h * std::f64::consts::SQRT_2 + d),
        BorderShape::Square => {
            let s = w.max(h) + d;
            Path::rect(BBox::new(Point::new(c.x - s, c.y - s), Point::new(c.x + s, c.y + s)))
        }
        BorderShape::RoundedSquare => {
            let r = (0.25 * h.min(w) + d).max(1.0);
            Path::rounded_rect(b.expand(d), r)
        }
        BorderShape::Diamond => {
            // |x|/a + |y|/b = 1 through the corners of the box.
            let (a, bb) = (2.0 * w + d * 1.5, 2.0 * h + d * 1.5);
            Path::polygon(&[
                Point::new(c.x - a, c.y),
                Point::new(c.x, c.y - bb),
                Point::new(c.x + a, c.y),
                Point::new(c.x, c.y + bb),
            ])
        }
    })
}

/// The border objects of `spec` round box `b`.
fn borders(spec: &MonogramSpec, b: &BBox) -> Vec<ObjectKind> {
    let bd = &spec.border;
    let width = bd.width_mm.clamp(0.8, 10.0);
    let stitch = |line: Path, stitch: BorderStitch| match stitch {
        BorderStitch::Satin => ObjectKind::Satin {
            geometry: SatinGeometry::from_centerline(&line, width),
            params: SatinParams::default(),
        },
        BorderStitch::Run | BorderStitch::Triple => ObjectKind::Running {
            path: line,
            params: RunningParams {
                repeats: if stitch == BorderStitch::Triple { 3 } else { 1 },
                ..RunningParams::default()
            },
        },
    };
    let inner = match bd.stitch {
        BorderStitch::Satin => bd.margin_mm + width / 2.0,
        _ => bd.margin_mm,
    };
    let Some(line) = border_line(bd.shape, b, inner) else {
        return Vec::new();
    };
    let mut out = vec![stitch(line, bd.stitch)];
    if bd.shape == BorderShape::DoubleCircle
        && let Some(outer) = border_line(bd.shape, b, inner + width / 2.0 + 2.0)
    {
        out.push(stitch(outer, BorderStitch::Triple));
    }
    out
}

#[cfg(test)]
mod tests {
    use emb_model::{FontRef, MoreBorder, OrnamentSpot, Ornaments};

    use super::*;
    use crate::bundled;

    fn spec(style: MonogramStyle) -> MonogramSpec {
        MonogramSpec {
            style,
            ..MonogramSpec::new(FontRef::embroidery(bundled::DEFAULT_EMBROIDERY, ""))
        }
    }

    fn letter_heights(m: &MonogramObjects) -> Vec<f64> {
        m.letters
            .letters
            .iter()
            .map(|x| parts_box(x.parts.iter()).unwrap().height())
            .collect()
    }

    #[test]
    fn styles() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let at = Point::new(10.0, 20.0);
        for style in MonogramStyle::ALL {
            let m = build("J m K", &spec(style), &f, at).unwrap();
            let b = parts_box(m.letters.parts()).unwrap();
            assert!(b.center().distance(at) < 1e-6, "{style:?} {b:?}");
            let n = if style == MonogramStyle::Single { 1 } else { 3 };
            assert_eq!(m.letters.letters.len(), n, "{style:?}");
            assert!(m.borders.is_empty() && m.ornaments.is_empty());
        }
        let classic = letter_heights(&build("JMK", &spec(MonogramStyle::Classic), &f, at).unwrap());
        assert!(
            classic[1] > classic[0] * 1.4 && classic[1] > classic[2] * 1.4,
            "{classic:?}"
        );
        assert!(
            (classic[1] - 30.0).abs() < 1.0,
            "the middle is the full height: {classic:?}"
        );
        // Stacked: the small initials are one above the other, to the right.
        let m = build("JMK", &spec(MonogramStyle::Stacked), &f, at).unwrap();
        let bx: Vec<BBox> = m
            .letters
            .letters
            .iter()
            .map(|x| parts_box(x.parts.iter()).unwrap())
            .collect();
        assert!(bx[1].max.y < bx[2].min.y, "{bx:?}");
        assert!(bx[1].min.x > bx[0].max.x && bx[2].min.x > bx[0].max.x);
        assert!(bx[1].height() < bx[0].height() * 0.6);
        assert_eq!(initials("a b c d", MonogramStyle::Block), "abc");
        // The envelope styles: the middle initial is the height of the spec
        // (ADR 0164), and the ends are lower.
        for style in [MonogramStyle::Oval, MonogramStyle::Diamond] {
            let h = letter_heights(&build("JMK", &spec(style), &f, at).unwrap());
            assert!(h[1] > 27.0 && h[1] < 30.5, "{style:?}: {h:?}");
            assert!(h[0] < h[1] && h[2] < h[1], "{style:?}: {h:?}");
        }
    }

    #[test]
    fn a_monogram_in_a_design_is_one_group_and_can_change() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut d = Design::new("");
        let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
        d.add_object(
            t,
            ObjectKind::Fill {
                outer: Path::rect(BBox::new(Point::new(-5.0, -5.0), Point::new(5.0, 5.0))),
                holes: vec![],
                params: FillParams::default(),
            },
        );
        let mut s = spec(MonogramStyle::Classic);
        s.border.shape = BorderShape::Circle;
        let m = build("JMK", &s, &f, Point::ZERO).unwrap();
        let ids = add_to_design(&mut d, "JMK", &s, m, Point::ZERO, None);
        assert_eq!(ids.len(), 2);
        let g = d.object(ids[0]).unwrap().group.unwrap();
        assert!(ids.iter().all(|id| d.object(*id).unwrap().group == Some(g)));
        assert_eq!(d.monograms.len(), 1);
        assert_ne!(
            d.object(ids[0]).unwrap().thread,
            d.object(ids[1]).unwrap().thread,
            "letters and border have their own colors"
        );
        // Change it: the same group, in the same place in the sew order.
        s.border.shape = BorderShape::DoubleCircle;
        let m = build("ABC", &s, &f, Point::ZERO).unwrap();
        let ids = add_to_design(&mut d, "ABC", &s, m, Point::ZERO, Some(g));
        assert_eq!(ids.len(), 3);
        assert_eq!(d.objects().len(), 4);
        assert_eq!(d.objects()[1].id, ids[0]);
        assert_eq!(d.monograms.len(), 1);
        assert_eq!(d.monograms[0].initials, "ABC");
    }

    #[test]
    fn borders_and_ornaments_go_round() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        for shape in BorderShape::ALL {
            for orn in OrnamentShape::ALL {
                let mut s = spec(MonogramStyle::Classic);
                s.border = Border {
                    shape,
                    ..Border::default()
                };
                s.ornaments = Ornaments {
                    shape: orn,
                    place: OrnamentPlace::All,
                    ..Ornaments::default()
                };
                let m = build("ABC", &s, &f, Point::ZERO).unwrap();
                let content = m
                    .ornaments
                    .iter()
                    .filter_map(|k| k.control_bbox())
                    .fold(parts_box(m.letters.parts()).unwrap(), BBox::union);
                let n = match shape {
                    BorderShape::None => 0,
                    BorderShape::DoubleCircle => 2,
                    _ => 1,
                };
                assert_eq!(m.borders.len(), n, "{shape:?}");
                assert_eq!(m.ornaments.len(), if orn == OrnamentShape::None { 0 } else { 4 });
                for border in &m.borders {
                    let bb = border.control_bbox().unwrap();
                    assert!(
                        bb.min.x < content.min.x && bb.max.x > content.max.x && bb.min.y < content.min.y,
                        "{shape:?} {orn:?}: {bb:?} {content:?}"
                    );
                }
            }
        }
    }

    /// Eight ornaments and four borders, each with its own shape, size, color
    /// and stitch (P32, ADR 0344): no ornament is on the letters or on another
    /// one, and each border is outside the one before it.
    #[test]
    fn eight_ornaments_and_four_borders() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let shapes = [
            BorderShape::Circle,
            BorderShape::Oval,
            BorderShape::Square,
            BorderShape::RoundedSquare,
        ];
        for first in BorderShape::ALL {
            let mut s = spec(MonogramStyle::Classic);
            s.border.shape = first;
            s.more_borders = (0..3)
                .map(|i| MoreBorder {
                    border: Border {
                        shape: if i == 1 { first } else { shapes[i] },
                        stitch: BorderStitch::ALL[i],
                        width_mm: 2.0 + i as f64,
                        margin_mm: 1.0,
                    },
                    column: ColumnPattern::EStitch,
                    color: Rgb(i as u8, 0, 0),
                })
                .collect();
            s.more_ornaments = (OrnamentSpot::ALL.iter().enumerate())
                .map(|(i, spot)| {
                    let mut o = Ornament::new(OrnamentShape::ALL[1 + i % 6], *spot, Rgb(0, i as u8, 0));
                    o.size_mm = 4.0 + i as f64;
                    o.stitch = OrnamentStitch::ALL[i % 3];
                    if i == 7 {
                        // A design of the user: two parts with their colors.
                        o.design = [(0.0, 90), (30.0, 91)]
                            .map(|(x, c)| OrnamentPart {
                                loose: None,
                                color: Rgb(c, c, c),
                                kind: ObjectKind::Fill {
                                    outer: Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 20.0, 10.0))),
                                    holes: vec![],
                                    params: FillParams::default(),
                                },
                            })
                            .to_vec();
                    }
                    o
                })
                .collect();
            let m = build("ABC", &s, &f, Point::ZERO).unwrap();
            assert_eq!(m.more_ornaments.len(), 9, "the design has two parts");
            let letters = parts_box(m.letters.parts()).unwrap();
            let design = m.more_ornaments[7].kind.control_bbox().unwrap();
            let design = design.union(m.more_ornaments[8].kind.control_bbox().unwrap());
            assert!((design.width() - 11.0).abs() < 1e-6, "{design:?}");
            let boxes: Vec<BBox> = m.more_ornaments[..7]
                .iter()
                .map(|p| p.kind.control_bbox().unwrap())
                .chain([design])
                .collect();
            let apart =
                |a: &BBox, b: &BBox| a.max.x < b.min.x || b.max.x < a.min.x || a.max.y < b.min.y || b.max.y < a.min.y;
            for (i, a) in boxes.iter().enumerate() {
                assert!(apart(a, &letters), "{i}");
                assert!(boxes[i + 1..].iter().all(|b| apart(a, b)), "{i}: {boxes:?}");
            }
            // The borders: from the inner to the outer one.
            let content = boxes.iter().fold(letters, |a, b| a.union(*b));
            let all: Vec<BBox> = (m.borders.iter())
                .chain(m.more_borders.iter().map(|(_, k)| k))
                .map(|k| k.control_bbox().unwrap())
                .collect();
            let mut before = content;
            for b in &all {
                assert!(
                    b.min.x < before.min.x
                        && b.max.x > before.max.x
                        && b.min.y < before.min.y
                        && b.max.y > before.max.y,
                    "{first:?}: {b:?} {before:?}"
                );
                before = *b;
            }
            assert!(before.width() < 6.0 * content.width(), "{first:?}: {before:?}");
            let mut d = Design::new("");
            let ids = add_to_design(&mut d, "ABC", &s, m, Point::ZERO, None);
            let back = emb_model::project::from_str(&emb_model::project::to_string(&d)).unwrap();
            assert_eq!(back.monograms[0].spec, s);
            assert!(
                ids.iter()
                    .all(|i| d.object(*i).unwrap().group == Some(d.monograms[0].group))
            );
        }
    }

    /// The letters of a monogram font take the form of their place.
    #[test]
    fn a_monogram_font_gives_the_forms() {
        let f = bundled::embroidery("Bebas Neue").unwrap();
        let round = crate::special::make(&f, crate::special::Look::Round, "Round").unwrap();
        let mut s = spec(MonogramStyle::Classic);
        s.font = round.font_ref();
        s.height_mm = 60.0;
        let m = build("jmk", &s, &round, Point::ZERO).unwrap();
        let text: Vec<char> = m.letters.text.chars().collect();
        assert_eq!(text, ['j', 'M', char::from_u32(RIGHT_FORMS + 10).unwrap()]);
        // All points are in the circle, and the middle letter is the highest.
        let b = parts_box(m.letters.parts()).unwrap();
        assert!((b.height() - 60.0).abs() < 1.5 && b.width() < 62.0, "{b:?}");
        let far = (m.letters.parts())
            .flat_map(|p| p.paths())
            .flat_map(|p| p.flatten(0.1))
            .flat_map(|p| p.points)
            .map(|p| p.distance(Point::ZERO))
            .fold(0.0, f64::max);
        assert!(far < 33.0, "{far}");
        let mut d = Design::new("");
        add_to_design(&mut d, "jmk", &s, m, Point::ZERO, None);
        assert_eq!(d.monograms[0].initials, "jmk");
        assert_eq!(build("AB", &s, &round, Point::ZERO).unwrap().letters.letters.len(), 2);
        assert!(build("1ü%", &s, &round, Point::ZERO).is_none());
    }

    /// The initials sew with any stitch type.
    #[test]
    fn the_initials_have_any_stitch() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut s = spec(MonogramStyle::Block);
        s.letters.column = ColumnPattern::EStitch;
        let m = build("AB", &s, &f, Point::ZERO).unwrap();
        assert!(
            m.letters
                .parts()
                .any(|p| matches!(p, ObjectKind::Satin { params, .. } if params.pattern == ColumnPattern::EStitch))
        );
        s.letters.stitch = emb_model::LetterStitch::Fill;
        s.letters.pattern = FillPattern::Spiral;
        let m = build("AB", &s, &f, Point::ZERO).unwrap();
        assert!(
            m.letters
                .parts()
                .all(|p| matches!(p, ObjectKind::Fill { params, .. } if params.pattern == FillPattern::Spiral))
        );
    }

    #[test]
    fn a_letter_with_its_mark_is_one_initial() {
        assert_eq!(initials("E\u{301}AB C", MonogramStyle::Classic), "\u{c9}AB");
    }
}
