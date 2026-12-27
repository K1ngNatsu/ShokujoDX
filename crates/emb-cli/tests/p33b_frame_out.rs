//! The frame-out and the new parts of an appliqué (P29, ADR 0303 and 0304)
//! together with the settings of the machine files, the borer, and the HUS and
//! SEW files (P33, ADR 0333 to 0335).

use emb_formats::{WRITE_EXTENSIONS, design_notes, read_machine, write_machine_with};
use emb_geom::{BBox, Path, Point};
use emb_model::applique::{Cover, CutLine};
use emb_model::needles::plan_for;
use emb_model::{
    AppliqueParams, AppliquePiece, Design, FileSettings, HoopCatalog, HoopSelection, MachineCatalog, MachineProfile,
    ObjectKind, Rgb, RunningParams, StitchDesign, StitchKind, ThreadId,
};
use emb_stitch::{PlanOptions, StitchCache, build_plan};

const BAR: u8 = 4;
const OFFSET: f64 = 12.0;

fn machine(format: &str, file: FileSettings) -> MachineProfile {
    MachineProfile {
        default_format: format.into(),
        file,
        ..MachineCatalog::builtin().get("tajima").unwrap().clone()
    }
}

fn run(x: f64, r: f64) -> ObjectKind {
    ObjectKind::Running {
        path: Path::ellipse(Point::new(x, -30.0), r, r),
        params: RunningParams::default(),
    }
}

fn applique(d: &mut Design, t: ThreadId, x: f64, params: AppliqueParams) {
    let b = BBox::new(Point::new(x, -10.0), Point::new(x + 25.0, 15.0));
    let pieces = vec![AppliquePiece::new(Path::rect(b), Vec::new())];
    d.add_object(t, ObjectKind::Applique { pieces, params });
}

/// A red line, two cuts of the borer, and two appliqués in blue and red: the
/// first one starts with a stop (it has no placement line), so its first
/// frame-out is right after the borer; the second one has a cutting line.
fn design(cuts: bool) -> Design {
    let mut d = Design::new("out");
    d.hoop.selection = HoopSelection::Preset {
        id: "medium_130x180".into(),
    };
    let red = d.add_thread("Red", Rgb(200, 0, 0));
    let blue = d.add_thread("Blue", Rgb(0, 0, 200));
    d.add_object(red, run(0.0, 8.0));
    if cuts {
        let holes = [-20.0, 20.0].map(|x| d.add_object(red, run(x, 3.0)));
        d.make_borer(&holes, 1.0);
    }
    let out = AppliqueParams {
        frame_out: true,
        ..Default::default()
    };
    let first = AppliqueParams {
        placement: false,
        ..out.clone()
    };
    applique(&mut d, blue, -35.0, first);
    let second = AppliqueParams {
        cut_line: Some(CutLine::default()),
        ..out
    };
    applique(&mut d, red, 5.0, second);
    d
}

fn sew(d: &Design, m: &MachineProfile) -> StitchDesign {
    build_plan(d, &PlanOptions::for_machine(m), &mut StitchCache::default()).stitches
}

fn write(ext: &str, d: &Design, m: &MachineProfile) -> (StitchDesign, Vec<u8>) {
    let s = sew(d, m);
    let n = plan_for(d, &s, m, None);
    let bytes = write_machine_with(ext, &s, "t", "20260101000000", Some(m), n.as_ref()).unwrap();
    (s, bytes)
}

fn points(s: &StitchDesign) -> Vec<Point> {
    let sewn = s.records.iter().filter(|r| r.kind == StitchKind::Stitch);
    sewn.map(|r| r.pos).collect()
}

fn settings() -> Vec<(&'static str, FileSettings)> {
    let mut out = vec![("standard", FileSettings::default())];
    macro_rules! set {
        ($($name:ident: $value:expr),* $(,)?) => {
            $({ let s = FileSettings { $name: $value, ..Default::default() }; out.push((stringify!($name), s)); })*
        };
    }
    set!(start_stop: true, start_jumps: 3, start_stitches: 2, end_trim: true, end_jumps: 3, end_stop: true,
         end_mark: true, no_trims: true, no_speeds: true, color_stop: true, shortest_mm: Some(1.0));
    let all = FileSettings {
        start_stop: true,
        start_jumps: 3,
        end_jumps: 3,
        end_stop: true,
        end_mark: true,
        no_trims: true,
        shortest_mm: Some(1.0),
        ..Default::default()
    };
    out.push(("all", all));
    out
}

