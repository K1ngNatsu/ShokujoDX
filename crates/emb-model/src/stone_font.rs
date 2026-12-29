//! Letters made for rhinestones (P34 Milestone 3, ADR 0365).
//!
//! The font "Line" has a skeleton for each letter: strokes on a grid where the
//! capitals are 6 units high. The stones go on the strokes one step apart: first
//! a stone at each end and corner, then the stones between them, evenly. A stone
//! never goes nearer than one step to another one, so no stones overlap at any
//! height. The font "Grid" has a stone in each cell of [`crate::pixel_font`].
//!
//! All places here are in steps: the distance between the middles of two
//! stones that lie side by side with the gap of the object.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use emb_geom::{Point, Transform, math};
use serde::{Deserialize, Serialize};

/// The fonts for stones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoneFont {
    /// One line of stones along each stroke.
    #[default]
    Line,
    /// Letters of 5 × 7 stones on a grid.
    Grid,
}

impl StoneFont {
    pub const ALL: [StoneFont; 2] = [StoneFont::Line, StoneFont::Grid];

    /// The heights of the capitals that look good, in rows of stones.
    pub fn rows(self) -> &'static [u32] {
        match self {
            StoneFont::Line => &[7, 10, 13, 16, 19, 25],
            StoneFont::Grid => &[7, 14, 21],
        }
    }

    /// The listed number of rows nearest to `rows`.
    pub fn nearest_rows(self, rows: f64) -> u32 {
        let near = |r: &u32| (f64::from(*r) - rows).abs();
        let all = self.rows().iter().copied();
        all.min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(7)
    }

    /// The letters that the font has (and the space).
    pub fn letters(self) -> Vec<char> {
        match self {
            StoneFont::Line => (SKELETON.iter().map(|g| g.0))
                .chain(ACCENTS.chars().step_by(3))
                .collect(),
            StoneFont::Grid => crate::pixel_font::letters().collect(),
        }
    }

    pub fn has(self, c: char) -> bool {
        c.is_whitespace() || self.letters().contains(&c)
    }
}

/// Where the lines of a text are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextSide {
    Left,
    #[default]
    Center,
    Right,
}

/// A text of rhinestones: the letters keep their stones apart at each height.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoneText {
    pub text: String,
    #[serde(default)]
    pub font: StoneFont,
    /// Rows of stones in a capital letter: the height.
    pub rows: u32,
    #[serde(default = "hundred", skip_serializing_if = "is_hundred")]
    pub width_percent: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub slant_deg: f64,
    /// More space between the letters, in steps of the stones.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub space: f64,
    #[serde(default)]
    pub side: TextSide,
    /// The left end, the middle or the right end of the first baseline.
    pub at: Point,
    /// The direction of the baseline, degrees.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle_deg: f64,
    /// Seen in a mirror.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mirror: bool,
}

fn hundred() -> f64 {
    100.0
}

fn is_hundred(v: &f64) -> bool {
    *v == 100.0
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl StoneText {
    pub fn new(text: impl Into<String>, at: Point) -> StoneText {
        StoneText {
            text: text.into(),
            font: StoneFont::Line,
            rows: 10,
            width_percent: 100.0,
            slant_deg: 0.0,
            space: 0.0,
            side: TextSide::Center,
            at,
            angle_deg: 0.0,
            mirror: false,
        }
    }

    fn style(&self) -> Style {
        Style {
            font: self.font,
            rows: self.rows,
            width_percent: self.width_percent,
            slant_deg: self.slant_deg,
            space: self.space,
        }
    }

    /// The letters of the text that the font does not have, each one time.
    pub fn missing(&self) -> Vec<char> {
        let have = self.font.letters();
        let mut out: Vec<char> = Vec::new();
        for c in self.text.chars() {
            if !(c.is_whitespace() || have.contains(&c) || out.contains(&c)) {
                out.push(c);
            }
        }
        out
    }

    /// The directions along the baseline and down.
    fn axes(&self) -> (Point, Point) {
        let (s, c) = math::sin_cos_deg(if self.angle_deg.is_finite() {
            self.angle_deg
        } else {
            0.0
        });
        let down = if self.mirror { -1.0 } else { 1.0 };
        (Point::new(c, s), Point::new(-s * down, c * down))
    }

    /// The middles of the stones that are `step` mm apart.
    pub fn centers(&self, step: f64) -> Vec<Point> {
        let st = self.style();
        let rows = f64::from(st.rows());
        let line_step = match self.font {
            StoneFont::Line => 1.8 * (rows - 1.0) + 1.0,
            StoneFont::Grid => 12.0 * (rows / 7.0).round().max(1.0),
        };
        let (u, v) = self.axes();
        let mut left = MAX_LETTERS;
        let mut out = Vec::new();
        for (i, l) in self.text.lines().enumerate().take(MAX_LETTERS) {
            let part: String = l.chars().take(left).collect();
            left -= part.chars().count();
            let made = line_kept(&part, &st);
            let x0 = match self.side {
                TextSide::Left => 0.0,
                TextSide::Center => -made.0 / 2.0,
                TextSide::Right => -made.0,
            };
            let y0 = i as f64 * line_step - (rows - 1.0);
            out.extend((made.1.iter()).map(|p| self.at + u * ((p.x + x0) * step) + v * ((p.y + y0) * step)));
        }
        out
    }

    /// The text after `t`. A letter has a whole number of rows, so the height
    /// goes to the nearest listed one.
    pub fn transform(&mut self, t: &Transform) {
        let (u, v) = self.axes();
        let (u, v) = (t.apply_vector(u), t.apply_vector(v));
        self.at = t.apply(self.at);
        let cross = u.x * v.y - u.y * v.x;
        let (along, down) = (u.length(), cross.abs() / u.length().max(1e-9));
        if along <= 1e-9 || down <= 1e-9 {
            return;
        }
        let deg = math::to_degrees(math::atan2(u.y, u.x));
        self.angle_deg = (deg * 1e9).round() / 1e9 + 0.0;
        self.mirror = cross < 0.0;
        if (down - 1.0).abs() > 1e-6 {
            let high = f64::from(self.style().rows() - 1) * down + 1.0;
            self.rows = self.font.nearest_rows(high);
        }
        let ratio = along / down;
        if (ratio - 1.0).abs() > 1e-6 {
            self.width_percent = (self.width_percent * ratio).clamp(WIDTH_PERCENT.0, WIDTH_PERCENT.1);
        }
    }
}

/// The lines of stones that were made last: the canvas asks for them often.
type Kept = Arc<(f64, Vec<Point>)>;
type Key = (String, StoneFont, u32, [u64; 3]);

fn line_kept(text: &str, st: &Style) -> Kept {
    static KEPT: LazyLock<Mutex<HashMap<Key, Kept>>> = LazyLock::new(Default::default);
    let bits = [st.width_percent, st.slant_deg, st.space].map(f64::to_bits);
    let key = (text.to_string(), st.font, st.rows(), bits);
    let kept = || KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = kept().get(&key) {
        return l.clone();
    }
    let made = Arc::new(line(text, st));
    let mut all = kept();
    if all.len() >= 200 {
        all.clear();
    }
    all.insert(key, made.clone());
    made
}

/// The most letters of one text.
pub const MAX_LETTERS: usize = 200;

/// How a text of stones looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub font: StoneFont,
    /// Rows of stones in a capital letter.
    pub rows: u32,
    /// The width of the letters in percent of the normal one.
    pub width_percent: f64,
    /// The slant to the right, degrees.
    pub slant_deg: f64,
    /// More space between the letters, steps.
    pub space: f64,
}

