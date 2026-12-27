//! The file settings of a machine (P33 Milestone 1, ADR 0333) in the stitch
//! plan and in the machine files.

use emb_formats::{WRITE_EXTENSIONS, read_machine, write_machine_with};
use emb_model::{Design, FilePart, FileSettings, MachineCatalog, MachineProfile, StitchDesign, StitchKind, needles};
use emb_stitch::{PlanOptions, StitchCache, StitchPlan, build_plan};

fn machine(format: &str, file: FileSettings) -> MachineProfile {
    MachineProfile {
        default_format: format.into(),
        file,
        ..MachineCatalog::builtin().get("tajima").unwrap().clone()
    }
}

fn plan(d: &Design, m: &MachineProfile) -> StitchPlan {
    build_plan(d, &PlanOptions::for_machine(m), &mut StitchCache::default())
}

fn write(ext: &str, d: &Design, m: &MachineProfile) -> Vec<u8> {
    let p = plan(d, m);
    let n = needles::plan_for(d, &p.stitches, m, None);
    write_machine_with(ext, &p.stitches, "t", "20260101000000", Some(m), n.as_ref()).unwrap()
}

fn count(s: &StitchDesign, kind: StitchKind) -> usize {
    s.records.iter().filter(|r| r.kind == kind).count()
}

fn all() -> FileSettings {
    FileSettings {
        start_stop: true,
        start_jumps: 2,
        start_stitches: 2,
        end_trim: true,
        end_jumps: 3,
        end_stop: true,
        end_mark: true,
        no_trims: true,
        no_speeds: true,
        color_stop: true,
        ..Default::default()
    }
}

fn designs() -> impl Iterator<Item = (&'static str, Design)> {
    (emb_cli::corpus::NAMES.iter().step_by(4))
        .filter_map(|n| Some((*n, emb_cli::corpus::build(n)?)))
        .filter(|(_, d)| d.objects().len() < 60)
}

/// The settings change what they say and nothing else: the same stitches are
/// at the same places, and the numbers of the objects still fit.
#[test]
fn the_plan_has_the_start_the_end_and_no_trims() {
    let (old, new) = (machine("dst", FileSettings::default()), machine("dst", all()));
    let cuts = |d: &Design| {
        (d.objects().iter()).any(|o| matches!(&o.kind, emb_model::ObjectKind::Running { params, .. } if params.cut))
    };
    for (name, d) in designs() {
        let (a, b) = (plan(&d, &old), plan(&d, &new));
        if a.stitches.stitch_count() == 0 {
            assert_eq!(a.stitches, b.stitches, "{name}");
            continue;
        }
        let points = |s: &StitchDesign| -> Vec<_> {
            (s.records.iter())
                .filter(|r| r.kind == StitchKind::Stitch)
                .map(|r| r.pos)
                .collect()
        };
        let (p, q) = (points(&a.stitches), points(&b.stitches));
        assert_eq!(q[..2], [p[0], p[0]], "{name}: two more at the start");
        assert_eq!(p, q[2..], "{name}");
        if !cuts(&d) {
            assert_eq!(b.stitches.trim_count(), 1, "{name}: only the trim at the end");
        }
        assert_eq!(count(&b.stitches, StitchKind::Slow), 0, "{name}");
        assert_eq!(b.stitches.color_count(), a.stitches.color_count(), "{name}");
        let stops = |s| count(s, StitchKind::Stop);
        assert_eq!(stops(&b.stitches), stops(&a.stitches) + 2, "{name}");
        // The spans, the stops and the functions name the same records.
        assert_eq!(a.spans.len(), b.spans.len(), "{name}");
        for (s, t) in a.spans.iter().zip(&b.spans) {
            assert_eq!(
                (s.object, a.stitches.records.get(s.records.start).map(|r| r.pos)),
                (t.object, b.stitches.records.get(t.records.start).map(|r| r.pos)),
                "{name}"
            );
        }
        assert_eq!(a.stop_notes(&d), b.stop_notes(&d), "{name}");
        for s in &b.stops {
            let k = b.stitches.records[s.record].kind;
            assert!(matches!(k, StitchKind::Stop | StitchKind::ColorChange), "{name}: {k:?}");
        }
        // The same as the settings on a file that has no design.
        if !cuts(&d) {
            let same = new.file.on_file(&a.stitches, "dst") == b.stitches;
            assert!(same, "{name}: other stitches with the settings on the file");
        }
    }
}

/// Each format reads back with the stitches of the plan: a format that
/// cannot hold a setting leaves it out, and the program says so.
#[test]
fn each_format_reads_back_with_the_settings() {
    for (name, d) in designs() {
        for ext in WRITE_EXTENSIONS {
            let standard = read_machine(ext, &write(ext, &d, &machine("dst", FileSettings::default()))).unwrap();
            let m = machine("dst", all());
            let back = read_machine(ext, &write(ext, &d, &m)).unwrap();
            let sewn = count(&standard, StitchKind::Stitch);
            let more = if sewn > 0 { 2 } else { 0 };
            assert_eq!(count(&back, StitchKind::Stitch), sewn + more, "{name}.{ext}");
            // Without the stops at the edges, a home machine has no more
            // color blocks than before.
            let blocks = |s: &StitchDesign| count(s, StitchKind::ColorChange) + count(s, StitchKind::Stop);
            let edges = if FilePart::Stops.in_format(ext) && sewn > 0 {
                2
            } else {
                0
            };
            assert_eq!(blocks(&back), blocks(&standard) + edges, "{name}.{ext}");
            let notes = emb_formats::file_notes(ext, &d, Some(&m)).len();
            let says = [FilePart::Stops, FilePart::Jumps, FilePart::NoTrims];
            let missing = says.iter().filter(|p| !p.in_format(ext)).count();
            assert_eq!(notes, emb_formats::design_notes(ext, &d).len() + missing, "{ext}");
        }
    }
}

#[test]
fn the_codes_of_the_writers() {
    let d = emb_cli::corpus::build("satin-lean-bands")
        .into_iter()
        .chain(designs().map(|(_, d)| d))
        .find(|d| plan(d, &machine("dst", FileSettings::default())).stitches.color_count() > 2)
        .unwrap();
    let set = |f: FileSettings| machine("dst", f);
    let old = write("dst", &d, &set(FileSettings::default()));
    let mark = write(
        "dst",
        &d,
        &set(FileSettings {
            end_mark: true,
            ..Default::default()
        }),
    );
    assert_eq!(mark[..old.len()], old[..]);
    assert_eq!(mark[old.len()..], [0x1a]);
    assert_eq!(read_machine("dst", &mark).unwrap(), read_machine("dst", &old).unwrap());
    // The needle codes become stops, and the first needle stays.
    let hand = set(FileSettings {
        color_stop: true,
        ..Default::default()
    });
    assert_eq!(write("dst", &d, &hand), old, "DST has one code for both");
    for ext in ["tbf", "u01"] {
        let bytes = write(ext, &d, &hand);
        let back = read_machine(ext, &bytes).unwrap();
        let before = read_machine(ext, &write(ext, &d, &set(FileSettings::default()))).unwrap();
        assert_eq!(count(&back, StitchKind::ColorChange), 0, "{ext}");
        assert_eq!(
            count(&back, StitchKind::Stop),
            count(&before, StitchKind::Stop) + count(&before, StitchKind::ColorChange),
            "{ext}"
        );
        assert_eq!(emb_formats::read_needles(ext, &bytes), [1], "{ext}");
    }
}
