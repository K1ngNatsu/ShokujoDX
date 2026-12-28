//! Machine embroidery formats: VP3, DST, PES, PEC, EXP, JEF, XXX, TBF, TAP,
//! U01, HUS and SEW (read and write); SHV, DSB, DSZ, 10O, 100, DAT, EXY,
//! FXY, GT, STX, PHB, PHC, BRO, EMD, INB, JPX, KSM, MAX, MIT, NEW, PCD, PCQ,
//! PCS, PCM, SPX, STC, ZHS and ZXY (read only). Thread color files (COL,
//! EDR, INF) are in [`colors`].
//!
//! Each format is one module with two functions:
//! `read(bytes) -> StitchDesign` and `write(&StitchDesign) -> bytes`.
//! Convert from mm to the format unit only in this crate.
//!
//! The formats follow pyembroidery (MIT, commit c16d1b4) where it has them:
//! each module names its source file in its header. The others follow public
//! descriptions (EMF, WMF, PDF, PostScript and EPS) or are our own (artwork, metadata).
//! The native project format is in `emb_model::project`, not here.
#![forbid(unsafe_code)]

pub mod artwork;
pub mod artwork_out;
pub mod barudan;
pub mod cgm;
pub mod colors;
mod common;
pub mod cutter;
mod drawing;
pub mod dsb;
pub mod dst;
pub mod dsz;
pub mod dxf;
pub mod emf;
pub mod eps;
pub mod exp;
pub mod hpgl;
pub mod hus;
pub mod inkstitch;
pub mod jef;
mod meta;
pub mod minor;
pub mod pdf;
pub mod pes;
pub mod sew;
pub mod shv;
pub mod stones;
pub mod svg;
mod tables;
pub mod tap;
pub mod tbf;
pub mod toyota;
pub mod vp3;
pub mod wmf;
pub mod xxx;

use std::borrow::Cow;

use emb_geom::text;
use emb_model::{FilePart, StitchDesign};

/// Machine formats that can be read, by file extension.
pub const READ_EXTENSIONS: [&str; 40] = [
    "dst", "vp3", "pes", "pec", "exp", "jef", "xxx", "sew", "hus", "shv", "tbf", "tap", "dsb", "dsz", "10o", "100",
    "u01", "dat", "exy", "fxy", "gt", "stx", "phb", "phc", "bro", "emd", "inb", "jpx", "ksm", "max", "mit", "new",
    "pcd", "pcq", "pcs", "pcm", "spx", "stc", "zhs", "zxy",
];

/// Machine formats that can be written, by file extension.
pub const WRITE_EXTENSIONS: [&str; 12] = [
    "dst", "vp3", "pes", "pec", "exp", "jef", "xxx", "tbf", "tap", "u01", "hus", "sew",
];

/// The formats of [`WRITE_EXTENSIONS`] that no machine has read yet: the
/// program offers them as a test (ADR 0335).
pub const TEST_FORMATS: [&str; 2] = ["hus", "sew"];

/// Why [`write_machine_with`] gives no file of the format `ext` for `design`
/// and the machine.
pub fn why_not_written(
    ext: &str,
    design: &StitchDesign,
    machine: Option<&emb_model::MachineProfile>,
) -> Option<String> {
    match ext {
        "sew" => sew::room(&for_file(ext, design, machine, None).0)
            .err()
            .map(|e| e.to_string()),
        e if WRITE_EXTENSIONS.contains(&e) => None,
        _ => Some(text::fill("The program cannot write .{} files.", &[&ext])),
    }
}

/// Reads a machine file. `ext` is the lower-case file extension. A file
/// with a stitch farther than a project file can keep (1 km,
/// `project::in_range`) is damaged: it gives an error (ADR 0139).
pub fn read_machine(ext: &str, bytes: &[u8]) -> Result<StitchDesign, String> {
    let design = read_format(ext, bytes)?;
    if design.records.iter().any(|r| !emb_model::project::in_range(r.pos)) {
        return Err(text::tr("the file has a stitch that is more than 1 km from the center of the design").into());
    }
    Ok(design)
}

