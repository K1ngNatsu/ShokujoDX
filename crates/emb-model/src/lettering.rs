//! Lettering objects: a text in a font, as letters made of satin and fill parts.
//!
//! The object keeps the letter shapes (ADR 0015), so a design opens and sews
//! without the font. `emb-letter` makes the shapes from the font; the app
//! makes them again when the text, the font or a setting changes.
//!
//! Lettering space: the baseline of the first line starts at the origin, X
//! goes to the right, Y goes down, in mm. `placement` maps lettering space
//! to the design. The parts are stored in design coordinates (placement
//! applied), so the other object code uses them as they are.
//!
//! Layout puts the letters on straight lines; the [`Baseline`] then moves
//! them onto an arc, a circle or a path. Changes to single letters by hand
//! (kerning, move, size, turn, a changed shape) are [`LetterEdit`]s, kept by
//! the character index in the text (ADR 0017). An [`Envelope`] bends the
//! whole text after that; the sew order and the connections of the letters
//! are settings of the object (ADR 0018).

use emb_geom::region::Region;
use emb_geom::{BBox, Point, Transform, text};
use serde::{Deserialize, Serialize};

use crate::letter_layout::{Fit, Flourish, LineLook, LineOrder, MAX_SLANT_DEG, WIDTH_PERCENT, line_is_rtl};
use crate::{
    Baseline, ColumnPattern, Envelope, FillParams, ObjectKind, SatinParams, ShapeStyle, SpacingStep, Underlay,
};

/// The default lettering height (capital height), in mm.
pub const DEFAULT_HEIGHT_MM: f64 = 25.0;

/// The kind of font file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontKind {
    /// A TrueType or OpenType font: letters come from glyph outlines.
    #[default]
    TrueType,
    /// An embroidery font (`.embfont`, ADR 0016): letters are stored as
    /// embroidery objects.
    Embroidery,
}

impl FontKind {
    fn is_true_type(&self) -> bool {
        *self == FontKind::TrueType
    }
}

/// A font by its names, as the font file gives them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct FontRef {
    /// Family name, for example "Lato".
    pub family: String,
    /// Style (subfamily) name, for example "Bold".
    pub style: String,
    #[serde(default, skip_serializing_if = "FontKind::is_true_type")]
    pub kind: FontKind,
}

impl FontRef {
    /// A TrueType or OpenType font.
    pub fn new(family: &str, style: &str) -> FontRef {
        FontRef {
            family: family.to_string(),
            style: style.to_string(),
            kind: FontKind::TrueType,
        }
    }

    /// An embroidery font.
    pub fn embroidery(family: &str, style: &str) -> FontRef {
        FontRef {
            kind: FontKind::Embroidery,
            ..FontRef::new(family, style)
        }
    }

    /// The same names and kind, in any letter case.
    pub fn same(&self, o: &FontRef) -> bool {
        self.kind == o.kind && self.family.eq_ignore_ascii_case(&o.family) && self.style.eq_ignore_ascii_case(&o.style)
    }

    /// "Lato Bold"; the family alone for the regular style.
    pub fn label(&self) -> String {
        if self.style.is_empty() || self.style.eq_ignore_ascii_case("regular") {
            self.family.clone()
        } else {
            format!("{} {}", self.family, self.style)
        }
    }
}

/// How the lines of a lettering object align to the origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Justify {
    #[default]
    Left,
    Center,
    Right,
    /// Each line is as long as the longest line (or as the length to fit
    /// in): more space between its letters.
    Full,
}

/// The direction of the text (v0.3 plan, Stage 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextDirection {
    /// Left to right on the baseline.
    #[default]
    Horizontal,
    /// Stacked: each letter upright, from top to bottom. Each line is a
    /// column; the columns go from left to right.
    Down,
    /// Stacked: each letter upright, the first letter at the bottom.
    Up,
}

impl TextDirection {
    pub const ALL: [TextDirection; 3] = [TextDirection::Horizontal, TextDirection::Down, TextDirection::Up];

    pub fn is_horizontal(&self) -> bool {
        *self == TextDirection::Horizontal
    }

    pub fn is_stacked(&self) -> bool {
        !self.is_horizontal()
    }

    /// The name (English; the app translates it).
    pub fn name(self) -> &'static str {
        match self {
            TextDirection::Horizontal => "Left to right",
            TextDirection::Down => "Stacked, top to bottom",
            TextDirection::Up => "Stacked, bottom to top",
        }
    }
}

/// A line under each line of text (v0.3 plan, Stage 5): a satin bar.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Underline {
    /// From the baseline to the top of the bar, in mm.
    pub gap_mm: f64,
    /// The width of the bar, in mm.
    pub thickness_mm: f64,
}

impl Underline {
    /// An underline that suits letters of capital height `height_mm`.
    pub fn for_height(height_mm: f64) -> Underline {
        Underline {
            gap_mm: (0.12 * height_mm).clamp(0.8, 3.0),
            thickness_mm: (0.1 * height_mm).clamp(1.0, 4.0),
        }
    }
}

/// The stitch type of the letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LetterStitch {
    /// Columns that follow the strokes, with one stitch for the text from
    /// the typical width of its columns (satin, with split stitches; tatami
    /// columns for very wide strokes; P20). A letter that the columns do
    /// not cover well is a fill.
    #[default]
    Auto,
    Satin,
    Fill,
}

/// The order in which the letters sew.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LetterOrder {
    /// In the order of the text.
    #[default]
    Text,
    /// From the middle letter to the right end, then from the middle to the
    /// left end (for caps: the fabric moves less).
    CenterOut,
    /// The nearest letter next; each letter ends near the next one.
    Closest,
    /// Each line from its right end to its left end, also Latin text (P27
    /// Milestone 4, ADR 0294). Not for lettering from shapes.
    RightToLeft,
}

/// How a letter joins the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LetterConnection {
    /// A travel stitch over a short gap, a trim over a longer one.
    #[default]
    Trim,
    /// No trims in the lettering: a long gap is a jump (for machines with
    /// no trimmer; cut the jumps by hand).
    Jump,
    /// The letters of a word join with run stitches along the baseline, so
    /// that a word needs no trims; between words, as `Trim` (P27 Milestone
    /// 4, ADR 0294).
    Baseline,
}

/// The gap above which letters get a trim, in mm (the default).
pub const TRIM_OVER_MM: f64 = 1.0;

/// One letter: its text (one character, or a cluster: a ligature, or a letter with its marks; ADR 0114) and its parts, in sew order.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Letter {
    pub text: String,
    /// The line of the text that the letter is on (from 0).
    #[serde(default)]
    pub line: usize,
    /// The index of the character in the text (all characters, with the
    /// line breaks).
    #[serde(default)]
    pub index: usize,
    /// From the letter frame (mm, the pen point on the baseline at the
    /// origin) to lettering space: the place on the line and the baseline,
    /// not the edit of the letter.
    #[serde(default)]
    pub frame: Transform,
    /// The middle of the letter box in the letter frame: the anchor on the
    /// baseline is `(center.x, 0)`; edits turn and scale the letter about
    /// `center`.
    #[serde(default)]
    pub center: Point,
    /// Satin and fill parts in design coordinates.
    pub parts: Vec<ObjectKind>,
    /// The parts sew in this order, each column from its start to its end
    /// (a letter of an embroidery font that a person put in order; else the
    /// stitch engine finds the order and the directions).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fixed: bool,
    /// The settings that the font gives to each part, in the order of
    /// `parts` (empty: none). [`Lettering::apply_params`] applies them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tuning: Vec<PartTuning>,
}

