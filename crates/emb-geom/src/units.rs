//! Lengths as text in the units of the program (ADR 0187). The values stay
//! in mm (rule 6); only the texts change: the fields and messages of the
//! program, the messages of the engine crates and the printed sheets.
//!
//! The program sets the units of each thread that makes texts
//! ([`set_current`]), as it sets the language of [`crate::text`]. With no
//! setting (the command line, the tests of the engine, the golden
//! snapshots) the units are mm.
//!
//! This module has no UI dependency (rule 5).

use std::cell::Cell;

use serde::{Deserialize, Serialize};

pub const MM_PER_INCH: f64 = 25.4;
/// The mm of one yard (36 inches), for lengths of thread.
const MM_PER_YARD: f64 = 36.0 * MM_PER_INCH;
/// The m of one yard.
pub const M_PER_YARD: f64 = MM_PER_YARD / 1000.0;

/// The units in which the program shows lengths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Units {
    #[default]
    Mm,
    Inch,
}

impl Units {
    pub fn suffix(self) -> &'static str {
        match self {
            Units::Mm => "mm",
            Units::Inch => "in",
        }
    }

    pub fn of_mm(self, mm: f64) -> f64 {
        match self {
            Units::Mm => mm,
            Units::Inch => mm / MM_PER_INCH,
        }
    }

    pub fn to_mm(self, v: f64) -> f64 {
        match self {
            Units::Mm => v,
            Units::Inch => v * MM_PER_INCH,
        }
    }

    /// The decimals of [`Units::fmt`].
    pub fn decimals(self) -> usize {
        match self {
            Units::Mm => 1,
            Units::Inch => 3,
        }
    }

    /// The decimals that a length in inches has more than in mm: 0.01 mm is
    /// about 0.0004 in.
    pub fn more_decimals(self) -> usize {
        match self {
            Units::Mm => 0,
            Units::Inch => 2,
        }
    }

    /// A length as text, for example "12.5 mm" or "0.492 in".
    pub fn fmt(self, mm: f64) -> String {
        format!("{:.*} {}", self.decimals(), self.of_mm(mm), self.suffix())
    }

    /// A length with one decimal more than [`Units::fmt`] and no zeros at
    /// the end, for example "0.35 mm" (the labels of test swatches).
    pub fn fmt_fine(self, mm: f64) -> String {
        format!("{} {}", self.fmt_plain(mm), self.suffix())
    }

    /// A length as a number in the units, for a text field: no unit and no
    /// zeros at the end, for example "20" or "12.25".
    pub fn fmt_plain(self, mm: f64) -> String {
        trimmed(self.of_mm(mm), self.decimals() + 1)
    }

    /// A length with at most `decimals` for mm (inches get two more) and
    /// no zeros at the end, for example "7 mm", "7.5 mm" or "0.28 in".
    pub fn fmt_trim(self, mm: f64, decimals: usize) -> String {
        let d = decimals + self.more_decimals();
        format!("{} {}", trimmed(self.of_mm(mm), d), self.suffix())
    }

    /// A length with `decimals` for mm (inches get two more), for example
    /// "12.50 mm" or "0.4921 in" with two decimals.
    pub fn fmt_dec(self, mm: f64, decimals: usize) -> String {
        let d = decimals + self.more_decimals();
        format!("{:.*} {}", d, self.of_mm(mm), self.suffix())
    }

    /// A width and a height with `decimals` for mm (inches get two more),
    /// for example "100 × 80 mm" with no decimals.
    pub fn fmt_size(self, width_mm: f64, height_mm: f64, decimals: usize) -> String {
        let d = decimals + self.more_decimals();
        format!(
            "{:.*} × {:.*} {}",
            d,
            self.of_mm(width_mm),
            d,
            self.of_mm(height_mm),
            self.suffix()
        )
    }

    /// A width and a height as [`Units::fmt_plain`] does, for example
    /// "100 × 80 mm" or "3.937 × 3.15 in" (the size of a hoop).
    pub fn fmt_size_plain(self, width_mm: f64, height_mm: f64) -> String {
        format!(
            "{} × {} {}",
            self.fmt_plain(width_mm),
            self.fmt_plain(height_mm),
            self.suffix()
        )
    }

    /// A range of lengths with `decimals` for mm (inches get two more), for
    /// example "10–80 mm" with no decimals.
    pub fn fmt_range(self, from_mm: f64, to_mm: f64, decimals: usize) -> String {
        let d = decimals + self.more_decimals();
        format!(
            "{:.*}–{:.*} {}",
            d,
            self.of_mm(from_mm),
            d,
            self.of_mm(to_mm),
            self.suffix()
        )
    }

    /// The other units.
    pub fn other(self) -> Units {
        match self {
            Units::Mm => Units::Inch,
            Units::Inch => Units::Mm,
        }
    }

    /// A width and a height in both units, these units first and the other
    /// units in parentheses, with `mm_decimals` in mm and `inch_decimals` in
    /// inches: "100 × 80 mm (3.9 × 3.1 in)" (the size of a design on a
    /// sheet).
    pub fn fmt_size_both(self, width_mm: f64, height_mm: f64, mm_decimals: usize, inch_decimals: usize) -> String {
        let one = |u: Units| {
            let d = match u {
                Units::Mm => mm_decimals,
                Units::Inch => inch_decimals,
            };
            format!("{:.d$} × {:.d$} {}", u.of_mm(width_mm), u.of_mm(height_mm), u.suffix())
        };
        format!("{} ({})", one(self), one(self.other()))
    }

    /// An area in mm² in the square units and the decimals that it has
    /// more than mm² (1 in² is 645 mm²).
    pub fn of_mm2(self, mm2: f64) -> (f64, usize, &'static str) {
        match self {
            Units::Mm => (mm2, 0, "mm²"),
            Units::Inch => (mm2 / (MM_PER_INCH * MM_PER_INCH), 3, "in²"),
        }
    }

    /// An area in mm² as text in the square units, for example "12.5 mm²".
    pub fn fmt_area(self, mm2: f64) -> String {
        self.fmt_area_dec(mm2, 1)
    }

    /// An area with `decimals` for mm² (square inches get three more).
    pub fn fmt_area_dec(self, mm2: f64, decimals: usize) -> String {
        let (v, more, unit) = self.of_mm2(mm2);
        format!("{:.*} {unit}", decimals + more, v)
    }

    /// A length of thread as text: mm under 1 m, else m; inches under one
    /// yard, else yards (the unit of thread on spools in inch countries).
    pub fn fmt_thread(self, mm: f64) -> String {
        if mm >= self.long_mm() {
            self.fmt_long(mm)
        } else {
            format!("{:.0} {}", self.of_mm(mm), self.suffix())
        }
    }

    /// From this length in mm, a length shows in m or in yards: 1 m, or
    /// one yard.
    pub fn long_mm(self) -> f64 {
        match self {
            Units::Mm => 1000.0,
            Units::Inch => MM_PER_YARD,
        }
    }

    /// A long length (a seam, a thread) in m or in yards, with one
    /// decimal: "12.3 m", "13.5 yd".
    pub fn fmt_long(self, mm: f64) -> String {
        match self {
            Units::Mm => format!("{:.1} m", mm / 1000.0),
            Units::Inch => format!("{:.1} yd", mm / MM_PER_YARD),
        }
    }

    /// The length of thread on a spool (in m) as text: m, or yards in
    /// inches, for example "1000 m" or "1094 yd".
    pub fn fmt_spool(self, m: f64) -> String {
        match self {
            Units::Mm => format!("{m:.0} m"),
            Units::Inch => format!("{:.0} yd", m / M_PER_YARD),
        }
    }

    /// The length in whole units nearest to `mm`, in mm: the length of a
    /// line that the user measures with a ruler (50 mm, or 2 in).
    pub fn whole(self, mm: f64) -> f64 {
        self.to_mm(self.of_mm(mm).round().max(1.0))
    }
}