impl Style {
    /// The rows, in the limits of a font.
    fn rows(&self) -> u32 {
        self.rows.clamp(MIN_ROWS, MAX_ROWS)
    }

    fn wide(&self) -> f64 {
        let w = self.width_percent;
        if w.is_finite() {
            w.clamp(WIDTH_PERCENT.0, WIDTH_PERCENT.1) / 100.0
        } else {
            1.0
        }
    }

    fn lean(&self) -> f64 {
        let a = if self.slant_deg.is_finite() {
            self.slant_deg
        } else {
            0.0
        };
        let (s, c) = math::sin_cos_deg(a.clamp(SLANT_DEG.0, SLANT_DEG.1));
        s / c
    }
}

const MIN_ROWS: u32 = 5;
const MAX_ROWS: u32 = 61;

/// The limits of the width and of the slant.
pub const WIDTH_PERCENT: (f64, f64) = (80.0, 150.0);
pub const SLANT_DEG: (f64, f64) = (0.0, 25.0);

/// The letters of the font "Line": the letter, its width, and its strokes.
///
/// `M x y` starts a stroke with a stone. `L x y` is a line to a stone. `l` is a
/// line to a place that needs no stone. `h x y` is a quarter of an ellipse that
/// leaves its start to the side, `v` one that leaves it up or down, and `c` a
/// curve with two control points. `H`, `V` and `C` end with a stone. The last
/// place of a stroke always has one. Y goes down; the baseline is at 6 and the
/// top of small letters at 2.
static SKELETON: [(char, f64, &str); 83] = [
    ('A', 4.0, "M 0 6 L 0.67 4 L 2 0 L 3.33 4 L 4 6 M 0.67 4 L 3.33 4"),
    (
        'B',
        4.0,
        "M 0 6 L 0 3 L 0 0 l 2.4 0 h 3.8 1.5 V 2.4 3 L 0 3 M 2.4 3 h 4 4.5 v 2.4 6 L 0 6",
    ),
    ('C', 4.0, "M 3.9 1.2 v 2.1 0 h 0 2.1 l 0 3.9 v 2.1 6 h 3.9 4.8"),
    ('D', 4.0, "M 0 6 L 0 0 l 1.8 0 h 4 2.2 l 4 3.8 v 1.8 6 L 0 6"),
    ('E', 3.6, "M 3.6 0 L 0 0 L 0 3 L 0 6 L 3.6 6 M 0 3 L 2.8 3"),
    ('F', 3.6, "M 3.6 0 L 0 0 L 0 3 L 0 6 M 0 3 L 2.8 3"),
    (
        'G',
        4.0,
        "M 3.9 1.2 v 2.1 0 h 0 2.1 l 0 3.9 v 2.1 6 h 4 4.4 L 4 3.2 L 2.4 3.2",
    ),
    ('H', 4.0, "M 0 0 L 0 3 L 0 6 M 4 0 L 4 3 L 4 6 M 0 3 L 4 3"),
    ('I', 0.0, "M 0 0 L 0 6"),
    ('J', 3.0, "M 3 0 l 3 4.4 v 1.5 6 h 0 4.7"),
    (
        'K',
        3.8,
        "M 0 0 L 0 3.9 L 0 6 M 3.7 0 L 1.4 2.4 L 0 3.9 M 1.4 2.4 L 3.8 6",
    ),
    ('L', 3.4, "M 0 0 L 0 6 L 3.4 6"),
    ('M', 5.0, "M 0 6 L 0 0 L 2.5 3.8 L 5 0 L 5 6"),
    ('N', 4.0, "M 0 6 L 0 0 L 4 6 L 4 0"),
    ('O', 4.2, "M 2.1 0 h 0 2.2 l 0 3.8 v 2.1 6 h 4.2 3.8 l 4.2 2.2 V 2.1 0"),
    ('P', 4.0, "M 0 6 L 0 3.2 L 0 0 l 2.4 0 h 4 1.6 v 2.4 3.2 L 0 3.2"),
    (
        'Q',
        4.4,
        "M 4.4 6.5 L 2.6 4.4 M 2.1 0 h 0 2.2 l 0 3.8 v 2.1 6 h 4.2 3.8 l 4.2 2.2 V 2.1 0",
    ),
    (
        'R',
        4.0,
        "M 0 6 L 0 3.2 L 0 0 l 2.4 0 h 3.9 1.6 v 2.4 3.2 L 1.9 3.2 L 0 3.2 M 1.9 3.2 L 4 6",
    ),
    ('S', 4.0, "M 3.8 1.1 v 2 0 h 0.1 1.5 v 2 3 h 4 4.5 v 2 6 h 0 4.9"),
    ('T', 4.0, "M 0 0 L 2 0 L 4 0 M 2 0 L 2 6"),
    ('U', 4.0, "M 0 0 l 0 3.9 v 2 6 h 4 3.9 L 4 0"),
    ('V', 4.2, "M 0 0 L 2.1 6 L 4.2 0"),
    ('W', 6.4, "M 0 0 L 1.6 6 L 3.2 1.2 L 4.8 6 L 6.4 0"),
    ('X', 4.0, "M 0 0 L 2 3 L 4 6 M 4 0 L 2 3 L 0 6"),
    ('Y', 4.0, "M 0 0 L 2 3 L 4 0 M 2 3 L 2 6"),
    ('Z', 4.0, "M 0 0 L 4 0 L 0 6 L 4 6"),
    (
        'a',
        3.7,
        "M 3.7 2 L 3.7 3 L 3.7 5 L 3.7 6 M 3.7 3 c 3.2 2.3 2.6 2 1.9 2 h 0 4 v 1.9 6 c 2.6 6 3.2 5.7 3.7 5",
    ),
    (
        'b',
        3.7,
        "M 0 0 L 0 3 L 0 5 L 0 6 M 0 3 c 0.5 2.3 1.1 2 1.8 2 h 3.7 4 v 1.8 6 c 1.1 6 0.5 5.7 0 5",
    ),
    (
        'c',
        3.4,
        "M 3.4 2.8 c 3 2.3 2.5 2 1.9 2 h 0 4 v 1.9 6 c 2.5 6 3 5.7 3.4 5.2",
    ),
    (
        'd',
        3.7,
        "M 3.7 0 L 3.7 3 L 3.7 5 L 3.7 6 M 3.7 3 c 3.2 2.3 2.6 2 1.9 2 h 0 4 v 1.9 6 c 2.6 6 3.2 5.7 3.7 5",
    ),
    ('e', 3.8, "M 0 4 L 3.8 4 v 1.9 2 H 0 4 v 1.9 6 c 2.5 6 3.1 5.7 3.5 5.2"),
    ('f', 2.6, "M 2.6 0 h 1 1.5 L 1 2 L 1 6 M 0 2 L 1 2 L 2.4 2"),
    (
        'g',
        3.7,
        "M 3.7 2 L 3.7 3 L 3.7 5 l 3.7 6.4 v 1.9 8 h 0 7.2 M 3.7 3 c 3.2 2.3 2.6 2 1.9 2 h 0 4 v 1.9 6 c 2.6 6 3.2 5.7 3.7 5",
    ),
    (
        'h',
        3.6,
        "M 0 0 L 0 3 L 0 6 M 0 3 c 0.5 2.3 1.1 2 1.8 2 h 3.6 3.8 L 3.6 6",
    ),
    ('i', 0.0, "M 0 2 L 0 6 M 0 0.4"),
    ('j', 1.5, "M 1.5 2 l 1.5 6.6 v 0 8 M 1.5 0.4"),
    (
        'k',
        3.3,
        "M 0 0 L 0 4.5 L 0 6 M 3.2 2 L 1.5 3.4 L 0 4.5 M 1.5 3.4 L 3.3 6",
    ),
    ('l', 0.0, "M 0 0 L 0 6"),
    (
        'm',
        5.6,
        "M 0 2 L 0 3 L 0 6 M 0 3 c 0.4 2.3 0.8 2 1.4 2 H 2.8 3.2 L 2.8 6 M 2.8 3.2 c 3.2 2.4 3.6 2 4.2 2 h 5.6 3.4 L 5.6 6",
    ),
    (
        'n',
        3.6,
        "M 0 2 L 0 3 L 0 6 M 0 3 c 0.5 2.3 1.1 2 1.8 2 h 3.6 3.8 L 3.6 6",
    ),
    ('o', 3.9, "M 1.95 2 h 0 4 v 1.95 6 h 3.9 4 V 1.95 2"),
    (
        'p',
        3.7,
        "M 0 2 L 0 3 L 0 5 L 0 8 M 0 3 c 0.5 2.3 1.1 2 1.8 2 h 3.7 4 v 1.8 6 c 1.1 6 0.5 5.7 0 5",
    ),
    (
        'q',
        3.7,
        "M 3.7 2 L 3.7 3 L 3.7 5 L 3.7 8 M 3.7 3 c 3.2 2.3 2.6 2 1.9 2 h 0 4 v 1.9 6 c 2.6 6 3.2 5.7 3.7 5",
    ),
    ('r', 2.4, "M 0 2 L 0 3 L 0 6 M 0 3 c 0.5 2.3 1.2 2 2.4 2"),
    ('s', 3.2, "M 3.1 2.7 v 1.6 2 h 0.1 3 v 1.6 4 h 3.2 5 v 1.6 6 h 0 5.3"),
    ('t', 2.7, "M 1.1 0.5 L 1.1 2 l 1.1 4.7 v 2.7 6 M 0 2 L 1.1 2 L 2.6 2"),
    (
        'u',
        3.6,
        "M 3.6 2 L 3.6 5 L 3.6 6 M 0 2 l 0 4.2 v 1.8 6 c 2.5 6 3.1 5.7 3.6 5",
    ),
    ('v', 3.6, "M 0 2 L 1.8 6 L 3.6 2"),
    ('w', 5.6, "M 0 2 L 1.4 6 L 2.8 2.6 L 4.2 6 L 5.6 2"),
    ('x', 3.4, "M 0 2 L 1.7 4 L 3.4 6 M 3.4 2 L 1.7 4 L 0 6"),
    ('y', 3.6, "M 0 2 L 1.8 6 M 3.6 2 L 1.8 6 L 0.9 8"),
    ('z', 3.4, "M 0 2 L 3.4 2 L 0 6 L 3.4 6"),
    ('ß', 3.8, "M 0 6 l 0 1.6 v 1.6 0 h 3.2 1.4 V 1.9 2.7 h 3.8 4.4 v 1.6 6"),
    ('0', 3.6, "M 1.8 0 h 0 2.2 l 0 3.8 v 1.8 6 h 3.6 3.8 l 3.6 2.2 V 1.8 0"),
    ('1', 1.5, "M 0 1.4 L 1.5 0 L 1.5 6"),
    ('2', 3.8, "M 0 1.5 v 1.9 0 h 3.8 1.8 C 3.8 3.2 1.6 4.2 0 6 L 3.8 6"),
    (
        '3',
        3.9,
        "M 0.1 1 v 1.9 0 h 3.6 1.4 C 3.6 2.2 2.9 2.7 2.1 2.9 L 1.2 2.9 M 2.1 2.9 c 3 3.2 3.9 3.6 3.9 4.5 v 1.9 6 h 0 5",
    ),
    ('4', 4.0, "M 3 0 L 3 4.2 L 3 6 M 3 0 L 0 4.2 L 3 4.2 L 4 4.2"),
    (
        '5',
        3.8,
        "M 3.5 0 L 0.4 0 L 0.2 2.8 c 0.8 2.3 1.4 2.2 1.9 2.2 h 3.8 4.1 v 1.9 6 h 0 5",
    ),
    (
        '6',
        3.8,
        "M 3.2 0 C 1.3 0.2 0 1.6 0 3.5 l 0 4.2 v 1.9 6 h 3.8 4.2 v 1.9 2.4 c 1.1 2.4 0.5 2.8 0 3.5",
    ),
    ('7', 3.8, "M 0 0 L 3.8 0 L 1.3 6"),
    (
        '8',
        4.0,
        "M 2 2.9 c 1.2 2.6 0.3 2.2 0.3 1.4 v 2 0 h 3.7 1.4 C 3.7 2.2 2.8 2.6 2 2.9 c 1.1 3.3 0 3.6 0 4.5 v 2 6 h 4 4.5 C 4 3.6 2.9 3.3 2 2.9",
    ),
    (
        '9',
        3.8,
        "M 0.6 6 C 2.5 5.8 3.8 4.4 3.8 2.5 l 3.8 1.8 v 1.9 0 h 0 1.8 v 1.9 3.6 c 2.7 3.6 3.3 3.2 3.8 2.5",
    ),
    ('.', 0.0, "M 0 6"),
    (',', 0.5, "M 0.5 6 L 0 7.2"),
    ('!', 0.0, "M 0 0 L 0 4.2 M 0 6"),
    ('?', 3.6, "M 0 1.5 v 1.8 0 h 3.6 1.6 c 3.6 2.9 1.8 2.7 1.8 4.2 M 1.8 6"),
    ('¡', 0.0, "M 0 8 L 0 3.8 M 0 2"),
    ('¿', 3.6, "M 3.6 6.5 v 1.8 8 h 0 6.4 c 0 5.1 1.8 5.3 1.8 3.8 M 1.8 2"),
    ('\'', 0.0, "M 0 0 L 0 1.4"),
    ('"', 1.4, "M 0 0 L 0 1.4 M 1.4 0 L 1.4 1.4"),
    ('-', 2.4, "M 0 3.4 L 2.4 3.4"),
    ('_', 4.0, "M 0 6 L 4 6"),
    ('+', 3.0, "M 0 3.6 L 1.5 3.6 L 3 3.6 M 1.5 2.1 L 1.5 3.6 L 1.5 5.1"),
    ('=', 3.0, "M 0 2.7 L 3 2.7 M 0 4.5 L 3 4.5"),
    ('/', 2.6, "M 0 6 L 2.6 0"),
    ('(', 1.3, "M 1.3 -0.3 c -0.4 1.5 -0.4 4.5 1.3 6.3"),
    (')', 1.3, "M 0 -0.3 c 1.7 1.5 1.7 4.5 0 6.3"),
    (':', 0.0, "M 0 2.8 M 0 5.6"),
    (';', 0.5, "M 0.5 2.8 M 0.5 5.6 L 0 6.8"),
    (
        '&',
        4.4,
        "M 4.4 6 L 1.8 2.8 c 0.6 1.3 1 0 2.1 0 C 3.6 0 3.4 1.9 1.8 2.8 c 0.6 3.5 0 3.8 0 4.6 c 0 5.5 0.7 6 1.7 6 c 3 6 4 5 4.3 3.4",
    ),
    (
        '#',
        4.0,
        "M 1 0 L 1 2 L 1 4 L 1 6 M 3 0 L 3 2 L 3 4 L 3 6 M -0.4 2 L 1 2 L 3 2 L 4.4 2 M -0.4 4 L 1 4 L 3 4 L 4.4 4",
    ),
    (
        '♥',
        5.0,
        "M 2.5 1.6 c 2 0 0 -0.3 0 2 C 0 3.6 1.6 4.8 2.5 6 c 3.4 4.8 5 3.6 5 2 C 5 -0.3 3 0 2.5 1.6",
    ),
];

