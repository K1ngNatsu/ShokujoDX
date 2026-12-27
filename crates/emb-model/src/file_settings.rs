//! The settings of the machine files of a machine (P33 Milestone 1,
//! ADR 0333): what a file has at its start and its end, and if it has trims
//! and speed codes.
//!
//! [`crate::MachineProfile::file`] has them. The stitch plan does what
//! changes the stitches; the writers do what is only another code. With the
//! standard settings each file is the same as with none.

use emb_geom::Point;
use serde::{Deserialize, Serialize};

use crate::{MachineProfile, StitchDesign, StitchKind, StitchRecord};

/// The most empty jumps or stitches at the start or the end of a file.
pub const MAX_EMPTY: u8 = 50;
/// The shortest stitch that a user can set, mm.
pub const SHORTEST_RANGE: std::ops::RangeInclusive<f64> = 0.05..=2.0;
fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

/// The settings of the machine files of one machine. The standard value is
/// what the program writes with no settings.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FileSettings {
    /// A stop at the first stitch, before the machine sews.
    #[serde(skip_serializing_if = "is_false")]
    pub start_stop: bool,
    /// Jumps with no move before the first stitch.
    #[serde(skip_serializing_if = "is_zero")]
    pub start_jumps: u8,
    /// More needle points in the hole of the first stitch.
    #[serde(skip_serializing_if = "is_zero")]
    pub start_stitches: u8,
    /// With [`FileSettings::no_trims`]: the trim at the end stays.
    #[serde(skip_serializing_if = "is_false")]
    pub end_trim: bool,
    /// Jumps with no move after the last trim.
    #[serde(skip_serializing_if = "is_zero")]
    pub end_jumps: u8,
    /// A stop just before the end code.
    #[serde(skip_serializing_if = "is_false")]
    pub end_stop: bool,
    /// DST: the byte 0x1A after the end code.
    #[serde(skip_serializing_if = "is_false")]
    pub end_mark: bool,
    /// The file has no trims: the machine has no trimmer, or the operator
    /// cuts the thread.
    #[serde(skip_serializing_if = "is_false")]
    pub no_trims: bool,
    /// The file has no codes for slow and fast.
    #[serde(skip_serializing_if = "is_false")]
    pub no_speeds: bool,
    /// The machine stops at a color change and the operator changes the
    /// thread: a file with needle codes (TBF, U01) has a stop there.
    #[serde(skip_serializing_if = "is_false")]
    pub color_stop: bool,
    /// The shortest stitch, mm. `None`: the one of the machine profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortest_mm: Option<f64>,
}

/// A part of the settings that not all formats can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePart {
    /// The stops at the start and at the end.
    Stops,
    /// The empty jumps at the start and at the end.
    Jumps,
    EndMark,
    NoTrims,
    Speeds,
    ColorStop,
}

impl FilePart {
    /// True if a file of the format `ext` can hold it.
    pub fn in_format(self, ext: &str) -> bool {
        let list: &[&str] = match self {
            // In the files of home machines, a stop is a color block with no
            // stitches at the start or the end.
            FilePart::Stops => &["dst", "tap", "exp", "tbf", "u01"],
            FilePart::Jumps => &["dst", "tap", "exp", "xxx", "u01"],
            FilePart::EndMark => &["dst"],
            // A PES, PEC, JEF or SEW machine trims at the jumps.
            FilePart::NoTrims => &["dst", "tap", "exp", "xxx", "tbf", "u01", "vp3", "hus"],
            FilePart::Speeds => &["u01"],
            FilePart::ColorStop => &["tbf", "u01"],
        };
        list.contains(&ext)
    }
}

impl FileSettings {
    pub fn is_standard(&self) -> bool {
        *self == FileSettings::default()
    }