/// Reads a machine file of the format `ext`.
fn read_format(ext: &str, bytes: &[u8]) -> Result<StitchDesign, String> {
    match ext {
        "dst" => dst::read(bytes).map(|f| f.design).map_err(|e| e.to_string()),
        "vp3" => vp3::read(bytes).map_err(|e| e.to_string()),
        "pes" | "pec" => pes::read(bytes).map_err(|e| e.to_string()),
        "exp" => Ok(exp::read(bytes)),
        "jef" => jef::read(bytes).map_err(|e| e.to_string()),
        "xxx" => Ok(xxx::read(bytes)),
        "sew" => Ok(sew::read(bytes)),
        "hus" => hus::read(bytes).map_err(|e| e.to_string()),
        "shv" => Ok(shv::read(bytes)),
        "tbf" => tbf::read(bytes).map_err(|e| e.to_string()),
        "tap" => Ok(tap::read(bytes)),
        "dsb" => dsb::read(bytes).map_err(|e| e.to_string()),
        "dsz" => dsz::read(bytes).map_err(|e| e.to_string()),
        "10o" => Ok(toyota::read_10o(bytes)),
        "100" => Ok(toyota::read_100(bytes)),
        "u01" => Ok(barudan::read(bytes)),
        "dat" => Ok(barudan::read_dat(bytes)),
        "exy" => dst::read_exy(bytes).map_err(|e| e.to_string()),
        "fxy" => dsz::read_fxy(bytes).map_err(|e| e.to_string()),
        "gt" => dsz::read_gt(bytes).map_err(|e| e.to_string()),
        "stx" => Ok(exp::read_stx(bytes)),
        "phb" => pes::read_phb(bytes).map_err(|e| e.to_string()),
        "phc" => pes::read_phc(bytes).map_err(|e| e.to_string()),
        "bro" => Ok(minor::read_bro(bytes)),
        "emd" => Ok(minor::read_emd(bytes)),
        "inb" => Ok(minor::read_inb(bytes)),
        "jpx" => Ok(minor::read_jpx(bytes)),
        "ksm" => Ok(minor::read_ksm(bytes)),
        "max" => Ok(minor::read_max(bytes)),
        "mit" => Ok(minor::read_mit(bytes)),
        "new" => Ok(minor::read_new(bytes)),
        "pcd" | "pcq" | "pcs" => Ok(minor::read_pcs(bytes)),
        "pcm" => Ok(minor::read_pcm(bytes)),
        "spx" => Ok(minor::read_spx(bytes)),
        "stc" => Ok(minor::read_stc(bytes)),
        "zhs" => Ok(minor::read_zhs(bytes)),
        "zxy" => Ok(minor::read_zxy(bytes)),
        _ => Err(text::fill("unknown machine format .{}", &[&ext])),
    }
}

/// Writes a machine file. `name` goes in the header where the format has a
/// name (DST, PES, TBF); `date` (`YYYYMMDDhhmmss`) where it has a date (JEF).
/// `None` if the format cannot be written.
pub fn write_machine(ext: &str, design: &StitchDesign, name: &str, date: &str) -> Option<Vec<u8>> {
    write_machine_with(ext, design, name, date, None, None)
}

/// The needle of each color block of a machine file that has needle codes
/// (TBF and U01), else an empty list. `ext` is the lower-case extension.
pub fn read_needles(ext: &str, bytes: &[u8]) -> Vec<u8> {
    match ext {
        "tbf" => tbf::read_needles(bytes),
        "u01" => barudan::read_needles(bytes),
        _ => Vec::new(),
    }
}

