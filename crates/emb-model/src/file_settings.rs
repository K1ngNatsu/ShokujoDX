//! The settings of the machine files of a machine (P33 Milestones 1 and 2,
//! ADR 0333 and 0334): what a file has at its start and its end, if it has
//! trims and speed codes, and the borer.
//!
//! [`crate::MachineProfile::file`] has them. The stitch plan does what
//! changes the stitches; the writers do what is only another code. With the
//! standard settings each file is the same as with none.

use emb_geom::Point;
use serde::{Deserialize, Serialize};

use crate::{MachineProfile, StitchDesign, StitchKind, StitchRecord, Thread};

/// The most empty jumps or stitches at the start or the end of a file.
pub const MAX_EMPTY: u8 = 50;
/// The shortest stitch that a user can set, mm.
pub const SHORTEST_RANGE: std::ops::RangeInclusive<f64> = 0.05..=2.0;
/// The offset of the knife of a borer, mm.
pub const BORER_OFFSET_RANGE: std::ops::RangeInclusive<f64> = -50.0..=50.0;

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero_mm(v: &f64) -> bool {
    *v == 0.0
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

/// The settings of the machine files of one machine. The standard value is
/// what the program writes with no settings. A field of a later version is
/// left out: it must not make the settings of the program unreadable.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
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
    /// The needle bar that has the borer (1 is the first): no thread goes
    /// on it (ADR 0334).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borer_needle: Option<u8>,
    /// How far the file moves the frame to the front of the machine for the
    /// knife of the borer, mm. 0: the machine does it. Only with
    /// [`FileSettings::borer_needle`].
    #[serde(skip_serializing_if = "is_zero_mm")]
    pub borer_offset_mm: f64,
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
    /// Cut lines of a borer: the maker says how the machine uses it with
    /// this format.
    Borer,
    /// The file moves the frame for the knife of the borer.
    BorerOffset,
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
            // A PES, PEC, JEF or SEW machine trims at the jumps. A VP3 file has
            // no jumps: with no trim, a long way is a long stitch.
            FilePart::NoTrims => &["dst", "tap", "exp", "xxx", "tbf", "u01", "hus"],
            FilePart::Speeds => &["u01"],
            FilePart::ColorStop => &["tbf", "u01"],
            FilePart::Borer => &["dst", "tbf", "u01"],
            FilePart::BorerOffset => &["dst", "tbf"],
        };
        list.contains(&ext)
    }
}

