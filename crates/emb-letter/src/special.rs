//! Special fonts (P32, ADR 0342): the letters of a font as outlines, in two
//! colors, for foam, as appliqué, or in the forms of a round monogram.
//!
//! [`set_up`] gives lettering the threads and the foam that its font needs.

use std::collections::BTreeMap;

use emb_geom::region::{self, Join, Region, ring_signed_area};
use emb_geom::{BBox, Path, Point, text};
use emb_model::letter_colors::MAX_FONT_COLOR;
use emb_model::object::ColumnPattern;
use emb_model::{
    AppliqueParams, AppliquePiece, Design, Lettering, LineBorder, ObjectKind, PartTuning, RunningParams, ThreadId,
};
use serde::{Deserialize, Serialize};

use crate::embfont::{EmbFont, EmbLetter, FontColor};
use crate::source::LetterSource;

/// The kind of a special font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Special {
    /// Lines along the edge of the letters.
    Outline,
    /// Letters with an edge in a thread of its own.
    TwoColor,
    /// Wide columns for a sheet of foam.
    Foam,
    /// Letters of fabric.
    Applique,
    /// Letters that make a circle together: "A" to "Z" for the middle, "a"
    /// to "z" for the left one, and [`RIGHT_FORMS`] for the right one.
    Monogram,
}

/// The characters of the right letters of a monogram font: "A" is the first
/// one. They are for private use in Unicode, so no text has them.
pub const RIGHT_FORMS: u32 = 0xE100;

/// Sets up `l` for its font `src`, when it gets this font: a thread of the
/// design for each color of the font, and foam for a foam font. `before` is
/// the font that it had: what that font set up goes. The other settings of
/// the lettering stay. A usual font changes nothing in the design. Returns the
/// threads that are new in the design.
pub fn set_up(
    d: &mut Design,
    l: &mut Lettering,
    src: &dyn LetterSource,
    before: Option<&dyn LetterSource>,
) -> Vec<ThreadId> {
    let mut new = Vec::new();
    l.part_threads.retain(|p| p.color > MAX_FONT_COLOR);
    for c in src.colors() {
        let there = d.threads.iter().find(|t| t.color == c.rgb).map(|t| t.id);
        let t = there.unwrap_or_else(|| {
            let t = if c.name.is_empty() {
                d.thread_for_color(c.rgb)
            } else {
                d.add_thread(c.name.clone(), c.rgb)
            };
            new.push(t);
            t
        });
        l.set_color_thread(c.color, Some(t));
    }
    let foam = |s: Option<Special>| s == Some(Special::Foam);
    if foam(src.special()) {
        l.satin.puff = true;
    } else if before.is_some_and(|b| foam(b.special())) {
        l.satin.puff = false;
    }
    if src.special() != Some(Special::Applique) {
        l.applique = None;
    }
    l.apply_params();
    new
}

/// [`set_up`] for each lettering of `d` in the font `src` (a new design, for
/// example a test sheet).
pub fn set_up_all(d: &mut Design, src: &dyn LetterSource) {
    if src.colors().is_empty() && src.special().is_none() {
        return;
    }
    let font = src.font_ref();
    let ids: Vec<_> = d.objects().iter().map(|o| o.id).collect();
    for id in ids {
        let Some(ObjectKind::Lettering(l)) = d.object(id).map(|o| &o.kind) else {
            continue;
        };
        if !l.font.same(&font) {
            continue;
        }
        let mut l = l.clone();
        set_up(d, &mut l, src, None);
        if let Some(o) = d.object_mut(id) {
            o.kind = ObjectKind::Lettering(l);
        }
    }
}

/// What [`make`] does with the letters of a font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    /// A triple run along the edge of the letters.
    Outline,
    /// A narrow satin column along the edge of the letters.
    SatinOutline,
    /// The letters with a satin edge in the second color.
    Edge,
    /// The letters with a shadow in the second color behind them.
    Shadow,
    /// The columns of the letters, for a sheet of foam under them.
    Foam,
    /// Fabric with a satin cover.
    Applique,
    /// Capitals in the forms of a monogram of three letters in a circle.
    Round,
    /// The same in a diamond.
    Diamond,
}

impl Look {
    pub const ALL: [Look; 8] = [
        Look::Outline,
        Look::SatinOutline,
        Look::Edge,
        Look::Shadow,
        Look::Foam,
        Look::Applique,
        Look::Round,
        Look::Diamond,
    ];