/// As [`write_machine`], with the encoding settings of a machine profile
/// (the trim code of DST and TAP, P10 Milestone 6) and the needle plan of a
/// multi-needle machine (ADR 0063). TBF and U01 write the needle of each
/// color block and a stop at each thread change; the other formats have no
/// needle codes. The file settings of the profile (ADR 0333) change the
/// codes that are not in the stitches; the stitch plan has done the others.
pub fn write_machine_with(
    ext: &str,
    design: &StitchDesign,
    name: &str,
    date: &str,
    machine: Option<&emb_model::MachineProfile>,
    needles: Option<&emb_model::NeedlePlan>,
) -> Option<Vec<u8>> {
    let trim = machine.map(dst::TrimCode::for_machine).unwrap_or_default();
    let file = (machine.map(|m| m.file_for_writer(ext))).filter(|f| !f.is_standard());
    let (own, own_needles) = for_file(ext, design, machine, needles);
    let design = own.as_ref();
    // The operator changes the thread: the file has no needles.
    let needles = (own_needles.as_deref()).filter(|_| !file.as_ref().is_some_and(|f| f.color_stop));
    let with_needles = |write: &dyn Fn(&StitchDesign, &[u8]) -> Vec<u8>| match needles {
        Some(p) => write(&p.with_stops(design), &p.blocks),
        None => write(design, &[]),
    };
    Some(match ext {
        "dst" => {
            let mut bytes = dst::write_with(design, name, trim);
            if file.as_ref().is_some_and(|f| f.end_mark) {
                bytes.push(dst::END_MARK);
            }
            bytes
        }
        "vp3" => vp3::write(design),
        "pes" => pes::write(design, name),
        "exp" => exp::write(design),
        "jef" => jef::write(design, date),
        "xxx" => xxx::write(design),
        "tbf" => with_needles(&|d, n| tbf::write_with(d, name, n)),
        "tap" => tap::write_with(design, trim),
        "pec" => pes::write_pec_file(design, name),
        "u01" => with_needles(&barudan::write_with),
        "hus" => hus::write(design),
        "sew" => sew::write(design).ok()?,
        _ => return None,
    })
}

/// The stitches and the needles as the file `ext` of the machine has them:
/// with the codes that its settings change (ADR 0333), and with no cut lines of
/// a borer if the machine does not find a borer in this file (ADR 0334). In a
/// file whose needles the user types, the codes of their blocks stay, so the
/// sequence of the sheets stays right.
#[allow(clippy::type_complexity)]
fn for_file<'a>(
    ext: &str,
    design: &'a StitchDesign,
    machine: Option<&emb_model::MachineProfile>,
    needles: Option<&'a emb_model::NeedlePlan>,
) -> (Cow<'a, StitchDesign>, Option<Cow<'a, emb_model::NeedlePlan>>) {
    let mut needles = needles.map(Cow::Borrowed);
    let mut design = Cow::Borrowed(design);
    if machine.and_then(|m| m.borer_in(ext)).is_none() {
        let codes = emb_model::file_settings::STOP_IS_COLOR_CHANGE.contains(&ext);
        if let Some((s, kept)) = emb_model::file_settings::without_borer(&design, codes) {
            design = Cow::Owned(s);
            needles = needles.map(|n| Cow::Owned(n.with_blocks(&kept)));
        }
    }
    let file = machine.map(|m| m.file_for_writer(ext)).filter(|f| !f.is_standard());
    if let Some(s) = file.and_then(|f| f.for_writer(&design, ext)) {
        design = Cow::Owned(s);
    }
    if let Some(s) = frame_moves(ext, &design) {
        design = Cow::Owned(s);
    }
    (design, needles)
}

/// The formats that cannot have a move with no stitch before a stop or a
/// color change. (PES and PEC: the needle would go in there; VP3: no jumps.)
/// HUS and SEW have jumps, but no public text says how these machines put a
/// design in the hoop. A place on one side only could move all of the design
/// (JEF names a hoop for it), so they have no move until a machine shows it.
const NO_FRAME_OUT: [&str; 5] = ["pes", "pec", "vp3", "hus", "sew"];