    /// The settings with each value in its range, for settings from a file.
    /// A value that is not a number is as not set.
    pub fn in_range(&self) -> FileSettings {
        let mut s = self.clone();
        for n in [&mut s.start_jumps, &mut s.start_stitches, &mut s.end_jumps] {
            *n = (*n).min(MAX_EMPTY);
        }
        s.shortest_mm = (s.shortest_mm)
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(*SHORTEST_RANGE.start(), *SHORTEST_RANGE.end()));
        s
    }

    /// The settings that change the stitches of a machine whose files are
    /// `ext`: what this format cannot hold is standard.
    pub fn for_plan(&self, ext: &str) -> FileSettings {
        let mut s = self.in_range();
        if !FilePart::Stops.in_format(ext) {
            (s.start_stop, s.end_stop) = (false, false);
        }
        if !FilePart::Jumps.in_format(ext) {
            (s.start_jumps, s.end_jumps) = (0, 0);
        }
        s.no_trims &= FilePart::NoTrims.in_format(ext);
        s.end_trim &= s.no_trims;
        s
    }

    /// The stops and the empty jumps before the first stitch and after the
    /// last one go: `ext` cannot hold them, but the plan of the machine has
    /// them, because its own format can.
    fn without_edges(&self, s: &mut StitchDesign, ext: &str) {
        let stops = !FilePart::Stops.in_format(ext) && (self.start_stop || self.end_stop);
        let jumps = !FilePart::Jumps.in_format(ext) && (self.start_jumps > 0 || self.end_jumps > 0);
        let is_stitch = |r: &StitchRecord| r.kind == StitchKind::Stitch;
        let (Some(first), Some(last)) = (
            s.records.iter().position(is_stitch),
            s.records.iter().rposition(is_stitch),
        ) else {
            return;
        };
        if !stops && !jumps {
            return;
        }
        let mut at = Point::ZERO;
        let mut k = 0;
        s.records.retain(|r| {
            let moved = std::mem::replace(&mut at, r.pos) != r.pos;
            k += 1;
            let edge = k - 1 < first || k - 1 > last;
            let gone = match r.kind {
                StitchKind::Stop => stops,
                StitchKind::Jump => jumps && !moved,
                _ => false,
            };
            !(edge && gone)
        });
    }

    /// The stitches as the writer of `ext` takes them: with the codes that
    /// these settings change (ADR 0333). `None`: nothing changes.
    pub fn for_writer(&self, s: &StitchDesign, ext: &str) -> Option<StitchDesign> {
        if self.is_standard() {
            return None;
        }
        let set = self.in_range();
        let mut out = s.clone();
        set.without_edges(&mut out, ext);
        if set.color_stop && FilePart::ColorStop.in_format(ext) {
            for r in &mut out.records {
                if r.kind == StitchKind::ColorChange {
                    r.kind = StitchKind::Stop;
                }
            }
        }
        Some(out)
    }

    /// The settings on the stitches of a file that is not made from a
    /// design (a machine file for a machine with other settings): the same
    /// starts, ends, trims and speeds as the stitch plan makes. What is there
    /// already does not come a second time.
    pub fn on_file(&self, s: &StitchDesign, ext: &str) -> StitchDesign {
        let set = self.for_plan(ext);
        let mut out = s.clone();
        let recs = &mut out.records;
        if set.no_trims {
            let last = recs.iter().rposition(|r| r.kind == StitchKind::Stitch);
            let mut k = 0;
            recs.retain(|r| {
                k += 1;
                r.kind != StitchKind::Trim || (set.end_trim && last.is_some_and(|l| k - 1 > l))
            });
        }
        if set.no_speeds {
            recs.retain(|r| !matches!(r.kind, StitchKind::Slow | StitchKind::Fast));
        }
        // The stops and the empty jumps at the start or the end.
        let edge = |recs: &[StitchRecord], end: bool| {
            let stitch = |r: &StitchRecord| r.kind == StitchKind::Stitch;
            let part = if end {
                let last = recs.iter().rposition(stitch).unwrap_or(0);
                &recs[last..]
            } else {
                &recs[..recs.iter().position(stitch).unwrap_or(0)]
            };
            let empty = part
                .windows(2)
                .filter(|w| w[1].kind == StitchKind::Jump && w[0].pos == w[1].pos && w[0].kind != StitchKind::Trim);
            (part.iter().any(|r| r.kind == StitchKind::Stop), empty.count() > 0)
        };
        let Some(first) = recs.iter().position(|r| r.kind == StitchKind::Stitch) else {
            return out;
        };
        let (stop, jumps) = edge(recs, true);
        let at = recs.iter().rposition(|r| r.kind != StitchKind::End).unwrap_or(0);
        let end = recs[at];
        let mut tail = Vec::new();
        if !jumps && set.end_jumps > 0 {
            tail.resize(end_jumps(end.kind, set.end_jumps), StitchKind::Jump);
        }
        if set.end_stop && !stop {
            tail.push(StitchKind::Stop);
        }
        recs.splice(at + 1..at + 1, tail.into_iter().map(|k| StitchRecord::new(end.pos, k)));
        let (stop, jumps) = edge(recs, false);
        let pos = recs[first].pos;
        let twice = (recs.get(first + 1)).is_some_and(|r| r.kind == StitchKind::Stitch && r.pos == pos);
        let extra = if twice { 0 } else { usize::from(set.start_stitches) };
        let extra = vec![StitchRecord::new(pos, StitchKind::Stitch); extra];
        recs.splice(first + 1..first + 1, extra);
        let mut head = Vec::new();
        if set.start_stop && !stop {
            head.push(StitchKind::Stop);
        }
        if !jumps && (first > 0 || !head.is_empty()) {
            head.extend(vec![StitchKind::Jump; usize::from(set.start_jumps)]);
        }
        recs.splice(first..first, head.into_iter().map(|k| StitchRecord::new(pos, k)));
        out
    }
}

