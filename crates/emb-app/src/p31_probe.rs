//! The probes of the reviews of P31: the new settings in the commands of the
//! program (blends that are cut, joined and changed, places that belong to an
//! object, the files of the user, drags that end where they began).

use eframe::egui::{Event, PointerButton, Pos2, Vec2};
use emb_geom::{BBox, Path, Point, Transform};
use emb_model::*;

use crate::manipulate::DragOp;
use crate::test_util::Harness;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn stamp(x: f64) -> StampPlacement {
    StampPlacement {
        stamp: Stamp::builtin("Heart").unwrap(),
        center: p(x, 0.0),
        size_mm: 6.0,
        angle_deg: 0.0,
    }
}

fn fill(x: f64, params: FillParams) -> ObjectKind {
    ObjectKind::Fill {
        outer: Path::rect(BBox::from_center_size(p(x, 0.0), 40.0, 30.0)),
        holes: vec![],
        params,
    }
}

fn column(x: f64, params: SatinParams) -> ObjectKind {
    let middle = Path::new().move_to(p(x - 20.0, 0.0)).line_to(p(x + 20.0, 0.0));
    ObjectKind::Satin {
        geometry: SatinGeometry::from_centerline(&middle, 8.0),
        params,
    }
}

fn bare_fill() -> FillParams {
    FillParams {
        underlay: Underlay::None,
        ..Default::default()
    }
}

fn bare_column() -> SatinParams {
    SatinParams {
        underlay: Underlay::None,
        ..Default::default()
    }
}

fn start(kinds: Vec<ObjectKind>) -> (Harness, Vec<ObjectId>) {
    let mut h = Harness::empty();
    h.st.stitch_tiles.sync = true;
    h.st.settings.snap_grid = false;
    let ids = h.st.doc.edit("Add", |d| {
        let t = d.add_thread("a", Rgb(200, 0, 0));
        kinds.into_iter().map(|k| d.add_object(t, k)).collect::<Vec<_>>()
    });
    h.st.selection.set_all(ids.clone());
    (h, ids)
}

/// `kind` as the blend number `n` of the program, with all layers selected.
fn blended(kind: ObjectKind, n: usize) -> (Harness, Vec<ObjectId>) {
    let (mut h, ids) = start(vec![kind]);
    h.st.selection.set(ids[0]);
    assert!(h.st.use_blend(&blend::blends()[n], BlendThreads::OfTheBlend));
    let layers = h.st.selected_blend().unwrap().1;
    h.st.selection.set_all(layers.clone());
    (h, layers)
}

/// The thread in the stitches of the design, mm.
fn thread_mm(h: &Harness) -> f64 {
    let plan = emb_stitch::build_plan(h.st.doc.design(), &Default::default(), &mut Default::default());
    let r = plan.stitches.records;
    let stitches = r.windows(2).filter(|w| w.iter().all(|r| r.kind == StitchKind::Stitch));
    stitches.map(|w| w[0].pos.distance(w[1].pos)).sum()
}

fn near(a: f64, b: f64, part: f64) -> bool {
    (a - b).abs() <= b * part
}

fn blends_of(h: &Harness) -> Vec<Vec<ObjectId>> {
    let d = h.st.doc.design();
    d.blend_ids().into_iter().map(|b| d.blend_layers(b)).collect()
}

fn densities(h: &Harness, id: ObjectId) -> [f64; 5] {
    h.st.doc.design().object(id).unwrap().kind.blend_densities()
}

/// The knife: each piece is a blend with all its layers and a group of its
/// own, and another blend for one piece leaves the other piece as it is.
#[test]
fn each_piece_of_a_blend_is_a_blend() {
    let up = (p(2.0, -50.0), p(2.5, 50.0));
    for (name, kind) in [("fill", fill(0.0, bare_fill())), ("column", column(0.0, bare_column()))] {
        for select_one in [false, true] {
            let (mut h, layers) = blended(kind.clone(), 0);
            let before = thread_mm(&h);
            if select_one {
                h.st.selection.set(layers[1]);
            }
            h.st.knife(up.0, up.1);
            let blends = blends_of(&h);
            assert_eq!(blends.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2], "{name}");
            let d = h.st.doc.design();
            let groups: std::collections::BTreeSet<_> = d.objects().iter().map(|o| o.group).collect();
            assert_eq!(groups.len(), 2, "{name}: a group for each piece");
            assert!(near(thread_mm(&h), before, 0.05), "{name}: {} {before}", thread_mm(&h));
            // Another blend, of three colors, for the first piece.
            let other = d.object(blends[1][0]).unwrap().kind.clone();
            h.st.selection.set(blends[0][0]);
            assert!(h.st.use_blend(&blend::blends()[12], BlendThreads::OfTheBlend));
            let d = h.st.doc.design();
            assert_eq!(d.objects().len(), 5, "{name}");
            assert_eq!(d.object(blends[1][0]).unwrap().kind, other, "{name}");
            h.st.undo();
            h.st.undo();
            assert_eq!(h.st.doc.design().objects().len(), 2, "{name}");
        }
    }
    // A locked layer: no cut at all.
    let (mut h, layers) = blended(fill(0.0, bare_fill()), 0);
    h.st.doc
        .edit("Lock", |d| d.object_mut(layers[1]).unwrap().locked = true);
    h.st.selection.set(layers[0]);
    let before = h.st.doc.design().clone();
    h.st.knife(up.0, up.1);
    assert!(h.st.doc.design().same_content(&before));
    assert!(h.st.message.contains("locked"), "{}", h.st.message);
}

/// The density of a blend goes on over the cut of the knife.
#[test]
fn a_blend_goes_on_over_the_knife() {
    // The rows of the fill go across: the cut is along them.
    let flat = FillParams {
        angle_deg: 0.0,
        ..bare_fill()
    };
    let along = (p(-50.0, 0.0), p(50.0, 0.0));
    let up = (p(0.0, -50.0), p(0.0, 50.0));
    for (kind, (a, b)) in [(fill(0.0, flat), along), (column(0.0, bare_column()), up)] {
        let (mut h, layers) = blended(kind, 0);
        assert_eq!(densities(&h, layers[0]), [100.0, 75.0, 50.0, 25.0, 0.0]);
        h.st.knife(a, b);
        let mut first: Vec<[f64; 5]> = blends_of(&h).iter().map(|l| densities(&h, l[0])).collect();
        first.sort_by(|a, b| b[0].total_cmp(&a[0]));
        for (got, want) in first
            .iter()
            .zip([[100.0, 87.5, 75.0, 62.5, 50.0], [50.0, 37.5, 25.0, 12.5, 0.0]])
        {
            assert!(
                got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1.0),
                "{got:?} {want:?}"
            );
        }
    }
    // A curved type sews the rows of the whole, also after the file.
    let spiral = bare_fill().with_pattern(FillPattern::Spiral);
    let (mut h, _) = blended(fill(0.0, spiral), 0);
    let whole = thread_mm(&h);
    h.st.knife(up.0, up.1);
    let cut = thread_mm(&h);
    assert!(near(cut, whole, 0.1), "{cut} {whole}");
    let text = project::to_string(h.st.doc.design());
    let again = project::from_str(&text).unwrap();
    assert!(again.same_content(h.st.doc.design()));
    // A piece that is made larger covers all of its new shape.
    let id = h.st.doc.design().objects()[0].id;
    let area = |h: &Harness| {
        let o = h.st.doc.design().object(id).unwrap();
        let runs = emb_stitch::stitch_object(o, Point::ZERO).unwrap().runs;
        BBox::from_points(runs.iter().flat_map(|r| r.points.iter().copied())).unwrap()
    };
    h.st.doc.edit("Reshape", |d| {
        if let ObjectKind::Fill { outer, .. } = &mut d.object_mut(id).unwrap().kind {
            *outer = Path::rect(BBox::from_center_size(p(60.0, 0.0), 40.0, 30.0));
        }
    });
    assert!(area(&h).width() > 35.0, "{:?}", area(&h));
}