/// The design with its moves of the frame to the operator
/// (`StitchKind::FrameOut`, ADR 0304) as jumps, or without them in a format
/// that cannot have them; `None`: nothing changes. The JEF writer needs to know them for its hoop.
fn frame_moves(ext: &str, design: &StitchDesign) -> Option<StitchDesign> {
    use emb_model::StitchKind;
    if ext == "jef" || !design.records.iter().any(|r| r.kind == StitchKind::FrameOut) {
        return None;
    }
    let mut d = design.clone();
    if NO_FRAME_OUT.contains(&ext) {
        d.records.retain(|r| r.kind != StitchKind::FrameOut);
    } else {
        for r in &mut d.records {
            if r.kind == StitchKind::FrameOut {
                r.kind = StitchKind::Jump;
            }
        }
    }
    Some(d)
}

/// The formats that keep a jump with no move. In the others it is a trim
/// (JEF, TBF), or the machine software makes its own jumps (PES, PEC, VP3),
/// or what the machine does is not known (HUS, SEW): the writers leave it
/// out.
const EMPTY_JUMPS: [&str; 5] = ["dst", "exp", "xxx", "tap", "u01"];

/// What a file of the format `ext` does not have of the functions at
/// stitches `kinds` (ADR 0282), a line for each.
pub fn not_written<'a>(ext: &str, kinds: impl IntoIterator<Item = &'a emb_model::FunctionKind>) -> Vec<String> {
    use emb_model::FunctionKind as F;
    let (mut jumps, mut out, mut trim) = (false, false, false);
    for k in kinds {
        jumps |= matches!(k, F::EmptyJumps { .. });
        out |= matches!(k, F::NeedleOut);
        trim |= matches!(k, F::Trim);
    }
    let name = ext.to_uppercase();
    let mut lines = Vec::new();
    if jumps && !EMPTY_JUMPS.contains(&ext) {
        lines.push(text::fill("A {} file does not keep the empty jumps.", &[&name]));
    }
    if trim && ext == "sew" {
        lines.push(text::fill(
            "A {} file has no trim code: the machine trims at a long jump, and a trim at one stitch is not in the file.",
            &[&name],
        ));
    }
    if trim && ext == "jef" {
        lines.push(text::fill(
            "The machine of a {} file trims at a jump of more than 3 mm: a trim at one stitch is not in the file.",
            &[&name],
        ));
    }
    if out && (ext == "pes" || ext == "pec") {
        lines.push(text::fill(
            "The machine of a {} file trims at each jump: it cuts the thread where the needle goes out. Before a stop or a color change right after the path, the needle goes in one time at the end of the path.",
            &[&name],
        ));
    }
    if out && ext == "vp3" {
        lines.push(text::fill(
            "A {} file has no jumps: the path with the needle out is one straight move.",
            &[&name],
        ));
    }
    lines
}

/// What a note of a file is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    /// A function at a stitch that the format does not have (ADR 0282).
    Function,
    /// The move of the frame to the operator (ADR 0304).
    FrameOut,
    /// The cut lines of a borer that are not in the file, or a thread object
    /// that has the borer (ADR 0334).
    Borer,
    /// A file setting of the machine that the format does not have (ADR 0333).
    Setting,
    /// Rhinestones do not sew: they are in no machine file.
    Stones,
}

/// As [`not_written`], for the objects of a design that sew.
pub fn design_notes(ext: &str, design: &emb_model::Design) -> Vec<String> {
    texts(notes_of_design(ext, design))
}

fn texts(notes: Vec<(NoteKind, String)>) -> Vec<String> {
    notes.into_iter().map(|(_, text)| text).collect()
}

