//! The faults that the review of P33, second part, found (ADR 0333, 0334): the
//! needle sequence with stops, the lock stitches with a longer shortest stitch,
//! and a borer that the machine does not have.

use emb_art::file_check::{Fault, Fixes, check, fix};
use emb_formats::{file_notes, read_machine, why_not_written, write_machine_with};
use emb_geom::{Path, Point};
use emb_model::hooping::{Hooping, HoopingLayout};
use emb_model::needles::plan_for;
use emb_model::{
    Design, FileSettings, HoopCatalog, HoopSelection, MachineCatalog, MachineProfile, ObjectKind, Rgb, RunningParams,
    StitchDesign, StitchKind,
};
use emb_stitch::{PlanOptions, StitchCache, build_plan};

const BAR: u8 = 4;

fn machine(format: &str, file: FileSettings) -> MachineProfile {
    MachineProfile {
        default_format: format.into(),
        file,
        ..MachineCatalog::builtin().get("tajima").unwrap().clone()
    }
}

fn with_borer() -> FileSettings {
    FileSettings {
        borer_needle: Some(BAR),
        ..Default::default()
    }
}

fn circle(x: f64, y: f64, r: f64) -> ObjectKind {
    ObjectKind::Running {
        path: Path::ellipse(Point::new(x, y), r, r),
        params: RunningParams::default(),
    }
}

/// A red circle, two holes of the borer, a blue circle.
fn design() -> Design {
    let mut d = Design::new("review");
    let red = d.add_thread("Red", Rgb(200, 0, 0));
    let blue = d.add_thread("Blue", Rgb(0, 0, 200));
    d.add_object(red, circle(0.0, 0.0, 8.0));
    let holes = [-15.0, 15.0].map(|x| d.add_object(red, circle(x, 0.0, 3.0)));
    d.add_object(blue, circle(0.0, 0.0, 22.0));
    assert_eq!(d.make_borer(&holes, 1.0).0.len(), 2);
    d
}

fn sew(d: &Design, m: &MachineProfile) -> StitchDesign {
    build_plan(d, &PlanOptions::for_machine(m), &mut StitchCache::default()).stitches
}

fn write(ext: &str, d: &Design, m: &MachineProfile) -> Vec<u8> {
    let s = sew(d, m);
    let n = plan_for(d, &s, m, None);
    write_machine_with(ext, &s, "t", "20260101000000", Some(m), n.as_ref()).unwrap()
}

fn points(s: &StitchDesign) -> Vec<Point> {
    let sewn = s.records.iter().filter(|r| r.kind == StitchKind::Stitch);
    sewn.map(|r| r.pos).collect()
}

/// The needle points of each code block of a file: a stop is a color change.
fn code_blocks(s: &StitchDesign) -> Vec<Vec<Point>> {
    let mut out = vec![Vec::new()];
    for r in &s.records {
        match r.kind {
            StitchKind::ColorChange | StitchKind::Stop => out.push(Vec::new()),
            StitchKind::Stitch => out.last_mut().unwrap().push(r.pos),
            _ => {}
        }
    }
    out
}

/// Is `p` on one of the two holes?
fn on_hole(p: Point) -> bool {
    [-15.0, 15.0]
        .iter()
        .any(|x| (p.distance(Point::new(*x, 0.0)) - 3.0).abs() < 0.3)
}

/// H1: the sequence that the user types has an entry for each code for a
/// color change in the file, and the cuts are in the blocks of the borer.
#[test]
fn the_needle_sequence_has_an_entry_for_each_code() {
    let first = FileSettings {
        start_stop: true,
        ..with_borer()
    };
    let m = machine("dst", first.clone());
    let d = design();
    let p = plan_for(&d, &sew(&d, &m), &m, None).unwrap();
    assert_eq!(p.sequence_text(), "1, 1 (stop), 4, 2");
    let both = FileSettings {
        end_stop: true,
        ..first
    };
    let mut stopped = design();
    let red = stopped.objects()[0].id;
    stopped.object_mut(red).unwrap().functions.stop = true;
    for (d, what) in [(&d, "plain"), (&stopped, "a stop of an object")] {
        for file in [FileSettings::default(), with_borer(), both.clone()] {
            for ext in ["dst", "tap", "exp"] {
                // DST only can have a borer.
                let m = machine(ext, file.clone());
                let s = sew(d, &m);
                let p = plan_for(d, &s, &m, None).unwrap();
                let bytes = write(ext, d, &m);
                let blocks = code_blocks(&read_machine(ext, &bytes).unwrap());
                let typed = p.sequence();
                assert_eq!(typed.len(), blocks.len(), "{ext}, {what}: {}", p.sequence_text());
                for (points, (_, needle, _)) in blocks.iter().zip(&typed) {
                    let cuts = !points.is_empty() && points.iter().all(|p| on_hole(*p));
                    assert_eq!(cuts, m.borer().is_some() && *needle == BAR, "{ext}, {what}");
                }
                if ext == "dst" {
                    let head = String::from_utf8_lossy(&bytes[..512]).to_string();
                    assert!(head.contains(&format!("CO:{:3}", typed.len() - 1)), "{head}");
                    let codes = bytes[512..].chunks(3).filter(|c| c.get(2) == Some(&0xC3)).count();
                    assert_eq!(codes, typed.len() - 1);
                }
                // The color files next to it have the same entries.
                let threads = emb_formats::colors::threads_of(&s, &[ext.to_string()]);
                assert_eq!(threads.len(), typed.len(), "{ext}");
                assert_eq!(emb_formats::colors::threads_of(&s, &["pes".into()]), s.threads);
            }
        }
    }
}