/// The letters with an accent: the letter, its base and the accent.
static ACCENTS: &str = "ÁA´ÉE´ÍI´ÓO´ÚU´áa´ée´íi´óo´úu´ÀA`ÈE`àa`èe`ùu`ÂA^ÊE^âa^êe^îi^ôo^ûu^ÄA¨ÖO¨ÜU¨äa¨öo¨üu¨ÑN~ñn~";

/// A stroke: its places close together, and the places of its fixed stones (the
/// number of the point).
#[derive(Debug, Clone, Default)]
struct Stroke {
    points: Vec<Point>,
    fixed: Vec<usize>,
}

/// The parts of a curve.
const PARTS: usize = 48;

/// Reads the strokes of a letter; `place` maps a place of the letter to steps.
fn strokes(text: &str, place: &dyn Fn(f64, f64) -> Point) -> Vec<Stroke> {
    let mut out: Vec<Stroke> = Vec::new();
    let mut at = (0.0, 0.0);
    let mut words = text.split(' ');
    while let Some(cmd) = words.next() {
        let n = if cmd.eq_ignore_ascii_case("c") { 6 } else { 2 };
        let v: Vec<f64> = words.by_ref().take(n).filter_map(|w| w.parse().ok()).collect();
        let [.., x, y] = v[..] else { return out };
        if cmd == "M" {
            if let Some(s) = out.last_mut() {
                s.end();
            }
            out.push(Stroke {
                points: vec![place(x, y)],
                fixed: vec![0],
            });
            at = (x, y);
            continue;
        }
        let Some(s) = out.last_mut() else { return out };
        let (x0, y0) = at;
        for i in 1..=PARTS {
            let t = i as f64 / PARTS as f64;
            let (sin, cos) = math::sin_cos_deg(90.0 * t);
            let (px, py) = match (cmd, &v[..]) {
                ("h" | "H", _) => (x0 + (x - x0) * sin, y + (y0 - y) * cos),
                ("v" | "V", _) => (x + (x0 - x) * cos, y0 + (y - y0) * sin),
                ("c" | "C", [x1, y1, x2, y2, ..]) => {
                    let u = 1.0 - t;
                    let f = |a: f64, b: f64, c: f64, d: f64| {
                        u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
                    };
                    (f(x0, *x1, *x2, x), f(y0, *y1, *y2, y))
                }
                _ => (x0 + (x - x0) * t, y0 + (y - y0) * t),
            };
            s.points.push(place(px, py));
        }
        if cmd.chars().all(|c| c.is_ascii_uppercase()) {
            s.fixed.push(s.points.len() - 1);
        }
        at = (x, y);
    }
    if let Some(s) = out.last_mut() {
        s.end();
    }
    out
}

