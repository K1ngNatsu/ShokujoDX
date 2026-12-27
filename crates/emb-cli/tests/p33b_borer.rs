//! The borer (P33 Milestone 2, ADR 0334) in the plan, the needles and the
//! machine files.

use emb_formats::{file_notes, read_machine, read_needles, write_machine_with};
use emb_geom::{Path, Point};
use emb_model::needles::{NeedleSetup, plan_for};
use emb_model::{
    Design, FileSettings, MachineCatalog, MachineProfile, ObjectKind, Rgb, RunningParams, StitchDesign, StitchKind,
    ThreadLook, project,
};
use emb_stitch::{PlanOptions, StitchCache, build_plan};

fn machine(format: &str, needle: Option<u8>, offset: f64) -> MachineProfile {
    MachineProfile {
        default_format: format.into(),
        file: FileSettings {
            borer_needle: needle,
            borer_offset_mm: offset,
            ..Default::default()
        },
        ..MachineCatalog::builtin().get("tajima").unwrap().clone()
    }
}

fn circle(x: f64, r: f64) -> ObjectKind {
    ObjectKind::Running {
        path: Path::ellipse(Point::new(x, 0.0), r, r),
        params: RunningParams::default(),
    }
}

/// A red circle, two holes of the borer 30 mm apart, a red circle.
fn design() -> Design {
    let mut d = Design::new("borer");
    let red = d.add_thread("Red", Rgb(200, 0, 0));
    d.add_object(red, circle(0.0, 6.0));
    let holes = [circle(0.0, 3.0), circle(30.0, 3.0)].map(|k| d.add_object(red, k));
    d.add_object(red, circle(30.0, 6.0));
    let (made, lost) = d.make_borer(&holes, 1.0);
    assert_eq!((made.len(), lost), (2, 0));
    d
}

fn sew(d: &Design, m: &MachineProfile) -> StitchDesign {
    build_plan(d, &PlanOptions::for_machine(m), &mut StitchCache::default()).stitches
}

fn file(ext: &str, d: &Design, m: &MachineProfile) -> Vec<u8> {
    let s = sew(d, m);
    let n = plan_for(d, &s, m, None);
    write_machine_with(ext, &s, "t", "20260101000000", Some(m), n.as_ref()).unwrap()
}

/// The records of each color block.
fn blocks(s: &StitchDesign) -> Vec<Vec<(StitchKind, Point)>> {
    let mut out = vec![Vec::new()];
    for r in &s.records {
        if r.kind == StitchKind::ColorChange {
            out.push(Vec::new());
        } else {
            out.last_mut().unwrap().push((r.kind, r.pos));
        }
    }
    out
}

#[test]
fn the_borer_is_one_block_with_no_trims_and_no_locks() {
    let d = design();
    let s = sew(&d, &machine("dst", Some(4), 0.0));
    let b = blocks(&s);
    assert_eq!(b.len(), 3);
    let has = |b: &[(StitchKind, Point)], k| b.iter().any(|r| r.0 == k);
    // The thread before the borer is cut; the borer has nothing to cut.
    assert!(has(&b[0], StitchKind::Trim) && !has(&b[1], StitchKind::Trim));
    // Each needle point of the borer is a cut of its own (a closed circle
    // comes back to its first point).
    let cuts: Vec<Point> = b[1].iter().filter(|r| r.0 == StitchKind::Stitch).map(|r| r.1).collect();
    let mut holes = cuts.clone();
    holes.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    holes.dedup_by(|a, b| a.distance(*b) < 1e-6);
    assert!(cuts.len() - holes.len() <= 2, "{} {}", cuts.len(), holes.len());
    // It uses no thread.
    let u = emb_model::thread_use::thread_use(&s, 0.4);
    assert_eq!((u.colors[1].top_mm, u.colors[1].bobbin_mm), (0.0, 0.0));
    assert!(u.colors[0].top_mm > 0.0);
    // The check of the file finds no fault, and the fix puts no lock there.
    let opts = PlanOptions::for_machine(&machine("dst", Some(4), 0.0));
    let c = emb_art::file_check::check(&s, &opts);
    assert_eq!(c.found, [], "no fault");
    let (fixed, _) = emb_art::file_check::fix(&s, &opts, emb_art::file_check::Fixes::ALL);
    assert_eq!(fixed.records, s.records);
    // Also not at the end, with only the last trim.
    let mut last = d.clone();
    last.remove_object(last.objects()[3].id);
    let mut m = machine("dst", Some(4), 0.0);
    (m.file.no_trims, m.file.end_trim) = (true, true);
    assert!(sew(&last, &m).records.iter().all(|r| r.kind != StitchKind::Trim));
    // The machine of a PES file knows no borer: a trim lifts the needle.
    let pes = blocks(&sew(&d, &machine("pes", None, 0.0)));
    assert!(has(&pes[1], StitchKind::Trim));
}