    pub fn special(self) -> Special {
        match self {
            Look::Outline | Look::SatinOutline => Special::Outline,
            Look::Edge | Look::Shadow => Special::TwoColor,
            Look::Foam => Special::Foam,
            Look::Applique => Special::Applique,
            Look::Round | Look::Diamond => Special::Monogram,
        }
    }

    /// The name for the lists (English; the app translates it).
    pub fn name(self) -> &'static str {
        match self {
            Look::Outline => "Outline, triple run",
            Look::SatinOutline => "Outline, satin",
            Look::Edge => "Two colors, with an edge",
            Look::Shadow => "Two colors, with a shadow",
            Look::Foam => "For foam",
            Look::Applique => "Appliqué",
            Look::Round => "Monogram in a circle",
            Look::Diamond => "Monogram in a diamond",
        }
    }

    /// The word for the font tool.
    pub fn word(self) -> &'static str {
        match self {
            Look::Outline => "outline",
            Look::SatinOutline => "satin-outline",
            Look::Edge => "edge",
            Look::Shadow => "shadow",
            Look::Foam => "foam",
            Look::Applique => "applique",
            Look::Round => "round",
            Look::Diamond => "diamond",
        }
    }

    /// The narrowest stroke of the letters that sews well with this look, in
    /// mm.
    fn least_stroke_mm(self) -> f64 {
        match self {
            Look::Outline => 2.4,
            Look::SatinOutline => 3.6,
            Look::Edge => 4.5,
            Look::Shadow => 1.6,
            Look::Foam => 3.0,
            Look::Applique => 7.0,
            Look::Round | Look::Diamond => 1.6,
        }
    }

    /// More space between the letters, in mm at the smallest height of the
    /// font: the edges have the same width at each height and go out of the
    /// letters.
    fn more_space_mm(self) -> f64 {
        match self {
            Look::SatinOutline => OUTLINE_MM + 0.6,
            Look::Edge => EDGE_MM + 0.6,
            Look::Applique => 3.0,
            _ => 0.0,
        }
    }

    /// The smallest height of a font with this look, in mm.
    fn least_height_mm(self) -> f64 {
        match self {
            Look::Outline => 12.0,
            Look::SatinOutline | Look::Edge => 20.0,
            Look::Shadow => 18.0,
            Look::Foam => 20.0,
            Look::Applique => 35.0,
            Look::Round | Look::Diamond => 25.0,
        }
    }
}

/// The width of a satin outline and of a satin edge, in mm (at each height).
const OUTLINE_MM: f64 = 1.6;
const EDGE_MM: f64 = 1.8;
/// How far the shadow goes to the right and down, as a part of the capital
/// height.
const SHADOW: f64 = 0.1;
/// How far the shadow goes under the letter, as a part of the capital height,
/// so that pull opens no gap.
const SHADOW_UNDER: f64 = 0.025;
/// The parts of a shadow narrower than this part of the capital height go.
const SHADOW_THIN: f64 = 0.035;
/// The second color of a font of two colors.
const SECOND: emb_model::Rgb = emb_model::Rgb(200, 150, 40);

/// The area of a letter: the outline that its fill letter keeps, or its own
/// fills. Empty for a letter of columns only.
fn area(letter: &EmbLetter) -> Vec<Region> {
    let own = letter.parts.iter().all(|p| matches!(p, ObjectKind::Fill { .. }));
    let fills = if letter.fill_parts.is_empty() && own {
        &letter.parts
    } else {
        &letter.fill_parts
    };
    let subs: Vec<Path> = fills
        .iter()
        .flat_map(|p| p.paths())
        .flat_map(|p| p.subpaths())
        .collect();
    let ring = |p: &Path| p.flatten(0.02).into_iter().next().map(|pl| pl.points);
    let rings: Vec<Vec<Point>> = subs.iter().filter_map(ring).filter(|r| r.len() >= 3).collect();
    region::even_odd_crossings(&rings).unwrap_or_else(|| {
        region::nest(&subs)
            .iter()
            .filter_map(|(o, holes)| Some(Region::new(ring(o)?, holes.iter().filter_map(ring).collect())))
            .filter(|r| r.outer.len() >= 3 && r.area() > 1e-6)
            .collect()
    })
}

/// The ring as a closed path, with no points that do not count.
fn ring_path(ring: &[Point]) -> Path {
    let mut pts = emb_geom::path::simplify(&[ring, &ring[..1]].concat(), 0.02);
    pts.pop();
    Path::polygon(&pts)
}