impl Stroke {
    fn end(&mut self) {
        let last = self.points.len() - 1;
        if self.fixed.last() != Some(&last) {
            self.fixed.push(last);
        }
    }
}

/// Two stones are this far apart at least, in steps.
const APART: f64 = 1.0 - 1e-6;

/// The stones of the strokes.
fn fill_strokes(strokes: &[Stroke]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    let free = |out: &[Point], p: Point| out.iter().all(|q| q.distance(p) >= APART);
    for s in strokes {
        for &i in &s.fixed {
            if free(&out, s.points[i]) {
                out.push(s.points[i]);
            }
        }
    }
    let parts: Vec<&[Point]> = (strokes.iter())
        .flat_map(|s| s.fixed.windows(2).map(|w| &s.points[w[0]..=w[1]]))
        .collect();
    // Two strokes that leave a stone at a small angle: the first stones of both
    // go out by the same distance.
    let trim = |k: usize, back: bool| -> f64 {
        let me = parts[k];
        let walk = |p: &[Point], back: bool, d: f64| -> Option<Point> {
            let start = if back { p[p.len() - 1] } else { p[0] };
            let far = |q: &&Point| q.distance(start) >= d;
            if back {
                p.iter().rev().find(far)
            } else {
                p.iter().find(far)
            }
            .copied()
        };
        let start = if back { me[me.len() - 1] } else { me[0] };
        let mut need = 1.0f64;
        for (j, other) in parts.iter().enumerate() {
            for b in [false, true] {
                let from = if b { other[other.len() - 1] } else { other[0] };
                if (j, b) == (k, back) || from.distance(start) > 1e-6 {
                    continue;
                }
                let mut d = need;
                while let (Some(a), Some(c)) = (walk(me, back, d), walk(other, b, d))
                    && a.distance(c) < 1.0
                {
                    d += 0.02;
                }
                need = need.max(d);
            }
        }
        need
    };
    for (k, p) in parts.iter().enumerate() {
        // The part of the stroke that is free: from its ends, and from all
        // other stones there.
        let (a, b) = (p[0], p[p.len() - 1]);
        let (ta, tb) = (trim(k, false), trim(k, true));
        let fine = refine(p);
        let ok: Vec<bool> = (fine.iter())
            .map(|q| q.distance(a) >= ta - 1e-9 && q.distance(b) >= tb - 1e-9 && free(&out, *q))
            .collect();
        let len = lengths(&fine);
        let all = len[len.len() - 1];
        // Its free pieces, each filled evenly. The space at an end of the
        // stroke grows with the spaces between the stones.
        let mut i = 0;
        while i < fine.len() {
            let n = ok[i..].iter().take_while(|x| **x).count();
            if n > 0 {
                let j = i + n - 1;
                let soft = |at: Point, trim: f64, q: Point| q.distance(at) < trim + 0.02;
                let ends = [(len[i], soft(a, ta, fine[i])), (all - len[j], soft(b, tb, fine[j]))];
                let made = even(&fine, &len, ends, &|q| free(&out, q));
                out.extend(made);
            }
            i += n.max(1);
        }
    }
    out
}