/// The settings that an embroidery font gives to one part of a letter (a
/// letter correction, ADR 0112). They change the settings of the lettering
/// object for this part only.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PartTuning {
    /// The underlay of the part, if not the one of the object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay: Option<Underlay>,
    /// Added to the pull compensation of the object, in mm (can be
    /// negative; the result is not less than 0).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pull_mm: f64,
    /// Added to the fill angle of the object, in degrees (fill parts).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle_deg: f64,
    /// A run part that is a stroke of the letter (a thin column that the
    /// layout sews as a run), not a travel run of its route: the stitch
    /// engine does not mark it as travel (ADR 0211).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stroke: bool,
    /// The color of the part in a letter of more than one thread
    /// ([`Lettering::part_threads`], ADR 0297). 0: the thread of the letter.
    #[serde(default, skip_serializing_if = "is_no_color")]
    pub color: u32,
}

fn is_no_color(c: &u32) -> bool {
    *c == 0
}

impl PartTuning {
    /// No change.
    pub fn is_empty(&self) -> bool {
        *self == PartTuning::default()
    }
}

/// A letter shape changed by hand, kept in the design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LetterShape {
    /// The character that the shape is for.
    pub text: String,
    /// The lettering height when the shape was made; the shape scales with
    /// the height.
    pub height_mm: f64,
    /// The parts in the letter frame, before the edit (see [`Letter::frame`]).
    pub parts: Vec<ObjectKind>,
    /// The bold, the slant and the width that the parts have already: the
    /// lettering had them when the shape was made. `None`: none (or a shape
    /// of a version before P27).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<ShapeStyle>,
    /// The color numbers of the parts ([`PartTuning::color`]; empty: none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<u32>,
}

/// Changes to one letter by hand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LetterEdit {
    /// The character index in the text (see [`Letter::index`]).
    pub index: usize,
    /// Extra space before the letter, in mm. It also moves the letters after
    /// it on the same line (manual kerning).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub kern_mm: f64,
    /// Move along the baseline (X) and down from it (Y), in mm. Only this
    /// letter moves.
    #[serde(default, skip_serializing_if = "is_origin")]
    pub offset: Point,
    /// Size factor about the middle of the letter.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub scale: f64,
    /// Turn about the middle of the letter, clockwise, in degrees.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotate_deg: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<LetterShape>,
    /// The stitch type of this letter (TrueType fonts), if not the one of
    /// the object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stitch: Option<LetterStitch>,
    /// The underlay of this letter, if not the one of the object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay: Option<Underlay>,
    /// The thread of this letter, if not the one of the object (P27
    /// Milestone 5, ADR 0297).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<crate::ThreadId>,
}

impl LetterEdit {
    pub fn new(index: usize) -> LetterEdit {
        LetterEdit {
            index,
            kern_mm: 0.0,
            offset: Point::ZERO,
            scale: 1.0,
            rotate_deg: 0.0,
            shape: None,
            stitch: None,
            underlay: None,
            thread: None,
        }
    }

    /// No change.
    pub fn is_empty(&self) -> bool {
        *self == LetterEdit::new(self.index)
    }

    /// Size, turn and move, in the letter frame of a letter with `center`.
    pub fn transform(&self, center: Point) -> Transform {
        Transform::translate(-center.x, -center.y)
            .then(Transform::scale(self.scale, self.scale))
            .then(Transform::rotate_deg(self.rotate_deg))
            .then(Transform::translate(center.x + self.offset.x, center.y + self.offset.y))
    }
}

/// The row angle of a letter part in the design: `angle` of the lettering
/// (as it lies in the design) and `added` by the font (in the letter, which
/// `placement` turns).
fn part_angle(angle: f64, added: f64, placement: &Transform) -> f64 {
    use crate::edit::transform_angle;
    let still = Transform::IDENTITY;
    let turned = [Point::new(1.0, 0.0), Point::new(0.0, 1.0)]
        .iter()
        .any(|p| placement.apply_vector(*p) != *p);
    match placement.inverse().filter(|_| turned && added != 0.0) {
        Some(back) => transform_angle(transform_angle(angle, &back) + added, placement),
        None => transform_angle(angle + added, &still),
    }
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_one(v: &f64) -> bool {
    *v == 1.0
}

fn is_origin(p: &Point) -> bool {
    *p == Point::ZERO
}

/// The character of each letter of lettering from shapes (ADR 0182): the
/// object replacement character. The text of such lettering has one for
/// each letter, so that the edits of single letters keep their indexes.
pub const SHAPE_CHAR: char = '\u{FFFC}';

/// The letters of lettering from shapes (ADR 0182, P23): the outlines of
/// shapes (the text of a logo) and the columns that the lettering engine
/// made from them. The layout takes the letters from here, not from a
/// font (`emb_letter::shape_letters::ShapesSource`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShapeLetters {
    /// The capital height of the letters as they are here, in mm.
    /// `Lettering::height_mm` scales them from it.
    pub height_mm: f64,
    /// The typical width of the columns at `height_mm`, in mm (for the
    /// size range).
    #[serde(default)]
    pub stroke_mm: f64,
    /// The text is Japanese (ADR 0218): the engine makes the letters with
    /// no tuning of the ends (as for the kana and kanji of a font, ADR
    /// 0154) and with the split of bridges where it has fewer faults. The
    /// user says it: shapes have no character.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub japanese: bool,
    pub letters: Vec<ShapeLetter>,
    /// The order in which the letters sew, as indexes into `letters` (ADR
    /// 0221): the lines in reading order, and each line after the first
    /// from its end that is nearer the end of the line before, so a line
    /// can sew from right to left (its letters are routed for it). Empty:
    /// the order of `letters` (one line, or lettering of an earlier
    /// version).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sew_order: Vec<usize>,
}

/// One letter of lettering from shapes, at the capital height of its
/// [`ShapeLetters`]. The letter frame has its origin at the bottom left
/// corner of the outline (Y down: the outline is above the origin).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShapeLetter {
    /// The origin of the letter frame in lettering space.
    pub at: Point,
    /// The outline: outer rings and their holes, in the letter frame.
    pub outline: Vec<Vec<Point>>,
    /// The baseline of the line of the letter: its Y in the letter frame.
    /// An envelope bends the box from the capital height to the baseline,
    /// as for the letters of a font.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub baseline: f64,
    /// The satin columns in the order and the directions of their route,
    /// with travel runs, in the letter frame. Empty: the letter has no
    /// columns (it sews as fills).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<ObjectKind>,
    /// The columns have a route: they sew in their order
    /// ([`Letter::fixed`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub routed: bool,
    /// The columns cover enough of the letter for the stitch type Auto;
    /// else it sews as fills.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub columns_cover: bool,
}

impl ShapeLetters {
    /// The letters in the order in which they sew (indexes into
    /// `letters`): `sew_order` if it has each letter one time, else the
    /// order of `letters`.
    pub fn sewing_order(&self) -> Vec<usize> {
        let n = self.letters.len();
        let mut seen = vec![false; n];
        let each_once = self.sew_order.len() == n
            && self
                .sew_order
                .iter()
                .all(|&i| i < n && !std::mem::replace(&mut seen[i], true));
        if each_once {
            self.sew_order.clone()
        } else {
            (0..n).collect()
        }
    }

    /// The points that a project file keeps (`project::out_of_range`): the
    /// place of each letter, the points of its outline and the corners of
    /// the box of its columns.
    pub fn points(&self) -> impl Iterator<Item = Point> + '_ {
        self.letters.iter().flat_map(|l| {
            [l.at, Point::new(0.0, l.baseline)]
                .into_iter()
                .chain(l.outline.iter().flatten().copied())
                .chain(
                    l.columns
                        .iter()
                        .filter_map(ObjectKind::control_bbox)
                        .flat_map(|b| [b.min, b.max]),
                )
        })
    }
}

impl ShapeLetter {
    /// The box of the outline in the letter frame.
    pub fn bbox(&self) -> Option<BBox> {
        BBox::from_points(self.outline.iter().flatten().copied())
    }
}