fn rings_of(area: &[Region]) -> impl Iterator<Item = &Vec<Point>> {
    area.iter().flat_map(|r| std::iter::once(&r.outer).chain(&r.holes))
}

fn fill_of(r: &Region) -> ObjectKind {
    ObjectKind::Fill {
        outer: ring_path(&r.outer),
        holes: r.holes.iter().map(|h| ring_path(h)).collect(),
        params: emb_model::lettering::letter_fill(),
    }
}

/// A line along each ring of `area`: a triple run, or a satin column
/// `width_mm` wide.
fn lines(area: &[Region], width_mm: Option<f64>) -> Vec<ObjectKind> {
    rings_of(area)
        .map(|ring| ObjectKind::Running {
            path: ring_path(ring),
            params: match width_mm {
                None => RunningParams {
                    stitch_length_mm: 2.0,
                    repeats: 3,
                    ..Default::default()
                },
                Some(w) => RunningParams {
                    border: Some(LineBorder::new(w, ColumnPattern::Satin)),
                    ..Default::default()
                },
            },
        })
        .collect()
}

/// The shadow of `area`: where the letter goes when it moves by `way`, less
/// the letter itself (but `under` of it) and with no part narrower than
/// `thin`.
fn shadow(area: &[Region], way: Point, under: f64, thin: f64) -> Vec<Region> {
    let mut swept: Vec<Vec<Point>> = Vec::new();
    for ring in rings_of(area) {
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            let mut q = vec![a, b, b + way, a + way];
            // All in one direction: the area is where one of them is.
            if ring_signed_area(&q) < 0.0 {
                q.reverse();
            }
            swept.push(q);
        }
    }
    let moved: Vec<Region> = (area.iter())
        .map(|r| {
            let go = |ring: &Vec<Point>| ring.iter().map(|&p| p + way).collect();
            Region::new(go(&r.outer), r.holes.iter().map(go).collect())
        })
        .collect();
    let all = region::union(&region::union(&region::fill_nonzero(&swept), &moved), area);
    let rest = region::difference(&all, &region::offset(area, -under, Join::Miter));
    // Away with the narrow parts.
    let core = region::offset(&rest, -thin / 2.0, Join::Miter);
    region::offset(&core, thin / 2.0, Join::ShortMiter)
}

/// Makes a special font from the letters of `source`: an embroidery font that
/// keeps the outline of its letters ([`EmbLetter::fill_parts`]), or a fill font.
/// The letters with no outline are left out. `Err`: the font cannot give this
/// look.
pub fn make(source: &EmbFont, look: Look, name: &str) -> Result<EmbFont, String> {
    let cap = source.cap_height_mm;
    let mut f = source.clone();
    f.family = name.to_string();
    f.style = String::new();
    f.notes = format!("Made from the embroidery font {}. {}", source.family, source.notes);
    f.special = Some(look.special());
    f.fill = false;
    f.tuned = false;
    f.small_text = false;
    f.quality = None;
    f.fill_letters = None;
    f.satin_max_mm = None;
    f.colors = Vec::new();
    // The strokes: their narrowest width at the design size.
    let thin = crate::quality::width_at(source, crate::quality::RANGE_TAIL)
        .filter(|w| *w > 0.0)
        .ok_or_else(|| text::fill("{} has no letters for this look", &[&source.family]))?;
    let least = (look.least_stroke_mm() / thin * cap).max(look.least_height_mm());
    f.min_height_mm = (least * 2.0).ceil() / 2.0;
    f.max_height_mm = crate::source::MAX_HEIGHT_MM;
    if matches!(look, Look::Round | Look::Diamond) {
        monogram_letters(source, &mut f, look);
    } else {
        // Above this height the columns are too wide for satin.
        let wide = source.fill_letters.map(|x| x.from_mm).unwrap_or(source.max_height_mm);
        let mut letters = BTreeMap::new();
        for (c, l) in &source.letters {
            if l.parts.is_empty() {
                letters.insert(*c, l.clone());
            } else if let Some(made) = look_of(l, look, cap, wide) {
                letters.insert(*c, made);
            }
        }
        let space =
            look.more_space_mm() / f.min_height_mm * cap + if look == Look::Shadow { SHADOW * cap } else { 0.0 };
        for l in letters.values_mut().filter(|l| !l.parts.is_empty()) {
            l.advance_mm = crate::embfont::round(l.advance_mm + space);
        }
        f.letters = letters;
        if look == Look::Foam {
            f.max_height_mm = wide.max(f.min_height_mm);
        }
    }
    if look.special() == Special::TwoColor {
        f.colors.push(FontColor {
            color: 1,
            name: "Letter color".into(),
            rgb: SECOND,
        });
    }
    if f.letters.values().all(|l| l.parts.is_empty()) {
        return Err(text::fill("{} has no letters for this look", &[&source.family]));
    }
    f.kerning
        .retain(|pair, _| pair.chars().all(|c| f.letters.contains_key(&c)));
    f.round_letters();
    // The pairs of the kerning are indexed again.
    EmbFont::from_json(&f.to_json()).map_err(|e| e.to_string())
}