/// The frame goes out before each stop of an appliqué with each setting and with
/// a borer: the thread is cut before, the place is the one of the hoop with no
/// offset of the knife, and each needle point after it is at its place.
#[test]
fn the_frame_goes_out_and_comes_back_with_each_setting() {
    let to = (HoopCatalog::builtin().get("medium_130x180").unwrap()).frame_out_place(None);
    for borer in [false, true] {
        let d = design(borer);
        for (name, mut file) in settings() {
            for ext in ["dst", "exp", "tap", "tbf", "u01", "xxx", "jef"] {
                if borer {
                    (file.borer_needle, file.borer_offset_mm) = (Some(BAR), OFFSET);
                }
                let m = machine(ext, file.clone());
                let what = format!("{name}.{ext}, borer {borer}");
                let (s, bytes) = write(ext, &d, &m);
                let r = &s.records;
                let outs: Vec<usize> = (0..r.len()).filter(|&i| r[i].kind == StitchKind::FrameOut).collect();
                assert_eq!(outs.len(), 4, "{what}");
                for &i in &outs {
                    let before = r[..i]
                        .iter()
                        .rev()
                        .find(|r| matches!(r.kind, StitchKind::Trim | StitchKind::Stitch | StitchKind::ColorChange));
                    let block = r[..i].iter().filter(|r| r.kind == StitchKind::ColorChange).count();
                    // The borer has no thread to cut.
                    let cut = before.unwrap().kind == StitchKind::Trim || s.threads[block].borer;
                    assert!(cut, "{what}: the thread is not cut before the frame goes out");
                    assert!(matches!(r[i + 1].kind, StitchKind::Stop | StitchKind::ColorChange));
                }
                // The file: each needle point and each place of the frame.
                let back = read_machine(ext, &bytes).unwrap();
                let mut block = 0;
                let moved = m.file_for_writer(ext).borer_offset_mm;
                let mut want = Vec::new();
                for r in r {
                    block += usize::from(r.kind == StitchKind::ColorChange);
                    if r.kind == StitchKind::Stitch {
                        let y = if s.threads[block].borer { -moved } else { 0.0 };
                        want.push(r.pos + Point::new(0.0, y));
                    }
                }
                let got = points(&back);
                assert_eq!(got.len(), want.len(), "{what}");
                let by = want[0] - got[0];
                for (a, b) in got.iter().zip(&want) {
                    assert!((*a + by).distance(*b) < 0.11, "{what}: {a:?} {b:?}");
                }
                let halts = |k| matches!(k, StitchKind::Stop | StitchKind::ColorChange);
                let b = &back.records;
                let at = (1..b.len()).filter(|&i| halts(b[i].kind)).filter(|&i| {
                    let moves = |r: &&emb_model::StitchRecord| matches!(r.kind, StitchKind::Jump | StitchKind::Stitch);
                    let last = b[..i].iter().rev().find(moves);
                    last.is_some_and(|r| (r.pos + by).distance(to) < 0.11)
                });
                assert_eq!(at.count(), 4, "{what}: the place of the frame before the stop");
                // The sequence that the user types has each stop.
                if ["dst", "exp", "tap"].contains(&ext) {
                    let p = plan_for(&d, &s, &m, None).unwrap();
                    let codes = b.iter().filter(|r| halts(r.kind)).count();
                    assert_eq!(p.sequence().len(), codes + 1, "{what}: {}", p.sequence_text());
                }
            }
        }
    }
}

/// The needle sequence of an appliqué: each stop repeats its needle, and a stop
/// that is a color change is one entry.
#[test]
fn the_sequence_has_the_stops_of_an_applique() {
    let file = FileSettings {
        borer_needle: Some(BAR),
        ..Default::default()
    };
    let (d, m) = (design(true), machine("dst", file));
    let p = plan_for(&d, &sew(&d, &m), &m, None).unwrap();
    // Red line, borer, blue with the stop to cut, red with the stops after the
    // placement line and after the cutting line.
    assert_eq!(p.sequence_text(), "1, 4, 2, 2 (stop), 1, 1 (stop), 1 (stop)");
}

/// A borer that the machine does not have: the frame still goes out before the
/// color change after its block.
#[test]
fn the_frame_goes_out_after_a_cut_that_the_file_does_not_have() {
    let d = design(true);
    let file = FileSettings {
        borer_needle: Some(BAR),
        ..Default::default()
    };
    let s = sew(&d, &machine("dst", file));
    for codes in [true, false] {
        let (w, _) = emb_model::file_settings::without_borer(&s, codes).unwrap();
        let outs = w.records.iter().filter(|r| r.kind == StitchKind::FrameOut).count();
        assert_eq!(outs, 4, "{codes}");
    }
}