/// A lettering object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lettering {
    /// The text; `\n` starts a new line.
    pub text: String,
    pub font: FontRef,
    /// Capital height (the height of "H"), in mm; for text with Japanese,
    /// Chinese or Korean characters, the height of those characters (see
    /// `character_height`).
    pub height_mm: f64,
    /// The height of text with Japanese, Chinese or Korean characters is the
    /// height of those characters, not the height of a Latin capital (P20
    /// Milestone 5). Lettering of a design saved before has `false` and
    /// keeps its size.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub character_height: bool,
    /// Extra space after each letter, in mm (can be negative).
    #[serde(default)]
    pub letter_spacing_mm: f64,
    /// More space after each letter by the number of letters of the line
    /// (P27, ADR 0291): short names wide, long names narrow. Empty: none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spacing_table: Vec<SpacingStep>,
    /// The width of the letters in percent of the width of the font
    /// ([`WIDTH_PERCENT`]). Not for lettering from shapes.
    #[serde(default = "hundred", skip_serializing_if = "is_hundred")]
    pub width_percent: f64,
    /// The slant of the letters in degrees, positive to the right (at most
    /// [`MAX_SLANT_DEG`]), added to the slant of a made italic.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub slant_deg: f64,
    /// Line distance as a factor of the line height of the font.
    #[serde(default = "one")]
    pub line_spacing: f64,
    #[serde(default)]
    pub justify: Justify,
    #[serde(default, skip_serializing_if = "Baseline::is_straight")]
    pub baseline: Baseline,
    /// The letters stay upright: they do not turn with the baseline (P27,
    /// ADR 0292). Not on a straight baseline and not in a badge.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub upright: bool,
    /// The length that each line of the text fits in (P27, ADR 0292). In a
    /// badge only its way counts: the arcs and the oval give the length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<Fit>,
    /// The size of the letters of the lines that a fit changed, from the
    /// last layout.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<LineLook>,
    /// Bends the text (with a straight baseline only).
    #[serde(default, skip_serializing_if = "Envelope::is_none")]
    pub envelope: Envelope,
    /// The text box that the envelope bends, in lettering space, from the
    /// last layout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope_box: Option<BBox>,
    #[serde(default)]
    pub order: LetterOrder,
    /// The order of the lines, for the orders `Text` and `RightToLeft`.
    #[serde(default, skip_serializing_if = "LineOrder::is_down")]
    pub line_order: LineOrder,
    #[serde(default)]
    pub connection: LetterConnection,
    /// Gaps between letters longer than this get a trim (or a jump), in mm.
    #[serde(default = "trim_over")]
    pub trim_over_mm: f64,
    /// Use the kerning of the font.
    #[serde(default = "yes")]
    pub kerning: bool,
    #[serde(default)]
    pub stitch: LetterStitch,
    #[serde(default = "letter_satin")]
    pub satin: SatinParams,
    #[serde(default = "letter_fill")]
    pub fill: FillParams,
    /// Satin columns that meet at a corner sew as one column that turns (a
    /// mitre corner, `crate::mitre`), not as a stop and a start.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mitre_corners: bool,
    /// A made bold: wider columns and larger fills, for a font with no bold
    /// face (a font with one uses it; v0.3 plan, Stage 5).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    /// A made italic: the letters slant, for a font with no italic face.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    /// A line under each line of text (horizontal text only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underline: Option<Underline>,
    /// An ornament at the ends of each line or under it (horizontal text
    /// only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flourish: Option<Flourish>,
    /// The threads of the parts with a color number: the colors of a font,
    /// the flourish and the underline (ADR 0297).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub part_threads: Vec<crate::PartThread>,
    /// Only the letters of one thread (ADR 0297). `None`: all letters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece: Option<crate::LetterPiece>,
    /// The appliqué steps of the letters of an appliqué font (P32, ADR 0340):
    /// the pieces of all letters sew as one appliqué. `None`: the settings of
    /// the font. Not used if the letters have no appliqué pieces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applique: Option<Box<crate::AppliqueParams>>,
    /// The direction of the text.
    #[serde(default, skip_serializing_if = "TextDirection::is_horizontal")]
    pub direction: TextDirection,
    /// The recommended height range of the font (min, max) in mm, from the
    /// last layout. The design checks warn outside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range_mm: Option<(f64, f64)>,
    /// From lettering space to the design.
    #[serde(default)]
    pub placement: Transform,
    /// Changes to single letters, in index order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<LetterEdit>,
    /// The area that objects in front cut out of the stitches (ADR 0093).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub knockout: Option<Knockout>,
    /// The letters are these shapes, not the letters of a font (ADR 0182):
    /// the text is one [`SHAPE_CHAR`] for each letter, and the font is not
    /// used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shapes: Option<Box<ShapeLetters>>,
    #[serde(default)]
    pub letters: Vec<Letter>,
}

/// A knockout of a lettering (ADR 0093): the objects that sew after the
/// lettering and cover it cut its stitches. The letters stay as they are;
/// only their stitches change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Knockout {
    /// How far the letters stay under the objects in front, in mm.
    #[serde(default)]
    pub overlap_mm: f64,
    /// The cut area in design coordinates, from the last edit
    /// (`Design::settle_knockouts`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub area: Vec<CutArea>,
}

impl Knockout {
    /// The cut area as regions.
    pub fn regions(&self) -> Vec<Region> {
        self.area.iter().map(CutArea::region).collect()
    }
}

/// One part of a cut area: an outer ring and its holes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CutArea {
    pub outer: Vec<Point>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<Point>>,
}

impl CutArea {
    pub fn region(&self) -> Region {
        Region::new(self.outer.clone(), self.holes.clone())
    }

    pub fn from_region(r: &Region) -> CutArea {
        CutArea {
            outer: r.outer.clone(),
            holes: r.holes.clone(),
        }
    }
}

fn one() -> f64 {
    1.0
}

fn hundred() -> f64 {
    100.0
}

fn is_hundred(v: &f64) -> bool {
    *v == 100.0
}

fn yes() -> bool {
    true
}

fn trim_over() -> f64 {
    TRIM_OVER_MM
}

/// Satin settings for letters: as a normal satin.
pub fn letter_satin() -> SatinParams {
    SatinParams::default()
}

/// Fill settings for letters: rows at 45 degrees.
pub fn letter_fill() -> FillParams {
    FillParams::default()
}

impl Lettering {
    /// A lettering object with no letters yet, with the baseline start at `at`.
    pub fn new(text: &str, font: FontRef, height_mm: f64, at: Point) -> Lettering {
        Lettering {
            text: text.to_string(),
            font,
            height_mm,
            character_height: true,
            letter_spacing_mm: 0.0,
            spacing_table: Vec::new(),
            width_percent: 100.0,
            slant_deg: 0.0,
            line_spacing: 1.0,
            justify: Justify::default(),
            baseline: Baseline::Straight,
            upright: false,
            fit: None,
            lines: Vec::new(),
            envelope: Envelope::default(),
            envelope_box: None,
            order: LetterOrder::Text,
            line_order: LineOrder::Down,
            connection: LetterConnection::Trim,
            trim_over_mm: TRIM_OVER_MM,
            kerning: true,
            stitch: LetterStitch::default(),
            satin: letter_satin(),
            fill: letter_fill(),
            mitre_corners: false,
            bold: false,
            italic: false,
            underline: None,
            flourish: None,
            part_threads: Vec::new(),
            applique: None,
            piece: None,
            direction: TextDirection::Horizontal,
            range_mm: None,
            placement: Transform::translate(at.x, at.y),
            edits: Vec::new(),
            knockout: None,
            shapes: None,
            letters: Vec::new(),
        }
    }

    /// Lettering from shapes (ADR 0182): the letters `shapes`, with the
    /// origin of lettering space at `at`. The letters are made by the
    /// layout (`emb_letter::relayout`).
    pub fn of_shapes(shapes: ShapeLetters, at: Point) -> Lettering {
        let text: String = std::iter::repeat_n(SHAPE_CHAR, shapes.letters.len()).collect();
        Lettering {
            character_height: false,
            ..Lettering::new(&text, FontRef::new("", ""), shapes.height_mm, at)
        }
        .with_shapes(shapes)
    }

