//! Color blends and density profiles (P31 Milestone 7, ADR 0327): the
//! layers of a blend share the rows of the shape, for each stitch type that
//! has a blend.

use emb_geom::{Path, Point};
use emb_model::blend::blends;
use emb_model::{
    Accordion, BlendThreads, ColumnPattern, Design, FillParams, FillPattern, HoopingLayout, ObjectId, ObjectKind, Rgb,
    SatinGeometry, SatinParams, StitchKind, Underlay,
};

fn design(kind: ObjectKind) -> (Design, ObjectId) {
    let mut d = Design::new("blend");
    let t = d.add_thread("a", Rgb(200, 0, 0));
    let id = d.add_object(t, kind);
    (d, id)
}

fn fill(mut pattern: FillPattern) -> ObjectKind {
    // Small motifs, so there are more than a few rows.
    if let FillPattern::Motif {
        length_mm, height_mm, ..
    } = &mut pattern
    {
        (*length_mm, *height_mm) = (3.0, 1.0);
    }
    ObjectKind::Fill {
        outer: Path::ellipse(Point::new(3.0, -4.0), 22.0, 17.0),
        holes: vec![Path::ellipse(Point::new(6.0, -4.0), 4.0, 4.0)],
        params: FillParams {
            underlay: Underlay::None,
            ..FillParams::default().with_pattern(pattern)
        },
    }
}

fn column(pattern: ColumnPattern) -> ObjectKind {
    let line = Path::new().move_to(Point::new(-30.0, 0.0)).cubic_to(
        Point::new(-10.0, -20.0),
        Point::new(10.0, 20.0),
        Point::new(30.0, 0.0),
    );
    ObjectKind::Satin {
        geometry: SatinGeometry::from_centerline(&line, 6.0),
        params: SatinParams {
            underlay: Underlay::None,
            short_stitches: false,
            ..SatinParams::with_pattern(pattern)
        },
    }
}

/// All the stitch types that have a blend.
fn kinds() -> Vec<ObjectKind> {
    let fills = FillPattern::all().into_iter().map(fill);
    let columns = ColumnPattern::ALL.into_iter().map(column);
    let all: Vec<ObjectKind> = fills.chain(columns).filter(ObjectKind::takes_blend).collect();
    assert!(all.len() >= 14, "{}", all.len());
    all
}

fn name(k: &ObjectKind) -> String {
    match k {
        ObjectKind::Fill { params, .. } => format!("{:?}", params.pattern).chars().take(40).collect(),
        ObjectKind::Satin { params, .. } => format!("{:?}", params.pattern),
        _ => String::new(),
    }
}

fn sewn(d: &Design) -> emb_model::StitchDesign {
    emb_stitch::build_plan(d, &Default::default(), &mut Default::default()).stitches
}

/// The length of the thread, mm.
fn thread_mm(d: &Design) -> f64 {
    let s = sewn(d);
    let steps = s
        .records
        .windows(2)
        .filter(|w| w.iter().all(|r| r.kind == StitchKind::Stitch));
    steps.map(|w| w[0].pos.distance(w[1].pos)).sum()
}

fn share_rows(k: &mut ObjectKind, share: Option<emb_model::RowShare>) {
    k.set_share(share);
}

/// A blend has about the thread of the shape in one color, and each layer
/// sews. (A row of a curved type has the way to the next row, so a little
/// more thread is right.)
#[test]
fn a_blend_has_the_thread_of_one_color() {
    let peacock = blends().into_iter().find(|b| b.name == "Peacock").unwrap();
    for kind in kinds() {
        let n = name(&kind);
        let (mut d, id) = design(kind);
        let one = thread_mm(&d);
        let ids = d.apply_blend(id, &peacock, BlendThreads::OfTheBlend).unwrap();
        assert_eq!(ids.len(), 3);
        let s = sewn(&d);
        assert_eq!(s.color_count(), 3, "{n}");
        let blend = thread_mm(&d);
        assert!(
            blend > one * 0.85 && blend < one * 1.35,
            "{n}: {one:.0} mm, blend {blend:.0} mm"
        );
        // Layers that are one half each: each has about half the thread.
        let half = emb_model::RowShare::of_layers(&[[50.0; 5], [50.0; 5]]);
        for h in half {
            let mut d = design(d.object(id).unwrap().kind.clone());
            share_rows(&mut d.0.object_mut(d.1).unwrap().kind, Some(h));
            let part = thread_mm(&d.0);
            assert!(
                part > one * 0.35 && part < one * 0.75,
                "{n}: {one:.0} mm, half {part:.0} mm"
            );
        }
    }
}

