//! Text layout: letters on lines, with kerning, spacing and justification,
//! then on the baseline, with the changes to single letters by hand, then
//! bent by the envelope.

use std::collections::HashMap;
use std::sync::Arc;

use emb_geom::{BBox, Point, Transform};
use emb_model::baseline::{BadgeLine, Follow, MIN_RADIUS_MM};
use emb_model::letter_colors::{FLOURISH_COLOR, UNDERLINE_COLOR};
use emb_model::letter_layout::{MIN_FIT_MM, WIDTH_PERCENT, is_rtl, table_spacing};
use emb_model::{Baseline, FitWay, Justify, Letter, LetterConnection, Lettering, LineLook, ObjectKind, PartTuning};

use crate::gaps::{self, Edges};
use crate::shape::ShapedGlyph;
use crate::shape_letters::ShapesSource;
use crate::shape_letters::{JOIN_MARGIN_MM, nearest_between};
use crate::source::LetterSource;
use crate::style;
use crate::turned::{Choice, NEAR_BASELINE, Way, best_ways, end_of, outline, start_near, turned};

/// A glyph of a letter: the letter of the source, and its place from the
/// start of the letter of the text, in the units of the source.
type Glyph = (u32, f64, f64);

/// A letter on a straight line before justification.
struct Placed {
    index: usize,
    /// The characters of the letter: one, or more for a ligature or a
    /// base with its marks.
    text: String,
    glyphs: Vec<Glyph>,
    x: f64,
    advance: f64,
}

/// The size of the letters of a line.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    /// The capital height, in mm.
    height: f64,
    /// The width of the letters as a factor of the width of the font.
    width: f64,
    /// The space after each letter, in mm.
    spacing: f64,
}

impl Look {
    /// The size that the settings of `l` give to a line with `letters`
    /// letters.
    fn of(l: &Lettering, letters: usize) -> Look {
        Look {
            height: l.height_mm,
            width: l.width_factor(),
            spacing: l.letter_spacing_mm + table_spacing(&l.spacing_table, letters),
        }
    }

    /// The part that a made bold adds on each side of a letter, in mm.
    fn bold_w(&self, l: &Lettering) -> f64 {
        if l.bold { style::bold_width(self.height) } else { 0.0 }
    }
}

/// The number of letters of `line` for the table of spaces: the characters
/// that are not spaces and not marks over the letter before them.
fn letters_in(line: &str) -> usize {
    line.chars()
        .filter(|c| !c.is_whitespace() && unicode_normalization::char::canonical_combining_class(*c) == 0)
        .count()
}

/// The letters of one line of text on a straight line from X = 0.
struct Line {
    placed: Vec<Placed>,
    width: f64,
    /// The spaces between its letters (and words) that get wider with the
    /// spacing.
    gaps: usize,
}

/// The letters of `line` with the size `look`. `base` is the index in the
/// text of its first character, `unit` the height in the units of the
/// source that `look.height` is.
fn place_line(
    l: &Lettering,
    src: &(impl LetterSource + ?Sized),
    line: &str,
    base: usize,
    look: Look,
    unit: f64,
) -> Line {
    let scale = look.height / unit;
    // Along the line, the letters also have the width factor.
    let along = scale * look.width;
    let bold_w = look.bold_w(l);
    if let Some(glyphs) = src.shape(line, l.kerning) {
        // The source shapes the line: ligatures, joined forms, marks, text
        // from right to left.
        return shaped_line(l, src, &glyphs, line, base, look, along);
    }
    let mut placed: Vec<Placed> = Vec::new();
    let mut spaces = 0;
    let mut x = 0.0;
    let mut prev: Option<(u32, char)> = None;
    for (n, c) in line.chars().enumerate() {
        let i = base + n;
        x += l.edit(i).map_or(0.0, |e| e.kern_mm);
        let Some(g) = src.letter(c) else {
            // No letter: a space (if it is one) or nothing.
            if c.is_whitespace() {
                x += src.space() * along + look.spacing;
                spaces += 1;
            }
            prev = None;
            continue;
        };
        if l.kerning
            && let Some((p, before)) = prev
        {
            x += src.kerning(p, g) * along;
            x += src.pair_change(before, c) * along;
        }
        let advance = src.advance(g) * along + 2.0 * bold_w;
        placed.push(Placed {
            index: i,
            text: c.to_string(),
            glyphs: vec![(g, 0.0, 0.0)],
            x,
            advance,
        });
        x += advance + look.spacing;
        prev = Some((g, c));
    }
    Line {
        width: (x - look.spacing).max(0.0),
        gaps: (placed.len() + spaces).saturating_sub(1),
        placed,
    }
}

/// The letters of a line from its shaped glyphs (see [`crate::shape`]):
/// one letter for each cluster, in visual order, with the width of the
/// line. `base` is the index in the text of the first character of the
/// line; `along` the size of a unit of the source along the line, in mm.
fn shaped_line(
    l: &Lettering,
    src: &(impl LetterSource + ?Sized),
    glyphs: &[ShapedGlyph],
    line: &str,
    base: usize,
    look: Look,
    along: f64,
) -> Line {
    let bold_w = look.bold_w(l);
    let chars: Vec<char> = line.chars().collect();
    let mut starts: Vec<usize> = glyphs.iter().map(|g| g.cluster).collect();
    starts.sort_unstable();
    starts.dedup();
    let embroidery = src.font_ref().kind == emb_model::FontKind::Embroidery;
    let mut placed: Vec<Placed> = Vec::new();
    // The pen in the units of the source, and the space that the spacing,
    // the kerning by hand and the made bold add, in mm.
    let (mut pen, mut extra) = (0.0, 0.0);
    let mut i = 0;
    while i < glyphs.len() {
        let cluster = glyphs[i].cluster;
        let group: Vec<&ShapedGlyph> = glyphs[i..].iter().take_while(|g| g.cluster == cluster).collect();
        i += group.len();
        let index = base + cluster;
        extra += l.edit(index).map_or(0.0, |e| e.kern_mm);
        let width: f64 = group.iter().map(|g| g.advance).sum();
        let end = if embroidery {
            // One letter for one character: a character with no letter (a
            // vowel point) is no part of the letter before it, so the program
            // can say that it does not sew (P32).
            cluster + 1
        } else {
            starts.iter().find(|s| **s > cluster).copied().unwrap_or(chars.len())
        };
        let text: String = chars[cluster.min(chars.len())..end.min(chars.len())].iter().collect();
        if l.kerning
            && let Some(before) = placed.last()
        {
            // The pair in the order of the text (a line from right to left
            // has the next letter of the text at the left).
            let (a, b) = if before.index < index {
                (before.text.chars().last(), text.chars().next())
            } else {
                (text.chars().last(), before.text.chars().next())
            };
            if let (Some(a), Some(b)) = (a, b) {
                extra += src.pair_change(a, b) * along;
            }
        }
        placed.push(Placed {
            index,
            text,
            // Glyph 0 is the sign for a character that the font does not
            // have: it does not sew.
            glyphs: group
                .iter()
                .filter(|g| g.letter != 0)
                .map(|g| (g.letter, g.x - pen, g.y))
                .collect(),
            x: pen * along + extra,
            advance: width * along + 2.0 * bold_w,
        });
        pen += width;
        extra += 2.0 * bold_w + look.spacing;
    }
    let width = if placed.is_empty() {
        0.0
    } else {
        (pen * along + extra - look.spacing).max(0.0)
    };
    Line {
        width,
        gaps: placed.len().saturating_sub(1),
        placed,
    }
}

/// The most that a line takes from the space after each letter to be shorter,
/// as a part of the capital height. Letters that are near to each other in
/// the font give less ([`Fitter::least`]).
const TIGHTEST: f64 = 0.035;

/// `line` with more space between its letters so that it is `target` mm
/// long ([`Justify::Full`]). A line with one letter stays as it is; a line
/// that is too long gets less space, down to [`Fitter::least`].
fn justified<S: LetterSource + ?Sized>(line: Line, look: Look, target: f64, fitter: &Fitter<S>) -> Line {
    if line.gaps == 0 || !(target.is_finite() && target > 0.0) {
        return line;
    }
    let mut more = (target - line.width) / line.gaps as f64;
    if more < 0.0 {
        more = more.max(fitter.least(look, look.spacing) - look.spacing);
    }
    if more.abs() < 1e-9 {
        return line;
    }
    fitter.place(Look {
        spacing: look.spacing + more,
        ..look
    })
}

/// What the layout makes of a lettering.
pub struct Laid {
    /// The letters in lettering space.
    pub letters: Vec<Letter>,
    /// The text box that the envelope bends: from the start of the first
    /// letter to the end of the last one, from the capital height of the
    /// first line to the baseline of the last line. `None` with no envelope.
    pub envelope_box: Option<BBox>,
    /// The size of the lines that a fit changed ([`Lettering::lines`]).
    pub lines: Vec<LineLook>,
}

/// The letters of `l` in lettering space (see `emb_model::lettering`). The
/// parts have the settings of the source; [`Lettering::set_letters`]
/// applies the placement and the settings of the object.
pub fn layout(l: &Lettering, src: &(impl LetterSource + ?Sized)) -> Vec<Letter> {
    lay_out(l, src).letters
}

/// A line of the text on its baseline.
struct SetLine {
    line: Line,
    look: Look,
    /// Down from the baseline, in mm.
    y: f64,
    baseline: Baseline,
}

/// The lines of the text at their size, with the fit, the badge and the
/// full justification of `l`.
fn set_lines(l: &Lettering, src: &(impl LetterSource + ?Sized), lines: &[&str], bases: &[usize]) -> Vec<SetLine> {
    let unit = height_unit(src, &l.text, l.character_height);
    let step_of = |height: f64| src.line_height() * (height / unit) * l.line_spacing.max(0.0);
    let looks: Vec<Look> = lines.iter().map(|line| Look::of(l, letters_in(line))).collect();
    // A line that gets a length of its own has no spaces at its ends.
    let trim = l.fit.is_some() || l.justify == Justify::Full || l.baseline.is_badge();
    let fitter = |k: usize| {
        let text = lines[k];
        let (text, skip) = if trim {
            let rest = text.trim_start();
            (rest.trim_end(), text.chars().count() - rest.chars().count())
        } else {
            (text, 0)
        };
        Fitter {
            l,
            src,
            text,
            base: bases[k] + skip,
            unit,
        }
    };
    if let Baseline::Badge {
        rx_mm,
        ry_mm,
        middle_percent,
    } = l.baseline
    {
        let blank: Vec<bool> = lines.iter().map(|t| t.trim().is_empty()).collect();
        return badge_lines(l, (rx_mm, ry_mm), middle_percent, (&looks, &blank), fitter, step_of);
    }
    let fit = l.fit.filter(|f| f.length_mm.is_finite());
    let mut set: Vec<(Line, Look)> = (0..lines.len())
        .map(|k| match fit {
            Some(f) => fitter(k).fit(looks[k], f.length_mm.max(MIN_FIT_MM), f.way, f.only_longer, None),
            None => (fitter(k).place(looks[k]), looks[k]),
        })
        .collect();
    if l.justify == Justify::Full {
        let widest = set.iter().map(|x| x.0.width).fold(0.0, f64::max);
        let target = l.baseline.path_length().filter(|_| fit.is_none()).unwrap_or(widest);
        set = set
            .into_iter()
            .enumerate()
            .map(|(k, (line, look))| (justified(line, look, target, &fitter(k)), look))
            .collect();
    }
    // The lines are as far apart as the size of the lower one asks for.
    let line_step = step_of(l.height_mm);
    let even = set.iter().all(|x| x.1.height == l.height_mm);
    let mut below = 0.0;
    set.into_iter()
        .enumerate()
        .map(|(k, (line, look))| {
            if k > 0 {
                below += step_of(look.height);
            }
            SetLine {
                line,
                look,
                y: if even { k as f64 * line_step } else { below },
                baseline: l.baseline.clone(),
            }
        })
        .collect()
}

/// The space between the straight lines of a badge and its ring at each
/// side, as a factor of the height of the line.
const BADGE_MARGIN: f64 = 0.4;