    fn with_shapes(mut self, shapes: ShapeLetters) -> Lettering {
        self.shapes = Some(Box::new(shapes));
        self
    }

    /// `true` for lettering from shapes (ADR 0182): it has no text and no
    /// font to show or change.
    pub fn from_shapes(&self) -> bool {
        self.shapes.is_some()
    }

    /// The name of the font of the lettering for messages: "Lettering from
    /// shapes" for lettering from shapes.
    pub fn font_label(&self) -> String {
        if self.from_shapes() {
            text::tr("Lettering from shapes").to_string()
        } else {
            self.font.label()
        }
    }

    /// `true` if a program before P27 cannot open the lettering, or shows other
    /// letters or colors after its next change of the text, with no word
    /// (ADR 0281): the threads of the letters, a baseline, an alignment, an order
    /// or a join that it does not know, and each setting that changes the
    /// shape or the place of the letters. Not the order of the lines: only
    /// the way of the needle is another one.
    pub fn needs_version_2(&self, own: crate::ThreadId) -> bool {
        self.piece.is_some()
            || self.named_threads().any(|t| t != own)
            || matches!(self.baseline, Baseline::Oval { .. } | Baseline::Badge { .. })
            || self.justify == Justify::Full
            || self.order == LetterOrder::RightToLeft
            || self.connection == LetterConnection::Baseline
            || self.width_percent != 100.0
            || self.slant_deg != 0.0
            || self.has_applique()
            || self.fit.is_some()
            || self.flourish.is_some()
            || (self.upright && !self.baseline.is_straight())
            || !self.spacing_table.is_empty()
            || self.edits.iter().any(|e| {
                let s = e.shape.as_ref().and_then(|s| s.style);
                s.is_some_and(|s| s.slant_deg != 0.0 || s.width_percent != 100.0)
            })
    }

    /// `true` if a letter has an appliqué piece (P32, ADR 0340): the font is
    /// an appliqué font.
    pub fn has_applique(&self) -> bool {
        self.parts().any(|p| matches!(p, ObjectKind::Applique { .. }))
    }

    /// The appliqué steps of the letters: of the lettering, else of the first
    /// piece as the font has it. `None`: the letters have no appliqué pieces.
    pub fn applique_params(&self) -> Option<&crate::AppliqueParams> {
        let of_font = self.parts().find_map(|p| match p {
            ObjectKind::Applique { params, .. } => Some(params),
            _ => None,
        })?;
        Some(self.applique.as_deref().unwrap_or(of_font))
    }

    /// The slant of the letters in degrees, in its range (a file can have
    /// any number).
    pub fn slant(&self) -> f64 {
        if self.slant_deg.is_finite() {
            self.slant_deg.clamp(-MAX_SLANT_DEG, MAX_SLANT_DEG)
        } else {
            0.0
        }
    }

    /// The width of the letters as a factor, in its range.
    pub fn width_factor(&self) -> f64 {
        if self.width_percent.is_finite() {
            self.width_percent.clamp(WIDTH_PERCENT.0, WIDTH_PERCENT.1) / 100.0
        } else {
            1.0
        }
    }

    /// The capital height and the width factor of the letters of line `line`,
    /// and the space that a fit added after each letter ([`Fit`], a badge).
    pub fn line_size(&self, line: usize) -> (f64, f64, f64) {
        match self.lines.iter().find(|x| x.line == line) {
            Some(x) => (x.height_mm, x.width_percent / 100.0, x.spacing_mm),
            None => (self.height_mm, self.width_factor(), 0.0),
        }
    }

    /// The lines of the text in their sew order, each with `true` if it sews
    /// from right to left. `None`: the letters do not sew line by line, or
    /// they sew in the order of the text.
    pub fn line_sequence(&self) -> Option<Vec<(usize, bool)>> {
        let to_left = match self.order {
            LetterOrder::Text => false,
            LetterOrder::RightToLeft => true,
            _ => return None,
        };
        if self.from_shapes() || self.direction.is_stacked() || (!to_left && self.line_order.is_down()) {
            return None;
        }
        let mut lines: Vec<(usize, bool)> = self
            .text
            .split('\n')
            .enumerate()
            // Text in Arabic or Hebrew always starts on the right.
            .map(|(i, line)| (i, to_left || line_is_rtl(line)))
            .collect();
        match self.line_order {
            LineOrder::Down => {}
            LineOrder::Up => lines.reverse(),
            LineOrder::BackAndForth => {
                // Each second line with letters goes back.
                let full: Vec<bool> = self.text.split('\n').map(|x| !x.trim().is_empty()).collect();
                let mut turn = false;
                let first = lines.iter().find(|(i, _)| full[*i]).is_some_and(|x| x.1);
                for (i, left) in &mut lines {
                    if full[*i] {
                        *left = first != turn;
                        turn = !turn;
                    }
                }
            }
        }
        Some(lines)
    }

    /// `true` if line `line` sews against the direction of its script.
    pub fn sews_back(&self, line: usize) -> bool {
        self.line_sequence()
            .and_then(|v| v.into_iter().find(|x| x.0 == line))
            .is_some_and(|(_, left)| left != self.text.split('\n').nth(line).is_some_and(line_is_rtl))
    }

    /// The styles that the letters of a line with the width factor `width`
    /// have, for a shape that is kept ([`LetterShape::style`]).
    fn shape_style(&self, width: f64) -> Option<ShapeStyle> {
        let style = ShapeStyle {
            bold: self.bold,
            italic: self.italic,
            slant_deg: self.slant(),
            width_percent: width * 100.0,
        };
        (style != ShapeStyle::default()).then_some(style)
    }

    /// The edit of the character at `index`, if it has one.
    pub fn edit(&self, index: usize) -> Option<&LetterEdit> {
        self.edits.iter().find(|e| e.index == index)
    }

    /// The edit of the character at `index`; a new empty one if it has none.
    pub fn edit_mut(&mut self, index: usize) -> &mut LetterEdit {
        let i = match self.edits.binary_search_by_key(&index, |e| e.index) {
            Ok(i) => i,
            Err(i) => {
                self.edits.insert(i, LetterEdit::new(index));
                i
            }
        };
        &mut self.edits[i]
    }

    /// Removes the edits that change nothing.
    pub fn prune_edits(&mut self) {
        self.edits.retain(|e| !e.is_empty());
    }

    /// Removes all changes by hand from the character at `index`.
    pub fn reset_letter(&mut self, index: usize) {
        self.edits.retain(|e| e.index != index);
    }

    /// A point of the letter frame of letter `letter` in the design, with
    /// the envelope.
    pub fn letter_point(&self, letter: usize, p: Point) -> Option<Point> {
        let q = self.letter_to_lettering(letter)?.apply(p);
        let q = self.warp().map_or(q, |(e, b)| e.warp(&b, q));
        Some(self.placement.apply(q))
    }

    /// Changes the edit of letter `letter` with `f` and moves its parts to
    /// match, with no new layout (so with no font). Use a new layout for a
    /// change of `kern_mm` or `shape`: they move other letters or change the
    /// parts.
    pub fn change_letter(&mut self, letter: usize, f: impl FnOnce(&mut LetterEdit)) {
        let Some(old) = self.letter_to_lettering(letter).and_then(|t| t.inverse()) else {
            return;
        };
        let index = self.letters[letter].index;
        f(self.edit_mut(index));
        self.prune_edits();
        let Some(new) = self.letter_to_lettering(letter) else {
            return;
        };
        let t = old.then(new);
        let Some(unplace) = self.placement.inverse() else {
            return;
        };
        let (place, warp) = (self.placement, self.warp());
        for p in &mut self.letters[letter].parts {
            crate::envelope::map_points(p, &|q| {
                let q = unplace.apply(q);
                let q = warp.map_or(q, |(e, b)| e.unwarp(&b, q));
                let q = t.apply(q);
                place.apply(warp.map_or(q, |(e, b)| e.warp(&b, q)))
            });
        }
        self.apply_params();
    }