/// The places of a line with more points between them.
fn refine(p: &[Point]) -> Vec<Point> {
    let mut out = vec![p[0]];
    for w in p.windows(2) {
        let n = (w[0].distance(w[1]) / 0.01).ceil().max(1.0) as usize;
        out.extend((1..=n).map(|i| w[0].lerp(w[1], i as f64 / n as f64)));
    }
    out
}

/// The length of the line to each of its points.
fn lengths(p: &[Point]) -> Vec<f64> {
    let mut sum = vec![0.0];
    for w in p.windows(2) {
        sum.push(sum[sum.len() - 1] + w[0].distance(w[1]));
    }
    sum
}

/// As many stones as have room on the line `p`, with even spaces from stone to
/// stone. `ends`: the first and the last stone are this far from the ends of the
/// line, and `true` if that space can grow with the others.
fn even(p: &[Point], len: &[f64], ends: [(f64, bool); 2], free: &dyn Fn(Point) -> bool) -> Vec<Point> {
    let all = len[len.len() - 1];
    let at = |s: f64| {
        let i = len.partition_point(|x| *x < s).clamp(1, p.len() - 1);
        let d = len[i] - len[i - 1];
        let t = if d > 0.0 {
            ((s - len[i - 1]) / d).clamp(0.0, 1.0)
        } else {
            0.0
        };
        p[i - 1].lerp(p[i], t)
    };
    let start = if ends[0].1 { 0.0 } else { ends[0].0 };
    let total = all - start - if ends[1].1 { 0.0 } else { ends[1].0 };
    let soft: f64 = ends.iter().filter(|e| e.1).map(|e| e.0).sum();
    let mut n = (total - soft + 1e-6).floor().max(0.0) as usize + 1;
    while n >= 1 {
        // The least space of each part: an end, and from stone to stone.
        let mut least: Vec<f64> = vec![1.0; n - 1];
        if ends[0].1 {
            least.insert(0, ends[0].0);
        }
        if ends[1].1 {
            least.push(ends[1].0);
        }
        if least.is_empty() {
            // One stone between two other ones: in the middle.
            return Some(at(start + total / 2.0)).filter(|q| free(*q)).into_iter().collect();
        }
        // On a curve the stones are nearer than the line is long: make the
        // spaces even in some steps.
        let sum: f64 = least.iter().sum();
        let mut gaps: Vec<f64> = least.iter().map(|w| w / sum * total).collect();
        let places = |gaps: &[f64]| -> Vec<Point> {
            let mut s = start;
            let mut out = vec![at(s)];
            for g in gaps {
                s += g;
                out.push(at(s));
            }
            out
        };
        let ratio = |pts: &[Point]| -> Vec<f64> {
            (pts.windows(2).zip(&least))
                .map(|(w, l)| (w[0].distance(w[1]) / l).max(1e-3))
                .collect()
        };
        let mut pts = places(&gaps);
        for _ in 0..30 {
            let r = ratio(&pts);
            for (g, r) in gaps.iter_mut().zip(&r) {
                *g /= r;
            }
            let k = total / gaps.iter().sum::<f64>();
            gaps.iter_mut().for_each(|g| *g *= k);
            pts = places(&gaps);
        }
        let wide = ratio(&pts).iter().all(|r| *r >= APART);
        let made = &pts[usize::from(ends[0].1)..pts.len() - usize::from(ends[1].1)];
        let apart = |i: usize| (0..i).all(|j| made[i].distance(made[j]) >= APART);
        if wide && (0..made.len()).all(|i| apart(i) && free(made[i])) {
            return made.to_vec();
        }
        n -= 1;
    }
    Vec::new()
}