/// The lines of a badge ([`Baseline::Badge`]): each line gets smaller or
/// narrower when it is longer than its place, so the three parts keep their
/// places with each text.
fn badge_lines<'a, S: LetterSource + ?Sized + 'a>(
    l: &Lettering,
    (rx, ry): (f64, f64),
    middle_percent: f64,
    (looks, blank): (&[Look], &[bool]),
    fitter: impl Fn(usize) -> Fitter<'a, S>,
    step_of: impl Fn(f64) -> f64,
) -> Vec<SetLine> {
    let way = l.fit.map_or(FitWay::default(), |f| f.way);
    let n = looks.len();
    let percent = if middle_percent.is_finite() {
        middle_percent.clamp(10.0, 1000.0)
    } else {
        100.0
    };
    let middle = l.height_mm * percent / 100.0;
    // The lines from the first to the last that has text: a line break after
    // the text (a push of Enter) does not move it.
    let full = |k: &usize| !blank[*k];
    let start = (1..n.saturating_sub(1)).find(full).unwrap_or(1);
    let end = (1..n.saturating_sub(1)).rfind(full).unwrap_or(start);
    let step = step_of(middle);
    // The capital letters of the block are in the middle of the oval.
    let first = -((end - start) as f64 * step + middle) / 2.0 + middle;
    (0..n)
        .map(|k| match BadgeLine::of(k, n) {
            BadgeLine::Middle => {
                let y = first + (k as f64 - start as f64) * step;
                let far = y.abs().max((y - middle).abs()) / ry.max(MIN_RADIUS_MM);
                let chord = 2.0 * rx.max(MIN_RADIUS_MM) * (1.0 - far * far).max(0.04).sqrt();
                let look = Look {
                    height: middle,
                    ..looks[k]
                };
                let room = (chord - 2.0 * BADGE_MARGIN * middle).max(chord * 0.3);
                let (line, look) = fitter(k).fit(look, room, way, true, None);
                SetLine {
                    line,
                    look,
                    // Smaller letters are in the middle of their place.
                    y: y - (middle - look.height) / 2.0,
                    baseline: Baseline::Straight,
                }
            }
            part => {
                let bottom = part == BadgeLine::Bottom;
                let arc = |height: f64| l.baseline.badge_arc(bottom, l.height_mm, height);
                let mut baseline = arc(l.height_mm);
                // The least space between the letters, as a part of their
                // height: on the sharp parts of the ring, the letters come
                // near to each other at their tops or at their feet.
                let mut floor = f64::NEG_INFINITY;
                if bottom {
                    // The tops of the letters are nearer to each other than
                    // their feet: more space, as if the text were as long
                    // half way up the letters.
                    let line = fitter(k).place(looks[k]);
                    let feet = (rx.max(MIN_RADIUS_MM) + ry.max(MIN_RADIUS_MM)) / 2.0 + l.height_mm;
                    if line.gaps > 0 && line.width.is_finite() {
                        let more = line.width / line.gaps as f64 * l.height_mm / (2.0 * feet);
                        floor = (looks[k].spacing + more) / l.height_mm.max(1e-9);
                    }
                }
                let mut out = None;
                // A smaller line is on another arc of the ring, and its
                // letters are at other places: again with its length.
                for _ in 0..8 {
                    let room = baseline.sweep_length().unwrap_or(0.0).max(MIN_FIT_MM);
                    let (line, look) = fitter(k).fit(looks[k], room, way, true, Some(floor));
                    baseline = arc(look.height);
                    let need = fitter(k).least_on(look, looks[k].spacing, &baseline) / look.height.max(1e-9);
                    let done = need <= look.spacing / look.height.max(1e-9) + 1e-6;
                    let same = out.as_ref().is_some_and(|(_, was): &(Line, Look)| {
                        (was.height - look.height).abs() < 1e-3 && (was.width - look.width).abs() < 1e-4
                    });
                    out = Some((line, look));
                    if done && same {
                        break;
                    }
                    if !done {
                        floor = floor.max(need);
                    }
                }
                let (line, look) = out.expect("made in the loop");
                SetLine {
                    line,
                    look,
                    y: 0.0,
                    baseline,
                }
            }
        })
        .collect()
}

/// The narrowest and the widest letters that a fit makes, as a factor of
/// their width: outside of it, the shapes of the letters look wrong.
const FIT_WIDTH: (f64, f64) = (0.7, 1.6);
/// The smallest letters that a fit makes, in mm.
const FIT_LEAST_MM: f64 = 0.5;
/// A line that is this near its length fits, in mm.
const FIT_NEAR_MM: f64 = 0.005;

/// The sides of the letters `placed`, each from its start on the baseline.
/// `None` for one with nothing to sew.
fn letter_edges(
    l: &Lettering,
    src: &(impl LetterSource + ?Sized),
    placed: &[Placed],
    look: Look,
    unit: f64,
) -> Vec<Option<Edges>> {
    // The same letter comes more times in a line.
    let mut made: HashMap<&str, Option<Edges>> = HashMap::new();
    let one = |p: &Placed| {
        let (mut parts, ..) = letter_parts(l, src, &p.glyphs, &p.text, l.edit(p.index), look, unit);
        let w = look.bold_w(l);
        if w > 0.0 {
            parts
                .iter_mut()
                .for_each(|q| q.transform(&Transform::translate(w, 0.0)));
        }
        Edges::of(&parts, look.height)
    };
    placed
        .iter()
        .map(|p| {
            // An edit or joined forms can make another shape of it.
            if l.edit(p.index).is_some() || p.glyphs.len() != 1 || !p.text.is_ascii() {
                return one(p);
            }
            made.entry(p.text.as_str()).or_insert_with(|| one(p)).clone()
        })
        .collect()
}

/// A line that fits in a length (ADR 0292).
struct Fitter<'a, S: LetterSource + ?Sized> {
    l: &'a Lettering,
    src: &'a S,
    text: &'a str,
    base: usize,
    unit: f64,
}

/// A step of a fit.
#[derive(Clone, Copy, PartialEq)]
enum FitStep {
    Spacing,
    Width,
    /// In the size range of the font.
    Size,
    /// Below the size range: the text fits, and the size warning shows.
    AnySize,
}

impl<S: LetterSource + ?Sized> Fitter<'_, S> {
    fn place(&self, look: Look) -> Line {
        place_line(self.l, self.src, self.text, self.base, look, self.unit)
    }

    /// The sides of the letters of `line`, and the transform of each letter from
    /// its start: `None` for one with nothing to sew.
    fn edges(&self, line: &Line, look: Look) -> Vec<Option<Edges>> {
        letter_edges(self.l, self.src, &line.placed, look, self.unit)
    }

    /// The least space after each letter with which the letters of a straight
    /// line do not come too near to each other, for a line whose own space
    /// is `own`: from the real shapes of the letters (ADR 0298). Two letters
    /// that touch in the font (a script) stay as they are.
    fn least(&self, look: Look, own: f64) -> f64 {
        let base = own.min(0.0);
        let line = self.place(Look { spacing: base, ..look });
        let edges = self.edges(&line, look);
        let clear = gaps::clear(look.height);
        let mut most = TIGHTEST * look.height;
        for (k, p) in line.placed.windows(2).enumerate() {
            if let (Some(a), Some(b)) = (&edges[k], &edges[k + 1]) {
                let at = |p: &Placed| Transform::translate(p.x, 0.0);
                most = most.min(a.gap(&at(&p[0]), b, &at(&p[1])) - clear);
            }
        }
        base - most.max(0.0)
    }

    /// As [`Self::least`], for a line with its middle at the start of
    /// `baseline`: there the letters turn to each other.
    fn least_on(&self, look: Look, own: f64, baseline: &Baseline) -> f64 {
        let at = |spacing: f64| self.place(Look { spacing, ..look });
        let line = at(own);
        if line.gaps == 0 || !line.width.is_finite() {
            return own;
        }
        let edges = self.edges(&line, look);
        let clear = gaps::clear(look.height);
        let flat = |p: &Placed| Transform::translate(p.x, 0.0);
        // The space that each pair must keep.
        let pairs: Vec<(usize, f64)> = (1..line.placed.len())
            .filter_map(|k| {
                let (a, b) = (edges[k - 1].as_ref()?, edges[k].as_ref()?);
                let gap = a.gap(&flat(&line.placed[k - 1]), b, &flat(&line.placed[k]));
                Some((k, gap.min(clear)))
            })
            .collect();
        let mut spacing = look.spacing.max(own);
        let least = 0.002 * look.height;
        for _ in 0..40 {
            let line = at(spacing);
            let on = |p: &Placed| {
                let (x, half) = (p.x - line.width / 2.0, p.advance / 2.0);
                Transform::translate(x, 0.0).then(baseline.letter_transform(x + half, 0.0, half))
            };
            let mut less = 0.0_f64;
            for &(k, want) in &pairs {
                if let (Some(a), Some(b)) = (&edges[k - 1], &edges[k]) {
                    less = less.max(want - a.gap(&on(&line.placed[k - 1]), b, &on(&line.placed[k])));
                }
            }
            if less <= least || spacing > own + 3.0 * look.height {
                break;
            }
            spacing += less.min(look.height);
        }
        spacing
    }

    /// The space at the two sides of `line` that has no stitches: the side
    /// spaces of its first and its last letter.
    fn sides(&self, line: &Line, look: Look) -> f64 {
        let ink = |p: &Placed| {
            let edit = self.l.edit(p.index);
            let (parts, ..) = letter_parts(self.l, self.src, &p.glyphs, &p.text, edit, look, self.unit);
            parts.iter().filter_map(|q| q.control_bbox()).reduce(BBox::union)
        };
        let w = look.bold_w(self.l);
        let left = line.placed.first().and_then(|p| ink(p).map(|b| b.min.x + w));
        let right = line
            .placed
            .last()
            .and_then(|p| ink(p).map(|b| p.advance - (b.max.x + w)));
        left.unwrap_or(0.0) + right.unwrap_or(0.0)
    }

    /// The length of the stitches of the line with `look`.
    fn length(&self, look: Look) -> f64 {
        let line = self.place(look);
        line.width - self.sides(&line, look)
    }

    /// The line with the size that makes it `target` mm long: first in the
    /// way that the user selected, then in the other ways, each in its
    /// limits, so that the letters can sew.
    ///
    /// `floor`, for a line on an arc of a badge: the least space after each
    /// letter as a part of the height ([`Self::least_on`]).
    fn fit(&self, start: Look, target: f64, way: FitWay, only_longer: bool, floor: Option<f64>) -> (Line, Look) {
        // The space `s` at another size: never below the floor.
        let above = |s: f64, height: f64| floor.map_or(s, |f| s.max(f * height));
        // Less space of the user is for letters of the size of `start`.
        let own = |look: Look| {
            let k = (look.width / start.width).min(1.0) * (look.height / start.height).min(1.0);
            if start.spacing < 0.0 && k.is_finite() {
                start.spacing * k
            } else {
                start.spacing
            }
        };
        let mut look = Look {
            spacing: above(start.spacing, start.height),
            ..start
        };
        let mut length = self.length(look);
        let done = |length: f64| (length - target).abs() <= FIT_NEAR_MM;
        if self.place(look).placed.is_empty() || done(length) || (only_longer && length <= target) {
            return (self.place(look), look);
        }
        let range = self.src.size_range(self.l.stitch);
        let shorter = length > target;
        let steps: &[FitStep] = match (way, shorter) {
            (FitWay::Spacing, true) => &[FitStep::Spacing, FitStep::Width, FitStep::Size, FitStep::AnySize],
            (FitWay::Width, true) => &[FitStep::Width, FitStep::Spacing, FitStep::Size, FitStep::AnySize],
            (FitWay::Size, true) => &[FitStep::Size, FitStep::Width, FitStep::Spacing, FitStep::AnySize],
            (FitWay::Spacing, false) => &[FitStep::Spacing, FitStep::Width, FitStep::Size],
            (FitWay::Width, false) => &[FitStep::Width, FitStep::Spacing, FitStep::Size],
            (FitWay::Size, false) => &[FitStep::Size, FitStep::Spacing, FitStep::Width],
        };
        for step in steps {
            match step {
                FitStep::Spacing => {
                    let gaps = self.place(look).gaps;
                    if gaps == 0 {
                        continue;
                    }
                    let least = match floor {
                        Some(f) => start.spacing.max(f * look.height),
                        None if length > target => self.least(look, own(look)),
                        None => f64::NEG_INFINITY,
                    };
                    look.spacing = (look.spacing + (target - length) / gaps as f64).max(least);
                }
                FitStep::Width => {
                    let (lo, hi) = if shorter {
                        (FIT_WIDTH.0, 1.0)
                    } else {
                        (1.0, FIT_WIDTH.1)
                    };
                    let most = |f: f64| (look.width * f).clamp(WIDTH_PERCENT.0 / 100.0, WIDTH_PERCENT.1 / 100.0);
                    // The space that the fit took off, and less space of the
                    // user, gets smaller with the letters.
                    let (old, less) = (look, (look.spacing - start.spacing.max(0.0)).min(0.0));
                    let of = |width: f64| Look {
                        width,
                        spacing: old.spacing - less + less * width / old.width,
                        ..old
                    };
                    look = of(solve(|w| self.length(of(w)), most(lo), most(hi), target));
                }
                FitStep::Size | FitStep::AnySize => {
                    let narrow = look.width.min(1.0);
                    let (lo, hi) = range.map_or((look.height, look.height), |(lo, hi)| (lo / narrow, hi));
                    let (lo, hi) = match step {
                        FitStep::AnySize => (FIT_LEAST_MM.min(look.height), look.height),
                        _ if shorter => (lo.min(look.height), look.height),
                        _ => (look.height, hi.max(look.height)),
                    };
                    // The space that the fit took off is a part of the
                    // height.
                    let less = match floor {
                        Some(_) => look.spacing - start.spacing,
                        None => (look.spacing - start.spacing.max(0.0)).min(0.0),
                    };
                    let old = look;
                    let of = |height: f64| Look {
                        height,
                        spacing: above(old.spacing - less + less * height / old.height, height),
                        ..old
                    };
                    look = of(solve(|h| self.length(of(h)), lo, hi, target));
                }
            }
            length = self.length(look);
            if done(length) {
                break;
            }
        }
        // Narrow letters with less space of their own (a file or a user can
        // set it) can come too near: then the whole line gets smaller.
        if shorter && floor.is_none() {
            let least = self.least(look, own(look));
            if look.spacing < least - 1e-3 {
                look.spacing = least;
                let old = look;
                let of = |height: f64| Look {
                    height,
                    spacing: old.spacing * height / old.height,
                    ..old
                };
                look = of(solve(
                    |h| self.length(of(h)),
                    FIT_LEAST_MM.min(old.height),
                    old.height,
                    target,
                ));
            }
        }
        (self.place(look), look)
    }
}