    /// The envelope and its box, if the text is bent.
    pub fn warp(&self) -> Option<(Envelope, BBox)> {
        (!self.envelope.is_none() && self.baseline.is_straight())
            .then_some(self.envelope_box.map(|b| (self.envelope, b)))
            .flatten()
    }

    /// The transform from the letter frame of letter `letter` to lettering
    /// space (before the envelope), with the edit of the letter.
    pub fn letter_to_lettering(&self, letter: usize) -> Option<Transform> {
        let l = self.letters.get(letter)?;
        let edit = self
            .edit(l.index)
            .map_or(Transform::IDENTITY, |e| e.transform(l.center));
        Some(edit.then(l.frame))
    }

    /// The letter (index in `letters`) that path `k` of the object (see
    /// `ObjectKind::paths`) is in.
    pub fn letter_of_path(&self, k: usize) -> Option<usize> {
        let mut first = 0;
        for (i, l) in self.letters.iter().enumerate() {
            let n: usize = l.parts.iter().map(|p| p.paths().count()).sum();
            if k < first + n {
                return Some(i);
            }
            first += n;
        }
        None
    }

    /// The paths of letter `letter`, as indexes into `ObjectKind::paths`.
    pub fn paths_of_letter(&self, letter: usize) -> std::ops::Range<usize> {
        let count = |l: &Letter| l.parts.iter().map(|p| p.paths().count()).sum::<usize>();
        let first = self.letters.iter().take(letter).map(count).sum();
        first..first + self.letters.get(letter).map_or(0, count)
    }

    /// Keeps the current parts of letter `letter` (for example after a
    /// change of its nodes) as its shape, so that a new layout keeps them.
    pub fn keep_shape(&mut self, letter: usize) {
        let Some(l) = self.letters.get(letter) else { return };
        // The shape is before the edit and the envelope.
        let (Some(inv), Some(unplace)) = (
            self.letter_to_lettering(letter).and_then(|t| t.inverse()),
            self.placement.inverse(),
        ) else {
            return;
        };
        let warp = self.warp();
        let (height_mm, width, _) = self.line_size(l.line);
        let parts = l
            .parts
            .iter()
            .map(|p| {
                let mut p = p.clone();
                crate::envelope::map_points(&mut p, &|q| {
                    let q = unplace.apply(q);
                    inv.apply(warp.map_or(q, |(e, b)| e.unwarp(&b, q)))
                });
                p
            })
            .collect();
        let shape = LetterShape {
            text: l.text.clone(),
            height_mm,
            parts,
            style: self.shape_style(width),
            colors: if l.tuning.iter().any(|t| t.color > 0) {
                l.tuning.iter().map(|t| t.color).collect()
            } else {
                Vec::new()
            },
        };
        let index = l.index;
        self.edit_mut(index).shape = Some(shape);
    }

    /// Moves the edits to a new text: the characters before and after the
    /// changed part keep their edits; the changed characters lose them.
    pub fn retarget_edits(&mut self, new_text: &str) {
        if self.edits.is_empty() {
            return;
        }
        let old: Vec<char> = self.text.chars().collect();
        let new: Vec<char> = new_text.chars().collect();
        let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let max_suffix = old.len().min(new.len()) - prefix;
        let suffix = old
            .iter()
            .rev()
            .zip(new.iter().rev())
            .take(max_suffix)
            .take_while(|(a, b)| a == b)
            .count();
        let (old_len, new_len) = (old.len(), new.len());
        self.edits.retain_mut(|e| {
            if e.index < prefix {
                true
            } else if e.index >= old_len - suffix && e.index < old_len {
                e.index = e.index + new_len - old_len;
                true
            } else {
                false
            }
        });
    }