/// Split at Needle cuts all layers of the blend.
#[test]
fn split_at_needle_cuts_all_layers() {
    for kind in [fill(0.0, bare_fill()), column(0.0, bare_column())] {
        let (mut h, _) = blended(kind, 0);
        let plan = h.st.plan_view().plan.clone();
        // A needle point near the middle.
        let near_middle = |r: &StitchRecord| r.kind == StitchKind::Stitch && r.pos.length() < 4.5;
        let i = plan.stitches.records.iter().position(near_middle).unwrap();
        h.st.cursor = Some(i);
        h.st.split_at_needle();
        let sizes: Vec<usize> = blends_of(&h).iter().map(Vec::len).collect();
        assert_eq!(sizes, [2, 2], "{}", h.st.message);
    }
}

/// A blend becomes one object: that object is selected, also when the canvas
/// draws before the news of the blend show.
#[test]
fn the_joined_object_of_a_blend_stays_selected() {
    let (mut h, layers) = blended(fill(0.0, bare_fill()), 0);
    h.st.doc.take_blend_news();
    h.st.selection.set(layers[1]);
    crate::stitch_types::set_fill(&mut h.st, &[layers[1]], FillPattern::Maze);
    assert!(h.st.doc.design().object(layers[1]).is_none());
    h.st.apply_groups_and_locks();
    h.st.show_blend_news();
    assert_eq!(h.st.selection.ids(), [layers[0]]);
}