#[test]
fn no_thread_goes_on_the_needle_bar_of_the_borer() {
    let d = design();
    let m = machine("tbf", Some(1), 0.0);
    let s = sew(&d, &m);
    let p = plan_for(&d, &s, &m, None).unwrap();
    assert_eq!((p.blocks.as_slice(), p.loads.as_slice()), (&[2, 1, 2][..], &[2][..]));
    assert_eq!((p.start[0], p.start[1], p.changes.len()), (Some(1), Some(0), 0));
    // Also not one that the user gave this needle, on a machine with three
    // needles, a fourth thread and red on needle 3 now.
    let mut many = d.clone();
    let red = many.threads[0].id;
    for k in 0..3 {
        let t = many.add_thread(format!("T{k}"), Rgb(0, 80 * k, 200));
        many.add_object(t, circle(60.0 + 20.0 * f64::from(k), 6.0));
    }
    many.set_needle_pin(red, Some(1));
    let setup = NeedleSetup {
        count: Some(3),
        threads: vec![None, None, Some(ThreadLook::of(&many.threads[0]))],
    };
    let s = sew(&many, &m);
    let p = plan_for(&many, &s, &m, Some(&setup)).unwrap();
    assert_eq!(p.blocks.len(), 6);
    assert_eq!(p.blocks[..3], [3, 1, 3], "red stays where it is");
    assert!(
        p.blocks.iter().enumerate().all(|(i, n)| (*n == 1) == (i == 1)),
        "{:?}",
        p.blocks
    );
    assert_eq!(p.changes, [4, 5], "four threads on the two needles that are left");
    // The threads that stay on the machine: not the borer.
    let end = p.end_setup(&emb_model::needles::block_threads(&s), &setup);
    assert!(end.threads[0].is_none() && end.threads[1].is_some());
    // The files with needle codes have the needles.
    for ext in ["tbf", "u01"] {
        let bytes = file(ext, &d, &machine(ext, Some(1), 0.0));
        assert_eq!(read_needles(ext, &bytes), [2, 1, 2], "{ext}");
    }
}

#[test]
fn the_offset_moves_only_the_cuts_and_only_in_tajima_files() {
    let d = design();
    let stitches = |ext: &str, offset| {
        let s = read_machine(ext, &file(ext, &d, &machine(ext, Some(4), offset))).unwrap();
        let of = |b: Vec<(StitchKind, Point)>| -> Vec<Point> {
            b.into_iter()
                .filter(|r| r.0 == StitchKind::Stitch)
                .map(|r| r.1)
                .collect()
        };
        blocks(&s).into_iter().map(of).collect::<Vec<_>>()
    };
    for ext in ["dst", "tbf"] {
        let (plain, moved) = (stitches(ext, 0.0), stitches(ext, 12.0));
        assert_eq!(plain.len(), 3, "{ext}");
        for (k, (a, b)) in plain.iter().zip(&moved).enumerate() {
            let y = if k == 1 { -12.0 } else { 0.0 };
            assert_eq!(a.len(), b.len(), "{ext} {k}");
            for (p, q) in a.iter().zip(b) {
                let e = Point::new(p.x, p.y + y);
                assert!(e.distance(*q) < 1e-6, "{ext} {k}: {p:?} {q:?}");
            }
        }
    }
    assert_eq!(stitches("u01", 0.0), stitches("u01", 12.0));
    // A machine whose format has no borer: the setting that is still there
    // from another format does nothing.
    let (old, new) = (machine("pes", None, 0.0), machine("pes", Some(4), 12.0));
    assert_eq!(file("dst", &d, &old), file("dst", &d, &new));
}

#[test]
fn the_notes_say_what_a_file_cannot_do() {
    let d = design();
    let notes = |ext: &str, m: &MachineProfile| file_notes(ext, &d, Some(m)).len();
    let with = machine("tbf", Some(4), 0.0);
    for ext in ["dst", "tbf", "u01"] {
        assert_eq!(notes(ext, &with), 0, "{ext}");
    }
    let without = machine("tbf", None, 0.0);
    assert_eq!(
        [notes("dst", &without), notes("tbf", &without), notes("u01", &without)],
        [1, 1, 1]
    );
    for ext in emb_formats::WRITE_EXTENSIONS {
        if !["dst", "tbf", "u01"].contains(&ext) {
            assert_eq!(notes(ext, &with), 1, "{ext}");
        }
    }
    // A fill with the borer.
    let mut wrong = d.clone();
    let borer = wrong.borer_thread();
    let first = wrong.objects()[0].id;
    wrong.object_mut(first).unwrap().thread = borer;
    assert_eq!(wrong.sewn_with_borer(), 1);
    assert_eq!(file_notes("dst", &wrong, Some(&with)).len(), 1);
}

/// The borer is no thread: a shape of its color, a chart, a merge of near
/// colors and a copy to another design keep it apart.
#[test]
fn the_borer_is_not_a_color_of_the_design() {
    let mut d = design();
    let borer = d.borer_thread();
    let grey = d.thread(borer).unwrap().color;
    assert_ne!(d.thread_for_color(grey), borer);
    let mut near = design();
    assert_ne!(near.nearest_thread(grey), borer);
    // Merge all colors.
    let mut merged = d.clone();
    let quick = emb_model::quicker::QuickerToSew {
        merge_threads: Some(1000.0),
        small_details_mm: None,
        fewer_color_changes: false,
        gap_mm: None,
    };
    emb_model::quicker::apply(&mut merged, &quick, &|_| 1);
    assert_eq!(merged.objects().iter().filter(|o| o.thread == borer).count(), 2);
    // The stitches as a design of their own.
    let s = sew(&d, &machine("dst", Some(4), 0.0));
    let own = emb_model::design_from_stitches(&s, "own");
    assert_eq!(own.threads.iter().filter(|t| t.borer).count(), 1);
    assert_eq!(own.sewn_with_borer(), 0);
    // Paste in a design with a thread of the same name and color.
    let mut other = Design::new("other");
    let plain = other.add_thread("Borer", grey);
    let hole = d.objects().iter().find(|o| o.thread == borer).unwrap().clone();
    let new = other.paste_objects(&[(*hole).clone()], &d.threads);
    let t = other.object(new[0]).unwrap().thread;
    assert!(t != plain && other.thread(t).unwrap().borer);
    // An older version refuses the file, and this one reads it back.
    let text = project::to_string(&d);
    assert_eq!(project::version_of(&d), 2);
    assert_eq!(project::to_string(&project::from_str(&text).unwrap()), text);
}