/// H2 and M1: a longer shortest stitch keeps the lock stitches (they are as long
/// as it), the crossings of narrow satin and all cuts.
#[test]
fn a_longer_shortest_stitch_keeps_locks_satin_and_cuts() {
    let set = |mm: Option<f64>| {
        let file = FileSettings {
            shortest_mm: mm,
            ..with_borer()
        };
        machine("dst", file)
    };
    let not_locked = |d: &Design, m: &MachineProfile| {
        let s = sew(d, m);
        let c = check(&s, &PlanOptions::for_machine(m));
        (c.found.iter())
            .filter(|f| matches!(f.fault, Fault::NoLockStart | Fault::NoLockEnd))
            .count()
    };
    for name in emb_cli::corpus::NAMES.iter().step_by(3) {
        let Some(d) = emb_cli::corpus::build(name).filter(|d| d.objects().len() < 60) else {
            continue;
        };
        let before = not_locked(&d, &set(None));
        for mm in [0.6, 1.0] {
            assert!(not_locked(&d, &set(Some(mm))) <= before, "{name} {mm}");
        }
    }
    // The lock at the start of a line: three points with the length of the setting.
    let mut line = Design::new("line");
    let red = line.add_thread("Red", Rgb(200, 0, 0));
    let path = Path::new().move_to(Point::ZERO).line_to(Point::new(20.0, 0.0));
    line.add_object(
        red,
        ObjectKind::Running {
            path,
            params: RunningParams::default(),
        },
    );
    let p = points(&sew(&line, &set(Some(1.0))));
    assert!(
        p[2].distance(p[0]) < 1e-6 && (p[1].distance(p[0]) - 1.0).abs() < 1e-6,
        "{p:?}"
    );
    // Narrow satin (0.5 mm): each crossing stays.
    let mut narrow = Design::new("narrow");
    let red = narrow.add_thread("Red", Rgb(200, 0, 0));
    let middle = Path::new().move_to(Point::ZERO).line_to(Point::new(30.0, 0.0));
    narrow.add_object(
        red,
        ObjectKind::Satin {
            geometry: emb_model::SatinGeometry::from_centerline(&middle, 0.5),
            params: Default::default(),
        },
    );
    let crossings = |m: &MachineProfile| {
        let p = points(&sew(&narrow, m));
        p.windows(2).filter(|w| (w[0].y - w[1].y).abs() > 0.3).count()
    };
    let before = crossings(&set(None));
    assert!(before > 60, "{before}");
    assert!(crossings(&set(Some(1.0))) >= before);
    // The fix of a file keeps them too, and the check names them.
    let m = set(Some(1.0));
    let opts = PlanOptions::for_machine(&m);
    let s = sew(&narrow, &m);
    let zigzag = |s: &StitchDesign| points(s).windows(2).filter(|w| (w[0].y - w[1].y).abs() > 0.3).count();
    assert!(check(&s, &opts).found.iter().any(|f| f.fault == Fault::Short));
    assert_eq!(zigzag(&fix(&s, &opts, Fixes::ALL).0), zigzag(&s));
    // The settings on a file with no design (M5) do the same.
    let old = sew(&narrow, &set(None));
    assert_eq!(zigzag(&m.file.on_file(&old, "dst")), zigzag(&old));
    // Fine cuts of the borer: all of them.
    let mut d = Design::new("cuts");
    let red = d.add_thread("Red", Rgb(200, 0, 0));
    let hole = d.add_object(red, circle(0.0, 0.0, 5.0));
    d.make_borer(&[hole], 0.5);
    let cuts = |m: &MachineProfile| points(&sew(&d, m));
    assert_eq!(cuts(&set(None)), cuts(&set(Some(1.0))));
    let all = sew(&d, &set(None));
    assert_eq!(points(&m.file.on_file(&all, "dst")), points(&all));
}