fn notes_of_design(ext: &str, design: &emb_model::Design) -> Vec<(NoteKind, String)> {
    let objects = design.objects().iter().filter(|o| o.kind.sews());
    let functions = not_written(ext, objects.flat_map(|o| o.stitch_functions.iter().map(|f| &f.kind)));
    let mut lines: Vec<_> = functions.into_iter().map(|t| (NoteKind::Function, t)).collect();
    if NO_FRAME_OUT.contains(&ext) && design.frame_goes_out() {
        let text = text::fill(
            "A {} file cannot move the frame out before a stop: the machine stops where it is.",
            &[&ext.to_uppercase()],
        );
        lines.push((NoteKind::FrameOut, text));
    }
    if design
        .objects()
        .iter()
        .any(|o| matches!(o.kind, emb_model::ObjectKind::Bling(_)))
    {
        let stones = design.stones().len();
        if stones > 0 {
            let text = text::fill(
                "The rhinestones ({}) are not in the {} file: Specialty > Template writes their template.",
                &[&stones, &ext.to_uppercase()],
            );
            lines.push((NoteKind::Stones, text));
        }
    }
    lines
}

/// As [`design_notes`], with what the file does not have of the file
/// settings of the machine (ADR 0333).
pub fn file_notes(ext: &str, design: &emb_model::Design, machine: Option<&emb_model::MachineProfile>) -> Vec<String> {
    texts(kinds_of_notes(ext, design, machine))
}

/// The notes of [`file_notes`], each with its kind.
pub fn kinds_of_notes(
    ext: &str,
    design: &emb_model::Design,
    machine: Option<&emb_model::MachineProfile>,
) -> Vec<(NoteKind, String)> {
    let mut lines = notes_of_design(ext, design);
    let borer = borer_notes(ext, design, machine);
    lines.extend(borer.into_iter().map(|t| (NoteKind::Borer, t)));
    let settings = settings_notes(ext, machine);
    lines.extend(settings.into_iter().map(|t| (NoteKind::Setting, t)));
    lines
}

/// What a file does not have of the file settings of the machine (ADR 0333).
/// For a file of the library, which has no design, these are all the notes.
pub fn settings_notes(ext: &str, machine: Option<&emb_model::MachineProfile>) -> Vec<String> {
    let mut lines = Vec::new();
    let Some(m) = machine.filter(|m| !m.file.is_standard()) else {
        return lines;
    };
    // The stitches are those of the format of the machine.
    let plan = m.file.for_plan(&m.default_format);
    let name = ext.to_uppercase();
    if (plan.start_stop || plan.end_stop) && !FilePart::Stops.in_format(ext) {
        lines.push(text::fill(
            "A {} file does not have the stops of Machine Settings at its start and its end.",
            &[&name],
        ));
    }
    if (plan.start_jumps > 0 || plan.end_jumps > 0) && !FilePart::Jumps.in_format(ext) {
        lines.push(text::fill(
            "A {} file does not have the empty jumps of Machine Settings at its start and its end.",
            &[&name],
        ));
    }
    if plan.no_trims && !FilePart::NoTrims.in_format(ext) {
        lines.push(text::fill(
            "The machine of a {} file trims at the jumps, also with no trims in Machine Settings.",
            &[&name],
        ));
    }
    lines
}

/// What the user must know of the borer in a file (ADR 0334).
fn borer_notes(ext: &str, design: &emb_model::Design, machine: Option<&emb_model::MachineProfile>) -> Vec<String> {
    let borer = |t: emb_model::ThreadId| design.thread(t).is_some_and(|t| t.borer);
    let mut objects = design.objects().iter().filter(|o| o.kind.sews());
    if !objects.any(|o| o.threads().into_iter().any(borer)) {
        return Vec::new();
    }
    let name = ext.to_uppercase();
    let mut lines = Vec::new();
    if !FilePart::Borer.in_format(ext) {
        lines.push(text::fill(
            "No public description says how a machine finds a borer in a {} file: the cut lines of the borer are not in the file.",
            &[&name],
        ));
    } else if machine.and_then(|m| m.borer_in(ext)).is_none() {
        lines.push(text::fill(
            "The machine has no needle bar with a borer (Hoop > Machine Settings > Machine Files): the cut lines of the borer are not in the {} file.",
            &[&name],
        ));
    }
    let sewn = design.sewn_with_borer();
    if sewn > 0 {
        lines.push(text::fill(
            "Objects that are not cut lines but have the borer: {}. Give them a thread.",
            &[&sewn],
        ));
    }
    lines
}