/// The value from `lo` to `hi` where `f`, which goes up with it, is
/// `target`; the nearest end if it is not between them.
fn solve(f: impl Fn(f64) -> f64, lo: f64, hi: f64, target: f64) -> f64 {
    let (mut a, mut b) = (lo, hi);
    let (mut fa, mut fb) = (f(a) - target, f(b) - target);
    if fa >= 0.0 {
        return a;
    }
    if fb <= 0.0 {
        return b;
    }
    // The secant rule with a weight for an end that stays (Illinois).
    let mut x = b;
    let mut last = 0;
    for _ in 0..40 {
        x = (a * fb - b * fa) / (fb - fa);
        let fx = f(x) - target;
        if fx.abs() <= FIT_NEAR_MM / 2.0 {
            break;
        }
        if fx < 0.0 {
            (a, fa) = (x, fx);
            if last == -1 {
                fb /= 2.0;
            }
            last = -1;
        } else {
            (b, fb) = (x, fx);
            if last == 1 {
                fa /= 2.0;
            }
            last = 1;
        }
    }
    x
}

/// The space between two upright letters that stand one over the other, as
/// a factor of the capital height.
const UPRIGHT_OVER: f64 = 0.15;

/// More space at the sides of upright letters, as a factor of the capital
/// height.
const UPRIGHT_SIDE: f64 = 0.05;

/// The steps along the baseline to look for the place of an upright letter.
const UPRIGHT_STEPS: usize = 200;

/// The places of the middles of upright letters along their baseline (ADR
/// 0292): each letter is so far from the letter before it that the two do
/// not touch, side by side or one over the other. `placed` is in visual
/// order, and `edges` has the real shapes: the lower part of a "p" needs
/// more space than a capital letter (ADR 0298).
fn upright_places(
    placed: &[Placed],
    edges: &[Option<Edges>],
    follow: &Follow,
    y: f64,
    height: f64,
    justify: Justify,
    path: Option<f64>,
) -> Vec<f64> {
    let flat = |p: &Placed| Transform::translate(p.x, 0.0);
    // The space that each letter has to the one before it on a straight line.
    let gaps: Vec<f64> = (0..placed.len())
        .map(
            |i| match (i.checked_sub(1).and_then(|k| edges[k].as_ref()), &edges[i]) {
                (Some(a), Some(b)) => a
                    .gap(&flat(&placed[i - 1]), b, &flat(&placed[i]))
                    .min(gaps::clear(height)),
                _ => f64::NEG_INFINITY,
            },
        )
        .collect();
    let walk = |start: f64| -> Vec<f64> {
        let mut out: Vec<f64> = Vec::with_capacity(placed.len());
        for (i, p) in placed.iter().enumerate() {
            let half = p.advance / 2.0;
            let Some((&at, q)) = out.last().zip(i.checked_sub(1).map(|k| &placed[k])) else {
                out.push(start + p.x + half);
                continue;
            };
            // On a slope, the corners of the letters come near: a little
            // more space than on a straight line.
            let side = p.x + half - (q.x + q.advance / 2.0) + UPRIGHT_SIDE * height;
            // Down or up from the letter before, with the space of the text.
            let apart = UPRIGHT_OVER * height + (p.x - q.x - q.advance).max(0.0);
            let (down, up) = match (&edges[i - 1], &edges[i]) {
                (Some(a), Some(b)) => (a.bbox.max.y - b.bbox.min.y + apart, b.bbox.max.y - a.bbox.min.y + apart),
                _ => (height + apart, height + apart),
            };
            let from = follow.frame(at, y, half).0;
            let clear = |d: f64| {
                let v = follow.frame(at + d, y, half).0 - from;
                if v.y >= down || -v.y >= up {
                    return true;
                }
                if v.x.abs() < side - 1e-9 {
                    return false;
                }
                // Side by side: the shapes at their other heights.
                let (Some(a), Some(b)) = (&edges[i - 1], &edges[i]) else {
                    return true;
                };
                let (ta, tb) = (
                    Transform::translate(-q.advance / 2.0, 0.0),
                    Transform::translate(v.x - half, v.y),
                );
                let gap = if v.x >= 0.0 {
                    a.gap(&ta, b, &tb)
                } else {
                    b.gap(&tb, a, &ta)
                };
                gap >= gaps[i].min(gaps::clear(height))
            };
            let first = side.min(down).min(up).max(0.0);
            // A tight turn can have no such place: then the letters are a
            // little nearer to each other.
            let most = first + 4.0 * (side.abs() + down.max(up).max(0.0));
            // A number of steps and not a length: also a damaged file with
            // very large spaces comes to an end.
            let step = (0.05 * height.max(0.1)).max((most - first) / UPRIGHT_STEPS as f64);
            let found = (0..=UPRIGHT_STEPS)
                .map(|k| first + step * k as f64)
                .take_while(|d| *d < most)
                .find(|d| clear(*d));
            let d = match found {
                None => side.max(0.0),
                Some(d) if d > first => {
                    let (mut lo, mut hi) = (d - step, d);
                    for _ in 0..12 {
                        let mid = (lo + hi) / 2.0;
                        if clear(mid) { hi = mid } else { lo = mid }
                    }
                    hi
                }
                Some(d) => d,
            };
            out.push(at + d);
        }
        out
    };
    let Some((first, last)) = placed.first().zip(placed.last()) else {
        return Vec::new();
    };
    let mut start = 0.0;
    let mut out = walk(start);
    // The length changes with the place on the curve: some rounds.
    for _ in 0..6 {
        let (a, b) = (out[0] - first.advance / 2.0, out[out.len() - 1] + last.advance / 2.0);
        let want = match (justify, path) {
            (Justify::Left, _) => 0.0,
            (Justify::Right, len) => len.unwrap_or(0.0) - (b - a),
            (Justify::Center | Justify::Full, len) => (len.unwrap_or(0.0) - (b - a)) / 2.0,
        };
        let more = want - a;
        if more.abs() < 1e-3 {
            break;
        }
        start += more;
        out = walk(start);
    }
    out
}

/// Lays out `l` with the letters of `src`.
pub fn lay_out(l: &Lettering, src: &(impl LetterSource + ?Sized)) -> Laid {
    let plain = |(letters, envelope_box)| Laid {
        letters,
        envelope_box,
        lines: Vec::new(),
    };
    // Lettering from shapes takes its letters from the shapes, not from
    // `src` (ADR 0182).
    if let Some(shapes) = l.shapes.as_deref() {
        return plain(shapes_layout(l, &ShapesSource::new(shapes)));
    }
    if l.direction.is_stacked() {
        return plain((stacked(l, src), None));
    }
    let unit = height_unit(src, &l.text, l.character_height);
    let lines: Vec<&str> = l.text.split('\n').collect();
    // The index in the text of the first character of each line.
    let mut bases = Vec::with_capacity(lines.len());
    let mut index = 0;
    for line in &lines {
        bases.push(index);
        // The line break too.
        index += line.chars().count() + 1;
    }
    let set = set_lines(l, src, &lines, &bases);
    let widest = set.iter().map(|x| x.line.width).fold(0.0, f64::max);
    let top = set.first().map_or(l.height_mm, |x| x.look.height);
    let order = l.line_sequence();
    let mut sizes = Vec::new();
    let mut letters = Vec::new();
    // The text box for the envelope.
    let mut span: Option<(f64, f64)> = None;
    let mut bottom = 0.0;
    for (line_no, set) in set.into_iter().enumerate() {
        let SetLine {
            line,
            look,
            y,
            baseline,
        } = set;
        let bold_w = look.bold_w(l);
        let was = Look::of(l, letters_in(lines[line_no]));
        if look != was && !line.placed.is_empty() {
            sizes.push(LineLook {
                line: line_no,
                height_mm: look.height,
                width_percent: look.width * 100.0,
                spacing_mm: look.spacing - was.spacing,
            });
        }
        let Line {
            mut placed,
            width,
            gaps,
        } = line;
        let justify = if l.baseline.is_badge() {
            Justify::Center
        } else {
            l.justify
        };
        let path_length = baseline.path_length();
        let shift = match (justify, path_length) {
            (Justify::Left, _) => 0.0,
            (Justify::Center, None) => -width / 2.0,
            (Justify::Right, None) => -width,
            (Justify::Center, Some(len)) => (len - width) / 2.0,
            (Justify::Right, Some(len)) => len - width,
            // On a curve, the text is in the middle of it. A line of one
            // letter is in the middle of the others.
            (Justify::Full, None) if baseline.is_straight() => {
                if gaps == 0 {
                    (widest - width) / 2.0
                } else {
                    0.0
                }
            }
            (Justify::Full, None) => -width / 2.0,
            (Justify::Full, Some(len)) => (len - width) / 2.0,
        };
        // Upright letters: the place of the middle of each one.
        let upright: Option<Vec<(usize, f64)>> =
            (l.upright && !baseline.is_straight() && !l.baseline.is_badge()).then(|| {
                let at = upright_places(
                    &placed,
                    &letter_edges(l, src, &placed, look, unit),
                    &baseline.follow(),
                    y,
                    look.height,
                    justify,
                    path_length,
                );
                placed.iter().map(|p| p.index).zip(at).collect()
            });
        // The underline goes from the start of the first letter to the end
        // of the last one.
        let line_span = placed
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let x = upright.as_ref().map_or(p.x + shift, |v| v[i].1 - p.advance / 2.0);
                (x, x + p.advance)
            })
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
        // The letters sew in the order of the text: text from right to
        // left sews from its right end.
        placed.sort_by_key(|p| p.index);
        // A line that sews against its script, or joins along the baseline.
        let back = order.is_some() && l.sews_back(line_no);
        let routes = if back || l.connection == LetterConnection::Baseline {
            let rtl = emb_model::letter_layout::line_is_rtl(lines[line_no]);
            other_routes(l, src, &placed, look, unit, rtl, back)
        } else {
            HashMap::new()
        };
        // The flourishes are letters with no text, as the underline: those at
        // the start of the line sew before its letters.
        let color_of = |color: u32, parts: usize| {
            let tune = PartTuning {
                color,
                ..Default::default()
            };
            l.color_thread(color).map_or(Vec::new(), |_| vec![tune; parts])
        };
        let ornament = |parts: Vec<emb_model::SatinGeometry>| Letter {
            tuning: color_of(FLOURISH_COLOR, parts.len()),
            text: String::new(),
            line: line_no,
            index: bases[line_no] + lines[line_no].chars().count(),
            frame: Transform::IDENTITY,
            center: Point::new(line_span.map_or(0.0, |(a, b)| (a + b) / 2.0), y),
            parts: parts
                .into_iter()
                .map(|geometry| ObjectKind::Satin {
                    geometry,
                    params: l.satin.clone(),
                })
                .collect(),
            fixed: false,
        };
        let mut depth = 0.0_f64;
        let flourish = |depth: f64| match (&l.flourish, line_span) {
            (Some(f), Some(span)) => crate::flourish::columns(&baseline, y, span, look.height, depth, f),
            _ => Default::default(),
        };
        let first = flourish(0.0).0;
        if !first.is_empty() {
            letters.push(ornament(first));
        }
        for p in placed {
            let edit = l.edit(p.index);
            let text = p.text;
            let route = routes.get(&p.index).map(|r| r.as_ref());
            let (mut parts, fixed, tuning) = letter_parts_routed(l, src, &p.glyphs, &text, edit, look, unit, route);
            if parts.is_empty() {
                continue;
            }
            if bold_w > 0.0 {
                // The letter starts after its left side.
                for q in &mut parts {
                    q.transform(&Transform::translate(bold_w, 0.0));
                }
            }
            if l.flourish.is_some() {
                let low = parts.iter().filter_map(|q| q.control_bbox()).map(|b| b.max.y);
                depth = low.fold(depth, f64::max);
            }
            let half = p.advance / 2.0;
            let at = upright
                .as_ref()
                .and_then(|v| v.iter().find(|x| x.0 == p.index))
                .map(|x| x.1);
            let px = at.map_or(p.x + shift, |c| c - half);
            let frame = if at.is_some() {
                let q = baseline.frame(px + half, y, half).0;
                Transform::translate(q.x - half, q.y)
            } else {
                Transform::translate(px, y).then(baseline.letter_transform(px + half, y, half))
            };
            let center = Point::new(half, -look.height / 2.0);
            let t = edit.map_or(Transform::IDENTITY, |e| e.transform(center)).then(frame);
            for q in &mut parts {
                q.transform(&t);
            }
            let (x0, x1) = span.map_or((px, px + p.advance), |(a, b)| (a.min(px), b.max(px + p.advance)));
            span = Some((x0, x1));
            bottom = y;
            letters.push(Letter {
                text,
                line: line_no,
                index: p.index,
                frame,
                center,
                parts,
                fixed,
                tuning,
            });
        }
        let last = flourish(depth).1;
        if !last.is_empty() {
            letters.push(ornament(last));
        }
        // The underline is a letter with no text, at the index of the line
        // break (no edit uses that index).
        if let (Some(u), Some((x0, x1))) = (&l.underline, line_span)
            && let Some(geometry) = style::underline(&baseline, y, x0, x1, u)
        {
            letters.push(Letter {
                text: String::new(),
                line: line_no,
                index: bases[line_no] + lines[line_no].chars().count(),
                frame: Transform::IDENTITY,
                center: Point::new((x0 + x1) / 2.0, y),
                parts: vec![ObjectKind::Satin {
                    geometry,
                    params: l.satin.clone(),
                }],
                fixed: false,
                tuning: color_of(UNDERLINE_COLOR, 1),
            });
        }
    }
    let warp = !l.envelope.is_none() && l.baseline.is_straight();
    let b = span
        .filter(|_| warp)
        .map(|(x0, x1)| BBox::new(Point::new(x0, -top), Point::new(x1, bottom)));
    if let Some(b) = &b {
        for q in letters.iter_mut().flat_map(|x| x.parts.iter_mut()) {
            l.envelope.warp_kind(b, q);
        }
    }
    // After the envelope: the columns as they sew (a column across the
    // stretch is wider; the audit of 2026-11-26, as ADR 0181 for the fonts
    // with columns and fills).
    auto_stitches(l, src, &mut letters);
    Laid {
        letters,
        envelope_box: b,
        lines: sizes,
    }
}