/// M5: the settings on the stitches of a file: the trims of cut lines stay, and
/// a short stitch on a line goes.
#[test]
fn the_settings_on_a_file_keep_cut_lines() {
    let file = FileSettings {
        no_trims: true,
        shortest_mm: Some(1.0),
        ..Default::default()
    };
    let rec = |x: f64, k| emb_model::StitchRecord::new(Point::new(x, 0.0), k);
    let block = |x: f64| {
        let mut b: Vec<_> = [0.0, 2.0, 2.5, 4.5].map(|d| rec(x + d, StitchKind::Stitch)).into();
        b.push(rec(x + 4.5, StitchKind::Trim));
        b
    };
    let mut records = block(0.0);
    records.push(rec(4.5, StitchKind::ColorChange));
    records.extend(block(20.0));
    let mut d = Design::new("t");
    d.add_thread("Red", Rgb(200, 0, 0));
    let mut knife = d.threads[0].clone();
    knife.borer = true;
    let s = StitchDesign {
        threads: vec![d.threads[0].clone(), knife],
        records,
    };
    let out = file.on_file(&s, "dst");
    let xs: Vec<f64> = points(&out).iter().map(|p| p.x).collect();
    assert_eq!(xs, [0.0, 2.0, 4.5, 20.0, 22.0, 22.5, 24.5]);
    let trims: Vec<f64> = (out.records.iter())
        .filter(|r| r.kind == StitchKind::Trim)
        .map(|r| r.pos.x)
        .collect();
    assert_eq!(trims, [24.5]);
}

/// H3 and H4: a machine with no borer that it can use gets no cut lines, no
/// offset and a note, in each format; the other stitches stay.
#[test]
fn a_machine_with_no_borer_does_not_sew_the_cuts() {
    let d = design();
    let mut none = d.clone();
    let holes: Vec<_> = none.objects()[1..3].iter().map(|o| o.id).collect();
    holes.into_iter().for_each(|id| {
        none.remove_object(id);
    });
    let borer = |needle| FileSettings {
        borer_needle: Some(needle),
        borer_offset_mm: 12.0,
        ..Default::default()
    };
    let one = |format: &str| MachineProfile {
        needles: Some(1),
        ..machine(format, borer(1))
    };
    let by_hand = FileSettings {
        color_stop: true,
        ..borer(4)
    };
    for ext in emb_formats::WRITE_EXTENSIONS {
        let mut machines = vec![
            ("no setting", machine(ext, FileSettings::default())),
            ("one needle", one(ext)),
            ("over the count", machine(ext, borer(200))),
        ];
        if ["tbf", "u01"].contains(&ext) {
            machines.push(("stop at a color change", machine(ext, by_hand.clone())));
        }
        for (what, m) in machines {
            assert_eq!(m.borer_in(ext), None, "{ext}, {what}");
            let back = read_machine(ext, &write(ext, &d, &m)).unwrap();
            let same = read_machine(ext, &write(ext, &none, &m)).unwrap();
            assert_eq!(points(&back), points(&same), "{ext}, {what}");
            assert_eq!(
                file_notes(ext, &d, Some(&m)).len(),
                file_notes(ext, &none, Some(&m)).len() + 1
            );
            let p = build_plan(&d, &PlanOptions::for_machine(&m), &mut StitchCache::default());
            assert_eq!(
                p.warnings.len(),
                2,
                "{ext}, {what}: the cuts are in the list of the skipped objects"
            );
        }
        // Stitches with the cuts of another machine: the writer leaves them out.
        let s = sew(&d, &machine("dst", borer(4)));
        let holes = |s: &StitchDesign| points(s).iter().filter(|p| on_hole(**p)).count();
        assert!(holes(&s) > 0);
        let m = machine(ext, FileSettings::default());
        for m in [None, Some(&m)] {
            let n = plan_for(&d, &s, &machine("dst", borer(4)), None);
            let bytes = write_machine_with(ext, &s, "t", "20260101000000", m, n.as_ref()).unwrap();
            assert_eq!(holes(&read_machine(ext, &bytes).unwrap()), 0, "{ext}");
        }
    }
    let ok = machine("tbf", borer(4));
    assert_eq!(
        (ok.borer_in("tbf"), ok.borer_in("dst"), ok.borer_in("pes")),
        (Some(4), Some(4), None)
    );
}