    /// All parts of all letters, in sew order.
    pub fn parts(&self) -> impl Iterator<Item = &ObjectKind> + '_ {
        self.letters.iter().flat_map(|l| l.parts.iter())
    }

    pub fn parts_mut(&mut self) -> impl Iterator<Item = &mut ObjectKind> + '_ {
        self.letters.iter_mut().flat_map(|l| l.parts.iter_mut())
    }

    /// Sets new letters, made in lettering space: applies the placement and
    /// the satin and fill settings of the object.
    pub fn set_letters(&mut self, mut letters: Vec<Letter>) {
        let t = self.placement;
        for part in letters.iter_mut().flat_map(|l| l.parts.iter_mut()) {
            part.transform(&t);
        }
        self.letters = letters;
        self.keep_piece();
        self.apply_params();
    }

    /// The middle of the box of the letters in lettering space (the box of
    /// the text before the turn of the placement), in design coordinates.
    /// `None` with no letters.
    pub fn middle(&self) -> Option<Point> {
        let inv = self.placement.inverse()?;
        let b = BBox::from_points(
            self.parts()
                .flat_map(|p| p.paths())
                .flat_map(|path| path.points())
                .map(|q| inv.apply(q)),
        )?;
        Some(self.placement.apply(b.center()))
    }

    /// Moves the lettering (its place and its letters) by `v` mm.
    pub fn move_by(&mut self, v: Point) {
        let t = Transform::translate(v.x, v.y);
        self.placement = self.placement.then(t);
        for part in self.parts_mut() {
            part.transform(&t);
        }
    }

    /// Moves the lettering so that its middle ([`Lettering::middle`]) is at
    /// `to` (ADR 0249): a change of the font or of the space between the
    /// letters keeps the middle of the text in its place. Returns the move.
    /// `None` (no move) with no letters, for lettering from shapes, or on an
    /// arc, a circle or a line: such a baseline stays in its place, and the
    /// alignment tells where the text gets longer or shorter.
    pub fn keep_middle(&mut self, to: Point) -> Option<Point> {
        if self.from_shapes() || !self.baseline.is_straight() {
            return None;
        }
        let v = to - self.middle()?;
        self.move_by(v);
        Some(v)
    }

    /// Moves the vertical scale of the placement into the lettering: the
    /// height, the spacing, the changes by hand, the baseline and the
    /// envelope box get larger or smaller, and the placement keeps only the
    /// turn, the move and a stretch (the width as a part of the height). The
    /// letters in the design do not change. After a scale on the canvas,
    /// `height_mm` is the real capital height again.
    pub fn scale_into_height(&mut self) {
        let s = self.placement.apply_vector(Point::new(0.0, 1.0)).length();
        if !(s.is_finite() && s > 1e-9) || (s - 1.0).abs() < 1e-12 {
            return;
        }
        let k = Transform::scale(s, s);
        self.placement = Transform::scale(1.0 / s, 1.0 / s).then(self.placement);
        self.height_mm *= s;
        self.letter_spacing_mm *= s;
        for step in &mut self.spacing_table {
            step.spacing_mm *= s;
        }
        if let Some(u) = &mut self.underline {
            u.gap_mm *= s;
            u.thickness_mm *= s;
        }
        for e in &mut self.edits {
            e.kern_mm *= s;
            e.offset = e.offset * s;
        }
        match &mut self.baseline {
            Baseline::Straight => {}
            Baseline::Arc { radius_mm, .. } | Baseline::Circle { radius_mm, .. } => *radius_mm *= s,
            Baseline::Path { path } => *path = path.transformed(&k),
            Baseline::Oval { rx_mm, ry_mm, .. } | Baseline::Badge { rx_mm, ry_mm, .. } => {
                *rx_mm *= s;
                *ry_mm *= s;
            }
        }
        if let Some(f) = &mut self.fit {
            f.length_mm *= s;
        }
        for x in &mut self.lines {
            x.height_mm *= s;
            x.spacing_mm *= s;
        }
        self.envelope_box = self.envelope_box.map(|b| BBox::new(k.apply(b.min), k.apply(b.max)));
        for l in &mut self.letters {
            l.frame.e *= s;
            l.frame.f *= s;
            l.center = l.center * s;
        }
    }

    /// Copies the satin and fill settings of the object to the parts, with
    /// the settings that the font gives to a part ([`PartTuning`]) and the
    /// underlay of each letter that has its own.
    ///
    /// The settings are those of the lettering as it lies in the design: a
    /// turn or a mirror changed them with the letters (`ObjectKind::transform`),
    /// so the placement does not turn them again (P27: after a turn of 30
    /// degrees, the next change of a setting turned the rows by 30 degrees
    /// more, ADR 0290). The angle that the font adds to a part is an angle in
    /// the letter: it turns with the placement.
    pub fn apply_params(&mut self) {
        let (satin, fill, t) = (self.satin.clone(), self.fill.clone(), self.placement);
        let applique = self.applique.clone();
        let underlays: Vec<Option<Underlay>> = self
            .letters
            .iter()
            .map(|l| self.edit(l.index).and_then(|e| e.underlay.clone()))
            .collect();
        for (letter, underlay) in self.letters.iter_mut().zip(underlays) {
            // The settings of the font are for the parts as the font has
            // them; a letter with other parts has none.
            let tuned = letter.tuning.len() == letter.parts.len();
            for (i, part) in letter.parts.iter_mut().enumerate() {
                let tune = tuned.then(|| &letter.tuning[i]);
                // The underlay: of the letter in this design, else of the
                // font, else of the object.
                // Under open stitches (P27 Milestone 6) the underlay of the
                // font would show.
                let open = match part {
                    ObjectKind::Fill { .. } => fill.pattern.is_open(),
                    _ => satin.pattern.is_open(),
                };
                let of_font = tune.filter(|_| !open).and_then(|t| t.underlay.as_ref());
                let underlay = underlay.as_ref().or(of_font);
                let pull = tune.map_or(0.0, |t| t.pull_mm);
                match part {
                    ObjectKind::Satin { params, .. } => {
                        // A wide column that the stitch type Auto made a
                        // tatami column (P20) stays one, if the object
                        // has satin columns.
                        let tatami = matches!(params.pattern, ColumnPattern::Tatami { .. }) && satin.pattern.is_satin();
                        *params = if tatami {
                            satin.with_type(params.pattern)
                        } else {
                            satin.clone()
                        };
                        params.pull_compensation_mm = (params.pull_compensation_mm + pull).max(0.0);
                        if let Some(u) = underlay {
                            params.underlay = u.clone();
                        }
                    }
                    ObjectKind::Fill { params, .. } => {
                        *params = fill.clone();
                        params.angle_deg = part_angle(fill.angle_deg, tune.map_or(0.0, |t| t.angle_deg), &t);
                        params.pull_compensation_mm = (params.pull_compensation_mm + pull).max(0.0);
                        if let Some(u) = underlay {
                            params.underlay = u.clone();
                        }
                    }
                    ObjectKind::Applique { params, .. } => {
                        if let Some(a) = &applique {
                            *params = (**a).clone();
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// A text for the design checks if the height is outside the
    /// recommended range of the font, in the units of the program
    /// (`emb_geom::units`, ADR 0187).
    pub fn size_warning(&self) -> Option<String> {
        let (lo, hi) = self.range_mm?;
        // The size of a line that a fit made smaller or narrower: narrow
        // letters have narrow columns, as smaller letters have.
        let own = self.width_factor();
        let least = self
            .lines
            .iter()
            .map(|x| x.height_mm * (x.width_percent / 100.0 / own).min(1.0))
            .fold(f64::INFINITY, f64::min);
        if least < lo - 1e-6 && least < self.height_mm {
            let units = emb_geom::units::current();
            let values: [&dyn std::fmt::Display; 3] = [
                &units.fmt_dec(least, 1),
                &self.font_label(),
                &units.fmt_range(lo, hi, 0),
            ];
            return Some(text::place(
                text::tr("The letters are as small as {} to fit: smaller than the size range of {} ({})"),
                &values,
            ));
        }
        let template = if self.height_mm < lo - 1e-6 {
            text::tr("Lettering {} is smaller than the size range of {} ({})")
        } else if self.height_mm > hi + 1e-6 {
            text::tr("Lettering {} is larger than the size range of {} ({})")
        } else {
            return None;
        };
        let units = emb_geom::units::current();
        let values: [&dyn std::fmt::Display; 3] = [
            &units.fmt_dec(self.height_mm, 1),
            &self.font_label(),
            &units.fmt_range(lo, hi, 0),
        ];
        Some(text::place(template, &values))
    }

    /// The characters of the text that have no letter: the font does not
    /// have them. Each one time, in the order of the text. Spaces and
    /// signs that are not seen are not in the list.
    pub fn missing_characters(&self) -> Vec<char> {
        // The letters of shapes are not characters of a font.
        if self.from_shapes() {
            return Vec::new();
        }
        let chars: Vec<char> = self.text.chars().collect();
        let mut has = vec![false; chars.len()];
        for letter in &self.letters {
            let n = letter.text.chars().count();
            for slot in has.iter_mut().skip(letter.index).take(n) {
                *slot = true;
            }
        }
        // Signs with no shape: they join or part letters, or set a direction.
        let unseen = |c: char| matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}');
        let mut out: Vec<char> = Vec::new();
        for (c, _) in chars.iter().zip(&has).filter(|(_, has)| !**has) {
            if !(c.is_whitespace() || c.is_control() || unseen(*c) || out.contains(c)) {
                out.push(*c);
            }
        }
        out
    }

    /// A text for the design checks if the font has no letters for some
    /// characters of the text.
    pub fn missing_warning(&self) -> Option<String> {
        let missing = self.missing_characters();
        if missing.is_empty() {
            return None;
        }
        let list: Vec<String> = missing.iter().take(12).map(char::to_string).collect();
        Some(text::fill(
            "The font {} has no letters for: {}",
            &[&self.font.label(), &list.join(" ")],
        ))
    }

    /// The lines of the text.
    pub fn lines(&self) -> Vec<&str> {
        self.text.split('\n').collect()
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;

    use super::*;

    /// ADR 0221: the layout takes the sew order of lettering from shapes
    /// only if it has each letter one time (a file can have any numbers).
    #[test]
    fn a_sew_order_with_each_letter_once_is_used() {
        let letter = ShapeLetter {
            at: Point::ZERO,
            outline: Vec::new(),
            baseline: 0.0,
            columns: Vec::new(),
            routed: false,
            columns_cover: false,
        };
        let mut s = ShapeLetters {
            height_mm: 10.0,
            stroke_mm: 1.0,
            japanese: false,
            letters: vec![letter; 3],
            sew_order: vec![0, 2, 1],
        };
        assert_eq!(s.sewing_order(), vec![0, 2, 1]);
        for bad in [vec![], vec![0, 1], vec![0, 0, 1], vec![0, 1, 3]] {
            s.sew_order = bad;
            assert_eq!(s.sewing_order(), vec![0, 1, 2]);
        }
    }
    use crate::SatinGeometry;

    fn square(at: f64) -> ObjectKind {
        ObjectKind::Fill {
            outer: Path::rect(emb_geom::BBox::new(Point::new(at, -10.0), Point::new(at + 5.0, 0.0))),
            holes: vec![],
            params: FillParams::default(),
        }
    }

    #[test]
    fn letters_get_placement_and_settings() {
        let mut l = Lettering::new("AB", FontRef::new("Lato", "Bold"), 10.0, Point::new(100.0, 50.0));
        l.fill.spacing_mm = 0.5;
        l.satin.spacing_mm = 0.3;
        l.set_letters(vec![
            Letter {
                text: "A".into(),
                line: 0,
                index: 0,
                frame: Transform::IDENTITY,
                center: Point::ZERO,
                parts: vec![square(0.0)],
                fixed: false,
                tuning: Vec::new(),
            },
            Letter {
                text: "B".into(),
                line: 0,
                index: 0,
                frame: Transform::IDENTITY,
                center: Point::ZERO,
                parts: vec![ObjectKind::Satin {
                    geometry: SatinGeometry::from_centerline(
                        &Path::new()
                            .move_to(Point::new(7.0, 0.0))
                            .line_to(Point::new(7.0, -10.0)),
                        1.0,
                    ),
                    params: SatinParams::default(),
                }],
                fixed: false,
                tuning: Vec::new(),
            },
        ]);
        let b = l
            .parts()
            .next()
            .unwrap()
            .paths()
            .next()
            .unwrap()
            .control_bbox()
            .unwrap();
        assert_eq!(b.min, Point::new(100.0, 40.0));
        let ObjectKind::Fill { params, .. } = &l.letters[0].parts[0] else {
            panic!()
        };
        assert_eq!(params.spacing_mm, 0.5);
        let ObjectKind::Satin { params, .. } = &l.letters[1].parts[0] else {
            panic!()
        };
        assert_eq!(params.spacing_mm, 0.3);
        assert_eq!(FontRef::new("Lato", "Regular").label(), "Lato");
        assert_eq!(l.font.label(), "Lato Bold");
        assert!(FontRef::new("lato", "BOLD").same(&l.font));
        assert!(!FontRef::embroidery("Lato", "Bold").same(&l.font));
        l.range_mm = Some((8.0, 40.0));
        assert!(l.size_warning().is_none());
        l.height_mm = 6.0;
        assert_eq!(
            l.size_warning().as_deref(),
            Some("Lettering 6.0 mm is smaller than the size range of Lato Bold (8–40 mm)")
        );
        // In the units of the program (ADR 0187).
        emb_geom::units::set_current(emb_geom::units::Units::Inch);
        let inch = l.size_warning();
        emb_geom::units::set_current(emb_geom::units::Units::Mm);
        assert_eq!(
            inch.as_deref(),
            Some("Lettering 0.236 in is smaller than the size range of Lato Bold (0.31–1.57 in)")
        );
    }

    #[test]
    fn the_characters_with_no_letter() {
        let mut l = Lettering::new(
            "ab ab
cd",
            FontRef::new("Lato", "Bold"),
            10.0,
            Point::ZERO,
        );
        let letter = |text: &str, index: usize| Letter {
            text: text.into(),
            index,
            parts: vec![square(0.0)],
            ..Default::default()
        };
        // The font has "a" and the ligature "cd", but no "b".
        l.set_letters(vec![letter("a", 0), letter("a", 3), letter("cd", 6)]);
        assert_eq!(l.missing_characters(), vec!['b']);
        let warning = l.missing_warning().unwrap();
        assert!(warning.contains("Lato Bold") && warning.ends_with(": b"), "{warning}");
        // All characters have a letter: no warning. Spaces and line breaks
        // are not characters with a letter.
        l.set_letters(vec![
            letter("a", 0),
            letter("b", 1),
            letter("a", 3),
            letter("b", 4),
            letter("cd", 6),
        ]);
        assert!(l.missing_characters().is_empty() && l.missing_warning().is_none());
    }

    #[test]
    fn change_one_letter_with_no_font() {
        let mut l = Lettering::new("AB", FontRef::new("Lato", "Bold"), 10.0, Point::new(100.0, 50.0));
        let letter = |at: f64, index: usize| Letter {
            text: "A".into(),
            line: 0,
            index,
            frame: Transform::translate(at, 0.0),
            center: Point::new(2.5, -5.0),
            parts: vec![square(at)],
            fixed: false,
            tuning: Vec::new(),
        };
        l.set_letters(vec![letter(0.0, 0), letter(7.0, 1)]);
        assert_eq!(l.paths_of_letter(1), 1..2);
        assert_eq!(l.letter_of_path(1), Some(1));
        assert_eq!(l.letter_of_path(2), None);
        let bb = |l: &Lettering, i: usize| l.letters[i].parts[0].control_bbox().unwrap();
        let before = bb(&l, 1);
        l.change_letter(1, |e| {
            e.offset = Point::new(1.0, 2.0);
            e.rotate_deg = 90.0;
        });
        let after = bb(&l, 1);
        // Turned a quarter about the middle (109.5, 45) of the letter box, then moved.
        assert!((after.width() - before.height()).abs() < 1e-9);
        assert!(after.center().distance(Point::new(110.5, 47.0)) < 1e-9, "{after:?}");
        assert_eq!(bb(&l, 0), square_box(100.0));
        // Back again: the edit is removed.
        l.change_letter(1, |e| {
            e.offset = Point::ZERO;
            e.rotate_deg = 0.0;
        });
        assert!(l.edits.is_empty());
        assert!(bb(&l, 1).min.distance(before.min) < 1e-9);
    }

    fn square_box(x: f64) -> emb_geom::BBox {
        emb_geom::BBox::new(Point::new(x, 40.0), Point::new(x + 5.0, 50.0))
    }

    #[test]
    fn edits_follow_text_changes() {
        let mut l = Lettering::new("Anna", FontRef::new("Lato", "Bold"), 10.0, Point::ZERO);
        for i in 0..4 {
            l.edit_mut(i).kern_mm = i as f64 + 1.0;
        }
        assert_eq!(l.edits.iter().map(|e| e.index).collect::<Vec<_>>(), [0, 1, 2, 3]);
        // "Anna" to "Annia": the changed middle loses its edits, the end moves.
        l.retarget_edits("Annia");
        assert_eq!(
            l.edits.iter().map(|e| (e.index, e.kern_mm)).collect::<Vec<_>>(),
            [(0, 1.0), (1, 2.0), (2, 3.0), (4, 4.0)]
        );
        l.text = "Annia".into();
        l.retarget_edits("Annika");
        assert_eq!(
            l.edits.iter().map(|e| (e.index, e.kern_mm)).collect::<Vec<_>>(),
            [(0, 1.0), (1, 2.0), (2, 3.0), (5, 4.0)]
        );
        l.text = "Annika".into();
        l.retarget_edits("Annika!");
        assert_eq!(l.edits.len(), 4);
        l.edit_mut(5).kern_mm = 0.0;
        l.prune_edits();
        assert_eq!(l.edits.len(), 3);
        l.reset_letter(0);
        assert_eq!(l.edits.len(), 2);
        assert!(l.edit(1).is_some() && l.edit(0).is_none());
    }

    #[test]
    fn a_tatami_column_of_auto_stays_one() {
        // Auto makes a wide column a tatami column (P20 Milestone 2); the
        // settings of the object keep its type.
        let column = |pattern: ColumnPattern| ObjectKind::Satin {
            geometry: SatinGeometry {
                rail_a: Path::new().move_to(Point::new(0.0, 0.0)).line_to(Point::new(0.0, 50.0)),
                rail_b: Path::new()
                    .move_to(Point::new(15.0, 0.0))
                    .line_to(Point::new(15.0, 50.0)),
                rungs: Vec::new(),
            },
            params: SatinParams::default().with_type(pattern),
        };
        let tatami = ColumnPattern::Tatami { stitch_mm: 3.5 };
        let mut l = Lettering::new("I", FontRef::new("Lato", "Bold"), 60.0, Point::ZERO);
        l.satin.pull_compensation_mm = 0.35;
        let letter = |parts: Vec<ObjectKind>| Letter {
            text: "I".into(),
            line: 0,
            index: 0,
            frame: Transform::IDENTITY,
            center: Point::ZERO,
            parts,
            fixed: false,
            tuning: Vec::new(),
        };
        l.set_letters(vec![letter(vec![column(tatami), column(ColumnPattern::Satin)])]);
        let params = |l: &Lettering, i: usize| match &l.letters[0].parts[i] {
            ObjectKind::Satin { params, .. } => params.clone(),
            _ => unreachable!(),
        };
        let p = params(&l, 0);
        assert_eq!(p.pattern, tatami);
        assert_eq!((p.spacing_mm, p.short_stitches), (0.8, false));
        assert_eq!(p.pull_compensation_mm, 0.35, "the pull compensation of the object");
        assert_eq!(params(&l, 1), l.satin, "a satin column gets the settings of the object");
        // Columns of another type for the object: all columns get it.
        l.satin = SatinParams::default().with_type(ColumnPattern::Zigzag);
        l.apply_params();
        assert_eq!(params(&l, 0).pattern, ColumnPattern::Zigzag);
        assert_eq!(params(&l, 1).pattern, ColumnPattern::Zigzag);
    }

    /// ADR 0290: a turn or a mirror turns the rows of the letters one time.
    /// Before, the next change of a setting (`apply_params`) turned them
    /// again.
    #[test]
    fn a_change_after_a_turn_does_not_turn_the_rows_again() {
        let angles = |k: &ObjectKind| match k {
            ObjectKind::Lettering(l) => l
                .parts()
                .map(|p| match p {
                    ObjectKind::Fill { params, .. } => params.angle_deg,
                    _ => unreachable!(),
                })
                .collect::<Vec<f64>>(),
            _ => unreachable!(),
        };
        let mirror = Transform::scale(-1.0, 1.0);
        for t in [
            Transform::rotate_deg(30.0),
            mirror,
            Transform::rotate_deg(70.0).then(mirror),
            Transform::scale(2.0, 1.0),
        ] {
            let mut l = Lettering::new("AB", FontRef::new("F", ""), 10.0, Point::new(3.0, 4.0));
            l.fill.angle_deg = 20.0;
            let letter = |at: f64, added: f64| Letter {
                text: "A".into(),
                parts: vec![square(at)],
                tuning: vec![PartTuning {
                    angle_deg: added,
                    ..Default::default()
                }],
                ..Default::default()
            };
            // The font turns the rows of the second letter by 25 degrees.
            l.set_letters(vec![letter(0.0, 0.0), letter(10.0, 25.0)]);
            let mut k = ObjectKind::Lettering(Box::new(l));
            assert_eq!(angles(&k), [20.0, 45.0]);
            k.transform(&t);
            let turned = angles(&k);
            if let ObjectKind::Lettering(l) = &mut k {
                l.satin.spacing_mm = 0.5;
                l.apply_params();
            }
            let after = angles(&k);
            for (a, b) in turned.iter().zip(&after) {
                let d = (a - b).rem_euclid(180.0);
                assert!(d.min(180.0 - d) < 1e-6, "{t:?}: {turned:?} {after:?}");
            }
        }
    }

    #[test]
    fn serde_round_trip_and_defaults() {
        let mut l = Lettering::new("Hi\nthere", FontRef::new("Lato", "Regular"), 12.0, Point::new(1.0, 2.0));
        l.baseline = Baseline::Arc {
            radius_mm: 30.0,
            clockwise: false,
        };
        l.edit_mut(0).rotate_deg = 5.0;
        l.set_letters(vec![Letter {
            text: "H".into(),
            line: 0,
            index: 0,
            frame: Transform::IDENTITY,
            center: Point::ZERO,
            parts: vec![square(0.0)],
            fixed: false,
            tuning: Vec::new(),
        }]);
        let kind = ObjectKind::Lettering(Box::new(l));
        let json = serde_json::to_string(&kind).unwrap();
        assert_eq!(serde_json::from_str::<ObjectKind>(&json).unwrap(), kind);
        let min: Lettering =
            serde_json::from_str(r#"{"text":"A","font":{"family":"F","style":""},"height_mm":5}"#).unwrap();
        assert!(min.kerning && min.line_spacing == 1.0 && min.letters.is_empty());
        // Lettering of a design saved before P20 Milestone 5 keeps the
        // capital height; new lettering has the height of its characters.
        assert!(!min.character_height);
        assert!(Lettering::new("A", FontRef::new("F", ""), 5.0, Point::ZERO).character_height);
        assert_eq!(min.lines(), ["A"]);
    }

    /// ADR 0249: the middle is the middle of the text box before the turn
    /// of the placement, and `keep_middle` moves the lettering, not its
    /// shape. An arc stays in its place.
    #[test]
    fn the_middle_of_turned_lettering_stays_in_its_place() {
        let letter = |at: f64| Letter {
            text: "A".into(),
            line: 0,
            index: 0,
            frame: Transform::IDENTITY,
            center: Point::ZERO,
            parts: vec![square(at)],
            fixed: false,
            tuning: Vec::new(),
        };
        let mut l = Lettering::new("AB", FontRef::new("F", ""), 10.0, Point::ZERO);
        l.placement = Transform::rotate_deg(30.0).then(Transform::translate(40.0, 20.0));
        l.set_letters(vec![letter(0.0), letter(10.0)]);
        // The text box is (0, -10) to (15, 0) in lettering space.
        let middle = l.middle().unwrap();
        assert!(middle.distance(l.placement.apply(Point::new(7.5, -5.0))) < 1e-9);
        // More space between the letters: the text is longer at its end.
        let mut wide = l.clone();
        wide.set_letters(vec![letter(0.0), letter(20.0)]);
        let v = wide.keep_middle(middle).unwrap();
        assert!(wide.middle().unwrap().distance(middle) < 1e-9);
        assert!((v.length() - 5.0).abs() < 1e-9, "half of the 10 mm more");
        // A pure move: the turn of the placement stays.
        let p = wide.placement.apply(Point::new(1.0, 0.0)) - wide.placement.apply(Point::ZERO);
        assert!((p.y.atan2(p.x).to_degrees() - 30.0).abs() < 1e-9);
        // An arc is a baseline in its place: no move.
        let mut arc = wide.clone();
        arc.baseline = Baseline::Arc {
            radius_mm: 50.0,
            clockwise: true,
        };
        assert_eq!(arc.keep_middle(Point::ZERO), None);
        assert_eq!(arc.placement, wide.placement);
    }

    #[test]
    fn the_underline_scales_with_the_height() {
        let mut l = Lettering::new("AB", FontRef::new("", ""), 20.0, Point::ZERO);
        l.underline = Some(Underline::for_height(20.0)); // 2.0 mm thick
        l.placement = l.placement.then(Transform::scale(2.0, 2.0));
        l.scale_into_height();
        assert!((l.height_mm - 40.0).abs() < 1e-9);
        assert!((l.underline.unwrap().thickness_mm - 4.0).abs() < 1e-9);
    }

    /// P27 Milestone 4: the lines and their directions, also for a line in
    /// Hebrew letters.
    #[test]
    fn the_lines_have_their_order_and_their_side() {
        let mut l = Lettering::new("ab\n\ncd\n\u{5D0}\u{5D1}", FontRef::new("F", ""), 10.0, Point::ZERO);
        assert_eq!(l.line_sequence(), None);
        l.line_order = LineOrder::Up;
        assert_eq!(
            l.line_sequence().unwrap(),
            [(3, true), (2, false), (1, false), (0, false)]
        );
        l.line_order = LineOrder::BackAndForth;
        // The empty line does not count.
        assert_eq!(
            l.line_sequence().unwrap(),
            [(0, false), (1, false), (2, true), (3, false)]
        );
        assert_eq!([0, 2, 3].map(|k| l.sews_back(k)), [false, true, true]);
        l.order = LetterOrder::RightToLeft;
        l.line_order = LineOrder::Down;
        assert_eq!([0, 2, 3].map(|k| l.sews_back(k)), [true, true, false]);
        // The other orders do not go line by line.
        l.line_order = LineOrder::Up;
        l.order = LetterOrder::CenterOut;
        assert_eq!(l.line_sequence(), None);
    }
}