/// The blend goes with the shape: a mirror and a mirror back give the same
/// stitches, and a layer sewn from its other end keeps its dense end.
#[test]
fn the_dense_end_stays_where_it_is() {
    for kind in kinds() {
        let n = name(&kind);
        let (mut d, id) = design(kind);
        // The few rows of a motif fill give a coarse middle.
        let off = if n.starts_with("Motif") { 8.0 } else { 4.0 };
        let share = emb_model::RowShare::of_layers(&[[100.0, 60.0, 20.0, 0.0, 0.0]])[0];
        share_rows(&mut d.object_mut(id).unwrap().kind, Some(share));
        let middle = |d: &Design| {
            let s = sewn(d);
            let at: Vec<Point> = (s.records.iter())
                .filter(|r| r.kind == StitchKind::Stitch)
                .map(|r| r.pos)
                .collect();
            let sum = at.iter().fold(Point::ZERO, |a, p| a + *p);
            sum * (1.0 / at.len().max(1) as f64)
        };
        let before = middle(&d);
        // From the left, from the right: the same end is dense.
        for start in [Point::new(-40.0, 0.0), Point::new(40.0, 0.0)] {
            d.object_mut(id).unwrap().start = Some(start);
            let at = middle(&d);
            assert!(at.distance(before) < off, "{n}: {before:?} {at:?}");
        }
        d.object_mut(id).unwrap().start = None;
        // A mirror takes the dense end along.
        d.transform_objects(&[id], &emb_geom::Transform::scale(-1.0, 1.0));
        let at = middle(&d);
        let want = Point::new(-before.x, before.y);
        assert!(at.distance(want) < off, "{n}: {want:?} {at:?}");
    }
}