/// The letter `l` with the look (not a monogram), at the capital height
/// `cap`. `wide`: above this height of the lettering, the letter is a fill.
fn look_of(l: &EmbLetter, look: Look, cap: f64, wide: f64) -> Option<EmbLetter> {
    let area = area(l);
    let mut out = EmbLetter {
        advance_mm: l.advance_mm,
        parts: Vec::new(),
        fixed: false,
        tuning: Vec::new(),
        fill_parts: Vec::new(),
        sizes: Vec::new(),
    };
    if look == Look::Foam {
        // Only columns: a fill holds the foam down.
        let columns = l.parts.iter().any(|p| matches!(p, ObjectKind::Satin { .. }))
            && !l.parts.iter().any(|p| matches!(p, ObjectKind::Fill { .. }));
        out.parts.clone_from(&l.parts);
        out.fixed = l.fixed;
        out.tuning.clone_from(&l.tuning);
        return columns.then_some(out);
    }
    if area.is_empty() {
        return None;
    }
    // The parts of the second color, and whether they sew first.
    let (first, second): (bool, Vec<ObjectKind>) = match look {
        Look::Outline => (false, lines(&area, None)),
        Look::SatinOutline => (false, lines(&area, Some(OUTLINE_MM))),
        Look::Edge => (false, lines(&area, Some(EDGE_MM))),
        Look::Shadow => {
            let way = Point::new(SHADOW * cap, SHADOW * cap);
            let s = shadow(&area, way, SHADOW_UNDER * cap, SHADOW_THIN * cap);
            let least = 0.002 * cap * cap;
            (true, s.iter().filter(|r| r.area() > least).map(fill_of).collect())
        }
        Look::Applique => {
            out.parts = vec![ObjectKind::Applique {
                pieces: (area.iter())
                    .map(|r| AppliquePiece::new(ring_path(&r.outer), r.holes.iter().map(|h| ring_path(h)).collect()))
                    .collect(),
                params: AppliqueParams::default(),
            }];
            return Some(out);
        }
        Look::Foam | Look::Round | Look::Diamond => return None,
    };
    if look.special() == Special::Outline {
        out.tuning = stroke_marks(second.len(), 0);
        out.parts = second;
        return Some(out);
    }
    // The letter with its second color: its columns, and its fills for large
    // lettering.
    let with = |own: &[ObjectKind], tuning: &[PartTuning]| {
        let mut own_marks = tuning.to_vec();
        own_marks.resize(own.len(), PartTuning::default());
        let marks = stroke_marks(second.len(), 1);
        if first {
            ([&second, own].concat(), [marks, own_marks].concat())
        } else {
            ([own, &second].concat(), [own_marks, marks].concat())
        }
    };
    (out.parts, out.tuning) = with(&l.parts, &l.tuning);
    out.fixed = l.fixed;
    if l.parts.iter().any(|p| matches!(p, ObjectKind::Satin { .. })) {
        let fills: Vec<ObjectKind> = area.iter().map(fill_of).collect();
        let (parts, tuning) = with(&fills, &[]);
        out.sizes.push(crate::embfont::LetterSize {
            from_mm: wide,
            parts,
            fixed: false,
            tuning,
        });
    }
    Some(out)
}

/// The settings of `n` lines in the color `color`: they are strokes of the
/// letter, not travel.
fn stroke_marks(n: usize, color: u32) -> Vec<PartTuning> {
    let mark = PartTuning {
        stroke: true,
        color,
        ..Default::default()
    };
    vec![mark; n]
}