/// The letters of lettering from shapes (ADR 0182): each letter at its
/// place, the height scales all of it. The edits of single letters, made
/// bold and italic, mitre corners, the envelope and the Auto stitch of the
/// columns apply as for a font. The envelope bends the box from the
/// capital height over the first baseline to the last baseline, as for a
/// font. The text, the spacing, the baseline and the direction of the
/// lettering are not used.
fn shapes_layout(l: &Lettering, src: &ShapesSource) -> (Vec<Letter>, Option<BBox>) {
    let shapes = src.shapes();
    let unit = shapes.height_mm.max(1e-9);
    let k = l.height_mm / unit;
    // The letters stay at their places: no width and no spacing.
    let look = Look {
        height: l.height_mm,
        width: 1.0,
        spacing: 0.0,
    };
    let slant = style::slant(l.italic, l.slant());
    let text = emb_model::SHAPE_CHAR.to_string();
    let mut letters = Vec::new();
    let mut span: Option<BBox> = None;
    // The first and the last baseline.
    let mut lines: Option<(f64, f64)> = None;
    // In the order in which they sew: a line can sew from right to left
    // (ADR 0221). Each letter keeps its index.
    for i in shapes.sewing_order() {
        let shape = &shapes.letters[i];
        let Some(b) = shape.bbox() else { continue };
        let edit = l.edit(i);
        let (mut parts, fixed, tuning) = letter_parts(l, src, &[(i as u32, 0.0, 0.0)], &text, edit, look, unit);
        if parts.is_empty() {
            continue;
        }
        let frame = Transform::translate(shape.at.x * k, shape.at.y * k);
        let center = b.center() * k;
        let mut t = edit.map_or(Transform::IDENTITY, |e| e.transform(center)).then(frame);
        if let Some(slant) = slant {
            // `letter_parts` slants about y = 0, the bottom of the box of
            // the letter: the letters with descenders slant about their
            // baseline as the other letters do.
            t = Transform::translate(-slant.c * shape.baseline * k, 0.0).then(t);
        }
        for q in &mut parts {
            q.transform(&t);
        }
        let placed = BBox::new(frame.apply(b.min * k), frame.apply(b.max * k));
        span = Some(span.map_or(placed, |x| x.union(placed)));
        let base = (shape.at.y + shape.baseline) * k;
        lines = Some(lines.map_or((base, base), |(a, z)| (a.min(base), z.max(base))));
        letters.push(Letter {
            text: text.clone(),
            line: 0,
            index: i,
            frame,
            center,
            parts,
            fixed,
            tuning,
        });
    }
    let b = span
        .zip(lines)
        .filter(|_| !l.envelope.is_none())
        .map(|(s, (first, last))| BBox::new(Point::new(s.min.x, first - l.height_mm), Point::new(s.max.x, last)));
    if let Some(b) = &b {
        for q in letters.iter_mut().flat_map(|x| x.parts.iter_mut()) {
            l.envelope.warp_kind(b, q);
        }
    }
    auto_stitches(l, src, &mut letters);
    (letters, b)
}

/// The stitch of the columns of the letters with the stitch type Auto, one
/// for the whole text ([`crate::glyph::auto_stitches`]). The letters of an
/// edit with its own shape and the underline keep theirs. A column that
/// becomes a run is a stroke of its letter ([`PartTuning::stroke`]): in a
/// letter with a route, the stitch engine marks the other runs as travel
/// (ADR 0211).
fn auto_stitches(l: &Lettering, src: &(impl LetterSource + ?Sized), letters: &mut [Letter]) {
    let columns: Vec<Vec<bool>> = letters
        .iter()
        .map(|x| x.parts.iter().map(|p| matches!(p, ObjectKind::Satin { .. })).collect())
        .collect();
    let mut parts: Vec<&mut ObjectKind> = letters
        .iter_mut()
        .filter(|x| {
            let edit = l.edit(x.index);
            !x.text.is_empty()
                && edit.and_then(|e| e.stitch).unwrap_or(l.stitch) == emb_model::LetterStitch::Auto
                && edit.and_then(|e| e.shape.as_ref()).is_none_or(|s| s.text != x.text)
        })
        .flat_map(|x| x.parts.iter_mut())
        .collect();
    // Thin columns become runs in the letters of a TrueType font.
    let thin = src.font_ref().kind == emb_model::FontKind::TrueType;
    crate::glyph::auto_stitches(&mut parts, thin);
    for (x, was) in letters.iter_mut().zip(columns) {
        let strokes: Vec<usize> = (0..x.parts.len())
            .filter(|&k| was[k] && matches!(x.parts[k], ObjectKind::Running { .. }))
            .collect();
        if strokes.is_empty() {
            continue;
        }
        x.tuning.resize(x.parts.len(), PartTuning::default());
        for k in strokes {
            x.tuning[k].stroke = true;
        }
    }
}

/// The parts of one letter in letter space (the baseline at y = 0, with the
/// size `look` for the height `unit` of the source): the shape of an edit of
/// the letter, else the letter of the font, with the width, the made bold
/// and the slant of `l`. Also: the parts sew
/// in this order ([`Letter::fixed`]), and the settings that the font gives
/// to each part ([`Letter::tuning`]); a shape of an edit has none of these.
fn letter_parts(
    l: &Lettering,
    src: &(impl LetterSource + ?Sized),
    glyphs: &[Glyph],
    text: &str,
    edit: Option<&emb_model::LetterEdit>,
    look: Look,
    unit: f64,
) -> (Vec<ObjectKind>, bool, Vec<PartTuning>) {
    letter_parts_routed(l, src, glyphs, text, edit, look, unit, None)
}

/// The height (as a factor of the height of the source) at which the font
/// chooses columns or fills for a letter: the size that the letter has in
/// the design, with the scale of its edit and the most that the envelope
/// makes the text taller (a monogram makes the middle initial larger so;
/// ADR 0181). Stacked text has no envelope.
fn font_size(l: &Lettering, edit: Option<&emb_model::LetterEdit>, scale: f64) -> f64 {
    let warp = if l.baseline.is_straight() && !l.direction.is_stacked() {
        l.envelope.max_stretch()
    } else {
        1.0
    };
    scale * edit.map_or(1.0, |e| e.scale.abs()).max(1e-9) * warp
}

/// The routes of the letters of a line that do not sew with the route of
/// their font ([`crate::turned`], ADR 0294): by the index of the letter.
/// `placed` is the line in the order of the text.
fn other_routes(
    l: &Lettering,
    src: &(impl LetterSource + ?Sized),
    placed: &[Placed],
    look: Look,
    unit: f64,
    line_rtl: bool,
    back: bool,
) -> HashMap<usize, Arc<Vec<ObjectKind>>> {
    // The letters of a line go to the left in a script from right to left,
    // or in another script against it.
    let to_left = back != line_rtl;
    let baseline = l.connection == LetterConnection::Baseline;
    let scale = look.height / unit;
    let rtl_letter = |p: &Placed| p.text.chars().any(is_rtl);
    // The parts of a letter as the font has them, if it can get another
    // route: one glyph, in the order of the font, with no settings for its
    // parts, and not reshaped. In the units of the source.
    let parts_of = |p: &Placed| -> Option<Vec<ObjectKind>> {
        let [(glyph, ..)] = p.glyphs.as_slice() else {
            return None;
        };
        let edit = l.edit(p.index);
        if edit.and_then(|e| e.shape.as_ref()).is_some_and(|s| s.text == p.text) {
            return None;
        }
        let stitch = edit.and_then(|e| e.stitch).unwrap_or(l.stitch);
        let size = font_size(l, edit, scale);
        // The parts first: a font file knows only then if the letter has a
        // route (the audit of P27).
        let parts = src.parts(*glyph, stitch, size);
        let plain =
            src.fixed(*glyph, stitch, size) && src.tuning(*glyph, stitch, size).iter().all(PartTuning::is_empty);
        plain.then_some(parts)
    };
    // A letter that the user moved or turned does not touch its neighbors.
    let moved = |p: &Placed| {
        l.edit(p.index)
            .is_some_and(|e| e.offset != Point::ZERO || e.scale != 1.0 || e.rotate_deg != 0.0)
    };
    let reach = ((l.trim_over_mm.min(5.0) - JOIN_MARGIN_MM) / scale).max(0.0);
    let parts: Vec<Option<Vec<ObjectKind>>> = placed.iter().map(parts_of).collect();
    let n = placed.len();
    // From letter `a` to letter `b` in the units of the source, in steps
    // that are the same for the same pair of letters in each line.
    let step = |a: usize, b: usize| {
        let d = (placed[b].x - placed[a].x) / (scale * look.width);
        Point::new((d * 1000.0 / src.cap_height()).round() * src.cap_height() / 1000.0, 0.0)
    };
    let shifted = |rings: Vec<Vec<Point>>, v: Point| -> Vec<Vec<Point>> {
        rings
            .into_iter()
            .map(|r| r.into_iter().map(|p| p + v).collect())
            .collect()
    };
    // The letters in sew order, with their next letters.
    let seq: Vec<usize> = if back { (0..n).rev().collect() } else { (0..n).collect() };
    let mut choices: Vec<Vec<Choice>> = Vec::with_capacity(n);
    let mut steps = Vec::with_capacity(n);
    // The end of the letter before, in the space of this letter.
    let mut end: Option<Point> = None;
    for (k, &i) in seq.iter().enumerate() {
        let next = seq.get(k + 1).copied();
        let before = end.take();
        let p = &placed[i];
        let one_word = next.is_some_and(|j| {
            let (a, b) = if i < j { (p, &placed[j]) } else { (&placed[j], p) };
            a.index + a.text.chars().count() == b.index
        });
        steps.push((
            next.map_or(Point::ZERO, |j| step(i, j)),
            (baseline && one_word).then(|| NEAR_BASELINE * src.cap_height()),
        ));
        let Some(own) = &parts[i] else {
            choices.push(vec![Choice::new(None, &[], reach)]);
            continue;
        };
        let near = next.filter(|&j| !moved(p) && !moved(&placed[j]));
        let touch = near.and_then(|j| {
            let rings = shifted(outline(parts[j].as_ref()?), step(i, j));
            let mine = outline(own);
            let (a, b) = (
                BBox::from_points(mine.iter().flatten().copied())?,
                BBox::from_points(rings.iter().flatten().copied())?,
            );
            let far = (b.min.x - a.max.x)
                .max(a.min.x - b.max.x)
                .max(b.min.y - a.max.y)
                .max(a.min.y - b.max.y);
            (far <= reach && nearest_between(&mine, &rings).is_some_and(|x| x.0 <= reach)).then_some(rings)
        });
        let lead = before.filter(|e| start_near(own, *e).distance(*e) <= reach);
        let target = touch.map(|rings| (rings, reach));
        let plain = Way {
            to_left,
            ..Way::default()
        };
        // The ways to try: the one of the font, the one from the other side,
        // and those that join the letters next to it.
        let mut ways = vec![
            plain.clone(),
            Way {
                target: target.clone(),
                ..plain.clone()
            },
            Way {
                lead,
                target,
                ..plain.clone()
            },
        ];
        if baseline {
            let more: Vec<Way> = ways
                .iter()
                .map(|w| Way {
                    baseline: true,
                    ..w.clone()
                })
                .collect();
            ways.extend(more);
        }
        ways.dedup();
        let (glyph, ..) = p.glyphs[0];
        let mut of_letter = vec![Choice::new(None, own, reach)];
        for way in &ways {
            if let Some(m) = turned(own, src.cap_height(), src.advance(glyph), rtl_letter(p), way) {
                of_letter.push(Choice::new(Some(m), own, reach));
            }
        }
        end = near.and_then(|j| {
            let last = of_letter.last().and_then(|c| c.route.as_deref()).map_or(own, |v| v);
            // The same place for the same pair of letters.
            let q = 1000.0 / src.cap_height();
            let e = end_of(last)? - step(i, j);
            Some(Point::new((e.x * q).round() / q, (e.y * q).round() / q))
        });
        choices.push(of_letter);
    }
    let best = best_ways(&choices, &steps, reach);
    let mut out = HashMap::new();
    for ((of_letter, i), at) in choices.into_iter().zip(seq).zip(best) {
        if let Some(route) = of_letter.into_iter().nth(at).and_then(|c| c.route) {
            out.insert(placed[i].index, route);
        }
    }
    out
}