/// `v` with at most `decimals` and no zeros at the end.
fn trimmed(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        &s
    };
    if s == "-0" { "0".into() } else { s.into() }
}

thread_local! {
    /// The units of the program on this thread (see [`current`]).
    static CURRENT: Cell<Units> = const { Cell::new(Units::Mm) };
}

/// Sets the units of the program on this thread. The program sets them
/// from its settings at the start of each frame, and in the threads that
/// take the language of the frame.
pub fn set_current(units: Units) {
    CURRENT.with(|u| u.set(units));
}

/// The units of the program on this thread: mm if the program did not set
/// them (the command line, the tests of the engine).
pub fn current() -> Units {
    CURRENT.with(Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_in_both_units() {
        let (mm, inch) = (Units::Mm, Units::Inch);
        assert_eq!(mm.fmt(12.5), "12.5 mm");
        assert_eq!(inch.fmt(25.4), "1.000 in");
        assert_eq!(mm.fmt_plain(20.0), "20");
        assert_eq!(mm.fmt_plain(-0.001), "0");
        assert_eq!(mm.fmt_trim(7.0, 1), "7 mm");
        assert_eq!(mm.fmt_trim(7.5, 1), "7.5 mm");
        assert_eq!(inch.fmt_trim(7.0, 1), "0.276 in");
        assert_eq!(mm.fmt_dec(0.4, 2), "0.40 mm");
        assert_eq!(inch.fmt_dec(0.4, 2), "0.0157 in");
        assert_eq!(mm.fmt_size(100.0, 80.0, 0), "100 × 80 mm");
        assert_eq!(inch.fmt_size(101.6, 50.8, 0), "4.00 × 2.00 in");
        assert_eq!(mm.fmt_range(4.0, 80.0, 0), "4–80 mm");
        assert_eq!(mm.fmt_area(12.5), "12.5 mm²");
        assert_eq!(inch.fmt_area(645.16), "1.0000 in²");
        assert_eq!(mm.fmt_thread(999.0), "999 mm");
        assert_eq!(mm.fmt_thread(12_340.0), "12.3 m");
        assert_eq!(inch.fmt_thread(254.0), "10 in");
        assert_eq!(inch.fmt_thread(9144.0), "10.0 yd");
        assert_eq!(mm.fmt_long(1500.0), "1.5 m");
        assert_eq!(inch.fmt_long(1371.6), "1.5 yd");
        assert_eq!(mm.fmt_spool(1000.0), "1000 m");
        assert_eq!(inch.fmt_spool(1000.0), "1094 yd");
        assert_eq!(mm.whole(50.0), 50.0);
        assert!((inch.whole(50.0) - 50.8).abs() < 1e-9);
        assert!((inch.whole(100.0) - 101.6).abs() < 1e-9);
        assert_eq!(mm.other(), inch);
        assert_eq!(mm.fmt_size_both(100.0, 80.0, 0, 1), "100 × 80 mm (3.9 × 3.1 in)");
        assert_eq!(inch.fmt_size_both(101.6, 50.8, 0, 2), "4.00 × 2.00 in (102 × 51 mm)");
    }

    #[test]
    fn the_units_of_a_thread() {
        assert_eq!(current(), Units::Mm, "mm with no setting");
        set_current(Units::Inch);
        assert_eq!(current(), Units::Inch);
        std::thread::spawn(|| assert_eq!(current(), Units::Mm, "each thread has its own"))
            .join()
            .unwrap();
        set_current(Units::Mm);
    }

    #[test]
    fn the_names_in_the_settings_stay() {
        // The settings file of the program keeps the units by these names.
        let s = serde_json::to_string(&[Units::Mm, Units::Inch]).unwrap();
        assert_eq!(s, r#"["Mm","Inch"]"#);
    }
}
