//! The layout settings of lettering that phase P27 added (ADR 0291, 0292):
//! the space by the number of letters, the length that the text fits in,
//! and what the layout made of the size of each line.

use serde::{Deserialize, Serialize};

/// The largest slant of letters, in degrees, to each side.
pub const MAX_SLANT_DEG: f64 = 45.0;
/// The range of the width of letters, in percent of the width of the font.
pub const WIDTH_PERCENT: (f64, f64) = (25.0, 400.0);
/// The most steps of a table of spaces that the layout reads.
pub const MAX_SPACING_STEPS: usize = 32;

/// One step of the table of spaces: a line with at most `letters` letters
/// (and more than the step before) gets `spacing_mm` more space after each
/// letter. A line with more letters than the last step gets none.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpacingStep {
    pub letters: u32,
    pub spacing_mm: f64,
}

/// The extra space of the table `steps` for a line of `letters` letters, in
/// mm: the step with the smallest number that is not less than `letters`.
pub fn table_spacing(steps: &[SpacingStep], letters: usize) -> f64 {
    steps
        .iter()
        .take(MAX_SPACING_STEPS)
        .filter(|s| s.letters as usize >= letters && s.spacing_mm.is_finite())
        .min_by_key(|s| s.letters)
        .map_or(0.0, |s| s.spacing_mm)
}

/// What the layout changes first to fit a text in a length (ADR 0292). Each
/// way has a limit; what is left goes to the next way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FitWay {
    /// The space between the letters, then the width, then the size.
    #[default]
    Spacing,
    /// The width of the letters, then the size.
    Width,
    /// The size of the letters.
    Size,
}

impl FitWay {
    pub const ALL: [FitWay; 3] = [FitWay::Spacing, FitWay::Width, FitWay::Size];
}

/// The length that the text fits in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fit {
    /// The length along the baseline, in mm.
    pub length_mm: f64,
    pub way: FitWay,
    /// Text that is shorter than the length stays as it is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub only_longer: bool,
}

/// The shortest length to fit in, in mm.
pub const MIN_FIT_MM: f64 = 1.0;

impl Default for Fit {
    fn default() -> Fit {
        Fit {
            length_mm: 90.0,
            way: FitWay::default(),
            only_longer: false,
        }
    }
}

/// The size of the letters of one line as the layout made them, where it is
/// not the one of the lettering (a fit, a badge).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LineLook {
    /// The line of the text (from 0).
    pub line: usize,
    pub height_mm: f64,
    pub width_percent: f64,
    /// The space that the fit added after each letter, in mm (can be
    /// negative).
    pub spacing_mm: f64,
}

/// The styles that are in the parts of a kept letter shape
/// (`LetterShape::style`): the layout does not make them again.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShapeStyle {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    pub slant_deg: f64,
    pub width_percent: f64,
}

impl Default for ShapeStyle {
    fn default() -> ShapeStyle {
        ShapeStyle {
            bold: false,
            italic: false,
            slant_deg: 0.0,
            width_percent: 100.0,
        }
    }
}

/// The order of the lines of a text (P27 Milestone 4, ADR 0294), for the
/// orders that go line by line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineOrder {
    /// From the first line to the last one.
    #[default]
    Down,
    /// From the last line to the first one.
    Up,
    /// Down, and each second line from its other end: the needle does not go
    /// back over the full width.
    BackAndForth,
}

impl LineOrder {
    pub fn is_down(&self) -> bool {
        *self == LineOrder::Down
    }
}

/// `true` for a character of a script that goes from right to left.
pub fn is_rtl(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

/// `true` if the text of a line goes from right to left: most of its
/// letters are of such a script.
pub fn line_is_rtl(line: &str) -> bool {
    let (mut right, mut left) = (0, 0);
    for c in line.chars().filter(|c| c.is_alphabetic()) {
        if is_rtl(c) { right += 1 } else { left += 1 }
    }
    right > left
}

/// An ornament at the ends of the lines of a text, or under them (P27
/// Milestone 7, ADR 0296). `emb_letter::flourish` makes its columns.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Flourish {
    #[serde(default)]
    pub shape: FlourishShape,
    #[serde(default)]
    pub place: FlourishPlace,
    /// The size in percent of the standard size, which goes with the height
    /// of the letters.
    #[serde(default = "hundred")]
    pub size_percent: f64,
}

fn hundred() -> f64 {
    100.0
}

impl Default for Flourish {
    fn default() -> Self {
        Flourish {
            shape: FlourishShape::default(),
            place: FlourishPlace::default(),
            size_percent: 100.0,
        }
    }
}

/// The shape of a [`Flourish`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlourishShape {
    /// A wave that gets thin at its ends.
    #[default]
    Swash,
    /// A line that rolls up at its end.
    Curl,
    /// Two rolls, one up and one down.
    Scroll,
    /// A stem with leaves.
    Leaves,
}

impl FlourishShape {
    pub const ALL: [FlourishShape; 4] = [
        FlourishShape::Swash,
        FlourishShape::Curl,
        FlourishShape::Scroll,
        FlourishShape::Leaves,
    ];
}

/// Where a [`Flourish`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlourishPlace {
    /// At the two ends of each line.
    #[default]
    Sides,
    /// At the left end.
    Start,
    /// At the right end.
    End,
    /// Under each line, as wide as the line.
    Under,
}

impl FlourishPlace {
    pub const ALL: [FlourishPlace; 4] = [
        FlourishPlace::Sides,
        FlourishPlace::Start,
        FlourishPlace::End,
        FlourishPlace::Under,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_takes_the_step_of_the_number_of_letters() {
        let step = |letters, spacing_mm| SpacingStep { letters, spacing_mm };
        let t = [step(6, 2.0), step(3, 8.0), step(9, -0.5)];
        let of = |n| table_spacing(&t, n);
        assert_eq!(
            [of(1), of(3), of(4), of(6), of(7), of(9), of(10)],
            [8.0, 8.0, 2.0, 2.0, -0.5, -0.5, 0.0]
        );
        assert_eq!(table_spacing(&[], 4), 0.0);
        assert_eq!(table_spacing(&[step(9, f64::NAN)], 4), 0.0);
    }

    #[test]
    fn a_fit_with_missing_fields_reads() {
        let f: Fit = serde_json::from_str("{}").unwrap();
        assert_eq!(f, Fit::default());
        assert_eq!(
            serde_json::to_string(&f).unwrap(),
            r#"{"length_mm":90.0,"way":"spacing"}"#
        );
    }
}
