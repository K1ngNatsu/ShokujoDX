//! The settings of the machine files and the borer (P33) together with the
//! lettering in more threads, the objects inside others and the name lists
//! (P26 and P27).

use std::sync::Arc;

use emb_geom::{Path, Point};
use emb_letter::{AnyFont, bundled, relayout, teamnames};
use emb_model::needles::plan_for;
use emb_model::{
    Design, FileSettings, Lettering, MachineCatalog, MachineProfile, ObjectId, ObjectKind, Rgb, RunningParams,
    StitchDesign, StitchKind, StitchPlace, TeamColumn, TeamNames, ThreadId,
};
use emb_stitch::{PlanOptions, StitchCache, build_plan};

const BAR: u8 = 4;

fn font() -> AnyFont {
    AnyFont::Embroidery(Arc::new(bundled::embroidery("Block Sans").unwrap()))
}

fn machine(file: FileSettings) -> MachineProfile {
    MachineProfile {
        default_format: "dst".into(),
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

/// The word NAME with letters in blue and red, an eyelet under it: a red
/// circle, the cut of the borer and a red border over the edge of the cut.
/// The objects: text, circle, cut, border.
fn design() -> (Design, [ObjectId; 4]) {
    let mut d = Design::new("together");
    let blue = d.add_thread("Blue", Rgb(20, 40, 200));
    let red = d.add_thread("Red", Rgb(200, 0, 0));
    let f = font();
    let mut l = Lettering::new("NAME", f.source().font_ref(), 14.0, Point::new(0.0, -15.0));
    l.edit_mut(0).thread = Some(red);
    l.edit_mut(2).thread = Some(red);
    relayout(&mut l, f.source());
    let text = d.add_object(blue, ObjectKind::Lettering(Box::new(l)));
    let circle = [5.0, 3.0, 3.5].map(|r| d.add_object(red, circle(0.0, 10.0, r)));
    assert_eq!(d.make_borer(&[circle[1]], 1.0).0.len(), 1);
    (d, [text, circle[0], circle[1], circle[2]])
}

fn sew(d: &Design, m: &MachineProfile) -> StitchDesign {
    build_plan(d, &PlanOptions::for_machine(m), &mut StitchCache::default()).stitches
}

fn count(s: &StitchDesign, k: StitchKind) -> usize {
    s.records.iter().filter(|r| r.kind == k).count()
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

/// Only the blocks of the borer have its needle bar; they have no trim, and
/// the thread before them is cut if the file has trims.
fn check(d: &Design, m: &MachineProfile, what: &str) -> StitchDesign {
    let s = sew(d, m);
    let b = blocks(&s);
    assert_eq!(b.len(), s.threads.len(), "{what}");
    let p = plan_for(d, &s, m, None).unwrap();
    assert!(s.threads.iter().any(|t| t.borer), "{what}");
    for (i, t) in s.threads.iter().enumerate() {
        assert_eq!(p.blocks[i] == BAR, t.borer, "{what}: block {i}");
        let trims = |b: &[(StitchKind, Point)]| b.iter().any(|r| r.0 == StitchKind::Trim);
        if t.borer {
            assert!(!trims(&b[i]), "{what}");
            assert!(
                i == 0 || m.file.no_trims || trims(&b[i - 1]),
                "{what}: the thread is cut"
            );
        }
    }
    // The file has the same needle points.
    let bytes = emb_formats::write_machine_with("dst", &s, "t", "", Some(m), Some(&p)).unwrap();
    let back = emb_formats::read_machine("dst", &bytes).unwrap();
    assert_eq!(
        count(&back, StitchKind::Stitch),
        count(&s, StitchKind::Stitch),
        "{what}"
    );
    assert_eq!(
        count(&back, StitchKind::ColorChange),
        count(&s, StitchKind::ColorChange),
        "{what}"
    );
    s
}

/// Letters in more threads, then the borer: each color block is right.
#[test]
fn the_borer_with_letters_in_more_threads() {
    let (d, [_, _, cut, _]) = design();
    let s = check(&d, &machine(with_borer()), "letters");
    let borer = d.object(cut).unwrap().thread;
    let names: Vec<ThreadId> = d.threads_in_a_row();
    assert_eq!(names.len(), s.threads.len());
    assert_eq!(names.iter().filter(|t| **t == borer).count(), 1);
    // A letter with the thread of the borer is not a cut line: the notes of
    // the file say so.
    let mut wrong = d.clone();
    if let ObjectKind::Lettering(l) = &mut wrong.object_mut(d.objects()[0].id).unwrap().kind {
        l.edit_mut(1).thread = Some(borer);
    }
    assert_eq!((d.sewn_with_borer(), wrong.sewn_with_borer()), (0, 1));
}

/// A cut inside another object: the host stops, the borer cuts, the host goes
/// on with its own thread and with lock stitches.
#[test]
fn a_borer_inside_another_object_keeps_its_place() {
    let (mut d, [text, circle, cut, border]) = design();
    d.remove_object(text);
    let place = StitchPlace {
        at: Point::new(-5.0, 10.0),
        along: 0.5,
        under: false,
    };
    assert_eq!(d.insert_into(circle, place, &[cut]), 1);
    let borer = d.object(cut).unwrap().thread;
    let red = d.object(circle).unwrap().thread;
    assert_eq!(d.threads_in_a_row(), [red, borer, red]);
    check(&d, &machine(with_borer()), "inside");
    for op in [Design::optimize_color_changes, Design::group_by_color] {
        let mut e = d.clone();
        op(&mut e);
        assert_eq!(e.threads_in_a_row(), [red, borer, red]);
        let at = |id| e.objects().iter().position(|o| o.id == id).unwrap();
        assert!(at(circle) < at(border));
    }
}

/// "No trims" and the shortest stitch in the blocks of the letters, and with
/// an object inside another one.
#[test]
fn no_trims_and_the_shortest_stitch_with_letters_and_inner_objects() {
    let (mut d, [text, circle, cut, border]) = design();
    d.remove_object(cut);
    let plain = sew(&d, &machine(FileSettings::default()));
    assert!(count(&plain, StitchKind::Trim) > 0);
    let place = StitchPlace {
        at: Point::new(-5.0, 10.0),
        along: 0.5,
        under: false,
    };
    let mut inner = d.clone();
    assert_eq!(inner.insert_into(circle, place, &[text]), 1);
    assert!(inner.object(border).is_some());
    for (what, d) in [("letters", &d), ("inside", &inner)] {
        let none = FileSettings {
            no_trims: true,
            ..Default::default()
        };
        let s = sew(d, &machine(none.clone()));
        assert_eq!(count(&s, StitchKind::Trim), 0, "{what}");
        let blocks = d.threads_in_a_row().len();
        assert_eq!(count(&s, StitchKind::ColorChange), blocks - 1, "{what}");
        let end = FileSettings { end_trim: true, ..none };
        let s = sew(d, &machine(end));
        assert_eq!(count(&s, StitchKind::Trim), 1, "{what}: only the last one");
        let short = |mm| {
            let file = FileSettings {
                shortest_mm: Some(mm),
                ..Default::default()
            };
            sew(d, &machine(file))
        };
        let (fine, coarse) = (short(0.1), short(1.0));
        assert!(coarse.stitch_count() < fine.stitch_count(), "{what}");
        assert_eq!(count(&coarse, StitchKind::ColorChange), blocks - 1, "{what}");
    }
}

/// A name list with an eyelet: one file for each name, and all the names in
/// one design. No border sews before the cut that it covers.
#[test]
fn the_borer_in_a_name_list() {
    let (d, [text, _, cut, _]) = design();
    let column = TeamColumn {
        object: text,
        title: "Name".into(),
        max_width_mm: None,
        shown_height_mm: None,
        file_only: false,
    };
    let mut tn = TeamNames {
        columns: vec![column],
        rows: Vec::new(),
    };
    tn.import_text("Anna\nMaria\nLee", false);
    let f = font();
    let mut fonts = |_: &emb_model::FontRef| Some(f.clone());
    let borer = d.object(cut).unwrap().thread;
    let m = machine(with_borer());
    for row in &tn.rows {
        let one = teamnames::row_design(&d, &tn, row, &mut fonts).unwrap();
        check(&one, &m, row.label());
    }
    let all = teamnames::layout_design(&d, &tn, &mut fonts, 200.0, 10.0).unwrap();
    let s = check(&all, &m, "all names");
    assert_eq!(
        s.threads.iter().filter(|t| t.borer).count(),
        1,
        "one block for all cuts"
    );
    assert_eq!(all.sewn_with_borer(), 0);
    let ring = |r: f64| -> Vec<(usize, f64)> {
        let of = |o: &emb_model::DesignObject| match &o.kind {
            ObjectKind::Running { path, .. } => path.control_bbox(),
            _ => None,
        };
        (all.objects().iter().enumerate())
            .filter_map(|(i, o)| Some((i, of(o)?)))
            .filter(|(_, b)| (b.width() - 2.0 * r).abs() < 0.1)
            .map(|(i, b)| (i, b.center().x))
            .collect()
    };
    let (under, cuts, over) = (ring(5.0), ring(3.0), ring(3.5));
    assert_eq!([under.len(), cuts.len(), over.len()], [3; 3]);
    assert!(cuts.iter().all(|c| all.objects()[c.0].thread == borer));
    let last_cut = cuts.iter().map(|c| c.0).max().unwrap();
    assert!(under.iter().all(|u| cuts.iter().all(|c| c.1 != u.1 || u.0 < c.0)));
    assert!(over.iter().all(|o| o.0 > last_cut), "{under:?} {cuts:?} {over:?}");
    // In more than one hooping (P32), each hooping has its cuts before the
    // borders over them.
    let page = teamnames::Page {
        width_mm: 200.0,
        height_mm: 50.0,
        step_mm: 300.0,
    };
    tn.import_text("Anna\nMaria\nLee\nNoah\nEmma\nLena\nOtto\nIda", false);
    let (pages, middles) = teamnames::layout_pages(&d, &tn, &mut fonts, page, 10.0).unwrap();
    assert!(middles.len() > 1);
    let order: Vec<(f64, f64)> = (pages.objects().iter())
        .filter_map(|o| match &o.kind {
            ObjectKind::Running { path, .. } => path.control_bbox(),
            _ => None,
        })
        .map(|b| (b.width() / 2.0, b.center().x))
        .collect();
    assert_eq!(order.len(), 33, "11 names");
    for m in &middles {
        let radii: Vec<f64> = (order.iter().filter(|o| (o.1 - m.x).abs() < 150.0))
            .map(|o| o.0)
            .collect();
        let at = |r: f64| radii.iter().position(|x| (x - r).abs() < 0.1);
        let last = |r: f64| radii.iter().rposition(|x| (x - r).abs() < 0.1);
        assert!(
            last(5.0) < at(3.0) && last(3.0) < at(3.5) && at(5.0).is_some(),
            "{radii:?}"
        );
    }
    // No trims in a file with all names.
    let none = FileSettings {
        no_trims: true,
        ..with_borer()
    };
    let s = check(&all, &machine(none), "all names, no trims");
    let trims = |b: &Vec<(StitchKind, Point)>| b.iter().any(|r| r.0 == StitchKind::Trim);
    assert!(!blocks(&s).iter().any(trims));
}