#[cfg(test)]
mod lib_tests {
    use super::*;

    /// Empty stitches are in the file of each format, and empty jumps in
    /// those that say so: the machine file gets longer, and the stitches
    /// read back (ADR 0282).
    #[test]
    fn empty_stitches_and_jumps_in_each_format() {
        use emb_geom::Point;
        use emb_model::{FunctionKind, StitchKind, StitchRecord};
        let base = common::tests::sample();
        let k = base.records.iter().rposition(|r| r.kind == StitchKind::Stitch).unwrap();
        let k = (1..k)
            .rev()
            .find(|&i| {
                [i - 1, i, i + 1]
                    .iter()
                    .all(|&j| base.records[j].kind == StitchKind::Stitch)
            })
            .unwrap_or(k);
        let with = |kind: StitchKind, n: usize| {
            let mut d = base.clone();
            let r = StitchRecord::new(d.records[k].pos, kind);
            d.records.splice(k + 1..k + 1, vec![r; n]);
            d
        };
        let count = |ext: &str, d: &StitchDesign| {
            let bytes = write_machine(ext, d, "t", "20000101000000").unwrap();
            let back = read_machine(ext, &bytes).unwrap();
            let n = back.records.iter().filter(|r| r.kind == StitchKind::Stitch).count();
            (n, bytes)
        };
        for ext in WRITE_EXTENSIONS {
            let (n, plain) = count(ext, &base);
            let (m, _) = count(ext, &with(StitchKind::Stitch, 3));
            assert_eq!(m, n + 3, "{ext}: empty stitches");
            let (m, bytes) = count(ext, &with(StitchKind::Jump, 2));
            assert_eq!(m, n, "{ext}: empty jumps are no stitches");
            let kept = EMPTY_JUMPS.contains(&ext);
            assert_eq!(bytes != plain, kept, "{ext}: empty jumps");
            let said = not_written(ext, [&FunctionKind::EmptyJumps { count: 2 }]);
            assert_eq!(said.is_empty(), kept, "{ext}: {said:?}");
        }
        // A trim with the next stitch at the same place (a trim at a
        // stitch): the plan writes a jump with no move after it, which is
        // the trim of PES and PEC files, and is not in the others.
        let mut d = with(StitchKind::Stitch, 1);
        d.records
            .insert(k + 1, StitchRecord::new(d.records[k].pos, StitchKind::Trim));
        let trims = |ext: &str, d: &StitchDesign| {
            let back = read_machine(ext, &write_machine(ext, d, "t", "").unwrap()).unwrap();
            back.records.iter().filter(|r| r.kind == StitchKind::Trim).count()
        };
        let before = write_machine("dst", &d, "t", "").unwrap();
        d.records
            .insert(k + 2, StitchRecord::new(d.records[k].pos, StitchKind::Jump));
        assert_eq!(write_machine("dst", &d, "t", "").unwrap(), before);
        for ext in WRITE_EXTENSIONS {
            // JEF and SEW have no trim code.
            let own = ext != "jef" && ext != "sew";
            let more = usize::from(own);
            assert_eq!(trims(ext, &d), trims(ext, &base) + more, "{ext}: a trim at a stitch");
            assert_eq!(not_written(ext, [&FunctionKind::Trim]).is_empty(), own);
        }
        // A jump that only the rounding makes empty is not in the file.
        let mut d = base.clone();
        let at = d.records[k].pos + Point::new(0.001, 0.0);
        d.records.insert(k + 1, StitchRecord::new(at, StitchKind::Jump));
        assert_eq!(count("dst", &d).1, count("dst", &base).1);
    }