/// M2: a setting acts only in the formats that it is for.
#[test]
fn a_stop_at_a_color_change_is_only_for_its_formats() {
    let d = design();
    let hand = FileSettings {
        color_stop: true,
        ..with_borer()
    };
    let dst = machine("dst", hand.clone());
    let p = plan_for(&d, &sew(&d, &dst), &dst, None).unwrap();
    assert_eq!(p.sequence_text(), "1, 4, 2");
    assert_eq!(write("dst", &d, &dst), write("dst", &d, &machine("dst", with_borer())));
    let tbf = machine("tbf", hand);
    assert!(plan_for(&d, &sew(&d, &tbf), &tbf, None).is_none() && tbf.borer().is_none());
}

/// M4: a VP3 file has no jumps with the thread in the fabric: "No trims" does
/// nothing there, also in a file from a machine of another format.
#[test]
fn a_vp3_file_keeps_its_trims() {
    let mut d = Design::new("far");
    let red = d.add_thread("Red", Rgb(200, 0, 0));
    for x in [-30.0, 0.0, 30.0] {
        d.add_object(red, circle(x, 0.0, 5.0));
    }
    let no_trims = FileSettings {
        no_trims: true,
        ..Default::default()
    };
    let longest = |b: &[u8]| {
        let s = read_machine("vp3", b).unwrap();
        let r = &s.records;
        (r.windows(2).filter(|w| w.iter().all(|r| r.kind == StitchKind::Stitch)))
            .map(|w| w[0].pos.distance(w[1].pos))
            .fold(0.0, f64::max)
    };
    let standard = write("vp3", &d, &machine("vp3", FileSettings::default()));
    assert!(write("vp3", &d, &machine("vp3", no_trims.clone())) == standard);
    let other = write("vp3", &d, &machine("dst", no_trims));
    assert!(longest(&other) <= longest(&standard) + 1e-6, "{}", longest(&other));
}

/// L1: the SEW file of a design with 12 colors has no stop at the start, so it
/// can be written.
#[test]
fn a_sew_file_with_twelve_colors_and_a_stop_at_the_start() {
    let mut d = Design::new("twelve");
    for k in 0..12u8 {
        let t = d.add_thread(format!("T{k}"), Rgb(20 * k, 0, 0));
        d.add_object(t, circle(8.0 * f64::from(k), 0.0, 3.0));
    }
    let start = FileSettings {
        start_stop: true,
        ..Default::default()
    };
    let m = machine("dst", start);
    let s = sew(&d, &m);
    assert_eq!(why_not_written("sew", &s, Some(&m)), None);
    assert!(write_machine_with("sew", &s, "t", "20260101000000", Some(&m), None).is_some());
    let t = d.add_thread("More", Rgb(1, 2, 3));
    d.add_object(t, circle(100.0, 0.0, 3.0));
    assert!(why_not_written("sew", &sew(&d, &m), Some(&m)).is_some());
}

/// Each setting alone.
fn each_setting() -> Vec<(&'static str, FileSettings)> {
    let f = with_borer;
    let mut out = Vec::new();
    macro_rules! set {
        ($($name:ident: $value:expr),* $(,)?) => {
            $({ let mut s = f(); s.$name = $value; out.push((stringify!($name), s)); })*
        };
    }
    set!(start_stop: true, start_jumps: 2, start_stitches: 2, end_trim: true, end_jumps: 3, end_stop: true,
         end_mark: true, no_trims: true, no_speeds: true, shortest_mm: Some(1.0), borer_offset_mm: 5.0);
    out
}