/// As [`letter_parts`], with the route `route` of the letter, if it is not
/// the one of its font.
#[allow(clippy::too_many_arguments)]
fn letter_parts_routed(
    l: &Lettering,
    src: &(impl LetterSource + ?Sized),
    glyphs: &[Glyph],
    text: &str,
    edit: Option<&emb_model::LetterEdit>,
    look: Look,
    unit: f64,
    route: Option<&Vec<ObjectKind>>,
) -> (Vec<ObjectKind>, bool, Vec<PartTuning>) {
    let scale = look.height / unit;
    let slant = style::slant(l.italic, l.slant());
    let shape = edit.and_then(|e| e.shape.as_ref()).filter(|s| s.text == text);
    // A damaged file: a kept shape with no height has no size, so the letter
    // comes from the font again.
    let shape = shape.filter(|s| s.height_mm.is_finite() && s.height_mm > 1e-3);
    // The styles that the parts have already.
    let has = shape.and_then(|s| s.style).unwrap_or_default();
    let (mut parts, fixed, tuning) = match shape {
        Some(shape) => {
            let k = look.height / shape.height_mm;
            let mut t = Transform::scale(k, k);
            if shape.style.is_some() {
                // Back to the letter with no slant and with the width of the
                // font; its bold stays.
                let shift = if has.bold {
                    style::bold_width(shape.height_mm)
                } else {
                    0.0
                };
                let back = style::slant(has.italic, has.slant_deg).and_then(|s| s.inverse());
                let width = (has.width_percent / 100.0).clamp(0.01, 100.0);
                t = Transform::translate(-shift, 0.0)
                    .then(back.unwrap_or(Transform::IDENTITY))
                    .then(Transform::scale(k / width, k));
            }
            let mut parts = shape.parts.clone();
            for q in &mut parts {
                q.transform(&t);
            }
            let mut tuning = Vec::new();
            if shape.colors.len() == parts.len() {
                emb_model::letter_colors::set_colors(&mut tuning, &shape.colors);
            }
            (parts, false, tuning)
        }
        None => {
            let stitch = edit.and_then(|e| e.stitch).unwrap_or(l.stitch);
            let size = font_size(l, edit, scale);
            let mut parts = Vec::new();
            for &(glyph, dx, dy) in glyphs {
                let mut of_glyph = src.parts(glyph, stitch, size);
                // A letter of more glyphs (a ligature, a cluster) does not
                // sew in the order of the route of each glyph: no travel
                // runs (P20 Milestone 4).
                if glyphs.len() > 1 {
                    of_glyph.retain(|p| !matches!(p, ObjectKind::Running { .. }));
                } else if let Some(route) = route {
                    of_glyph = route.clone();
                }
                let mut t = Transform::scale(scale, scale);
                if dx != 0.0 || dy != 0.0 {
                    t = t.then(Transform::translate(dx * scale, dy * scale));
                }
                for q in &mut of_glyph {
                    q.transform(&t);
                }
                parts.extend(of_glyph);
            }
            // A letter that a person put in order keeps its joins. The
            // order and the settings are for one letter of the source.
            let one = match glyphs {
                [(letter, ..)] => Some(*letter),
                _ => None,
            };
            let fixed = one.is_some_and(|letter| src.fixed(letter, stitch, size));
            let mut tuning = one.map(|letter| src.tuning(letter, stitch, size)).unwrap_or_default();
            if l.mitre_corners {
                if fixed {
                    // The order of the font stays: only parts that sew one
                    // after the other join (ADR 0121).
                    emb_model::mitre::join_in_order(&mut parts, &mut tuning);
                } else if tuning.iter().all(|t| t.color == 0) {
                    emb_model::mitre::join_parts(&mut parts);
                }
            }
            // The settings are for the parts as the font has them.
            if tuning.len() != parts.len() || tuning.iter().all(PartTuning::is_empty) {
                tuning.clear();
            }
            (parts, fixed, tuning)
        }
    };
    if look.width != 1.0 {
        for q in &mut parts {
            q.transform(&Transform::scale(look.width, 1.0));
        }
    }
    if l.bold && !has.bold {
        let w = style::bold_width(look.height);
        for q in &mut parts {
            style::embolden(q, w);
        }
    }
    if let Some(t) = slant {
        for q in &mut parts {
            q.transform(&t);
        }
    }
    // No stitches across a column cross (P21 Milestone 12).
    crate::glyph::untangle_parts(&mut parts, look.height);
    (parts, fixed, tuning)
}

/// The space between stacked letters, as a factor of the capital height.
const STACK_GAP: f64 = 0.3;
/// The step of a space in stacked text, as a factor of the letter step.
const STACK_SPACE: f64 = 0.6;

/// The one character for the letter `base` and the mark `mark` after it.
pub(crate) fn compose(base: char, mark: char) -> Option<char> {
    if unicode_normalization::char::canonical_combining_class(mark) == 0 {
        return None;
    }
    unicode_normalization::char::compose(base, mark)
}

/// Stacked text (v0.3 plan, Stage 5): each letter upright, centered on the
/// vertical line of its column, from top to bottom (`TextDirection::Down`)
/// or with the first letter at the bottom (`Up`). Each line of the text is
/// a column; the columns go from left to right. Justify puts the top
/// (Left), the middle (Center) or the bottom (Right) of each column at the
/// origin. A straight baseline only: no envelope and no underline.
fn stacked(l: &Lettering, src: &(impl LetterSource + ?Sized)) -> Vec<Letter> {
    let unit = height_unit(src, &l.text, l.character_height);
    let along = l.height_mm / unit * l.width_factor();
    let bold_w = if l.bold { style::bold_width(l.height_mm) } else { 0.0 };
    // The columns are as far apart as the widest letter of the text.
    let widest = l
        .text
        .chars()
        .filter_map(|c| src.letter(c))
        .map(|g| src.advance(g) * along + 2.0 * bold_w)
        .fold(0.0, f64::max);
    let column_step = (widest + l.height_mm * STACK_GAP) * l.line_spacing.max(0.0);
    let mut letters = Vec::new();
    let mut index = 0;
    for (line_no, line) in l.text.split('\n').enumerate() {
        let cx = line_no as f64 * column_step;
        let look = Look::of(l, letters_in(line));
        let step = l.height_mm * (1.0 + STACK_GAP) + look.spacing;
        let mut chars: Vec<(usize, char)> = Vec::new();
        for c in line.chars() {
            // A mark over the letter before it (text from a PDF file or from a
            // file name on a Mac) goes in the letter, and not on a row of
            // its own.
            match chars.last_mut().map(|b| (compose(b.1, c), b)) {
                Some((Some(one), b)) => b.1 = one,
                _ => chars.push((index, c)),
            }
            index += 1;
        }
        // The line break.
        index += 1;
        if l.direction == emb_model::TextDirection::Up {
            chars.reverse();
        }
        // (index, char, letter, advance, baseline y) of each letter.
        let mut column = Vec::new();
        let mut y = 0.0;
        for (i, c) in chars {
            y += l.edit(i).map_or(0.0, |e| e.kern_mm);
            match src.letter(c) {
                Some(g) => {
                    let advance = src.advance(g) * along + 2.0 * bold_w;
                    column.push((i, c, g, advance, y + l.height_mm));
                    y += step;
                }
                None if c.is_whitespace() => y += step * STACK_SPACE,
                None => {}
            }
        }
        let length = column.last().map_or(0.0, |c| c.4);
        let shift = match l.justify {
            // The letters of a column are at even steps: no full justification.
            Justify::Left | Justify::Full => 0.0,
            Justify::Center => -length / 2.0,
            Justify::Right => -length,
        };
        for (i, c, g, advance, base) in column {
            let edit = l.edit(i);
            let text = c.to_string();
            let (mut parts, fixed, tuning) = letter_parts(l, src, &[(g, 0.0, 0.0)], &text, edit, look, unit);
            if parts.is_empty() {
                continue;
            }
            if bold_w > 0.0 {
                for q in &mut parts {
                    q.transform(&Transform::translate(bold_w, 0.0));
                }
            }
            let half = advance / 2.0;
            let frame = Transform::translate(cx - half, base + shift);
            let center = Point::new(half, -l.height_mm / 2.0);
            let t = edit.map_or(Transform::IDENTITY, |e| e.transform(center)).then(frame);
            for q in &mut parts {
                q.transform(&t);
            }
            letters.push(Letter {
                text,
                line: line_no,
                index: i,
                frame,
                center,
                parts,
                fixed,
                tuning,
            });
        }
    }
    auto_stitches(l, src, &mut letters);
    letters
}

/// `true` for a Japanese, Chinese or Korean character: kana, a kanji (a
/// Han ideograph) or a Hangul syllable (P20 Milestone 5).
pub fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF66..=0xFF9F | 0xAC00..=0xD7AF | 0x20000..=0x3134F
    )
}

/// The height in the units of `src` that the height of lettering is: for
/// text with Japanese, Chinese or Korean characters in a source that has
/// them, the height of the characters ([`LetterSource::character_height`]),
/// if `characters` (new lettering, `Lettering::character_height`); else
/// the capital height.
pub fn height_unit(src: &(impl LetterSource + ?Sized), text: &str, characters: bool) -> f64 {
    if characters
        && text.chars().any(is_cjk)
        && let Some(h) = src.character_height()
    {
        return h;
    }
    src.cap_height()
}

/// Makes the letters of lettering from shapes again from its shapes, in
/// place, with the size range of its letters (ADR 0182). `false` (and no
/// change) for lettering in a font.
pub fn relayout_shapes(l: &mut Lettering) -> bool {
    let Some(shapes) = l.shapes.take() else {
        return false;
    };
    let src = ShapesSource::new(&shapes);
    let (letters, b) = shapes_layout(l, &src);
    l.range_mm = src.size_range(l.stitch);
    l.envelope_box = b;
    l.lines.clear();
    l.shapes = Some(shapes);
    l.set_letters(letters);
    true
}