/// The covers and the cutting line with a longer shortest stitch: each prong and
/// each crossing stays, and all lines go on where they went.
#[test]
fn covers_and_the_cutting_line_with_a_longer_shortest_stitch() {
    for cover in Cover::ALL {
        let mut d = Design::new("cover");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let mut params = AppliqueParams {
            cut_line: Some(CutLine::default()),
            ..Default::default()
        };
        params.set_cover_kind(cover);
        params.cover_prong_mm = 1.2;
        applique(&mut d, t, 0.0, params);
        let set = |mm| {
            let file = FileSettings {
                shortest_mm: mm,
                ..Default::default()
            };
            let m = machine("dst", file);
            let s = sew(&d, &m);
            let c = emb_art::file_check::check(&s, &PlanOptions::for_machine(&m));
            use emb_art::file_check::Fault;
            (s, c.count(Fault::NoLockStart) + c.count(Fault::NoLockEnd))
        };
        let (old, not_locked) = set(None);
        let old_points = points(&old);
        for mm in [0.6, 1.0, 2.0] {
            let (new, n) = set(Some(mm));
            assert!(n <= not_locked, "{cover:?} {mm}: {n} parts with no lock stitches");
            let count = |s: &StitchDesign, k| s.records.iter().filter(|r| r.kind == k).count();
            assert_eq!(
                count(&new, StitchKind::Stop),
                count(&old, StitchKind::Stop),
                "{cover:?}"
            );
            // Turns of more than a right angle: the prongs and the crossings.
            let turns = |p: &[Point]| {
                p.windows(3)
                    .filter(|w| w[0].distance(w[1]) > 0.55 && w[1].distance(w[2]) > 0.55)
                    .filter(|w| (w[1] - w[0]).dot(w[2] - w[1]) < 0.0)
                    .count()
            };
            let new_points = points(&new);
            assert!(turns(&new_points) >= turns(&old_points), "{cover:?} {mm}");
            for p in &old_points {
                let near = new_points.iter().map(|q| q.distance(*p)).fold(f64::MAX, f64::min);
                assert!(near <= mm + 0.05, "{cover:?} {mm}: {near} mm from {p:?}");
            }
        }
    }
}

/// HUS and SEW: no move, and a note, as no public text says where such a machine
/// puts a design with a place on one side only. All needle points and stops stay.
#[test]
fn hus_and_sew_have_a_note_in_place_of_the_move() {
    let d = design(false);
    let mut plain = d.clone();
    for id in plain.objects().iter().map(|o| o.id).collect::<Vec<_>>() {
        if let ObjectKind::Applique { params, .. } = &mut plain.object_mut(id).unwrap().kind {
            params.frame_out = false;
        }
    }
    let to = Point::new(0.0, -85.0);
    for ext in WRITE_EXTENSIONS {
        let says = design_notes(ext, &d).len() > design_notes(ext, &plain).len();
        assert_eq!(says, ["pes", "pec", "vp3", "hus", "sew"].contains(&ext), "{ext}");
        let (s, bytes) = write(ext, &d, &machine(ext, FileSettings::default()));
        let back = read_machine(ext, &bytes).unwrap();
        let by = points(&s)[0] - points(&back)[0];
        let goes = back.records.iter().any(|r| (r.pos + by).distance(to) < 0.11);
        assert_eq!(goes, !says, "{ext}");
    }
    for ext in ["hus", "sew"] {
        let (s, bytes) = write(ext, &d, &machine(ext, FileSettings::default()));
        let back = read_machine(ext, &bytes).unwrap();
        assert_eq!(points(&back).len(), points(&s).len(), "{ext}");
        let halts = |s: &StitchDesign| {
            let halt = |k| matches!(k, StitchKind::Stop | StitchKind::ColorChange);
            s.records.iter().filter(|r| halt(r.kind)).count()
        };
        assert_eq!(halts(&back), halts(&s), "{ext}");
        // The same places as with no frame-out.
        let (_, old) = write(ext, &plain, &machine(ext, FileSettings::default()));
        let old = read_machine(ext, &old).unwrap();
        let extents = |s: &StitchDesign| s.extents().unwrap();
        assert!((extents(&old).min).distance(extents(&back).min) < 0.6, "{ext}");
    }
}