/// The formats that have one code for a color change and for a stop: the user
/// types the needles on the machine, and each stop needs its entry too.
pub const STOP_IS_COLOR_CHANGE: [&str; 3] = ["dst", "tap", "exp"];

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
        s.borer_needle = s.borer_needle.filter(|n| crate::needles::NEEDLES_RANGE.contains(n));
        s.borer_offset_mm = if s.borer_offset_mm.is_finite() && s.borer_needle.is_some() {
            (s.borer_offset_mm).clamp(*BORER_OFFSET_RANGE.start(), *BORER_OFFSET_RANGE.end())
        } else {
            0.0
        };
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
        s.color_stop &= FilePart::ColorStop.in_format(ext);
        s.no_speeds &= FilePart::Speeds.in_format(ext);
        // With no needle codes, the machine never goes to the borer.
        if !FilePart::Borer.in_format(ext) || s.color_stop {
            (s.borer_needle, s.borer_offset_mm) = (None, 0.0);
        }
        if !FilePart::BorerOffset.in_format(ext) {
            s.borer_offset_mm = 0.0;
        }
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
        if set.borer_offset_mm != 0.0 && FilePart::BorerOffset.in_format(ext) {
            move_borer(&mut out, set.borer_offset_mm);
        }
        if set.no_trims && !FilePart::NoTrims.in_format(ext) {
            trim_at_jumps(&mut out.records);
        }
        if set.no_speeds && FilePart::Speeds.in_format(ext) {
            out.records
                .retain(|r| !matches!(r.kind, StitchKind::Slow | StitchKind::Fast));
        }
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
    /// already does not come a second time. Cut lines keep their trims and
    /// their stitches, if the threads tell which blocks are cut lines.
    pub fn on_file(&self, s: &StitchDesign, ext: &str) -> StitchDesign {
        let set = self.for_plan(ext);
        let mut out = s.clone();
        let cuts: Vec<bool> = out.threads.iter().map(crate::cutwork::is_cutting).collect();
        let cut = |block: usize| cuts.get(block).copied().unwrap_or(false);
        let recs = &mut out.records;
        if set.no_trims {
            let last = recs.iter().rposition(|r| r.kind == StitchKind::Stitch);
            let (mut k, mut block) = (0, 0);
            recs.retain(|r| {
                k += 1;
                block += usize::from(r.kind == StitchKind::ColorChange);
                r.kind != StitchKind::Trim || cut(block) || (set.end_trim && last.is_some_and(|l| k - 1 > l))
            });
        }
        if let Some(mm) = set.shortest_mm {
            leave_out_short(recs, mm, &cut);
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

/// `true` if the needle point `p` is on the way from `needle` to `next`, and
/// the stitch before (`prev` to `needle`) goes that way too. Such a point can
/// go with no change of the look, because the next stitch covers the way. A
/// needle point where the stitches turn makes the shape: a crossing of a satin
/// column, the end of a row, a stitch that sews again (ADR 0333).
pub fn on_the_way(prev: Point, needle: Point, p: Point, next: Point) -> bool {
    let along = |a: Point, b: Point| match (a.normalized(), b.normalized()) {
        (Some(a), Some(b)) => a.dot(b) > 0.5,
        _ => false,
    };
    along(needle - prev, p - needle) && along(p - needle, next - p)
}

/// Leaves out the stitches shorter than `shortest` mm that are
/// [`on_the_way`], not in the color blocks that `cut` names.
fn leave_out_short(recs: &mut Vec<StitchRecord>, shortest: f64, cut: &dyn Fn(usize) -> bool) {
    let stitch = |r: &StitchRecord| r.kind == StitchKind::Stitch;
    let mut out: Vec<StitchRecord> = Vec::with_capacity(recs.len());
    let mut block = 0;
    for (k, r) in recs.iter().enumerate() {
        block += usize::from(r.kind == StitchKind::ColorChange);
        let gone = match (out.as_slice(), recs.get(k + 1)) {
            ([.., a, b], Some(next)) if [a, b, r, next].into_iter().all(stitch) => {
                b.pos.distance(r.pos) < shortest && !cut(block) && on_the_way(a.pos, b.pos, r.pos, next.pos)
            }
            _ => false,
        };
        if !gone {
            out.push(*r);
        }
    }
    *recs = out;
}

/// Puts a trim before each jump that moves and has none: for a format that
/// has no jumps with the thread in the fabric.
fn trim_at_jumps(recs: &mut Vec<StitchRecord>) {
    let mut out: Vec<StitchRecord> = Vec::with_capacity(recs.len());
    for r in recs.iter() {
        if r.kind == StitchKind::Jump
            && let Some(b) = out.last().filter(|b| b.kind == StitchKind::Stitch && b.pos != r.pos)
        {
            out.push(StitchRecord::new(b.pos, StitchKind::Trim));
        }
        out.push(*r);
    }
    *recs = out;
}

/// The stitches with no block of the borer, and for each block of `s` if it
/// is still there. `None`: no block has the borer. `codes`: the color changes
/// stay, so the needles that the user types on the machine stay right.
pub fn without_borer(s: &StitchDesign, codes: bool) -> Option<(StitchDesign, Vec<bool>)> {
    let kept: Vec<bool> = (0..s.color_count().max(s.threads.len()))
        .map(|k| codes || !s.threads.get(k).is_some_and(|t| t.borer))
        .collect();
    let is_borer = |k: usize| s.threads.get(k).is_some_and(|t| t.borer);
    if !s.threads.iter().any(|t| t.borer) {
        return None;
    }
    let mut out: Vec<StitchRecord> = Vec::with_capacity(s.records.len());
    let (mut block, mut at, mut before, mut left_out) = (0, Point::ZERO, false, false);
    for r in &s.records {
        match r.kind {
            StitchKind::ColorChange => {
                before |= kept.get(block).copied().unwrap_or(true);
                block += 1;
                if codes || (before && !is_borer(block)) {
                    out.push(StitchRecord::new(at, r.kind));
                }
            }
            StitchKind::Stop | StitchKind::End => {
                // The end of the design stays where it is.
                let pos = if is_borer(block) { at } else { r.pos };
                out.push(StitchRecord::new(pos, r.kind));
            }
            // The frame goes out for the stop after the cuts (ADR 0304).
            StitchKind::FrameOut => {
                at = r.pos;
                out.push(*r);
            }
            _ if is_borer(block) => left_out = true,
            k => {
                if std::mem::take(&mut left_out) && k == StitchKind::Stitch && r.pos != at {
                    out.push(StitchRecord::new(r.pos, StitchKind::Jump));
                }
                at = r.pos;
                out.push(*r);
            }
        }
    }
    let threads: Vec<Thread> = (s.threads.iter().enumerate())
        .filter(|(k, _)| kept[*k])
        .map(|(_, t)| t.clone())
        .collect();
    Some((StitchDesign { threads, records: out }, kept))
}

/// The number of jump records for `n` empty jumps after a record of the kind
/// `before`: the first one right after a trim is the trim of some files, and
/// the others leave it out (ADR 0282).
pub fn end_jumps(before: StitchKind, n: u8) -> usize {
    usize::from(n) + usize::from(before == StitchKind::Trim)
}

/// Moves the needle points of the borer by `offset_mm` to the back of the
/// machine, so the frame goes to the front and the knife is where the needle
/// was. A jump goes there and back, right after the color change, and after
/// the last stitch if the borer is last: the end of the file stays.
fn move_borer(s: &mut StitchDesign, offset_mm: f64) {
    let is_borer = |block: usize| s.threads.get(block).is_some_and(|t| t.borer);
    let last = s.records.iter().rposition(|r| r.kind == StitchKind::Stitch);
    let to_back = Point::new(0.0, -offset_mm);
    let mut out = Vec::with_capacity(s.records.len() + 4);
    let mut block = 0;
    let mut off = is_borer(0);
    let mut at = Point::ZERO;
    // The frame is out: the place is one of the hoop, with no offset.
    let mut frame_out = false;
    for (k, r) in s.records.iter().enumerate() {
        let moves = matches!(r.kind, StitchKind::Stitch | StitchKind::Jump);
        frame_out = r.kind == StitchKind::FrameOut || (frame_out && !moves);
        let change = r.kind == StitchKind::ColorChange;
        block += usize::from(change);
        let now = is_borer(block) && last.is_some_and(|l| k <= l);
        if now != off || change {
            // The code of the change first, at the place of the frame.
            if change {
                out.push(StitchRecord::new(at, r.kind));
            }
            if now != off {
                at = if now { r.pos + to_back } else { r.pos };
                out.push(StitchRecord::new(at, StitchKind::Jump));
            }
            off = now;
            if change {
                continue;
            }
        }
        at = if off && !frame_out { r.pos + to_back } else { r.pos };
        out.push(StitchRecord::new(at, r.kind));
    }
    s.records = out;
}

impl MachineProfile {
    /// The settings for the writer of `ext`: with no borer that
    /// [`MachineProfile::borer_in`] does not give, nothing of it acts.
    pub fn file_for_writer(&self, ext: &str) -> FileSettings {
        let mut f = self.file.clone();
        if self.borer_in(ext).is_none() {
            (f.borer_needle, f.borer_offset_mm) = (None, 0.0);
        }
        if !FilePart::BorerOffset.in_format(ext) {
            f.borer_offset_mm = 0.0;
        }
        f
    }

    /// The number of needles: the one that the user set, else the one of the
    /// profile.
    pub fn needle_count(&self) -> u8 {
        let n = self.needles_now.or(self.needles).unwrap_or(1);
        n.min(crate::needles::MAX_NEEDLES)
    }

    /// The needle bar with the borer in the `ext` files of the machine. This
    /// is the one rule for the stitch plan, the needles, the writers, the notes
    /// and the windows (ADR 0334): the format of the machine and `ext` can use
    /// a borer, the bar is one of two or more needles, and the machine
    /// changes the needle by itself.
    pub fn borer_in(&self, ext: &str) -> Option<u8> {
        if !FilePart::Borer.in_format(&self.default_format) {
            return None;
        }
        let count = self.needle_count();
        let own = self.file.for_plan(&self.default_format).borer_needle;
        own.and(self.file.for_plan(ext).borer_needle)
            .filter(|n| *n <= count && count > 1)
    }

    /// The first cut of the borer that leaves the field of `hoop`, because a
    /// file of the machine moves the frame for the knife (ADR 0334). The place
    /// is the one of the cut in the design; `s` has the middle of the hoop at 0.
    pub fn knife_out(&self, s: &StitchDesign, hoop: &crate::HoopPreset) -> Option<Point> {
        let offsets = self.formats.iter().map(|e| self.file_for_writer(e).borer_offset_mm);
        let offset = offsets.fold(0.0, |a: f64, b| if b.abs() > a.abs() { b } else { a });
        if offset == 0.0 {
            return None;
        }
        let mut block = 0;
        for r in &s.records {
            block += usize::from(r.kind == StitchKind::ColorChange);
            if r.kind == StitchKind::Stitch
                && s.threads.get(block).is_some_and(|t| t.borer)
                && !hoop.contains(r.pos + Point::new(0.0, -offset), 0.0)
            {
                return Some(r.pos);
            }
        }
        None
    }

    /// [`MachineProfile::borer_in`] for the own format of the machine.
    pub fn borer(&self) -> Option<u8> {
        self.borer_in(&self.default_format)
    }

    /// The shortest stitch of the machine: the one that the user set for its
    /// files, else the one of the profile. A longer one than that of the
    /// profile is for the stitches that are [`on_the_way`] only.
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

    /// Three blocks of a line, the second one of the borer.
    fn with_borer() -> StitchDesign {
        let thread = |borer| Thread {
            borer,
            ..Thread::default()
        };
        StitchDesign {
            threads: vec![thread(false), thread(true), thread(false)],
            records: vec![
                rec(0.0, StitchKind::Jump),
                rec(0.0, StitchKind::Stitch),
                rec(2.0, StitchKind::Stitch),
                rec(2.0, StitchKind::Trim),
                rec(2.0, StitchKind::ColorChange),
                rec(5.0, StitchKind::Jump),
                rec(5.0, StitchKind::Stitch),
                rec(6.0, StitchKind::Stitch),
                rec(6.0, StitchKind::ColorChange),
                rec(6.0, StitchKind::Stitch),
                rec(8.0, StitchKind::Stitch),
                rec(8.0, StitchKind::End),
            ],
        }
    }

    #[test]
    fn the_needle_points_of_the_borer_move_and_the_others_do_not() {
        let f = FileSettings {
            borer_needle: Some(4),
            borer_offset_mm: 12.0,
            ..Default::default()
        };
        let s = f.for_writer(&with_borer(), "dst").unwrap();
        let ys = |s: &StitchDesign| -> Vec<f64> {
            (s.records.iter())
                .filter(|r| r.kind == StitchKind::Stitch)
                .map(|r| r.pos.y)
                .collect()
        };
        assert_eq!(ys(&s), [0.0, 0.0, -12.0, -12.0, 0.0, 0.0]);
        // The frame moves with the needle out, after the change.
        for (k, r) in s.records.iter().enumerate() {
            if r.kind == StitchKind::ColorChange {
                assert_eq!(s.records[k + 1].kind, StitchKind::Jump);
            }
        }
        // The borer is last: the frame goes back, and the end is as before.
        let mut last = with_borer();
        last.records.truncate(8);
        last.records.push(rec(6.0, StitchKind::End));
        let s = f.for_writer(&last, "tbf").unwrap();
        let tail: Vec<_> = s.records[s.records.len() - 2..]
            .iter()
            .map(|r| (r.kind, r.pos.y))
            .collect();
        assert_eq!(tail, [(StitchKind::Jump, 0.0), (StitchKind::End, 0.0)]);
        // U01 has no public description of the offset, and with no borer
        // needle the offset does nothing.
        assert_eq!(f.for_writer(&with_borer(), "u01").unwrap(), with_borer());
        let none = FileSettings {
            borer_needle: None,
            ..f
        };
        assert_eq!(none.for_writer(&with_borer(), "dst").unwrap(), with_borer());
    }
}