/// The stones of a letter, and the width of its skeleton. The top of the
/// capitals is at 0 and the baseline at `rows` − 1.
fn letter(c: char, st: &Style) -> Option<(f64, Vec<Point>)> {
    let high = f64::from(st.rows() - 1);
    let (slant, wide) = (st.lean(), st.wide());
    match st.font {
        StoneFont::Grid => {
            let (w, cells) = crate::pixel_font::letter(c)?;
            // A cell has one stone, or 2 × 2 or 3 × 3 stones.
            let k = (f64::from(st.rows()) / 7.0).round().max(1.0) as i32;
            let stones = cells.iter().flat_map(|(x, y)| {
                (0..k * k).map(move |i| Point::new(f64::from(x * k + i % k), f64::from(y * k + i / k)))
            });
            // The rows of a slanted letter move by themselves: at more than a
            // small slant the stones of two rows still have room.
            let slanted = stones.map(|p| Point::new(p.x * wide.max(1.0) + (high - p.y) * slant, p.y));
            Some((f64::from(w * k - 1) * wide.max(1.0), slanted.collect()))
        }
        StoneFont::Line => {
            let unit = high / 6.0;
            let place = move |x: f64, y: f64| Point::new((x * wide + (6.0 - y) * slant) * unit, y * unit);
            let find = |c: char| SKELETON.iter().find(|g| g.0 == c);
            let accent = || {
                let all: Vec<char> = ACCENTS.chars().collect();
                all.chunks(3).find(|a| a[0] == c).map(|a| (a[1], a[2]))
            };
            let (w, text) = match find(c) {
                Some(g) => (g.1, g.2.to_string()),
                None => {
                    let (base, mark) = accent()?;
                    let g = find(base)?;
                    let small = base.is_lowercase();
                    let top = if small { 2.0 } else { 0.0 };
                    let mid = g.1 / 2.0;
                    let mut text = g.2.to_string();
                    if base == 'i' {
                        text = text.replace(" M 0 0.4", "");
                    }
                    let line: &[(f64, f64)] = match mark {
                        '´' => &[(-0.2, -1.3), (0.7, -2.2)],
                        '`' => &[(0.2, -1.3), (-0.7, -2.2)],
                        '^' => &[(-1.0, -1.3), (0.0, -2.1), (1.0, -1.3)],
                        '~' => &[(-1.6, -1.3), (-0.7, -2.0), (0.7, -1.4), (1.6, -2.1)],
                        _ => &[(-1.0, -1.5), (1.0, -1.5)],
                    };
                    for (i, (x, y)) in line.iter().enumerate() {
                        let cmd = if i == 0 || mark == '¨' { "M" } else { "L" };
                        text += &format!(" {cmd} {} {}", mid + x, top + y);
                    }
                    (g.1, text)
                }
            };
            Some((w * wide * unit, fill_strokes(&strokes(&text, &place))))
        }
    }
}