/// The shape is turned over or turned round: each place of it keeps its
/// density, in a blend and with a density profile.
#[test]
fn a_mirror_and_a_half_turn_take_the_density_along() {
    let fade = Accordion {
        points: vec![(0.0, 1.0), (0.3, 1.5), (1.0, 6.0)],
    };
    for kind in FillPattern::all().into_iter().map(fill).filter(ObjectKind::takes_blend) {
        let n = name(&kind);
        for blend in [true, false] {
            let (mut d, id) = design(kind.clone());
            if let ObjectKind::Fill { params, .. } = &mut d.object_mut(id).unwrap().kind {
                if blend {
                    let share = emb_model::RowShare::of_layers(&[[100.0, 60.0, 20.0, 0.0, 0.0]])[0];
                    params.share = Some(Box::new(share));
                } else {
                    params.accordion = Some(fade.clone());
                    params.curve_profile = true;
                }
            }
            // The mean distance from the middle of the shape, and the mean
            // place.
            let at = |d: &Design| {
                let s = sewn(d);
                let c = d.object(id).unwrap().control_bbox().unwrap().center();
                let on = s.records.iter().filter(|r| r.kind == StitchKind::Stitch);
                let all: Vec<Point> = on.map(|r| r.pos - c).collect();
                let k = 1.0 / all.len().max(1) as f64;
                let mean = all.iter().fold(Point::ZERO, |a, p| a + *p) * k;
                (mean, all.iter().map(|p| p.length()).sum::<f64>() * k)
            };
            let before = at(&d);
            // Few rows give a coarse mean (the rows of an open zigzag fill
            // are far apart, and those of a motif fill too).
            let off = match &n {
                n if n.starts_with("Motif") => 7.5,
                n if n.contains("Zigzag") => 5.0,
                _ => 2.5,
            };
            for (x, y) in [(-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                let mut d = d.clone();
                d.transform_objects(&[id], &emb_geom::Transform::scale(x, y));
                let after = at(&d);
                let want = Point::new(before.0.x * x, before.0.y * y);
                assert!(
                    after.0.distance(want) < off && (after.1 - before.1).abs() < off,
                    "{n} blend {blend} ({x}, {y}): {before:?} {after:?}"
                );
            }
        }
    }
}

/// The profile of the curved types changes the rows, and a file of before
/// with a profile there sews as before.
#[test]
fn the_curved_types_have_a_density_profile() {
    let fade = Accordion {
        points: vec![(0.0, 1.0), (1.0, 5.0)],
    };
    let mut n = 0;
    for kind in FillPattern::all().into_iter().map(fill) {
        let ObjectKind::Fill { params, .. } = &kind else {
            panic!()
        };
        if !params.has_curve_profile() {
            continue;
        }
        n += 1;
        let name = name(&kind);
        let (mut d, id) = design(kind);
        let plain = sewn(&d).records;
        let mut set = |curve_profile: bool| {
            if let ObjectKind::Fill { params, .. } = &mut d.object_mut(id).unwrap().kind {
                params.accordion = Some(fade.clone());
                params.curve_profile = curve_profile;
            }
            (sewn(&d).records, thread_mm(&d))
        };
        let (old, full) = set(false);
        assert!(old == plain, "{name}: an old file sews in another way");
        let (_, open) = set(true);
        assert!(open < full * 0.75, "{name}: {open:.0} of {full:.0} mm");
        assert!(open > full * 0.1, "{name}: {open:.0} of {full:.0} mm");
    }
    assert_eq!(n, 7);
}

/// A blend over two hoopings: the density goes on over the cut.
#[test]
fn a_blend_goes_on_over_a_hooping() {
    let mut d = Design::new("large");
    let t = d.add_thread("a", Rgb(200, 0, 0));
    let params = FillParams {
        angle_deg: 90.0,
        ..FillParams::default()
    };
    let outer = Path::rect(emb_geom::BBox::from_center_size(Point::ZERO, 340.0, 60.0));
    let id = d.add_object(
        t,
        ObjectKind::Fill {
            outer,
            holes: Vec::new(),
            params,
        },
    );
    d.apply_blend(id, &blends()[0], BlendThreads::OfTheBlend).unwrap();
    let hoop = emb_model::HoopCatalog::builtin().get("topaz20_crown").unwrap().clone();
    d.hooping = HoopingLayout::auto(
        &d,
        &hoop,
        emb_model::hooping::DEFAULT_OVERLAP_MM,
        emb_model::hooping::DEFAULT_MARGIN_MM,
    );
    let outs = d.hoopings(&hoop);
    assert!(outs.len() >= 2);
    let at: Vec<[f64; 5]> = (outs.iter())
        .map(|o| {
            // (The first objects can be marks to put the hoop.)
            let mut fills = o.design.objects().iter().map(|o| &o.kind);
            fills.find(|k| k.takes_blend()).unwrap().blend_densities()
        })
        .collect();
    let mut ends: Vec<(f64, f64)> = at.iter().map(|d| (d[0].max(d[4]), d[0].min(d[4]))).collect();
    ends.sort_by(|a, b| b.0.total_cmp(&a.0));
    assert!(
        (ends[0].0 - 100.0).abs() < 1.0 && ends[ends.len() - 1].1 < 1.0,
        "{ends:?}"
    );
    assert!((ends[0].1 - ends[1].0).abs() < 8.0, "{ends:?}");
}

/// Shares with numbers of a damaged file: no endless work, no panic.
#[test]
fn wrong_shares_do_no_harm() {
    let bad = [
        ([0.0; 5], [0.0; 5]),
        ([1e300; 5], [-1e300; 5]),
        ([-500.0, 900.0, 3.0, 1e12, 0.0], [1e12, 0.0, 50.0, 7.0, 100.0]),
        ([0.0; 5], [0.4; 5]),
    ];
    for kind in kinds() {
        for (from, to) in &bad {
            let share: emb_model::RowShare =
                serde_json::from_value(serde_json::json!({ "from": from, "to": to })).unwrap();
            let (mut d, id) = design(kind.clone());
            share_rows(&mut d.object_mut(id).unwrap().kind, Some(share));
            let s = sewn(&d);
            assert!(s.records.iter().all(|r| r.pos.x.is_finite() && r.pos.y.is_finite()));
        }
    }
}