/// The number of jump records for `n` empty jumps after a record of the kind
/// `before`: the first one right after a trim is the trim of some files, and
/// the others leave it out (ADR 0282).
pub fn end_jumps(before: StitchKind, n: u8) -> usize {
    usize::from(n) + usize::from(before == StitchKind::Trim)
}

impl MachineProfile {
    /// The shortest stitch of the machine: the one that the user set for its
    /// files, else the one of the profile.
    pub fn shortest_stitch_mm(&self) -> f64 {
        let own = self.file.in_range().shortest_mm;
        own.map_or(self.min_stitch_length_mm, |v| v.min(self.max_stitch_length_mm / 2.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Thread;

    fn rec(x: f64, kind: StitchKind) -> StitchRecord {
        StitchRecord::new(Point::new(x, 0.0), kind)
    }

    fn sample() -> StitchDesign {
        use StitchKind::*;
        let threads = vec![Thread::default(), Thread::default(), Thread::default()];
        let records = vec![
            rec(5.0, Jump),
            rec(5.0, Stitch),
            rec(7.0, Stitch),
            rec(7.0, Trim),
            rec(7.0, ColorChange),
            rec(9.0, Jump),
            rec(9.0, Stitch),
            rec(10.0, Stitch),
            rec(10.0, ColorChange),
            rec(12.0, Jump),
            rec(12.0, Stitch),
            rec(13.0, Stitch),
            rec(13.0, Trim),
            rec(13.0, End),
        ];
        StitchDesign { threads, records }
    }

    fn kinds(s: &StitchDesign) -> Vec<StitchKind> {
        s.records.iter().map(|r| r.kind).collect()
    }

    #[test]
    fn the_standard_settings_are_not_written_and_change_nothing() {
        let f = FileSettings::default();
        assert_eq!(serde_json::to_string(&f).unwrap(), "{}");
        assert!(f.for_writer(&sample(), "dst").is_none());
        assert_eq!(f.on_file(&sample(), "dst"), sample());
        assert_eq!(f.for_plan("dst"), f);
    }

    #[test]
    fn wrong_values_of_a_file_go_in_their_range() {
        let f = FileSettings {
            start_jumps: 255,
            shortest_mm: Some(f64::NAN),
            ..Default::default()
        }
        .in_range();
        assert_eq!((f.start_jumps, f.shortest_mm), (MAX_EMPTY, None));
        let far = FileSettings {
            shortest_mm: Some(1e9),
            ..Default::default()
        }
        .in_range();
        assert_eq!(far.shortest_mm, Some(2.0));
    }

    #[test]
    fn a_format_that_cannot_hold_a_setting_does_not_get_it() {
        let f = FileSettings {
            start_stop: true,
            end_jumps: 2,
            no_trims: true,
            end_trim: true,
            start_stitches: 1,
            ..Default::default()
        };
        assert_eq!(f.for_plan("dst"), f);
        let pes = f.for_plan("pes");
        assert!(!pes.start_stop && pes.end_jumps == 0 && !pes.no_trims && !pes.end_trim);
        assert_eq!(pes.start_stitches, 1);
        // The plan of a DST machine written as PES: the edges go again.
        let made = f.on_file(&sample(), "dst");
        let back = f.for_writer(&made, "pes").unwrap();
        assert!(!kinds(&back).contains(&StitchKind::Stop));
        assert_eq!(back.jump_count(), sample().jump_count());
    }

    #[test]
    fn a_file_gets_its_start_and_end_one_time() {
        use StitchKind::*;
        let f = FileSettings {
            start_stop: true,
            start_jumps: 2,
            start_stitches: 1,
            end_jumps: 1,
            end_stop: true,
            no_trims: true,
            end_trim: true,
            ..Default::default()
        };
        let made = f.on_file(&sample(), "dst");
        let k = kinds(&made);
        assert_eq!(k[..7], [Jump, Stop, Jump, Jump, Stitch, Stitch, Stitch]);
        // The first jump after the trim is not written (see `end_jumps`).
        assert_eq!(k[k.len() - 5..], [Trim, Jump, Jump, Stop, End]);
        assert_eq!(made.trim_count(), 1);
        assert_eq!(f.on_file(&made, "dst"), made);
    }

    #[test]
    fn color_changes_are_stops_in_files_with_needles_only() {
        let f = FileSettings {
            color_stop: true,
            ..Default::default()
        };
        assert_eq!(f.for_writer(&sample(), "tbf").unwrap().color_count(), 1);
        assert_eq!(f.for_writer(&sample(), "dst").unwrap(), sample());
    }
}
