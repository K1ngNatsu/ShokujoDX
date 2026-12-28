//! The functions at stitches in machine files (P26, ADR 0282): what the
//! reader of the program finds in a file of each format.

use emb_formats::{WRITE_EXTENSIONS, read_machine, write_machine};
use emb_geom::{Path, Point};
use emb_model::{
    Design, FunctionKind, ObjectKind, Rgb, RunningParams, StitchFunction, StitchKind, StitchPlace, StitchRecord,
};

/// Two red lines of 30 mm, one after the other (the second a little higher),
/// with functions in the first.
fn plan(functions: &[(f64, FunctionKind)]) -> emb_model::StitchDesign {
    let mut d = Design::new("t");
    let red = d.add_thread("Red", Rgb(200, 0, 0));
    for x in [0.0, 31.0] {
        let id = d.add_object(
            red,
            ObjectKind::Running {
                path: Path::new()
                    .move_to(Point::new(x, x / 50.0))
                    .line_to(Point::new(x + 30.0, x / 50.0)),
                params: RunningParams {
                    stitch_length_mm: 3.0,
                    ..Default::default()
                },
            },
        );
        if x == 0.0 {
            let list = functions.iter().cloned();
            d.object_mut(id).unwrap().stitch_functions = list
                .map(|(x, k)| StitchFunction::new(StitchPlace::at(Point::new(x, 0.0)), k))
                .collect();
        }
    }
    emb_stitch::build_plan(&d, &Default::default(), &mut Default::default()).stitches
}

fn read(ext: &str, d: &emb_model::StitchDesign) -> emb_model::StitchDesign {
    read_machine(ext, &write_machine(ext, d, "t", "20000101000000").unwrap()).unwrap()
}

fn count(d: &emb_model::StitchDesign, k: StitchKind) -> usize {
    d.records.iter().filter(|r| r.kind == k).count()
}

/// The trim at a stitch is in a PES and a PEC file, also with other functions
/// at the same stitch.
#[test]
fn a_trim_with_other_functions_is_in_the_file() {
    use FunctionKind::{EmptyJumps, EmptyStitches, Stop, Trim};
    let plain = plan(&[]);
    for (list, more) in [
        (vec![Trim], 1),
        (vec![Trim, Trim], 1),
        (vec![Trim, EmptyStitches { count: 3 }], 1),
        (vec![EmptyStitches { count: 3 }, Trim], 1),
        (vec![Trim, EmptyJumps { count: 2 }], 1),
    ] {
        let with = plan(&list.iter().map(|k| (9.0, k.clone())).collect::<Vec<_>>());
        for ext in WRITE_EXTENSIONS.iter().filter(|e| **e != "jef" && **e != "sew") {
            let (a, b) = (read(ext, &plain), read(ext, &with));
            let trims = count(&b, StitchKind::Trim) - count(&a, StitchKind::Trim);
            assert_eq!(trims, more, "{ext}: {list:?}");
        }
    }
    // No jump with no move that nobody asked for.
    for list in [
        vec![Trim, Stop { note: String::new() }],
        vec![Trim, EmptyStitches { count: 3 }],
    ] {
        let with = plan(&list.iter().map(|k| (9.0, k.clone())).collect::<Vec<_>>());
        let last = |k| with.records.iter().rposition(move |r| r.kind == k);
        let mut bare = with.clone();
        let mut before = None;
        bare.records.retain(|r| {
            let empty = r.kind == StitchKind::Jump && before == Some(r.pos);
            before = Some(r.pos);
            !empty
        });
        assert!(last(StitchKind::Trim).is_some());
        let bytes = |d| write_machine("dst", d, "t", "").unwrap();
        assert_eq!(bytes(&with), bytes(&bare), "{list:?}");
    }
}

/// A path with the needle out has no needle point in it, also not where it
/// ends (the independent review: PES and PEC files had one).
#[test]
fn no_stitch_on_the_path_with_the_needle_out() {
    let out = (9.0, FunctionKind::NeedleOut);
    for (list, end) in [
        (vec![out.clone()], 31.0),
        (vec![out.clone(), (18.0, FunctionKind::NeedleIn)], 18.0),
        (vec![out.clone(), (20.0, FunctionKind::NeedleIn)], 21.0),
        // The whole object, up to its last stitch.
        (vec![(0.0, FunctionKind::NeedleOut)], 31.0),
    ] {
        let start = list[0].0;
        let made = plan(&list);
        for ext in WRITE_EXTENSIONS {
            let back = read(ext, &made);
            let x0 = back
                .records
                .iter()
                .find(|r| r.kind == StitchKind::Stitch)
                .unwrap()
                .pos
                .x;
            let first = if start == 0.0 { end } else { 0.0 };
            // (Some formats put the design in the middle.)
            let at = |x: f64| x - x0 + first;
            let wrong = back.records.iter().filter(|r| {
                let x = at(r.pos.x);
                r.kind == StitchKind::Stitch && x > start + 0.3 && x < end - 0.3
            });
            assert_eq!(wrong.count(), 0, "{ext}: {list:?}");
        }
    }
}

/// A PES file has a needle point before a color change that comes right after
/// jumps: the program says so.
#[test]
fn a_color_change_after_the_path_is_in_the_notes() {
    let mut p = plan(&[(9.0, FunctionKind::NeedleOut)]);
    let last = p.records.iter().rposition(|r| r.kind == StitchKind::Jump).unwrap();
    let at = p.records[last - 1].pos;
    p.records.insert(last, StitchRecord::new(at, StitchKind::ColorChange));
    p.threads.push(p.threads[0].clone());
    let back = read("pes", &p);
    let there = |r: &&StitchRecord| r.kind == StitchKind::Stitch && (r.pos.x - 30.0).abs() < 0.1;
    assert_eq!(back.records.iter().filter(there).count(), 1);
    let notes = emb_formats::not_written("pes", [&FunctionKind::NeedleOut]);
    assert!(
        notes.iter().any(|n| n.contains("one time at the end of the path")),
        "{notes:?}"
    );
}

/// Remove Overlaps keeps the objects of a branched object in one another, so
/// it adds no trims (the independent review: 12 inside to 0, 1 trim to 10).
#[test]
fn remove_overlaps_keeps_a_branched_object() {
    let mut d = emb_cli::corpus::build("branched-objects").unwrap();
    let trims = |d: &Design| {
        let p = emb_stitch::build_plan(d, &Default::default(), &mut Default::default());
        count(&p.stitches, StitchKind::Trim)
    };
    let (inside, before) = (d.inserted().len(), trims(&d));
    assert!(inside >= 12);
    let ids: Vec<_> = d.objects().iter().map(|o| o.id).collect();
    d.shape(&ids, emb_model::ShapeOp::Flatten, Default::default()).unwrap();
    println!("{inside} -> {}, {before} -> {}", d.inserted().len(), trims(&d));
    assert!(d.inserted().len() >= inside);
    assert!(trims(&d) <= before + 1);
}