/// The least distance between the stones of two letters, steps.
const BETWEEN: f64 = 1.6;

/// The stones of a line of text in steps, from x = 0; the baseline is at
/// `rows` − 1. A letter that the font does not have is left out. Returns the
/// width, too.
pub fn line(text: &str, st: &Style) -> (f64, Vec<Point>) {
    let unit = f64::from(st.rows() - 1) / 6.0;
    let mut out: Vec<Point> = Vec::new();
    let mut made: HashMap<char, Option<(f64, Vec<Point>)>> = Default::default();
    let mut before: Vec<Point> = Vec::new();
    let mut x = 0.0;
    let mut end = 0.0;
    let space = if st.space.is_finite() {
        st.space.clamp(0.0, 50.0)
    } else {
        0.0
    };
    for c in text.chars().take(MAX_LETTERS) {
        if c.is_whitespace() {
            x += 3.0 * unit + space;
            before.clear();
            continue;
        }
        let Some((w, stones)) = made.entry(c).or_insert_with(|| letter(c, st)) else {
            continue;
        };
        // The normal place, and nearer while the stones have their distance
        // (as between L and T).
        let gap = BETWEEN
            + if st.font == StoneFont::Line {
                0.5 * unit
            } else {
                0.4 * unit
            };
        let least = |x: f64| {
            (stones.iter())
                .flat_map(|p| before.iter().map(move |q| q.distance(Point::new(p.x + x, p.y))))
                .fold(f64::INFINITY, f64::min)
        };
        if !before.is_empty() && st.font == StoneFont::Line {
            let most = 1.3 * unit;
            let mut k = 0.0;
            while k < most && least(x - k - 0.1) >= gap {
                k += 0.1;
            }
            x -= k;
        }
        let moved: Vec<Point> = stones.iter().map(|p| Point::new(p.x + x, p.y)).collect();
        out.extend(moved.iter().copied());
        end = x + *w;
        x = end + gap + space;
        before = moved;
    }
    (end, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bling::{Bling, BlingLayout, STONE_SIZES, Stone};

    fn style(font: StoneFont, rows: u32) -> Style {
        Style {
            font,
            rows,
            width_percent: 100.0,
            slant_deg: 0.0,
            space: 0.0,
        }
    }

    fn least(s: &[Point]) -> f64 {
        let mut d = f64::INFINITY;
        for i in 0..s.len() {
            for j in 0..i {
                d = d.min(s[i].distance(s[j]));
            }
        }
        d
    }

    /// The exit test of the milestone, in steps: no two stones of a letter are
    /// nearer than one step, at each height, width and slant.
    #[test]
    fn no_stones_of_a_letter_touch() {
        for font in StoneFont::ALL {
            for &rows in font.rows() {
                for (width_percent, slant_deg) in [(100.0, 0.0), (80.0, 0.0), (150.0, 0.0), (100.0, 12.0), (80.0, 25.0)]
                {
                    let st = Style {
                        width_percent,
                        slant_deg,
                        ..style(font, rows)
                    };
                    for c in font.letters() {
                        let (w, s) = letter(c, &st).unwrap();
                        assert!(!s.is_empty() && w.is_finite(), "{font:?} {c}");
                        assert!(
                            least(&s) >= 1.0 - 1e-5,
                            "{font:?} {rows} {c} {width_percent} {slant_deg}: {}",
                            least(&s)
                        );
                    }
                }
            }
        }
    }

    /// The same in a design: each letter with SS6 to SS16 at each listed
    /// height. The program finds no overlap, and each stone has its gap.
    #[test]
    fn stones_of_each_size_have_their_gap_at_each_height() {
        for font in StoneFont::ALL {
            for (ss, d) in STONE_SIZES.into_iter().filter(|s| s.0 <= 16) {
                for &rows in font.rows() {
                    let mut design = crate::Design::new("t");
                    let th = design.add_thread("Stones", crate::Rgb(0, 0, 0));
                    for (i, c) in font.letters().into_iter().enumerate() {
                        let mut t = StoneText::new(c.to_string(), Point::new(500.0 * i as f64, 0.0));
                        (t.font, t.rows) = (font, rows);
                        let stone = Stone { ss, ..Stone::default() };
                        let b = Bling::new(stone, BlingLayout::Text(t));
                        let places = b.centers();
                        assert!(least(&places) >= d + b.gap_mm - 1e-4, "{font:?} SS{ss} {rows} {c}");
                        if c.is_ascii_uppercase() && c != 'Q' {
                            let high = b.text_height_mm().unwrap();
                            let (a, z) =
                                (places.iter()).fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p.y), m.1.max(p.y)));
                            assert!(
                                (z - a + d - high).abs() < 0.7 * (d + b.gap_mm),
                                "{c}: {} and {high}",
                                z - a + d
                            );
                        }
                        design.add_object(th, crate::ObjectKind::Bling(Box::new(b)));
                    }
                    let all: usize = (design.objects().iter())
                        .filter_map(|o| match &o.kind {
                            crate::ObjectKind::Bling(b) => Some(b.centers().len()),
                            _ => None,
                        })
                        .sum();
                    let stones = design.stones();
                    assert_eq!(stones.len(), all, "no stone goes away");
                    assert!(stones.iter().all(|s| !s.overlaps));
                }
            }
        }
    }

    /// The capitals have the listed height to the row, and a stroke has no hole
    /// that a stone fits in.
    #[test]
    fn letters_have_their_height_and_no_holes() {
        for font in StoneFont::ALL {
            for &rows in font.rows() {
                for c in ('A'..='Z').chain('0'..='9') {
                    let (_, s) = letter(c, &style(font, rows)).unwrap();
                    let top = s.iter().map(|p| p.y).fold(f64::MAX, f64::min);
                    let base = f64::from(rows - 1);
                    assert!(top.abs() < 0.35, "{font:?} {rows} {c}: {top}");
                    assert!(s.iter().any(|p| (p.y - base).abs() < 0.35), "{font:?} {rows} {c}");
                }
            }
        }
        let (mut bad, mut all) = (0.0f64, Vec::new());
        // Along the skeleton of each letter, a stone is never far away.
        for &rows in StoneFont::Line.rows() {
            let unit = f64::from(rows - 1) / 6.0;
            for (g, slant_deg) in SKELETON.iter().flat_map(|g| [(g, 0.0), (g, 14.0)]) {
                let st = Style {
                    slant_deg,
                    ..style(StoneFont::Line, rows)
                };
                let (_, stones) = letter(g.0, &st).unwrap();
                let (sin, cos) = math::sin_cos_deg(slant_deg);
                let lean = move |x: f64, y: f64| Point::new((x + (6.0 - y) * sin / cos) * unit, y * unit);
                for s in strokes(g.2, &lean) {
                    for p in &s.points {
                        let d = stones.iter().map(|q| q.distance(*p)).fold(f64::INFINITY, f64::min);
                        bad = bad.max(d);
                        if d >= 1.3 {
                            all.push(format!("{} {rows} {slant_deg}: {d:.2} at {p:?}", g.0));
                        }
                    }
                }
            }
        }
        all.dedup_by_key(|s| s.split(':').next().unwrap_or("").to_string());
        assert!(all.is_empty(), "{bad}: {all:#?}");
    }

    /// The width of a letter of cells is that of its stones.
    #[test]
    fn a_letter_of_cells_is_as_wide_as_its_stones() {
        for &rows in StoneFont::Grid.rows() {
            for c in ['H', 'M', 'O'] {
                let (width, s) = letter(c, &style(StoneFont::Grid, rows)).unwrap();
                let b = emb_geom::BBox::from_points(s).unwrap();
                assert!((b.width() - width).abs() < 1e-9, "{c} {rows}: {width} {b:?}");
            }
        }
    }

    #[test]
    fn a_line_of_text_has_room_between_its_letters() {
        for font in StoneFont::ALL {
            for &rows in font.rows() {
                let all: String = font.letters().into_iter().collect();
                let (w, s) = line(&all, &style(font, rows));
                assert!(w > 100.0 && least(&s) >= 1.0 - 1e-5, "{font:?} {rows}: {}", least(&s));
            }
        }
        let st = style(StoneFont::Line, 13);
        let width = |t: &str| line(t, &st).0;
        assert!(width("LT") < width("LH") - 0.5, "a pair with an open space gets nearer");
        assert_eq!(line("漢", &st), (0.0, Vec::new()));
        assert_eq!(line("", &st), (0.0, Vec::new()));
        assert_eq!(StoneFont::Line.nearest_rows(11.0), 10);
        assert_eq!(StoneFont::Grid.nearest_rows(f64::NAN), 7);
    }

    #[test]
    fn a_text_goes_with_a_transform() {
        let mut t = StoneText::new("Rose\nÄg", Point::new(5.0, 7.0));
        let before = t.centers(3.0);
        assert_eq!(before.len(), t.centers(3.0).len());
        // A turn, a move and a mirror put each stone at its place.
        for m in [
            Transform::rotate_deg(30.0).then(Transform::translate(4.0, -9.0)),
            Transform::scale(-1.0, 1.0),
        ] {
            let mut n = t.clone();
            n.transform(&m);
            for (a, b) in before.iter().zip(n.centers(3.0)) {
                assert!(m.apply(*a).distance(b) < 1e-6);
            }
        }
        // The height goes to a listed one, and the width stays right.
        t.transform(&Transform::scale(1.4, 1.4));
        assert_eq!((t.rows, t.width_percent), (13, 100.0));
        t.transform(&Transform::scale(1.2, 1.0));
        assert_eq!(t.rows, 13);
        assert!((t.width_percent - 120.0).abs() < 1e-9);
        t.transform(&Transform::scale(0.0, 1.0));
        t.space = f64::NAN;
        t.slant_deg = f64::INFINITY;
        t.rows = u32::MAX;
        t.width_percent = -5.0;
        t.text = "漢W".repeat(300);
        assert!(!t.centers(3.0).is_empty() && t.centers(3.0).iter().all(|p| p.x.is_finite()));
        assert_eq!(t.missing(), ['漢']);
    }
}