/// Makes the letters of `l` again from `src`, in place, with the size range
/// of the font. Lettering from shapes is made from its shapes
/// ([`relayout_shapes`]), with any `src`.
pub fn relayout(l: &mut Lettering, src: &(impl LetterSource + ?Sized)) {
    if relayout_shapes(l) {
        return;
    }
    let laid = lay_out(l, src);
    l.range_mm = if l.character_height {
        src.text_size_range(&l.text, l.stitch)
    } else {
        src.size_range(l.stitch)
    };
    // Narrow letters have narrow columns, and wide letters wide ones.
    let w = l.width_factor();
    if w != 1.0 {
        l.range_mm = l.range_mm.map(|(lo, hi)| {
            let lo = lo / w.min(1.0);
            (lo, (hi / w.max(1.0)).max(lo))
        });
    }
    l.envelope_box = laid.envelope_box;
    l.lines = laid.lines;
    l.set_letters(laid.letters);
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path, Transform};
    use emb_model::{Baseline, Envelope, EnvelopeShape, FontRef, ObjectKind};

    use super::*;
    use crate::bundled;
    use emb_model::LetterStitch;

    fn bbox(letters: &[Letter]) -> BBox {
        letters
            .iter()
            .flat_map(|l| l.parts.iter())
            .filter_map(|p| p.paths().filter_map(|q| q.control_bbox()).reduce(BBox::union))
            .reduce(BBox::union)
            .unwrap()
    }

    fn lettering(text: &str) -> Lettering {
        Lettering::new(text, FontRef::new("Lato", "Bold"), 20.0, Point::new(0.0, 0.0))
    }

    /// ADR 0211: at a small size the thin columns of a TrueType font sew as
    /// runs (P20 Milestone 5). Each one is a stroke of its letter, so the
    /// stitch engine does not take it for a travel run of the route.
    #[test]
    fn a_thin_column_that_sews_as_a_run_is_a_stroke() {
        let f = bundled::font("Lato", "Regular").unwrap();
        let strokes = |height: f64| {
            let l = Lettering::new("Hil", FontRef::new("Lato", "Regular"), height, Point::ZERO);
            let mut n = 0;
            for x in layout(&l, &f) {
                for (k, t) in x.tuning.iter().enumerate() {
                    if t.stroke {
                        assert!(matches!(x.parts[k], ObjectKind::Running { .. }), "{:?}", x.parts[k]);
                        n += 1;
                    }
                }
            }
            n
        };
        assert!(strokes(4.0) >= 3, "{}", strokes(4.0));
        assert_eq!(strokes(30.0), 0);
    }

    #[test]
    fn a_ligature_is_one_letter_of_the_text() {
        let f = bundled::font("Lato", "Bold").unwrap();
        let letters = layout(&lettering("office"), &f);
        let texts: Vec<&str> = letters.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(texts, ["o", "ffi", "c", "e"]);
        // Each letter has the index of its first character.
        assert_eq!(letters.iter().map(|x| x.index).collect::<Vec<_>>(), [0, 1, 4, 5]);
        // The ligature is one glyph: narrower than its three letters.
        let width = |text: &str| bbox(&layout(&lettering(text), &f)).width();
        assert!(width("ffi") < width("f") * 2.6, "{} {}", width("ffi"), width("f"));
        // Kerning by hand before the letter after the ligature moves it
        // and the letters after it.
        let mut l = lettering("office");
        l.edit_mut(4).kern_mm = 3.0;
        let moved = layout(&l, &f);
        let x = |v: &[Letter], i: usize| bbox(&v[i..=i]).min.x;
        assert!((x(&moved, 1) - x(&letters, 1)).abs() < 1e-9);
        assert!((x(&moved, 2) - x(&letters, 2) - 3.0).abs() < 1e-9);
        assert!((x(&moved, 3) - x(&letters, 3) - 3.0).abs() < 1e-9);
        // Letter spacing is between the letters of the text, not in the
        // ligature.
        let mut l = lettering("office");
        l.letter_spacing_mm = 2.0;
        let spaced = layout(&l, &f);
        assert!((x(&spaced, 3) - x(&letters, 3) - 6.0).abs() < 1e-9);
        // With no kerning, "AV" is wider.
        let mut l = lettering("AV");
        let kerned = bbox(&layout(&l, &f)).width();
        l.kerning = false;
        assert!(bbox(&layout(&l, &f)).width() > kerned + 0.3);
        // A character that the font does not have sews nothing, and the
        // other letters stay.
        let with = layout(&lettering("a\u{0633}b"), &f);
        assert_eq!(with.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn text_from_right_to_left_sews_in_reading_order() {
        let (family, style) = bundled::ARABIC;
        let f = bundled::font(family, style).unwrap();
        // "salam": seen, lam, alef, meem.
        let l = Lettering::new(
            "\u{0633}\u{0644}\u{0627}\u{0645}",
            f.font_ref(),
            20.0,
            Point::new(0.0, 0.0),
        );
        let letters = layout(&l, &f);
        // Three letters (lam and alef are one), in the order of the text.
        assert_eq!(letters.iter().map(|x| x.index).collect::<Vec<_>>(), [0, 1, 3]);
        assert_eq!(letters[1].text.chars().count(), 2);
        // The first letter of the text is at the right, and the line
        // starts at the origin.
        let x = |i: usize| bbox(&letters[i..=i]).min.x;
        assert!(x(0) > x(1) && x(1) > x(2), "{} {} {}", x(0), x(1), x(2));
        assert!(x(2) >= -1.0 && x(2) < 3.0, "{}", x(2));
        // A Devanagari word: one letter for each cluster.
        let (family, style) = bundled::DEVANAGARI;
        let f = bundled::font(family, style).unwrap();
        let l = Lettering::new(
            "\u{0915}\u{094D}\u{0937}\u{0924}\u{094D}\u{0930}\u{093F}\u{092F}",
            f.font_ref(),
            20.0,
            Point::new(0.0, 0.0),
        );
        let letters = layout(&l, &f);
        assert_eq!(letters.iter().map(|x| x.index).collect::<Vec<_>>(), [0, 3, 7]);
        assert_eq!(letters[1].text.chars().count(), 4);
        assert!(x_of(&letters, 0) < x_of(&letters, 1) && x_of(&letters, 1) < x_of(&letters, 2));
    }

    fn x_of(letters: &[Letter], i: usize) -> f64 {
        bbox(&letters[i..=i]).min.x
    }

    #[test]
    fn japanese_text_has_the_height_of_its_characters() {
        // P20 Milestone 5: the height unit is the height of the characters
        // for text with Japanese, Chinese or Korean characters, if the font
        // has them, for new lettering; else the capital height.
        assert!(is_cjk('刺') && is_cjk('あ') && is_cjk('サ') && is_cjk('한'));
        assert!(!is_cjk('A') && !is_cjk('。') && !is_cjk('1'));
        let f = bundled::font("Lato", "Bold").unwrap();
        assert_eq!(f.character_height, None, "Lato has no kanji");
        assert_eq!(height_unit(&f, "刺繍", true), f.cap_height);
        let height = crate::font::character_height_of(|c| match c {
            '国' => Some(900.0),
            '永' => Some(940.0),
            '東' => Some(920.0),
            _ => None,
        });
        assert_eq!(height, Some(920.0));
        assert_eq!(crate::font::character_height_of(|_| None), None);
    }

    #[test]
    fn height_is_the_capital_height() {
        let f = bundled::font("Lato", "Bold").unwrap();
        let letters = layout(&lettering("H"), &f);
        let b = bbox(&letters);
        assert!((b.height() - 20.0).abs() < 0.3, "{}", b.height());
        assert!(b.max.y.abs() < 0.3, "on the baseline: {}", b.max.y);
        // Satin columns, and the travel runs of its route.
        assert!(
            letters[0]
                .parts
                .iter()
                .all(|p| matches!(p, ObjectKind::Satin { .. } | ObjectKind::Running { .. }))
        );
    }

    #[test]
    fn spaces_lines_justification_and_kerning() {
        let f = bundled::font("Lato", "Bold").unwrap();
        let mut l = lettering("A B\nCD");
        let letters = layout(&l, &f);
        assert_eq!(letters.iter().map(|x| x.text.as_str()).collect::<String>(), "ABCD");
        assert_eq!(letters[2].line, 1);
        assert!(bbox(&letters[2..]).min.y > 10.0, "the second line is lower");
        l.justify = Justify::Right;
        assert!(bbox(&layout(&l, &f)).max.x < 0.5);
        l.text = "AV".into();
        let kerned = bbox(&layout(&l, &f)).width();
        l.kerning = false;
        assert!(bbox(&layout(&l, &f)).width() > kerned + 0.1);
        l.stitch = LetterStitch::Fill;
        assert!(
            layout(&l, &f)
                .iter()
                .flat_map(|x| &x.parts)
                .all(|p| matches!(p, ObjectKind::Fill { .. }))
        );
    }

    #[test]
    fn size_ranges() {
        let bold = bundled::font("Lato", "Bold").unwrap();
        let regular = bundled::font("Lato", "Regular").unwrap();
        let (lo_b, hi_b) = LetterSource::size_range(&bold, LetterStitch::Satin).unwrap();
        let (lo_r, _) = LetterSource::size_range(&regular, LetterStitch::Satin).unwrap();
        assert!(lo_b < lo_r, "thicker strokes sew smaller: {lo_b} {lo_r}");
        assert!(lo_b >= 5.0 && hi_b > 30.0, "{lo_b} {hi_b}");
        let (lo_f, _) = LetterSource::size_range(&bold, LetterStitch::Fill).unwrap();
        assert!(lo_f > lo_b);
        let mut l = lettering("Hi");
        relayout(&mut l, &bold);
        assert_eq!(l.range_mm, LetterSource::size_range(&bold, LetterStitch::Auto));
    }

    fn center(l: &Letter) -> Point {
        let b = bbox(std::slice::from_ref(l));
        b.min.midpoint(b.max)
    }

    #[test]
    fn letters_on_a_circle() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut l = lettering("TEAM");
        l.font = LetterSource::font_ref(&f);
        l.justify = Justify::Center;
        l.baseline = Baseline::Circle {
            radius_mm: 40.0,
            clockwise: true,
        };
        let letters = layout(&l, &f);
        assert_eq!(letters.len(), 4);
        for x in &letters {
            let r = center(x).length();
            // The middle of each letter box is about half a capital height outside
            // the circle.
            assert!((r - 50.0).abs() < 4.0, "{} {r}", x.text);
        }
        // Over the top, from left to right.
        assert!(center(&letters[0]).x < 0.0 && center(&letters[3]).x > 0.0);
        assert!(letters.iter().all(|x| center(x).y < -25.0));
        // Under the bottom (counter-clockwise), the letters hang inside.
        l.baseline = Baseline::Circle {
            radius_mm: 40.0,
            clockwise: false,
        };
        let letters = layout(&l, &f);
        for x in &letters {
            assert!((center(x).length() - 30.0).abs() < 4.0, "{}", x.text);
        }
        assert!(
            center(&letters[0]).x < 0.0 && center(&letters[0]).y > 10.0,
            "{:?}",
            center(&letters[0])
        );
    }

    #[test]
    fn justify_on_a_path() {
        let f = bundled::font("Lato", "Bold").unwrap();
        let mut l = lettering("Hi");
        l.baseline = Baseline::Path {
            path: Path::new()
                .move_to(Point::new(0.0, 0.0))
                .line_to(Point::new(100.0, 0.0)),
        };
        let left = bbox(&layout(&l, &f));
        assert!(left.min.x < 3.0);
        l.justify = Justify::Right;
        let right = bbox(&layout(&l, &f));
        assert!(right.max.x > 97.0 && right.max.x < 100.5, "{right:?}");
        l.justify = Justify::Center;
        let mid = bbox(&layout(&l, &f));
        assert!((mid.min.x + mid.max.x - 100.0).abs() < 3.0, "{mid:?}");
    }

    #[test]
    fn edits_of_single_letters() {
        let f = bundled::font("Lato", "Bold").unwrap();
        let mut l = lettering("HIH");
        let plain = layout(&l, &f);
        // Kerning before the "I" moves the "I" and the last "H".
        l.edit_mut(1).kern_mm = 3.0;
        let kerned = layout(&l, &f);
        assert!((center(&kerned[0]).x - center(&plain[0]).x).abs() < 1e-9);
        for i in 1..3 {
            assert!((center(&kerned[i]).x - center(&plain[i]).x - 3.0).abs() < 1e-6);
        }
        // A move changes only its letter.
        l.edits.clear();
        l.edit_mut(1).offset = Point::new(0.0, 5.0);
        let moved = layout(&l, &f);
        assert!((center(&moved[1]).y - center(&plain[1]).y - 5.0).abs() < 1e-6);
        assert!((center(&moved[2]).x - center(&plain[2]).x).abs() < 1e-9);
        // Size and turn are about the middle of the letter.
        l.edits.clear();
        let e = l.edit_mut(0);
        e.scale = 1.5;
        e.rotate_deg = 90.0;
        let turned = layout(&l, &f);
        let (a, b) = (bbox(&plain[0..1]), bbox(&turned[0..1]));
        assert!((b.width() - a.height() * 1.5).abs() < 0.5, "{a:?} {b:?}");
        assert!(center(&turned[0]).distance(center(&plain[0])) < 1.0);
        // An edit for a character with no letter (the space) only kerns.
        l.edits.clear();
        l.text = "H H".into();
        l.edit_mut(1).kern_mm = 2.0;
        let spaced = layout(&l, &f);
        assert_eq!(spaced[1].index, 2);
    }

    #[test]
    fn a_shape_changed_by_hand_stays() {
        let f = bundled::font("Lato", "Bold").unwrap();
        let mut l = lettering("HI");
        l.placement = Transform::rotate_deg(30.0).then(Transform::translate(10.0, 20.0));
        l.edit_mut(1).rotate_deg = 10.0;
        relayout(&mut l, &f);
        // Move the "I" 2 mm to the right in the design, as the Reshape tool
        // does, and keep it.
        for p in &mut l.letters[1].parts {
            p.transform(&Transform::translate(2.0, 0.0));
        }
        let changed = l.letters[1].parts.clone();
        l.keep_shape(1);
        relayout(&mut l, &f);
        let near = |a: &[ObjectKind], b: &[ObjectKind]| {
            let pa: Vec<Point> = a
                .iter()
                .flat_map(|p| p.paths().flat_map(|q| q.points().collect::<Vec<_>>()))
                .collect();
            let pb: Vec<Point> = b
                .iter()
                .flat_map(|p| p.paths().flat_map(|q| q.points().collect::<Vec<_>>()))
                .collect();
            pa.len() == pb.len() && pa.iter().zip(&pb).all(|(x, y)| x.distance(*y) < 1e-6)
        };
        assert!(near(&l.letters[1].parts, &changed), "the new layout keeps the shape");
        // A larger height scales the shape.
        let before = bbox(&l.letters[1..2]).width();
        l.height_mm *= 2.0;
        relayout(&mut l, &f);
        assert!((bbox(&l.letters[1..2]).width() / before - 2.0).abs() < 0.01);
        // Another character at that index does not take the shape.
        l.edits[0].shape.as_mut().unwrap().text = "X".into();
        relayout(&mut l, &f);
        assert!(!near(&l.letters[1].parts, &changed));
    }

    #[test]
    fn a_bridge_envelope_bends_the_text() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut l = lettering("HIIIH");
        l.font = LetterSource::font_ref(&f);
        let flat = layout(&l, &f);
        l.envelope = Envelope {
            shape: EnvelopeShape::Bridge,
            amount: 0.5,
        };
        let Laid {
            letters: bent,
            envelope_box: b,
            ..
        } = lay_out(&l, &f);
        let b = b.unwrap();
        assert!((b.height() - 20.0).abs() < 1e-9 && b.width() > 40.0, "{b:?}");
        let h = |x: &[Letter], i: usize| bbox(&x[i..=i]).height();
        // The middle letter is about half again as tall; the ends less so.
        assert!(h(&bent, 2) > h(&flat, 2) * 1.4, "{} {}", h(&bent, 2), h(&flat, 2));
        assert!(h(&bent, 0) < h(&bent, 2));
        // The bottom stays on the baseline.
        assert!(bbox(&bent).max.y.abs() < 0.3);
        // No envelope on a curved baseline.
        l.baseline = Baseline::Arc {
            radius_mm: 50.0,
            clockwise: true,
        };
        assert!(lay_out(&l, &f).envelope_box.is_none());
    }

    #[test]
    fn a_letter_keeps_its_place_in_the_envelope() {
        let f = bundled::font("Lato", "Bold").unwrap();
        let mut l = lettering("HIH");
        l.envelope = Envelope {
            shape: EnvelopeShape::ArchOver,
            amount: 0.4,
        };
        relayout(&mut l, &f);
        // A move by hand without a new layout is the same as with one.
        l.change_letter(1, |e| e.offset = Point::new(0.0, 2.0));
        let moved = l.letters[1].parts.clone();
        relayout(&mut l, &f);
        let pts = |k: &[ObjectKind]| -> Vec<Point> {
            k.iter()
                .flat_map(|p| p.paths().flat_map(|q| q.points().collect::<Vec<_>>()))
                .collect()
        };
        let (a, b) = (pts(&moved), pts(&l.letters[1].parts));
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(&b).all(|(x, y)| x.distance(*y) < 1e-6));
        // A kept shape comes back the same through the envelope.
        let before = pts(&l.letters[1].parts);
        l.keep_shape(1);
        relayout(&mut l, &f);
        let after = pts(&l.letters[1].parts);
        assert!(after.len() >= before.len());
        let worst = before
            .iter()
            .map(|p| after.iter().map(|q| p.distance(*q)).fold(f64::MAX, f64::min))
            .fold(0.0, f64::max);
        assert!(worst < 0.05, "{worst}");
    }

    #[test]
    fn one_letter_with_its_own_stitch_type() {
        let f = bundled::font("Lato", "Bold").unwrap();
        let mut l = lettering("II");
        l.stitch = LetterStitch::Satin;
        l.edit_mut(1).stitch = Some(LetterStitch::Fill);
        let x = layout(&l, &f);
        assert!(x[0].parts.iter().all(|p| matches!(p, ObjectKind::Satin { .. })));
        assert!(x[1].parts.iter().all(|p| matches!(p, ObjectKind::Fill { .. })));
        // And its own underlay.
        l.edit_mut(0).underlay = Some(emb_model::Underlay::None);
        relayout(&mut l, &f);
        let underlay = |k: &ObjectKind| match k {
            ObjectKind::Satin { params, .. } => params.underlay.clone(),
            ObjectKind::Fill { params, .. } => params.underlay.clone(),
            _ => unreachable!(),
        };
        assert!(
            l.letters[0]
                .parts
                .iter()
                .all(|p| underlay(p) == emb_model::Underlay::None)
        );
        assert!(
            l.letters[1]
                .parts
                .iter()
                .all(|p| underlay(p) == emb_model::Underlay::Auto)
        );
    }

    #[test]
    fn a_scale_on_the_canvas_is_a_new_height() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        for (baseline, envelope) in [
            (Baseline::Straight, EnvelopeShape::None),
            (Baseline::Straight, EnvelopeShape::Bridge),
            (
                Baseline::Arc {
                    radius_mm: 40.0,
                    clockwise: true,
                },
                EnvelopeShape::None,
            ),
        ] {
            let mut l = lettering("Anna");
            l.font = LetterSource::font_ref(&f);
            l.baseline = baseline.clone();
            l.envelope = Envelope {
                shape: envelope,
                amount: 0.4,
            };
            l.edit_mut(1).kern_mm = 2.0;
            l.edit_mut(2).offset = Point::new(0.5, 1.0);
            l.placement = Transform::rotate_deg(20.0).then(Transform::translate(5.0, 7.0));
            relayout(&mut l, &f);
            l.range_mm = Some((10.0, 30.0));
            // A scale by 1.5 on the canvas.
            let mut kind = ObjectKind::Lettering(Box::new(l));
            let t = Transform::translate(-3.0, -4.0)
                .then(Transform::scale(1.5, 1.5))
                .then(Transform::translate(3.0, 4.0));
            kind.transform(&t);
            let ObjectKind::Lettering(mut l) = kind else { panic!() };
            assert!((l.height_mm - 30.0).abs() < 1e-9, "{}", l.height_mm);
            assert!(l.size_warning().is_none());
            let scaled = bbox(&l.letters);
            // A new layout from the font gives the same letters.
            relayout(&mut l, &f);
            let again = bbox(&l.letters);
            assert!(
                scaled.min.distance(again.min) < 0.05 && scaled.max.distance(again.max) < 0.05,
                "{baseline:?} {envelope:?}: {scaled:?} {again:?}"
            );
            // Larger again (above a range of 10 to 30 mm): the size warning shows.
            l.range_mm = Some((10.0, 30.0));
            let mut kind = ObjectKind::Lettering(l);
            kind.transform(&Transform::scale(1.2, 1.2));
            let ObjectKind::Lettering(l) = kind else { panic!() };
            assert!((l.height_mm - 36.0).abs() < 1e-9);
            assert!(l.size_warning().is_some_and(|w| w.contains("larger")));
        }
    }

    #[test]
    fn auto_uses_tatami_columns_for_wide_strokes() {
        // A stem of about 17 mm is a tatami column, also after the settings
        // of the object are applied (P20 Milestone 2; it was a fill).
        let f = bundled::font("Lato", "Bold").unwrap();
        let mut l = lettering("I");
        l.height_mm = 120.0;
        relayout(&mut l, &f);
        assert!(matches!(
            &l.letters[0].parts[0],
            ObjectKind::Satin { params, .. } if matches!(params.pattern, emb_model::ColumnPattern::Tatami { .. })
        ));
        l.height_mm = 10.0;
        relayout(&mut l, &f);
        assert!(matches!(
            &l.letters[0].parts[0],
            ObjectKind::Satin { params, .. } if params.pattern.is_satin()
        ));
    }

    #[test]
    fn auto_chooses_the_columns_after_the_envelope() {
        // The bar of a hyphen sews across the stretch of an oval envelope:
        // at some sizes it is a satin with no envelope and a tatami column
        // in the envelope (before the audit of 2026-11-26 the choice came
        // before the envelope, so the two were the same).
        let f = bundled::font("Lato", "Bold").unwrap();
        let tatami = |envelope: EnvelopeShape, h: f64| {
            let mut l = lettering("-");
            l.height_mm = h;
            l.envelope = Envelope {
                shape: envelope,
                amount: 0.45,
            };
            relayout(&mut l, &f);
            let columns: Vec<_> = l.letters[0]
                .parts
                .iter()
                .filter_map(|p| match p {
                    ObjectKind::Satin { params, .. } => Some(!params.pattern.is_satin()),
                    _ => None,
                })
                .collect();
            assert!(!columns.is_empty(), "{h}");
            columns.iter().all(|t| *t)
        };
        let sizes: Vec<f64> = (12..=30).map(|i| f64::from(i) * 5.0).collect();
        let changed: Vec<f64> = sizes
            .iter()
            .copied()
            .filter(|h| tatami(EnvelopeShape::Oval, *h) && !tatami(EnvelopeShape::None, *h))
            .collect();
        assert!(!changed.is_empty(), "no size where the envelope changes the column");
        for h in sizes {
            assert!(!tatami(EnvelopeShape::None, h) || tatami(EnvelopeShape::Oval, h), "{h}");
        }
    }
}