/// The repeats, and a design in two hoopings that a split line cuts, with
/// each setting: the sequence fits the codes, only the borer cuts the holes.
#[test]
fn repeats_and_hoopings_with_each_setting() {
    let mut rows = design();
    rows.repeat = Some(emb_model::RepeatSpec {
        columns: 2,
        rows: 2,
        step_x: Point::new(45.0, 0.0),
        step_y: Point::new(0.0, 50.0),
        show: false,
    });
    assert_eq!(rows.make_repeats().len(), 12);
    let hoops = HoopCatalog::builtin();
    let hoop = hoops.get("medium_130x180").unwrap();
    let mut two = design();
    let at = |x| Hooping {
        center: Point::new(x, 0.0),
        turned: false,
        position: None,
    };
    two.hooping = Some(HoopingLayout {
        hoop: hoop.id.clone(),
        hoopings: vec![at(-75.0), at(75.0)],
        splits: vec![vec![Point::new(0.0, -50.0), Point::new(0.0, 50.0)]],
        overlap_mm: 0.5,
        join_mm: 0.0,
        margin_mm: 0.0,
        marks: true,
    });
    let halves = two.hoopings(hoop);
    assert_eq!(halves.len(), 2);
    let mut designs = vec![("repeats", rows, 8)];
    designs.extend(halves.into_iter().map(|h| ("hooping", h.design, 1)));
    for (what, d, holes) in &designs {
        for (name, file) in each_setting() {
            let m = machine("dst", file);
            let s = sew(d, &m);
            let p = plan_for(d, &s, &m, None).unwrap();
            let blocks = code_blocks(&read_machine("dst", &write("dst", d, &m)).unwrap());
            assert_eq!(
                p.sequence().len(),
                blocks.len(),
                "{what}, {name}: {}",
                p.sequence_text()
            );
            let sizes = blocks.iter().zip(p.sequence()).filter(|(_, e)| e.1 == BAR);
            let cuts: usize = sizes.map(|(b, _)| b.len()).sum();
            assert!(cuts >= holes * 15, "{what}, {name}: {cuts} cuts");
            // The cuts are the same with each setting.
            let plain = sew(d, &machine("dst", with_borer()));
            let of = |s: &StitchDesign| -> Vec<Point> {
                let (mut k, mut out) = (0, Vec::new());
                for r in &s.records {
                    k += usize::from(r.kind == StitchKind::ColorChange);
                    if r.kind == StitchKind::Stitch && s.threads[k].borer {
                        out.push(r.pos);
                    }
                }
                out
            };
            assert_eq!(of(&s), of(&plain), "{what}, {name}");
        }
    }
}

/// Optimize Color Changes with a cut between two red shapes that overlap it:
/// the red border does not go under the cut.
#[test]
fn optimized_color_changes_keep_a_cut_between_overlapping_objects() {
    let mut d = Design::new("order");
    let red = d.add_thread("Red", Rgb(200, 0, 0));
    let blue = d.add_thread("Blue", Rgb(0, 0, 200));
    d.add_object(red, circle(0.0, 0.0, 3.2));
    let hole = d.add_object(red, circle(0.0, 0.0, 3.0));
    d.add_object(red, circle(0.5, 0.0, 3.0));
    d.add_object(blue, circle(40.0, 0.0, 5.0));
    d.add_object(red, circle(80.0, 0.0, 5.0));
    let border = d.objects()[2].id;
    d.make_borer(&[hole], 1.0);
    let borer = |d: &Design| d.objects().iter().position(|o| d.is_borer(o.thread)).unwrap();
    let place = |d: &Design, id| d.objects().iter().position(|o| o.id == id).unwrap();
    for op in [Design::optimize_color_changes, Design::group_by_color] {
        let mut e = d.clone();
        op(&mut e);
        assert_eq!((place(&e, d.objects()[0].id), borer(&e)), (0, 1));
        assert!(place(&e, border) > 1);
    }
}

/// The offset moves the frame: a cut near the front edge can leave the field.
#[test]
fn the_offset_of_the_knife_and_the_field_of_the_hoop() {
    let hoops = HoopCatalog::builtin();
    let hoop = hoops.get("medium_130x180").unwrap();
    let file = |mm| FileSettings {
        borer_offset_mm: mm,
        ..with_borer()
    };
    let at = |y: f64| {
        let mut d = Design::new("edge");
        d.hoop.selection = HoopSelection::Preset { id: hoop.id.clone() };
        let red = d.add_thread("Red", Rgb(200, 0, 0));
        d.add_object(red, circle(0.0, y, 8.0));
        let hole = d.add_object(red, circle(0.0, y, 3.0));
        d.make_borer(&[hole], 1.0);
        d
    };
    let edge = hoop.height_mm / 2.0 - 10.0;
    let out = |y: f64, m: &MachineProfile| m.knife_out(&sew(&at(y), m), hoop).is_some();
    let m = machine("dst", file(12.0));
    assert!(out(-edge, &m) && !out(edge, &m) && !out(0.0, &m));
    assert!(!out(-edge, &machine("dst", file(0.0))));
    // A U01 file has no offset: no warning.
    let u01 = MachineProfile {
        formats: vec!["u01".into()],
        ..machine("u01", file(12.0))
    };
    assert!(u01.borer().is_some() && !out(-edge, &u01));
    // The same as in the file.
    let d = at(-edge);
    let back = read_machine("dst", &write("dst", &d, &m)).unwrap();
    assert!(points(&back).iter().any(|p| !hoop.contains(*p, 0.0)));
}