/// The gap between two letters of a monogram, as a part of its height.
const FORM_GAP: f64 = 0.035;
/// The width of the middle letter, and where the outer edge of a side letter
/// is, as parts of the height of the monogram.
const MIDDLE_WIDTH: f64 = 0.36;
const SIDE_EDGE: f64 = 0.46;

/// The letters of a monogram font: the capitals of `source` in three forms.
/// The middle letter has the capital height of the font, so the height of the
/// lettering is the height of the monogram.
fn monogram_letters(source: &EmbFont, f: &mut EmbFont, look: Look) {
    let cap = f.cap_height_mm;
    // Half the height of the form at `x` from the middle (both as parts of
    // the height of the monogram).
    let half = |x: f64| match look {
        Look::Round => (0.25 - x * x).max(0.0).sqrt(),
        _ => 0.5 - 0.62 * x.abs(),
    };
    f.letters.retain(|c, _| *c == ' ');
    f.kerning.clear();
    for (c, l) in &source.letters {
        if !c.is_ascii_uppercase() || l.parts.is_empty() {
            continue;
        }
        let boxed = l.parts.iter().filter_map(|p| p.control_bbox()).reduce(BBox::union);
        let Some(b) = boxed.filter(|b| b.width() > 1e-6) else {
            continue;
        };
        let side = MIDDLE_WIDTH / 2.0 + FORM_GAP;
        let forms = [
            (*c, -MIDDLE_WIDTH / 2.0, MIDDLE_WIDTH / 2.0),
            (c.to_ascii_lowercase(), -SIDE_EDGE, -side),
        ];
        let right = char::from_u32(RIGHT_FORMS + (*c as u32 - 'A' as u32)).map(|r| (r, side, SIDE_EDGE));
        for (form, x0, x1) in forms.into_iter().chain(right) {
            // A narrow letter (I) keeps a part of its width.
            let part = (b.width() / (0.5 * cap)).clamp(0.32, 1.0);
            let (x0, x1) = match (form == *c, form.is_ascii_lowercase()) {
                (true, _) => (x0 * part, x1 * part),
                (_, true) => (x1 - (x1 - x0) * part, x1),
                _ => (x0, x0 + (x1 - x0) * part),
            };
            let warp = |p: Point| {
                let u = (p.x - b.min.x) / b.width();
                let v = (p.y - b.min.y) / b.height().max(1e-6);
                let x = x0 + u * (x1 - x0);
                Point::new((x - x0) * cap, -cap / 2.0 + (2.0 * v - 1.0) * half(x) * cap)
            };
            let bend = |parts: &[ObjectKind]| -> Vec<ObjectKind> {
                let mut parts = parts.to_vec();
                for p in &mut parts {
                    fine_lines(p, 0.02 * cap);
                    emb_model::envelope::map_points(p, &warp);
                }
                parts
            };
            f.letters.insert(
                form,
                EmbLetter {
                    advance_mm: (x1 - x0 + FORM_GAP) * cap,
                    parts: bend(&l.parts),
                    fixed: l.fixed,
                    tuning: l.tuning.clone(),
                    fill_parts: bend(&l.fill_parts),
                    sizes: Vec::new(),
                },
            );
        }
    }
    // The columns are as wide as before for each mm of the width: the middle
    // of the columns of the bent letters says where the fill letters start.
    let wide = crate::quality::width_at(f, 0.9).unwrap_or(0.2 * cap);
    let from_mm = (crate::source::MAX_SATIN_MM / wide * cap).clamp(f.min_height_mm, f.max_height_mm);
    f.fill_letters = Some(crate::embfont::FillSizes {
        from_mm,
        min_mm: f.min_height_mm,
    });
}

/// More points on the long straight lines of `kind`, so that they bend.
fn fine_lines(kind: &mut ObjectKind, step: f64) {
    for path in kind.paths_mut() {
        let lines = path.flatten(0.01);
        let mut out = Path::new();
        for pl in lines {
            let mut pts = Vec::new();
            for (a, b) in pl.segments() {
                let n = (a.distance(b) / step).ceil().clamp(1.0, 200.0) as usize;
                pts.extend((0..n).map(|i| a.lerp(b, i as f64 / n as f64)));
            }
            if !pl.closed {
                pts.extend(pl.points.last());
            }
            let Some((first, rest)) = pts.split_first() else {
                continue;
            };
            out = rest.iter().fold(out.move_to(*first), |p, q| p.line_to(*q));
            if pl.closed {
                out = out.close();
            }
        }
        *path = out;
    }
}