#[cfg(test)]
mod style_tests {
    use emb_geom::BBox;
    use emb_model::{FontRef, TextDirection, Underline};

    use super::*;
    use crate::bundled;

    fn bbox(letters: &[Letter]) -> BBox {
        letters
            .iter()
            .flat_map(|l| l.parts.iter())
            .filter_map(|p| p.paths().filter_map(|q| q.control_bbox()).reduce(BBox::union))
            .reduce(BBox::union)
            .unwrap()
    }

    fn lettering(text: &str) -> Lettering {
        Lettering::new(
            text,
            FontRef::embroidery(bundled::DEFAULT_EMBROIDERY, ""),
            20.0,
            Point::new(0.0, 0.0),
        )
    }

    fn center(x: &Letter) -> Point {
        bbox(std::slice::from_ref(x)).center()
    }

    #[test]
    fn made_bold_and_italic_change_the_letters() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut l = lettering("HIL");
        let plain = bbox(&layout(&l, &f));
        l.bold = true;
        let bold = bbox(&layout(&l, &f));
        assert!(bold.width() > plain.width() + 2.0, "{plain:?} {bold:?}");
        assert!(
            bold.height() > plain.height(),
            "the strokes are wider at the top and bottom too"
        );
        l.bold = false;
        l.italic = true;
        let letters = layout(&l, &f);
        // The top of the "I" moves to the right; its bottom does not.
        let i = &letters[1];
        let b = bbox(std::slice::from_ref(i));
        let plain_i = bbox(&layout(&lettering("HIL"), &f)[1..2]);
        assert!(b.max.x > plain_i.max.x + 2.0, "{plain_i:?} {b:?}");
        assert!((b.min.x - plain_i.min.x).abs() < 1.0);
    }

    #[test]
    fn an_underline_is_under_each_line() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut l = lettering("AB\nCDE");
        l.underline = Some(Underline::for_height(20.0));
        let letters = layout(&l, &f);
        let bars: Vec<&Letter> = letters.iter().filter(|x| x.text.is_empty()).collect();
        assert_eq!(bars.len(), 2);
        let line0 = bbox(
            &letters
                .iter()
                .filter(|x| x.line == 0 && !x.text.is_empty())
                .cloned()
                .collect::<Vec<_>>(),
        );
        let bar0 = bbox(&[bars[0].clone()]);
        assert!(bar0.min.y > 0.0, "under the baseline: {bar0:?}");
        assert!(bar0.min.x <= line0.min.x + 0.5 && bar0.max.x >= line0.max.x - 0.5);
        // Stacked text has no underline.
        l.direction = TextDirection::Down;
        assert!(layout(&l, &f).iter().all(|x| !x.text.is_empty()));
    }

    /// ADR 0291: the slant turns the top of a letter to each side about its
    /// baseline, and adds to a made italic.
    #[test]
    fn the_slant_goes_to_each_side() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut l = lettering("I");
        let plain = bbox(&layout(&l, &f));
        for deg in [-45.0_f64, -10.0, 20.0, 45.0] {
            l.slant_deg = deg;
            let b = bbox(&layout(&l, &f));
            let lean = plain.height() * deg.abs().to_radians().tan();
            assert!((b.width() - plain.width() - lean).abs() < 0.3, "{deg}: {plain:?} {b:?}");
            assert!((b.height() - plain.height()).abs() < 1e-6);
            assert_eq!(b.min.x < plain.min.x - 0.5, deg < 0.0);
        }
        // Out of its range (from a file): the end of the range.
        l.slant_deg = 1e9;
        assert_eq!(bbox(&layout(&l, &f)), {
            l.slant_deg = 45.0;
            bbox(&layout(&l, &f))
        });
        // An italic of 12 degrees and a slant of -12 degrees are upright.
        l.italic = true;
        l.slant_deg = -12.0;
        assert!((bbox(&layout(&l, &f)).width() - plain.width()).abs() < 1e-6);
    }

    /// ADR 0291: the width changes the letters and their distances, not the
    /// height, the letter spacing or the kerning by hand.
    #[test]
    fn the_width_changes_the_letters_along_the_line() {
        for src in [
            &bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap() as &dyn LetterSource,
            &bundled::font("Lato", "Bold").unwrap(),
        ] {
            let mut l = lettering("HIT");
            l.font = src.font_ref();
            let plain = bbox(&layout(&l, src));
            l.width_percent = 60.0;
            relayout(&mut l, src);
            let narrow = bbox(&l.letters);
            assert!(
                (narrow.width() / plain.width() - 0.6).abs() < 0.01,
                "{plain:?} {narrow:?}"
            );
            assert!((narrow.height() - plain.height()).abs() < 0.01);
            // The narrow columns need larger letters.
            let range = src.size_range(l.stitch).unwrap();
            assert!((l.range_mm.unwrap().0 - range.0 / 0.6).abs() < 1e-9);
            l.letter_spacing_mm = 2.0;
            let spaced = bbox(&layout(&l, src));
            assert!((spaced.width() - narrow.width() - 4.0).abs() < 1e-6);
        }
    }

    /// ADR 0291: a line of few letters gets the space of its step.
    #[test]
    fn the_space_follows_the_number_of_letters() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut l = lettering("ABC\nABCDEF\nA B C");
        let width = |l: &Lettering, line: usize| {
            let v: Vec<Letter> = layout(l, &f).into_iter().filter(|x| x.line == line).collect();
            bbox(&v).width()
        };
        let before: Vec<f64> = (0..3).map(|k| width(&l, k)).collect();
        l.spacing_table = vec![
            emb_model::SpacingStep {
                letters: 3,
                spacing_mm: 5.0,
            },
            emb_model::SpacingStep {
                letters: 5,
                spacing_mm: 2.0,
            },
        ];
        let more: Vec<f64> = (0..3).map(|k| width(&l, k) - before[k]).collect();
        // 2 gaps of 5 mm; 6 letters: none; 3 letters with 2 spaces: 4 gaps.
        for (m, want) in more.iter().zip([10.0, 0.0, 20.0]) {
            assert!((m - want).abs() < 1e-6, "{more:?}");
        }
    }

    /// ADR 0291: with full justification each line starts and ends where the
    /// longest line does; a line of one letter is in the middle.
    #[test]
    fn full_justification_makes_the_lines_equal() {
        for src in [
            &bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap() as &dyn LetterSource,
            &bundled::font("Lato", "Bold").unwrap(),
        ] {
            let mut l = lettering("HAPPY BIRTHDAY\nHENRY H\nH");
            l.font = src.font_ref();
            l.justify = Justify::Full;
            let letters = layout(&l, src);
            let line = |k: usize| bbox(&letters.iter().filter(|x| x.line == k).cloned().collect::<Vec<_>>());
            let (a, b, c) = (line(0), line(1), line(2));
            // The side space of the "H" and the "Y" is not the same.
            assert!((a.min.x - b.min.x).abs() < 0.01, "{a:?} {b:?}");
            assert!((a.max.x - b.max.x).abs() < 2.5, "{a:?} {b:?}");
            assert!((c.center().x - a.center().x).abs() < 1.5, "{a:?} {c:?}");
        }
    }

    /// ADR 0292: a long name fits in 90 mm in each way, and in each way the
    /// letters stay apart. A short one gets as long, or stays.
    #[test]
    fn a_name_fits_in_its_length_in_each_way() {
        for src in [
            &bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap() as &dyn LetterSource,
            &bundled::font("Lato", "Bold").unwrap(),
        ] {
            for (text, bold) in [
                ("Maximiliane Huber", false),
                ("Maximiliane Huber", true),
                ("Al", false),
                ("I", false),
            ] {
                for way in FitWay::ALL {
                    let mut l = lettering(text);
                    (l.font, l.bold, l.height_mm) = (src.font_ref(), bold, 14.0);
                    l.fit = Some(emb_model::Fit {
                        length_mm: 90.0,
                        way,
                        only_longer: false,
                    });
                    relayout(&mut l, src);
                    let b = bbox(&l.letters);
                    if text == "I" {
                        // One letter has no spaces: it gets larger in the
                        // limits only.
                        assert!(b.width() < 90.0, "{b:?}");
                        continue;
                    }
                    assert!((b.width() - 90.0).abs() < 0.05, "{text} {way:?}: {}", b.width());
                    let (h, w, _) = l.line_size(0);
                    let shorter = text.len() > 5;
                    match way {
                        FitWay::Spacing if !shorter => assert_eq!((h, w), (14.0, 1.0)),
                        FitWay::Width if shorter => assert!((0.699..1.0).contains(&w), "{w}"),
                        FitWay::Size => assert!((h < 14.0) == shorter, "{h}"),
                        _ => {}
                    }
                    // Kept letters are as they were.
                    let before = bbox(&l.letters[1..2]);
                    l.keep_shape(1);
                    relayout(&mut l, src);
                    let after = bbox(&l.letters[1..2]);
                    assert!(before.min.distance(after.min) < 0.05 && before.max.distance(after.max) < 0.05);
                    // A text that is short enough stays as it is.
                    if !shorter {
                        l.edits.clear();
                        l.fit.as_mut().unwrap().only_longer = true;
                        relayout(&mut l, src);
                        assert!(l.lines.is_empty());
                    }
                }
            }
            // So long that the letters are too small: it fits, and the check
            // says so.
            let mut l = lettering(&"  Maximiliane ".repeat(9));
            (l.font, l.fit) = (src.font_ref(), Some(emb_model::Fit::default()));
            relayout(&mut l, src);
            let w = bbox(&l.letters).width();
            assert!((w - 90.0).abs() < 0.2, "{w} {:?}", l.lines);
            assert!(
                l.size_warning().is_some_and(|w| w.contains("fit")),
                "{:?}",
                l.size_warning()
            );
        }
    }

    /// ADR 0292: upright letters do not turn, and do not touch each other on
    /// a steep part of the baseline.
    #[test]
    fn upright_letters_stay_apart_on_each_slope() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut l = lettering("HEMDEN HOME");
        for (deg, justify) in [
            (20.0_f64, Justify::Left),
            (70.0, Justify::Center),
            (90.0, Justify::Right),
        ] {
            let far = Point::new(deg.to_radians().cos(), -deg.to_radians().sin()) * 200.0;
            l.baseline = Baseline::Path {
                path: emb_geom::Path::new().move_to(Point::ZERO).line_to(far),
            };
            (l.upright, l.justify) = (true, justify);
            check_upright(&layout(&l, &f), deg);
        }
        l.baseline = Baseline::Oval {
            rx_mm: 90.0,
            ry_mm: 50.0,
            clockwise: true,
            tilt_deg: 15.0,
        };
        check_upright(&layout(&l, &f), 0.0);
    }

    fn check_upright(letters: &[Letter], deg: f64) {
        assert_eq!(letters.len(), 10);
        for x in letters {
            assert_eq!((x.frame.a, x.frame.b), (1.0, 0.0));
            assert!((bbox(std::slice::from_ref(x)).height() - 20.0).abs() < 1.0);
        }
        for (i, a) in letters.iter().enumerate() {
            for b in &letters[i + 1..] {
                let (a, b) = (bbox(std::slice::from_ref(a)), bbox(std::slice::from_ref(b)));
                let apart = (a.min.x - b.max.x)
                    .max(b.min.x - a.max.x)
                    .max(a.min.y - b.max.y)
                    .max(b.min.y - a.max.y);
                assert!(apart > 0.5, "{deg}: {apart} {a:?} {b:?}");
            }
        }
    }

    /// ADR 0293: the three lines of a badge keep their places with each
    /// text, stay in the ring, and the bottom line reads from left to right.
    #[test]
    fn the_lines_of_a_badge_keep_their_places() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut l = lettering("");
        l.height_mm = 10.0;
        l.baseline = Baseline::Badge {
            rx_mm: 40.0,
            ry_mm: 30.0,
            middle_percent: 150.0,
        };
        for text in [
            "FIRE DEPT\n1897\nMILLTOWN",
            "A\nB\nC",
            "VOLUNTEER FIRE DEPARTMENT\nENGINE COMPANY NINE\nNORTH MILLTOWN VALLEY",
        ] {
            for underline in [None, Some(emb_model::Underline::for_height(10.0))] {
                (l.text, l.underline) = (text.into(), underline);
                relayout(&mut l, &f);
                let line = |k: usize| -> Vec<Letter> {
                    l.letters
                        .iter()
                        .filter(|x| x.line == k && !x.text.is_empty())
                        .cloned()
                        .collect()
                };
                let (top, middle, bottom) = (line(0), line(1), line(2));
                for (part, y) in [(&top, -1.0), (&bottom, 1.0)] {
                    let b = bbox(part);
                    assert!(b.center().x.abs() < 1.5, "{text}: {b:?}");
                    for p in part.iter().map(center) {
                        // In the ring from 40 x 30 to 50 x 40 mm.
                        let (inner, outer) = ((p.x / 40.0).hypot(p.y / 30.0), (p.x / 50.0).hypot(p.y / 40.0));
                        assert!(inner > 1.0 && outer < 1.0, "{text}: {p:?}");
                        assert!(p.y * y > 0.0);
                    }
                }
                let b = bbox(&middle);
                assert!(b.center().distance(Point::ZERO) < 1.0, "{text}: {b:?}");
                for q in [b.min, b.max] {
                    assert!((q.x / 40.0).hypot(q.y / 30.0) < 0.98, "{text}: {b:?}");
                }
                // Reads from left to right with its tops up.
                let x: Vec<f64> = bottom.iter().map(|b| center(b).x).collect();
                assert!(x.windows(2).all(|w| w[0] < w[1]), "{x:?}");
                assert!(bottom.iter().all(|x| x.frame.a > 0.0));
            }
        }
        for (text, lines) in [
            ("TOP", 1),
            ("TOP\nBOTTOM", 2),
            ("T\n1\n2\n3\nB", 5),
            ("", 0),
            ("\n\n", 0),
        ] {
            (l.text, l.underline) = (text.into(), None);
            relayout(&mut l, &f);
            let ys: Vec<f64> = l.letters.iter().map(|x| center(x).y).collect();
            assert_eq!(l.letters.iter().map(|x| x.line + 1).max().unwrap_or(0), lines);
            assert!(ys.first().is_none_or(|y| *y < 0.0));
        }
        // A push of Enter after the middle text does not move it.
        let mut middle_of = |text: &str| {
            l.text = text.into();
            relayout(&mut l, &f);
            let of_line = l.letters.iter().find(|x| x.text == "M").unwrap();
            center(of_line).y
        };
        let y = middle_of("T\nM\nB");
        assert!(y.abs() < 1.0, "{y}");
        for text in ["T\nM\n\nB", "T\n\nM\nB", "T\n \nM\n\n\nB"] {
            assert!((middle_of(text) - y).abs() < 1e-9, "{text:?}");
        }
    }

    /// Values from a damaged file make letters with real numbers.
    #[test]
    fn wrong_values_of_the_layout_do_no_harm() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let values = [f64::NAN, f64::INFINITY, -50.0, 0.0, 1e6];
        for a in values {
            for b in values {
                let mut l = lettering("Ab c\nD\nEf");
                l.fit = Some(emb_model::Fit {
                    length_mm: a,
                    way: FitWay::Size,
                    only_longer: false,
                });
                l.width_percent = b;
                l.justify = Justify::Full;
                for baseline in [
                    Baseline::Straight,
                    Baseline::Oval {
                        rx_mm: a,
                        ry_mm: b,
                        clockwise: false,
                        tilt_deg: a,
                    },
                    Baseline::Badge {
                        rx_mm: a,
                        ry_mm: b,
                        middle_percent: a,
                    },
                ] {
                    l.baseline = baseline;
                    l.upright = !l.upright;
                    let letters = layout(&l, &f);
                    let b = bbox(&letters);
                    assert!(b.min.is_finite() && b.max.is_finite(), "{a} {b:?} {:?}", l.baseline);
                }
            }
        }
    }

    /// ADR 0291: a letter reshaped in a lettering with a style keeps its
    /// shape in a new layout (before, a made italic slanted it again), and
    /// it follows a new slant and width.
    #[test]
    fn a_kept_shape_does_not_get_the_style_two_times() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        for (bold, italic, slant, width) in [
            (false, true, 0.0, 100.0),
            (true, false, 0.0, 100.0),
            (true, true, -20.0, 70.0),
        ] {
            let mut l = lettering("HIL");
            (l.bold, l.italic, l.slant_deg, l.width_percent) = (bold, italic, slant, width);
            relayout(&mut l, &f);
            let before = bbox(&l.letters[1..2]);
            l.keep_shape(1);
            relayout(&mut l, &f);
            let after = bbox(&l.letters[1..2]);
            let near = |a: BBox, b: BBox, d: f64| a.min.distance(b.min) < d && a.max.distance(b.max) < d;
            assert!(near(before, after, 0.02), "{before:?} {after:?}");
            // A new slant and width: as the letter of the font.
            (l.slant_deg, l.width_percent, l.italic) = (15.0, 130.0, false);
            relayout(&mut l, &f);
            let kept = bbox(&l.letters[1..2]);
            l.edits.clear();
            relayout(&mut l, &f);
            let font = bbox(&l.letters[1..2]);
            // The bold of the kept shape gets wider with the letter.
            assert!(near(kept, font, if bold { 0.8 } else { 0.02 }), "{kept:?} {font:?}");
        }
    }

    #[test]
    fn stacked_letters_go_down_or_up_on_one_line() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut l = lettering("OPEN");
        l.direction = TextDirection::Down;
        let letters = layout(&l, &f);
        assert_eq!(letters.len(), 4);
        let boxes: Vec<BBox> = letters.iter().map(|x| bbox(std::slice::from_ref(x))).collect();
        // Each letter is under the one before it, on one vertical line.
        for w in boxes.windows(2) {
            assert!(w[1].min.y > w[0].max.y, "{w:?}");
            assert!((w[1].center().x - w[0].center().x).abs() < 2.0, "{w:?}");
        }
        assert_eq!(letters[0].text, "O");
        // Up: the first letter is at the bottom.
        l.direction = TextDirection::Up;
        let up = layout(&l, &f);
        assert_eq!(up[0].text, "N");
        assert_eq!(up[3].text, "O");
        // A second line is a column to the right.
        l.direction = TextDirection::Down;
        l.text = "AB\nCD".into();
        let two = layout(&l, &f);
        let c = two.iter().find(|x| x.text == "C").unwrap();
        let a = two.iter().find(|x| x.text == "A").unwrap();
        assert!(bbox(std::slice::from_ref(c)).min.x > bbox(std::slice::from_ref(a)).max.x);
    }
}