    #[test]
    fn a_machine_file_with_a_far_stitch_is_refused() {
        use emb_model::{StitchKind, StitchRecord};
        let mut d = common::tests::sample();
        assert!(read_machine("dst", &dst::write_with(&d, "near", dst::TrimCode::default())).is_ok());
        // A jump of 2 km: 165,000 records of a DST file.
        let far = emb_geom::Point::new(2.0 * emb_model::project::MAX_COORD_MM, 0.0);
        let end = d.records.len() - 1;
        d.records.insert(
            end,
            StitchRecord {
                pos: far,
                kind: StitchKind::Jump,
            },
        );
        let file = dst::write_with(&d, "far", dst::TrimCode::default());
        let e = read_machine("dst", &file).unwrap_err();
        assert!(e.contains("1 km"), "{e}");
    }

    #[test]
    fn needle_plans_go_in_tbf_and_u01() {
        let d = common::tests::sample();
        let blocks = emb_model::needles::block_threads(&d);
        // Both threads pinned to needle 4: the second is a thread change.
        let pins: Vec<emb_model::NeedlePin> = d
            .threads
            .iter()
            .map(|t| emb_model::NeedlePin {
                thread: t.id,
                needle: 4,
            })
            .collect();
        let plan = emb_model::needles::assign(&blocks, 6, &Default::default(), &pins);
        assert_eq!(plan.blocks, [4, 4]);
        assert_eq!(plan.changes, [1]);
        for ext in ["tbf", "u01"] {
            let bytes = write_machine_with(ext, &d, "t", "", None, Some(&plan)).unwrap();
            assert_eq!(read_needles(ext, &bytes), [4, 4], "{ext}");
            let back = read_machine(ext, &bytes).unwrap();
            let stops = back
                .records
                .iter()
                .filter(|r| r.kind == emb_model::StitchKind::Stop)
                .count();
            assert_eq!(stops, 1, "{ext}: a stop at the thread change");
        }
        // DST has no needle codes: the plan changes nothing.
        let plain = write_machine("dst", &d, "t", "").unwrap();
        assert_eq!(
            write_machine_with("dst", &d, "t", "", None, Some(&plan)).unwrap(),
            plain
        );
    }

    #[test]
    fn machine_profiles_name_formats_of_this_crate() {
        for m in emb_model::MachineCatalog::builtin().machines {
            assert!(
                WRITE_EXTENSIONS.contains(&m.default_format.as_str()),
                "{}: the default format must be writable",
                m.id
            );
            for f in &m.formats {
                // VIP waits for a public reference (see the spec).
                assert!(READ_EXTENSIONS.contains(&f.as_str()) || f == "vip", "{}: {f}", m.id);
            }
        }
    }

    #[test]
    fn every_writer_reads_back() {
        let d = common::tests::sample();
        for ext in WRITE_EXTENSIONS {
            let bytes = write_machine(ext, &d, "t", "20000101000000").unwrap();
            let back = read_machine(ext, &bytes).unwrap();
            let n = |s: &StitchDesign| {
                s.records
                    .iter()
                    .filter(|r| r.kind == emb_model::StitchKind::Stitch)
                    .count()
            };
            assert_eq!(n(&back), n(&d), "{ext}");
        }
        assert!(write_machine("shv", &d, "t", "").is_none());
        assert!(why_not_written("shv", &d, None).is_some() && why_not_written("sew", &d, None).is_none());
        assert!(read_needles("dst", &[]).is_empty());
        assert!(write_machine("10o", &d, "t", "").is_none());
        assert!(read_machine("abc", &[]).is_err());
    }
}