/// A new stitch type for a whole blend: the layers share the rows of the new
/// type, or they become one object. There is never thread for two objects.
#[test]
fn a_blend_with_a_new_type_has_the_thread_of_one_object() {
    type Command = (&'static str, bool, fn(&mut Harness));
    let columns: [Command; 5] = [
        ("tatami", true, |h| {
            let ids = h.st.selection.ids().to_vec();
            crate::stitch_types::set_column(&mut h.st, &ids, ColumnPattern::Tatami { stitch_mm: 3.0 });
        }),
        ("e stitch", false, |h| {
            let ids = h.st.selection.ids().to_vec();
            crate::stitch_types::set_column(&mut h.st, &ids, ColumnPattern::EStitch);
        }),
        ("to fill", true, |h| h.st.convert_vectors(ConvertTo::Fill)),
        ("to outline", false, |h| h.st.convert_vectors(ConvertTo::Outline)),
        ("to center line", false, |h| h.st.convert_to_center_lines()),
    ];
    let fills: [Command; 7] = [
        ("spiral", true, |h| {
            let ids = h.st.selection.ids().to_vec();
            crate::stitch_types::set_fill(&mut h.st, &ids, FillPattern::Spiral);
        }),
        ("maze", false, |h| {
            let ids = h.st.selection.ids().to_vec();
            crate::stitch_types::set_fill(&mut h.st, &ids, FillPattern::Maze);
        }),
        ("to satin", true, |h| {
            h.st.convert_vectors(ConvertTo::Satin);
            h.st.poll_convert_job(true);
        }),
        ("to outline", false, |h| h.st.convert_vectors(ConvertTo::Outline)),
        ("to applique", false, |h| h.st.convert_to_applique()),
        ("to vectors", false, |h| h.st.convert_to_vectors()),
        ("simplify", true, |h| h.st.quick_simplify()),
    ];
    let columns = columns.map(|c| (column(0.0, Default::default()), c));
    let fills = fills.map(|c| (fill(0.0, Default::default()), c));
    for (kind, (name, shares, f)) in columns.into_iter().chain(fills) {
        let (mut one, _) = start(vec![kind.clone()]);
        f(&mut one);
        let (mut h, _) = blended(kind, 0);
        let before = h.st.doc.design().clone();
        h.st.doc.take_blend_news();
        f(&mut h);
        assert!(!h.st.doc.design().same_content(&before) || name == "simplify", "{name}");
        let (want, got) = (thread_mm(&one), thread_mm(&h));
        assert!(
            near(got, want, 0.1) || (got - want).abs() < 1.0,
            "{name}: {got} mm, one object {want} mm"
        );
        assert_eq!(!blends_of(&h).is_empty(), shares, "{name}");
        h.st.message.clear();
        h.st.show_blend_news();
        assert_eq!(h.st.message.contains("one object now"), !shares, "{name}");
        if !shares {
            let n = one.st.doc.design().objects().len();
            assert_eq!(h.st.doc.design().objects().len(), n, "{name}");
        }
        h.st.undo();
        assert!(
            h.st.doc.design().same_content(&before) || name == "simplify",
            "{name}: one undo"
        );
    }
}

/// Weld and the other commands on the layers of a blend, and Join.
#[test]
fn the_layers_of_a_blend_do_not_cut_each_other() {
    let far = || fill(30.0, bare_fill());
    let both = |h: &mut Harness| {
        let t = h.st.doc.design().threads[0].id;
        let id = h.st.doc.edit("Add", |d| d.add_object(t, far()));
        let mut all = h.st.selection.ids().to_vec();
        all.push(id);
        h.st.selection.set_all(all);
    };
    for op in [
        ShapeOp::Weld,
        ShapeOp::Flatten,
        ShapeOp::Divide,
        ShapeOp::Exclude,
        ShapeOp::BackMinusFront,
    ] {
        let (mut one, _) = start(vec![fill(0.0, bare_fill()), far()]);
        one.st.shape_selection(op);
        let (mut h, _) = blended(fill(0.0, bare_fill()), 0);
        both(&mut h);
        h.st.shape_selection(op);
        let (got, want) = (thread_mm(&h), thread_mm(&one));
        assert!(near(got, want, 0.03), "{op:?}: {got} {want}");
    }
    // Remove Overlaps with one layer selected leaves the other layers.
    let (mut h, layers) = blended(fill(0.0, bare_fill()), 0);
    let kinds = |h: &Harness| -> Vec<ObjectKind> {
        let all = h.st.doc.design().objects().iter();
        all.map(|o| o.kind.clone()).collect()
    };
    let before = kinds(&h);
    h.st.selection.set(layers[1]);
    h.st.shaping.overlap_mm = 0.5;
    h.st.remove_overlaps();
    assert_eq!(h.st.selected_blend().unwrap().1, layers);
    assert_eq!(kinds(&h), before);
    // Two layers of one color become one layer with the rows of both.
    let (mut h, layers) = blended(fill(0.0, bare_fill()), 12);
    let before = thread_mm(&h);
    h.st.doc.edit("Color", |d| {
        let t = d.object(layers[0]).unwrap().thread;
        d.object_mut(layers[1]).unwrap().thread = t;
    });
    h.st.selection.set_all(layers[..2].to_vec());
    h.st.join_selection();
    assert_eq!(blends_of(&h), [vec![layers[0], layers[2]]]);
    assert!(near(thread_mm(&h), before, 0.03), "{} {before}", thread_mm(&h));
}

/// Another blend for a blend: what the layers have at a stitch stays.
#[test]
fn another_blend_keeps_the_functions_of_the_layers() {
    let stop = || StitchFunction::new(StitchPlace::at(p(0.0, 5.0)), FunctionKind::Stop { note: "Look".into() });
    // To two, to three and to four colors.
    for (from, to) in [(12, 0), (0, 12), (0, 21)] {
        let (mut h, layers) = blended(fill(0.0, bare_fill()), from);
        let last = layers[layers.len() - 1];
        let guest = h.st.doc.edit("Functions", |d| {
            let t = d.threads[0].id;
            let line = Path::new().move_to(p(-3.0, 0.0)).line_to(p(3.0, 0.0));
            let guest = d.add_object(
                t,
                ObjectKind::Running {
                    path: line,
                    params: Default::default(),
                },
            );
            assert_eq!(d.insert_into(last, StitchPlace::at(p(0.0, 5.0)), &[guest]), 1);
            let o = d.object_mut(last).unwrap();
            o.stitch_functions.push(stop());
            o.functions.stop = true;
            guest
        });
        h.st.selection.set(layers[0]);
        assert!(h.st.use_blend(&blend::blends()[to], BlendThreads::OfTheBlend));
        let d = h.st.doc.design();
        let all = || d.objects().iter().flat_map(|o| &o.stitch_functions);
        assert_eq!(all().filter(|f| **f == stop()).count(), 1, "{from} {to}");
        assert!(d.inserted().contains_key(&guest), "{from} {to}");
        assert_eq!(d.objects().iter().filter(|o| o.functions.stop).count(), 1);
    }
    // A color change at a stitch cannot go to another layer: the message
    // says so.
    let (mut h, layers) = blended(fill(0.0, bare_fill()), 12);
    h.st.doc.edit("Color change", |d| {
        let thread = d.threads[0].id;
        let f = StitchFunction::new(StitchPlace::at(p(0.0, 5.0)), FunctionKind::Color { thread });
        d.object_mut(layers[2]).unwrap().stitch_functions.push(f);
    });
    h.st.selection.set(layers[0]);
    assert!(h.st.use_blend(&blend::blends()[0], BlendThreads::OfTheBlend));
    h.st.show_blend_news();
    assert!(h.st.message.contains("Color changes at a stitch"), "{}", h.st.message);
}

/// Copy Properties: the stamps and the rows belong to the object.
#[test]
fn copy_properties_leaves_the_places_of_a_column() {
    let own = SatinParams {
        stamps: vec![stamp(80.0)],
        ..Default::default()
    };
    let (mut h, layers) = blended(
        column(
            0.0,
            SatinParams {
                stamps: vec![stamp(0.0)],
                spacing_mm: 0.7,
                ..Default::default()
            },
        ),
        0,
    );
    let other = h.st.doc.edit("Add", |d| {
        let t = d.threads[0].id;
        d.add_object(t, column(80.0, own.clone()))
    });
    let params = |h: &Harness, id| match &h.st.doc.design().object(id).unwrap().kind {
        ObjectKind::Satin { params, .. } => params.clone(),
        _ => unreachable!(),
    };
    h.st.selection.set(other);
    h.st.copy_properties_from(layers[0]);
    let got = params(&h, other);
    assert_eq!((&got.stamps, &got.share, got.spacing_mm), (&own.stamps, &None, 0.7));
    // The other way: the layers stay layers.
    let before: Vec<_> = layers.iter().map(|l| params(&h, *l)).collect();
    h.st.selection.set_all(layers.clone());
    h.st.copy_properties_from(other);
    for (l, b) in layers.iter().zip(before) {
        let now = params(&h, *l);
        assert_eq!((now.share, now.stamps), (b.share, b.stamps));
    }
    // A line with a width.
    let line = |x: f64, stamps: Vec<StampPlacement>| ObjectKind::Running {
        path: Path::new().move_to(p(x - 20.0, 0.0)).line_to(p(x + 20.0, 0.0)),
        params: RunningParams {
            border: Some(LineBorder {
                column: SatinParams {
                    stamps,
                    ..Default::default()
                },
                ..LineBorder::new(6.0, ColumnPattern::Satin)
            }),
            ..Default::default()
        },
    };
    let (mut h, ids) = start(vec![line(0.0, vec![stamp(0.0)]), line(80.0, vec![stamp(80.0)])]);
    h.st.selection.set(ids[1]);
    h.st.copy_properties_from(ids[0]);
    let ObjectKind::Running { params, .. } = &h.st.doc.design().object(ids[1]).unwrap().kind else {
        unreachable!()
    };
    assert_eq!(params.border.as_ref().unwrap().column.stamps, [stamp(80.0)]);
}

/// The settings that the user gave a piece of a linked cut stay when the
/// object that cuts it moves.
#[test]
fn a_linked_piece_keeps_its_places() {
    type Set = (&'static str, fn(&mut ObjectKind));
    let sets: [Set; 5] = [
        ("stamp", |k| k.stamps_mut().unwrap().push(stamp(-8.0))),
        ("center", |k| {
            if let ObjectKind::Fill { params, .. } = k {
                *params = params.with_pattern(FillPattern::Spiral);
                params.set_center(Some(p(-9.0, 2.0)));
            }
        }),
        ("radial center", |k| {
            if let ObjectKind::Fill { params, .. } = k {
                *params = params.with_pattern(FillPattern::Radial {
                    center: Some(p(-9.0, 2.0)),
                });
            }
        }),
        ("share", |k| {
            if let ObjectKind::Fill { params, .. } = k {
                let two = blend::RowShare::of_layers(&[[100.0, 75.0, 50.0, 25.0, 0.0]]);
                params.share = Some(Box::new(two[0]));
            }
        }),
        ("spacing", |k| {
            if let ObjectKind::Fill { params, .. } = k {
                params.spacing_mm = 1.7;
            }
        }),
    ];
    for owner in [fill(0.0, bare_fill()), column(0.0, bare_column())] {
        for (name, set) in sets {
            // The object that cuts goes over the end, and over the middle
            // (two parts: Divide makes a piece of each).
            let (mut h, ids) = start(vec![owner.clone(), fill(25.0, bare_fill())]);
            h.st.doc
                .edit("Cut", |d| d.remove_overlaps(&[ids[1]], 0.0, true))
                .unwrap();
            let piece = h.st.doc.design().objects()[0].id;
            h.st.doc.edit("Set", |d| set(&mut d.object_mut(piece).unwrap().kind));
            let params = |h: &Harness| match &h.st.doc.design().objects()[0].kind {
                ObjectKind::Fill { params, .. } => params.clone(),
                _ => unreachable!(),
            };
            let want = params(&h);
            for _ in 0..2 {
                let by = Transform::translate(3.0, 0.0);
                h.st.doc.edit("Move", |d| d.transform_objects(&[ids[1]], &by));
                assert_eq!(params(&h), want, "{name}");
            }
            // A stamp that the user takes away is away.
            if name == "stamp" {
                h.st.doc.edit("No stamp", |d| {
                    d.object_mut(piece).unwrap().kind.stamps_mut().unwrap().clear();
                });
                let by = Transform::translate(-3.0, 0.0);
                h.st.doc.edit("Move", |d| d.transform_objects(&[ids[1]], &by));
                assert!(params(&h).stamps.is_empty());
            }
        }
    }
}

/// One of two pieces of an object moves: the other one goes along, and the
/// places in the settings too.
#[test]
fn the_places_of_all_pieces_move_together() {
    let params = FillParams {
        stamps: vec![stamp(-12.0)],
        ..bare_fill()
    };
    let bar = ObjectKind::Fill {
        outer: Path::rect(BBox::from_center_size(p(0.0, 0.0), 6.0, 60.0)),
        holes: vec![],
        params: bare_fill(),
    };
    let (mut h, ids) = start(vec![fill(0.0, params), bar]);
    let new = h.st.doc.edit("Divide", |d| {
        d.shape(
            &ids,
            ShapeOp::Divide,
            ShapeOptions {
                linked: true,
                ..Default::default()
            },
        )
    });
    let of_fill = |h: &Harness| -> Vec<StampPlacement> {
        let all = h.st.doc.design().objects().iter();
        all.filter_map(|o| match &o.kind {
            ObjectKind::Fill { params, .. } => params.stamps.first().cloned(),
            _ => None,
        })
        .collect()
    };
    let before = of_fill(&h);
    assert!(new.is_ok() && before.len() >= 2, "{}", before.len());
    let first = h.st.doc.design().objects()[0].id;
    h.st.doc.edit("Move", |d| {
        d.transform_objects(&[first], &Transform::translate(0.0, 4.0))
    });
    for s in of_fill(&h) {
        assert_eq!(s.center, p(-12.0, 4.0));
    }
}

/// A new column type keeps what it can have.
#[test]
fn a_new_column_type_keeps_stamps_and_looks() {
    let look = Box::new(HandLook {
        along_mm: 0.4,
        ..Default::default()
    });
    let full = SatinParams {
        stamps: vec![stamp(0.0)],
        jagged_mm: 0.5,
        jagged_b_mm: Some(0.0),
        hand_mm: 0.2,
        hand_look: look.clone(),
        ..Default::default()
    };
    for (pattern, stamps) in [
        (ColumnPattern::Raised { layers: 2 }, 1),
        (ColumnPattern::Tatami { stitch_mm: 3.0 }, 1),
        (ColumnPattern::ProgramSplit { scale: 1.0 }, 1),
        (ColumnPattern::EStitch, 0),
    ] {
        let (mut h, ids) = start(vec![column(0.0, full.clone())]);
        assert_eq!(crate::stitch_types::set_column(&mut h.st, &ids, pattern), 1);
        let ObjectKind::Satin { params, .. } = &h.st.doc.design().objects()[0].kind else {
            unreachable!()
        };
        assert_eq!(params.stamps.len(), stamps, "{pattern:?}");
        assert_eq!(
            (params.jagged_b_mm, &params.hand_look),
            (Some(0.0), &look),
            "{pattern:?}"
        );
    }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

/// A drag from `a` out and back to `a`.
fn there_and_back(h: &mut Harness, a: Pos2) {
    h.frame(vec![Event::PointerMoved(a)]);
    h.frame(vec![button(a, true)]);
    for x in [1.0, 40.0, 80.0, 30.0, 0.0] {
        h.frame(vec![Event::PointerMoved(a + Vec2::new(x, 0.0))]);
    }
    h.frame(vec![button(a, false)]);
    h.frame(vec![]);
}

/// A drag that ends where it began leaves no undo step, and the redo steps
/// stay.
#[test]
fn a_drag_there_and_back_leaves_no_step() {
    let spiral = FillParams {
        layout: PatternLayout {
            center: Some(p(6.0, 3.0)),
            ..Default::default()
        },
        ..bare_fill().with_pattern(FillPattern::Spiral)
    };
    let (mut h, ids) = start(vec![fill(0.0, spiral)]);
    h.st.doc.edit("Name", |d| d.name = "x".into());
    h.st.undo();
    let steps = h.st.doc.undo_len();
    let before = h.st.doc.design().clone();
    h.st.set_tool(crate::draw::Tool::PatternLayout);
    h.st.selection.set_all(ids.clone());
    h.frame(vec![]);
    let object = h.st.doc.design().object(ids[0]).unwrap();
    let at = h.screen(object.kind.handles(LayoutPart::Pattern).unwrap().center);
    there_and_back(&mut h, at);
    assert!(h.st.doc.design().same_content(&before));
    assert_eq!(
        (h.st.doc.undo_len(), h.st.doc.can_redo()),
        (steps, true),
        "Pattern Layout"
    );
    h.st.set_tool(crate::draw::Tool::Select);
    h.frame(vec![]);
    let at = h.screen(p(-12.0, 8.0));
    there_and_back(&mut h, at);
    assert!(h.st.doc.design().same_content(&before));
    assert_eq!((h.st.doc.undo_len(), h.st.doc.can_redo()), (steps, true), "Select");
}

/// Pattern Layout with several objects: nothing to drag, but the layers of a
/// blend have one pattern together.
#[test]
fn pattern_layout_with_several_objects() {
    let spiral = || bare_fill().with_pattern(FillPattern::Spiral);
    let (mut h, ids) = start(vec![fill(0.0, spiral()), fill(60.0, spiral())]);
    h.st.set_tool(crate::draw::Tool::PatternLayout);
    h.st.selection.set_all(ids);
    assert!(h.st.layout_object().is_none());

    let (mut h, layers) = blended(fill(0.0, spiral()), 0);
    h.st.set_tool(crate::draw::Tool::PatternLayout);
    h.st.selection.set_all(layers.clone());
    h.frame(vec![]);
    let center = |h: &Harness, id| {
        let o = h.st.doc.design().object(id).unwrap();
        o.kind.handles(LayoutPart::Pattern).unwrap().center
    };
    let at = h.screen(center(&h, layers[0]));
    let steps = h.st.doc.undo_len();
    h.drag(
        PointerButton::Primary,
        at,
        at + Vec2::new(40.0, 0.0),
        Default::default(),
    );
    assert!(center(&h, layers[0]).x > 1.0);
    assert_eq!(center(&h, layers[0]), center(&h, layers[1]));
    assert_eq!(h.st.doc.undo_len(), steps + 1);
}

/// Place Motif: a drag that goes on in another tab places nothing there.
#[test]
fn a_motif_does_not_go_to_another_design() {
    let (mut h, _) = start(vec![fill(0.0, bare_fill())]);
    h.st.place_motif(&Motif::builtin("Wave").unwrap());
    h.frame(vec![]);
    let a = Pos2::new(200.0, 200.0);
    h.frame(vec![Event::PointerMoved(a)]);
    h.frame(vec![button(a, true)]);
    h.frame(vec![Event::PointerMoved(a + Vec2::new(40.0, 20.0))]);
    h.st.open_tab();
    h.frame(vec![button(a + Vec2::new(40.0, 20.0), false)]);
    h.frame(vec![]);
    assert!(h.st.doc.design().objects().is_empty());
}

const ROPE: Rgb = Rgb(10, 200, 90);

fn cord(length: f64) -> ObjectKind {
    ObjectKind::Running {
        path: Path::new().move_to(p(-length / 2.0, 0.0)).line_to(p(length / 2.0, 0.0)),
        params: RunningParams {
            cording: true,
            cord: Box::new(Cord {
                width_mm: 4.0,
                hold_spacing_mm: 8.0,
                name: "Rope".into(),
                color: ROPE,
            }),
            ..Default::default()
        },
    }
}

/// The cord shows in each picture where its line shows: the flat picture of
/// Save Picture (over the line that shows its place), the hoop template and the
/// approval sheet. (The view of a second design is a canvas as the first one.)
#[test]
fn the_cord_shows_in_all_pictures() {
    let (mut h, _) = start(vec![cord(60.0)]);
    let dir = std::env::temp_dir().join(format!("emb-cord-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("cord.png");
    h.st.save_picture.flat = true;
    assert!(h.st.save_picture_to(&file));
    h.st.wait_jobs();
    let png = image::load_from_memory(&std::fs::read(&file).unwrap())
        .unwrap()
        .to_rgba8();
    std::fs::remove_dir_all(&dir).ok();
    // Along the middle of the cord: its color, but where the zigzag is.
    let y = png.height() / 2;
    let row: Vec<_> = (0..png.width()).map(|x| png.get_pixel(x, y).0).collect();
    let cords = row.iter().filter(|c| c[1] > 150 && c[0] < 90).count();
    let red = row.iter().filter(|c| c[0] > 150 && c[1] < 90).count();
    assert!(cords > 5 * red.max(1), "cord {cords}, thread {red}");

    let pages = h.st.hoop_template_pages().unwrap();
    let ops = pages.iter().flat_map(|p| &p.ops);
    let wide = |o: &&emb_render::page::Op| matches!(o, emb_render::page::Op::Line { width_mm, .. } if *width_mm == 4.0);
    assert!(ops.filter(wide).count() > 0);

    let mut data = h.st.current_sheet_data();
    h.st.sheet_picture(&mut data);
    let pic = data.picture.as_ref().unwrap().0.clone();
    let green = pic
        .rgba
        .chunks(4)
        .filter(|c| c[1] > 100 && c[0] < 90 && c[2] < 130)
        .count();
    assert!(green > 200, "the approval sheet: {green}");
}

/// A cord over the cut of two hoopings: a piece in each of them, on the
/// canvas and on the worksheet.
#[test]
fn a_cord_in_two_hoopings_is_two_pieces() {
    let (mut h, _) = start(vec![cord(400.0)]);
    let big = emb_cli::corpus::build("multi-hoop").unwrap();
    h.st.doc.edit("Hoop", |d| {
        d.hoop.selection = big.hoop.selection.clone();
    });
    h.st.auto_layout();
    let views = h.st.hooping_views();
    let with_cord = views
        .iter()
        .filter(|v| v.segments.iter().any(|(s, _)| s.cord.is_some()))
        .count();
    assert!(with_cord >= 2, "{} hoopings", views.len());
    let data = h.st.current_sheet_data();
    let hoopings: Vec<_> = data.cords.iter().map(|c| (c.hooping, c.lines)).collect();
    assert_eq!(hoopings.len(), with_cord, "{hoopings:?}");
    assert!(hoopings.iter().all(|(n, lines)| n.is_some() && *lines == 1));
    let all: f64 = data.cords.iter().map(|c| c.length_mm).sum();
    assert!(all >= 400.0 - 1e-6, "{all}");
}

/// A border trace round an object on a blend: the cut blend stays a blend,
/// with the thread of one object, also after the object moves, and it comes
/// back whole.
#[test]
fn a_border_trace_cuts_all_layers_of_a_blend() {
    let small = |x: f64| ObjectKind::Fill {
        outer: Path::rect(BBox::from_center_size(p(x, 0.0), 8.0, 50.0)),
        holes: vec![],
        params: bare_fill(),
    };
    let spec = |thread| TraceSpec {
        border_mm: 2.0,
        gap_mm: 1.0,
        stitch: TraceStitch::Run,
        thread,
        order: Default::default(),
        place: Default::default(),
    };
    let trace = |h: &mut Harness| {
        h.st.doc.edit("Trace", |d| {
            let t = d.threads[0].id;
            let id = d.add_object(t, small(5.0));
            (id, d.add_border_trace(&[id], spec(t)).unwrap())
        })
    };
    for pattern in [FillPattern::Tatami, FillPattern::Spiral] {
        let params = || FillParams {
            stamps: vec![stamp(-12.0)],
            ..bare_fill().with_pattern(pattern.clone())
        };
        let (mut one, _) = start(vec![fill(0.0, params())]);
        let (mut h, _) = blended(fill(0.0, params()), 0);
        let whole =
            h.st.doc
                .design()
                .objects()
                .iter()
                .map(|o| o.kind.clone())
                .collect::<Vec<_>>();
        let (id, _) = trace(&mut one);
        assert!(id.0 > 0);
        let (id, trace) = trace(&mut h);
        let sizes = |h: &Harness| blends_of(h).iter().map(Vec::len).collect::<Vec<_>>();
        assert_eq!(sizes(&h), [2]);
        let (got, want) = (thread_mm(&h), thread_mm(&one));
        assert!(near(got, want, 0.05), "{pattern:?}: {got} {want}");
        h.st.doc
            .edit("Move", |d| d.transform_objects(&[id], &Transform::translate(-6.0, 0.0)));
        assert_eq!(sizes(&h), [2]);
        h.st.doc.edit("Remove", |d| {
            d.remove_border_trace(trace);
            d.remove_object(id);
        });
        let back =
            h.st.doc
                .design()
                .objects()
                .iter()
                .map(|o| o.kind.clone())
                .collect::<Vec<_>>();
        assert_eq!(back, whole, "{pattern:?}");
    }
}

/// A trim at a stitch in the layer of a blend sews in that layer, and stays
/// one after the knife.
#[test]
fn a_trim_at_a_stitch_stays_in_its_layer() {
    let (mut h, layers) = blended(fill(0.0, bare_fill()), 0);
    let trims = |h: &Harness| {
        let plan = emb_stitch::build_plan(h.st.doc.design(), &Default::default(), &mut Default::default());
        plan.stitches.trim_count()
    };
    let before = trims(&h);
    h.st.doc.edit("Trim", |d| {
        let f = StitchFunction::new(StitchPlace::at(p(10.0, 5.0)), FunctionKind::Trim);
        d.object_mut(layers[1]).unwrap().stitch_functions.push(f);
    });
    assert_eq!(trims(&h), before + 1);
    h.st.selection.set_all(layers);
    h.st.knife(p(2.0, -50.0), p(2.5, 50.0));
    let d = h.st.doc.design();
    let with: Vec<_> = d.objects().iter().filter(|o| !o.stitch_functions.is_empty()).collect();
    assert_eq!(with.len(), 1);
    assert!(with[0].control_bbox().unwrap().max.x > 15.0, "the right piece");
}

/// Reshape of one layer: the other layers and the blend stay, and another
/// blend gives all layers the new shape.
#[test]
fn a_reshaped_layer_stays_in_its_blend() {
    let (mut h, layers) = blended(fill(0.0, bare_fill()), 0);
    h.st.doc.edit("Reshape", |d| {
        if let ObjectKind::Fill { outer, .. } = &mut d.object_mut(layers[0]).unwrap().kind {
            *outer = Path::rect(BBox::from_center_size(p(0.0, 0.0), 40.0, 36.0));
        }
    });
    assert_eq!(blends_of(&h), std::slice::from_ref(&layers));
    h.st.selection.set(layers[1]);
    assert!(h.st.use_blend(&blend::blends()[1], BlendThreads::OfTheBlend));
    let d = h.st.doc.design();
    let boxes: Vec<_> = d.objects().iter().map(|o| o.control_bbox().unwrap().height()).collect();
    assert_eq!(boxes, [36.0, 36.0]);
}

/// Two views: the tools of P31 end with their design. A drag of Pattern
/// Layout or of Place Motif that another design interrupts changes nothing
/// there.
#[test]
fn the_tools_end_with_their_design() {
    use crate::beside::tests::Two;
    for motif in [true, false] {
        let mut t = Two::new();
        let round = |d: &mut emb_model::Design| {
            let id = d.objects()[0].id;
            let o = d.object_mut(id).unwrap();
            let ObjectKind::Fill { params, .. } = &mut o.kind else {
                panic!("the first sample is a fill")
            };
            *params = params.with_pattern(FillPattern::Spiral);
        };
        t.second(round);
        t.st().doc.edit("Spiral", round);
        let id = t.st().doc.design().objects()[0].id;
        let from = t.at(false, 0);
        if motif {
            t.st().place_motif(&Motif::builtin("Wave").unwrap());
        } else {
            t.st().selection.set(id);
            t.st().set_tool(crate::draw::Tool::PatternLayout);
        }
        t.frame(vec![]);
        let before = t.designs();
        t.frame(vec![Event::PointerMoved(from)]);
        t.button(from, true);
        for k in 1..4 {
            t.frame(vec![Event::PointerMoved(from + Vec2::new(12.0 * k as f32, 0.0))]);
        }
        let started = t.st().draw.motif_from.is_some() || matches!(t.st().drag, Some(DragOp::Layout(_)));
        assert!(started, "{motif}");
        t.st().switch_tab(1);
        assert!(t.st().drag.is_none() && t.st().draw.motif_from.is_none());
        for k in 4..8 {
            t.frame(vec![Event::PointerMoved(from + Vec2::new(12.0 * k as f32, 0.0))]);
        }
        t.button(from + Vec2::new(84.0, 0.0), false);
        t.frame(vec![]);
        assert_eq!(t.designs()[1], before[1], "{motif}");
        if motif {
            assert_eq!(t.designs()[0], before[0]);
        }
    }
}

/// The names of the types and the blends of the objects.
fn types(h: &Harness) -> Vec<(&'static str, bool)> {
    let of = |o: &DesignObject| match &o.kind {
        ObjectKind::Fill { params, .. } => params.pattern.name(),
        ObjectKind::Satin { params, .. } => params.pattern.name(),
        k => k.type_name(),
    };
    let d = h.st.doc.design();
    d.objects().iter().map(|o| (of(o), o.blend.is_some())).collect()
}

/// A command on **one** layer of a blend is for all layers: they share the
/// rows of the new type, or the blend is one object, and the message has the
/// real number. (Before, the layer sewed all rows on top of the others.)
#[test]
fn a_new_type_of_one_layer_is_for_the_whole_blend() {
    type Command = (&'static str, bool, fn(&mut Harness));
    let fills: [Command; 9] = [
        ("spiral", true, |h| {
            let ids = h.st.selection.ids().to_vec();
            assert_eq!(crate::stitch_types::set_fill(&mut h.st, &ids, FillPattern::Spiral), 1);
        }),
        ("maze", false, |h| {
            let ids = h.st.selection.ids().to_vec();
            assert_eq!(crate::stitch_types::set_fill(&mut h.st, &ids, FillPattern::Maze), 1);
        }),
        ("motif", true, |h| {
            let ids = h.st.selection.ids().to_vec();
            assert_eq!(h.st.apply_motif(&ids, &Motif::builtin("Wave").unwrap()), 1);
        }),
        ("to satin", true, |h| {
            h.st.convert_vectors(ConvertTo::Satin);
            h.st.poll_convert_job(true);
        }),
        ("to outline", false, |h| h.st.convert_vectors(ConvertTo::Outline)),
        ("to applique", false, |h| {
            h.st.convert_to_applique();
            assert!(h.st.message.starts_with("1 objects"), "{}", h.st.message);
        }),
        ("to stones", false, |h| {
            h.st.convert_to_stones(crate::bling::ToStones::Fill);
            assert!(h.st.message.starts_with("1 objects"), "{}", h.st.message);
        }),
        ("to vectors", false, |h| h.st.convert_to_vectors()),
        ("a script", true, |h| {
            let id = h.st.selection.ids()[0];
            h.st.doc.edit("script", |d| {
                let ObjectKind::Fill { outer, .. } = &d.object(id).unwrap().kind else {
                    unreachable!()
                };
                let new = ObjectKind::Fill {
                    outer: outer.clone(),
                    holes: vec![],
                    params: FillParams::default().with_pattern(FillPattern::Contour),
                };
                d.object_mut(id).unwrap().kind = new;
            });
        }),
    ];
    let columns: [Command; 4] = [
        ("tatami", true, |h| {
            let ids = h.st.selection.ids().to_vec();
            let c = ColumnPattern::Tatami { stitch_mm: 3.0 };
            assert_eq!(crate::stitch_types::set_column(&mut h.st, &ids, c), 1);
        }),
        ("e stitch", false, |h| {
            let ids = h.st.selection.ids().to_vec();
            assert_eq!(
                crate::stitch_types::set_column(&mut h.st, &ids, ColumnPattern::EStitch),
                1
            );
        }),
        ("to fill", true, |h| h.st.convert_vectors(ConvertTo::Fill)),
        ("to center line", false, |h| {
            h.st.convert_to_center_lines();
            assert!(h.st.message.contains(" 1 "), "{}", h.st.message);
        }),
    ];
    let fills = fills.map(|c| (fill(0.0, Default::default()), c));
    let columns = columns.map(|c| (column(0.0, Default::default()), c));
    for (kind, (name, shares, f)) in fills.into_iter().chain(columns) {
        // (Blend 0 has two layers, blend 12 has three.)
        for (n, layer) in [(0, 0), (0, 1), (12, 0), (12, 1), (12, 2)] {
            let name = format!("{name}, blend {n}, layer {layer}");
            let (mut one, _) = start(vec![kind.clone()]);
            f(&mut one);
            let (mut h, layers) = blended(kind.clone(), n);
            let before = h.st.doc.design().clone();
            let steps = h.st.doc.undo_len();
            h.st.doc.take_blend_news();
            h.st.selection.set(layers[layer]);
            f(&mut h);
            h.st.show_refused_change();
            h.st.show_blend_news();
            assert!(!h.st.doc.design().same_content(&before), "{name}");
            let (want, got) = (thread_mm(&one), thread_mm(&h));
            assert!(
                near(got, want, 0.12) || (got - want).abs() < 1.0,
                "{name}: {got} mm, one object {want} mm"
            );
            let now = types(&h);
            let count = if shares { layers.len() } else { 1 };
            assert_eq!(
                now,
                vec![(types(&one)[0].0, shares); count * types(&one).len()],
                "{name}"
            );
            assert_eq!(h.st.message.contains("one object now"), !shares, "{name}");
            // The selection has objects that are there.
            let d = h.st.doc.design();
            assert!(h.st.selection.ids().iter().all(|id| d.object(*id).is_some()), "{name}");
            assert!(!h.st.selection.is_empty(), "{name}");
            if !shares {
                let first = before.object(layers[0]).unwrap().thread;
                assert_eq!(d.objects()[0].thread, first, "{name}: the first color");
            }
            assert_eq!(h.st.doc.undo_len(), steps + 1, "{name}");
            h.st.undo();
            assert!(h.st.doc.design().same_content(&before), "{name}: one undo");
        }
    }
}

/// A locked layer does not change with the others: the program makes no
/// change, and says why.
#[test]
fn a_locked_layer_stops_a_new_type_of_the_blend() {
    for pattern in [FillPattern::Maze, FillPattern::Spiral] {
        for (chosen, locked) in [(0, 1), (1, 0)] {
            let (mut h, l) = blended(fill(0.0, bare_fill()), 0);
            h.st.doc
                .edit("lock", |d| d.object_mut(l[locked]).unwrap().locked = true);
            let before = h.st.doc.design().clone();
            let steps = h.st.doc.undo_len();
            crate::stitch_types::set_fill(&mut h.st, &[l[chosen]], pattern.clone());
            h.st.show_refused_change();
            assert!(h.st.message.contains("locked"), "{}", h.st.message);
            assert!(h.st.notice.is_none());
            assert!(h.st.doc.design().same_content(&before));
            assert_eq!(h.st.doc.undo_len(), steps);
            // Unlocked, it goes on.
            h.st.doc
                .edit("unlock", |d| d.object_mut(l[locked]).unwrap().locked = false);
            crate::stitch_types::set_fill(&mut h.st, &[l[chosen]], pattern.clone());
            assert!(!h.st.doc.is_refused());
            assert!(!h.st.doc.design().same_content(&before));
        }
    }
}

/// A file with one Maze layer in a blend (a version before this rule made
/// it): it opens as it is, the window shows all layers, and each command on the
/// blend takes all of them.
#[test]
fn a_file_with_a_blend_of_two_types_behaves() {
    for (n, odd) in [(0, 0), (0, 1), (12, 1)] {
        let (one, _) = start(vec![fill(0.0, bare_fill())]);
        let one = thread_mm(&one);
        let (h, l) = blended(fill(0.0, bare_fill()), n);
        let mut d = h.st.doc.design().clone();
        let ObjectKind::Fill { params, .. } = &mut d.object_mut(l[odd]).unwrap().kind else {
            unreachable!()
        };
        *params = params.with_pattern(FillPattern::Maze);
        let d = project::from_str(&project::to_string(&d)).unwrap();
        for pick in 0..l.len() {
            let name = format!("blend {n}, maze {odd}, selected {pick}");
            let open = || {
                let mut h = Harness::empty();
                h.st.stitch_tiles.sync = true;
                h.st.doc = Document::new(d.clone());
                h.st.selection.set(l[pick]);
                h
            };
            // A change of another thing leaves it as it is.
            let mut h = open();
            assert_eq!(h.st.selected_blend().unwrap().1, l, "{name}");
            h.st.doc.edit("name", |d| d.notes = "x".into());
            assert_eq!(types(&h), types(&open()), "{name}");
            // Another blend.
            assert!(h.st.use_blend(&blend::blends()[1], BlendThreads::OfTheBlend), "{name}");
            assert_eq!(
                h.st.doc.design().objects().len(),
                blend::blends()[1].layers.len(),
                "{name}"
            );
            let mm = thread_mm(&h);
            assert!(near(mm, one, 0.05), "{name}: {mm} {one}");
            // The knife: two pieces, with no other object below.
            let mut h = open();
            h.st.knife(p(0.5, -50.0), p(0.0, 50.0));
            let mm = thread_mm(&h);
            assert!(mm < one * 1.1, "{name}: knife {mm} {one}");
            let d = h.st.doc.design();
            let half = |o: &std::sync::Arc<DesignObject>| o.control_bbox().unwrap().width() < 25.0;
            assert!(d.objects().iter().all(half), "{name}: knife {:?}", types(&h));
            // A layer that is locked stops both.
            let mut h = open();
            h.st.doc.edit("lock", |d| d.object_mut(l[odd]).unwrap().locked = true);
            let before = h.st.doc.design().clone();
            assert!(!h.st.use_blend(&blend::blends()[1], BlendThreads::OfTheBlend), "{name}");
            h.st.knife(p(0.5, -50.0), p(0.0, 50.0));
            assert!(h.st.doc.design().same_content(&before), "{name}: locked");
            // A layer goes.
            if l.len() > 2 {
                let mut h = open();
                h.st.doc.edit("remove", |d| d.remove_blend_layer(&l, pick));
                let mm = thread_mm(&h);
                assert!(mm < one * 1.1, "{name}: remove {mm} {one}");
            }
        }
    }
}

/// A new type for one piece of one layer of a linked blend, then the object
/// that cuts it moves: no layer comes back as a second full object.
#[test]
fn a_joined_blend_stays_joined_when_its_cutter_moves() {
    for pattern in [FillPattern::Maze, FillPattern::Spiral] {
        let (mut h, _) = blended(fill(0.0, bare_fill()), 0);
        let cutter = h.st.doc.edit("cutter", |d| {
            let t = d.threads[0].id;
            let kind = ObjectKind::Fill {
                outer: Path::rect(BBox::from_center_size(p(0.0, 0.0), 60.0, 6.0)),
                holes: vec![],
                params: bare_fill(),
            };
            let id = d.add_object(t, kind);
            d.remove_overlaps(&[id], 0.0, true).unwrap();
            id
        });
        let piece = h.st.doc.design().objects()[0].id;
        assert_ne!(piece, cutter);
        crate::stitch_types::set_fill(&mut h.st, &[piece], pattern.clone());
        for v in [p(0.0, 3.0), p(0.0, -2.0), p(300.0, 0.0)] {
            h.st.doc.edit("move", |d| {
                d.transform_objects(&[cutter], &Transform::translate(v.x, v.y))
            });
            let d = h.st.doc.design();
            let under = |at: Point| {
                let on = d
                    .objects()
                    .iter()
                    .filter(|o| o.id != cutter && o.control_bbox().is_some_and(|b| b.contains(at)));
                let on: Vec<_> = on.collect();
                let alone = on.iter().filter(|o| o.blend.is_none()).count();
                let blends: std::collections::BTreeSet<_> = on.iter().filter_map(|o| o.blend).collect();
                alone + blends.len()
            };
            assert_eq!(
                (under(p(0.0, 13.0)), under(p(0.0, -13.0))),
                (1, 1),
                "{pattern:?} {v:?}: {:?}",
                types(&h)
            );
        }
    }
}

/// Each piece of a column in a linked Divide keeps its own settings when the
/// link makes the pieces again.
#[test]
fn each_piece_of_a_linked_column_keeps_its_settings() {
    let bar = ObjectKind::Fill {
        outer: Path::rect(BBox::from_center_size(p(2.0, 0.0), 6.0, 20.0)),
        holes: vec![],
        params: bare_fill(),
    };
    let (mut h, ids) = start(vec![column(0.0, bare_column()), bar]);
    let options = ShapeOptions {
        linked: true,
        ..Default::default()
    };
    h.st.doc
        .edit("Divide", |d| d.shape(&ids, ShapeOp::Divide, options))
        .unwrap();
    let link = h.st.doc.design().shape_links[0].clone();
    let cut = link.cuts.iter().find(|c| c.original.id == ids[0]).unwrap();
    let pieces = cut.pieces.clone();
    assert!(pieces.len() >= 2, "{pieces:?}");
    // The angle says the place.
    h.st.doc.edit("Angles", |d| {
        for id in &pieces {
            let o = d.object_mut(*id).unwrap();
            let x = o.control_bbox().unwrap().center().x;
            if let ObjectKind::Fill { params, .. } = &mut o.kind {
                params.angle_deg = 60.0 + x.round();
                params.spacing_mm = if x < 0.0 { 0.5 } else { 0.9 };
            }
        }
    });
    let settings = |h: &Harness| -> Vec<(f64, f64)> {
        let of = |id: &ObjectId| match &h.st.doc.design().object(*id).unwrap().kind {
            ObjectKind::Fill { params, .. } => (params.angle_deg, params.spacing_mm),
            k => panic!("{}", k.type_name()),
        };
        pieces.iter().map(of).collect()
    };
    let want = settings(&h);
    assert_ne!(want[0], want[1]);
    h.st.doc.edit("Again", |d| d.refresh_link(link.id));
    assert_eq!(settings(&h), want);
}

/// All layers of a blend are selected, and the command makes one object of
/// them: the message counts this one object, and not the layers that went.
#[test]
fn the_messages_count_the_objects_that_are_there() {
    type Command = (&'static str, fn(&mut Harness));
    let maze = || fill(80.0, bare_fill().with_pattern(FillPattern::Maze));
    let commands: [Command; 7] = [
        ("1 objects are appliqué", |h| h.st.convert_to_applique()),
        ("1 objects are rhinestones", |h| {
            h.st.convert_to_stones(crate::bling::ToStones::Fill)
        }),
        ("1 of", |h| {
            let ids = h.st.selection.ids().to_vec();
            let n = crate::stitch_types::set_fill(&mut h.st, &ids, FillPattern::Maze);
            h.st.message = format!("{n} of {}", ids.len());
        }),
        ("the color to 1 objects, the stitch settings to 1", |h| {
            let last = h.st.doc.design().objects().last().unwrap().id;
            h.st.copy_properties_from(last);
        }),
        ("applied to 1 objects", |h| h.st.apply_style(0)),
        ("properties applied to 1 objects", |h| h.st.apply_current_properties()),
        ("1 embroidery objects", |h| h.st.convert_vectors(ConvertTo::Outline)),
    ];
    let mut wrong = Vec::new();
    for (want, f) in commands {
        for n in [0, 12] {
            let (mut h, layers) = blended(fill(0.0, bare_fill()), n);
            h.st.doc.edit("Maze", |d| {
                let t = d.threads[0].id;
                let id = d.add_object(t, maze());
                let style = Style::from_objects("s", d.object(id)).unwrap();
                d.styles = vec![style];
                d.current.fill = d.current.fill.with_pattern(FillPattern::Maze);
            });
            h.st.doc.take_blend_news();
            f(&mut h);
            assert_eq!(h.st.doc.design().objects().len(), 2, "{want}");
            if !h.st.message.contains(want) {
                wrong.push(format!("{want}, {} layers: {}", layers.len(), h.st.message));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
