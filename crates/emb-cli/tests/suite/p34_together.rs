//! Stones with the other parts of the program (the second review of P34):
//! colorways, groups, copies, other designs, arrangements, linked objects,
//! machine files, the worksheet and hoopings.

use emb_geom::{BBox, Path, Point, Transform};
use emb_model::arrange::{Arrangement, WreathWays};
use emb_model::bling::{BlingFill, PlacedStone, StoneChange};
use emb_model::stone_font::StoneText;
use emb_model::{Bling, BlingLayout, Design, FillParams, ObjectId, ObjectKind, Rgb, RunningParams, Stone, StoneShape};

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn stone(shape: StoneShape) -> Stone {
    Stone {
        width_mm: 3.0,
        length_mm: 5.0,
        ..Stone::default().with_shape(shape)
    }
}

/// One object of each layout, each with a moved, a turned, a removed and a
/// recolored stone.
fn stones() -> Vec<Bling> {
    let area = Path::ellipse(p(10.0, 5.0), 22.0, 14.0);
    let line = Path::new()
        .move_to(p(-30.0, -20.0))
        .line_to(p(5.0, -28.0))
        .line_to(p(30.0, -20.0));
    let fill = |fill| BlingLayout::Fill {
        outer: area.clone(),
        holes: vec![Path::ellipse(p(10.0, 5.0), 5.0, 4.0)],
        fill,
    };
    let layouts = [
        BlingLayout::Stones {
            points: (0..8).map(|k| p(f64::from(k) * 6.0, f64::from(k % 3) * 7.0)).collect(),
        },
        BlingLayout::Run { path: line },
        fill(BlingFill::Rows { angle_deg: 25.0 }),
        fill(BlingFill::Rings),
        BlingLayout::Text(StoneText::new("Ab", p(3.0, 4.0))),
    ];
    let mut out = Vec::new();
    for layout in layouts {
        for shape in [StoneShape::Round, StoneShape::Drop] {
            let mut b = Bling::new(stone(shape), layout.clone());
            b.turn_deg = 20.0;
            let at: Vec<Point> = b.laid().iter().map(|s| s.laid).collect();
            assert!(at.len() >= 8, "{}", at.len());
            b.edit_stones(&at[1..2], &StoneChange::Move(p(0.4, -0.7)));
            b.edit_stones(&at[3..4], &StoneChange::Turn(30.0));
            b.edit_stones(&at[4..5], &StoneChange::Remove);
            let mut other = stone(StoneShape::Triangle);
            (other.color, other.name) = (Rgb(9, 8, 7), "Mine".into());
            b.edit_stones(&at[6..7], &StoneChange::Stone(other));
            out.push(b);
        }
    }
    out
}

fn design_with(b: &Bling) -> (Design, ObjectId) {
    let mut d = Design::new("t");
    let t = d.add_thread("Stones", Rgb(1, 2, 3));
    let id = d.add_object(t, ObjectKind::Bling(Box::new(b.clone())));
    (d, id)
}

fn of(d: &Design, id: ObjectId) -> Vec<PlacedStone> {
    // Alone, so that no stone of another object is in its way.
    let mut one = Design::new("one");
    let t = one.add_thread("t", Rgb(0, 0, 0));
    one.add_object(t, d.object(id).unwrap().kind.clone());
    one.stones()
}

/// The stones `b` are the stones `a` moved by `t`: the same number, kinds,
/// places and outlines.
fn same_moved(a: &[PlacedStone], b: &[PlacedStone], t: &Transform, what: &str) {
    assert_eq!(a.len(), b.len(), "{what}: the number of stones");
    for s in a {
        let at = t.apply(s.at);
        let o = (b.iter())
            .min_by(|x, y| x.at.distance(at).total_cmp(&y.at.distance(at)))
            .unwrap();
        assert!(o.at.distance(at) < 1e-3, "{what}: {at:?} {:?}", o.at);
        assert_eq!(s.stone, o.stone, "{what}");
        let ring = o.outline();
        for q in s.outline() {
            let q = t.apply(q);
            let far = (0..ring.len())
                .map(|k| q.distance_to_segment(ring[k], ring[(k + 1) % ring.len()]))
                .fold(f64::MAX, f64::min);
            assert!(far < 0.02, "{what}: {far}");
        }
    }
}

#[test]
fn a_copy_has_the_same_stones_in_each_way_to_copy() {
    for (i, b) in stones().iter().enumerate() {
        let (d, id) = design_with(b);
        let first = of(&d, id);
        let ways = [
            Transform::translate(31.7, -12.3),
            Transform::rotate_deg(90.0),
            Transform::rotate_deg(33.0).then(Transform::translate(5.1, 60.0)),
            Transform::scale(-1.0, 1.0),
            Transform::scale(1.0, -1.0).then(Transform::rotate_deg(71.0)),
        ];
        let mut c = d.clone();
        for (t, new) in ways.iter().zip(c.copies_of(&[id], &ways)) {
            same_moved(&first, &of(&c, new[0]), t, &format!("{i} copy {t:?}"));
        }
        same_moved(&first, &of(&c, id), &Transform::IDENTITY, "the original stays");
        // To another design, that has other colors and stones of its own.
        for t in &ways {
            let (mut other, _) = design_with(&stones()[(i + 3) % 10]);
            other.add_thread("Other", Rgb(200, 0, 0));
            let new = other.copies_from(&d, &[id], t);
            same_moved(&first, &of(&other, new[0]), t, &format!("{i} other design"));
        }
        let (mut other, _) = design_with(&stones()[(i + 1) % 10]);
        let objects: Vec<_> = d.objects().iter().map(|o| (**o).clone()).collect();
        let new = other.paste_objects(&objects, &d.threads);
        same_moved(&first, &of(&other, new[0]), &Transform::IDENTITY, "paste");
        // The repeats.
        for a in [
            Arrangement::MirrorMerge {
                horizontal: true,
                vertical: true,
                gap_mm: 3.0,
            },
            Arrangement::Array {
                rows: 2,
                columns: 3,
                gap_x_mm: 2.0,
                gap_y_mm: 2.0,
                ways: Default::default(),
            },
            Arrangement::Wreath {
                count: 5,
                radius_mm: 60.0,
                ways: WreathWays::default(),
            },
            Arrangement::Kaleidoscope {
                count: 6,
                radius_mm: 60.0,
            },
        ] {
            let mut c = d.clone();
            let sets = c.arrange_copies(&[id], &a);
            assert!(!sets.is_empty());
            for s in &sets {
                assert_eq!(of(&c, s[0]).len(), first.len(), "{i} {a:?}");
            }
            let text = emb_model::project::to_string(&c);
            assert_eq!(emb_model::project::from_str(&text).unwrap().stones(), c.stones());
        }
    }
}

#[test]
fn a_group_and_the_colorways_leave_the_stones() {
    let mut d = Design::new("t");
    let t = d.add_thread("Stones", Rgb(1, 2, 3));
    let red = d.add_thread("Red", Rgb(200, 0, 0));
    let mut ids: Vec<ObjectId> = (stones().into_iter())
        .map(|b| d.add_object(t, ObjectKind::Bling(Box::new(b))))
        .collect();
    ids.push(d.add_object(
        red,
        ObjectKind::Running {
            path: Path::rect(BBox::new(p(-50.0, -50.0), p(50.0, 50.0))),
            params: RunningParams::default(),
        },
    ));
    for id in &ids {
        d.object_mut(*id).unwrap().group = Some(1);
    }
    let first: Vec<_> = ids[..10].iter().map(|id| of(&d, *id)).collect();
    let all = d.stones();
    let to = Transform::translate(-20.0, 0.0)
        .then(Transform::rotate_deg(47.0))
        .then(Transform::translate(11.0, 3.0));
    let mut moved = d.clone();
    moved.transform_objects(&ids, &to);
    for (id, a) in ids.iter().zip(&first) {
        same_moved(a, &of(&moved, *id), &to, "group");
    }
    assert_eq!(moved.stones().len(), all.len(), "the overlaps are the same");
    // A colorway changes threads. The stones have their own color, and it
    // stays in all colorways and after a merge of the threads.
    let mut c = d.clone();
    c.add_colorway("Night");
    for t in &mut c.threads {
        t.color = Rgb(0, 0, 90);
    }
    assert_eq!(c.stones(), all);
    assert!(c.switch_colorway(0));
    assert_eq!(c.stones(), all);
    assert!(c.switch_colorway(1));
    let back = emb_model::project::from_str(&emb_model::project::to_string(&c)).unwrap();
    assert_eq!(back.stones(), all);
}

/// A run, a fill and a run, with or without stones before, between and after.
fn sewn(with_stones: bool) -> Design {
    let mut d = Design::new("Rose");
    d.notes = "x".into();
    let red = d.add_thread("Red", Rgb(200, 0, 0));
    let blue = d.add_thread("Blue", Rgb(0, 0, 200));
    let gold = d.add_thread("Gold", Rgb(200, 180, 0));
    let mut all = stones().into_iter().cycle();
    let mut put = |d: &mut Design, t| {
        let b = all.next().unwrap();
        if with_stones {
            d.add_object(t, ObjectKind::Bling(Box::new(b)));
        }
    };
    let line = |x: f64| ObjectKind::Running {
        path: Path::new().move_to(p(x, -20.0)).line_to(p(x + 3.0, 20.0)),
        params: RunningParams::default(),
    };
    put(&mut d, gold);
    d.add_object(red, line(-25.0));
    put(&mut d, blue);
    d.add_object(red, line(-15.0));
    put(&mut d, gold);
    d.add_object(
        blue,
        ObjectKind::Fill {
            outer: Path::rect(BBox::new(p(-5.0, -10.0), p(12.0, 10.0))),
            holes: vec![],
            params: FillParams::default(),
        },
    );
    put(&mut d, red);
    d.add_object(blue, line(20.0));
    d.add_object(red, line(26.0));
    put(&mut d, gold);
    d
}

fn options(formats: &[&str]) -> emb_cli::OutputOptions {
    emb_cli::OutputOptions {
        formats: formats.iter().map(|s| s.to_string()).collect(),
        worksheet: true,
        approval: false,
        colorways: false,
        films: false,
        picture: false,
        svg: false,
        paper: emb_render::page::Paper::A4,
        fabric: None,
        barcode: emb_render::barcode::BarcodeKind::None,
        stone_template: true,
        stone_clearance_mm: emb_model::bling::DEFAULT_CLEARANCE_MM,
        stone_files: Default::default(),
        pattern: false,
        flat_picture: false,
        picture_dpi: emb_cli::DEFAULT_DPI,
        clear_picture: false,
        sewout_gif: false,
        replace: true,
    }
}

/// The machine files of a design with stones are, byte for byte, those of the
/// design with no stones: no stitch, no stop, no color.
#[test]
fn stones_are_not_in_a_machine_file() {
    // Some formats have the time in seconds: the two can be of two seconds.
    let other: Vec<&str> = (0..5)
        .map(|_| other_machine_file())
        .find(|o| o.is_empty())
        .unwrap_or_else(other_machine_file);
    assert!(other.is_empty(), "{other:?}: another file with stones");
}

/// The formats with another file for the design with stones.
fn other_machine_file() -> Vec<&'static str> {
    let dir = std::env::temp_dir().join(format!("emb-stones-machine-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut data = Vec::new();
    for with in [false, true] {
        let to = dir.join(format!("{with}"));
        std::fs::create_dir_all(&to).unwrap();
        let from = dir.join("Rose.embproj");
        emb_model::project::save(&sewn(with), &from).unwrap();
        let (_, d) = emb_cli::output(&from, &to, None, &options(&emb_formats::WRITE_EXTENSIONS)).unwrap();
        data.push(d);
    }
    let read = |with: bool, ext: &str| std::fs::read(dir.join(format!("{with}/Rose.{ext}"))).unwrap();
    let other = (emb_formats::WRITE_EXTENSIONS.into_iter())
        .filter(|ext| read(true, ext) != read(false, ext))
        .collect();
    std::fs::remove_dir_all(dir).ok();
    let (a, b) = (&data[0], &data[1]);
    assert_eq!((a.stitches, a.trims, a.stops), (b.stitches, b.trims, b.stops));
    assert_eq!(a.colors.len(), 3);
    assert_eq!(b.colors.len(), 3);
    assert_eq!(a.size, b.size);
    assert!(a.stones.is_empty() && !b.stones.is_empty());
    let n: usize = b.stone_counts.iter().map(|c| c.2).sum();
    assert_eq!(n, sewn(true).stones().len());
    assert!(!b.process_steps.is_empty());
    other
}

/// Each file says that the stones are not in it.
#[test]
fn each_machine_file_says_that_it_has_no_stones() {
    for ext in emb_formats::WRITE_EXTENSIONS {
        let notes = |with| emb_formats::file_notes(ext, &sewn(with), None);
        assert!(notes(false).is_empty(), "{ext}");
        let n = sewn(true).stones().len().to_string();
        let told = notes(true);
        assert_eq!(told.len(), 1, "{ext}: {told:?}");
        assert!(
            told[0].contains(&n) && told[0].contains(&ext.to_uppercase()),
            "{told:?}"
        );
    }
}

/// The commands for the sew order count no color for the stones.
#[test]
fn stones_change_no_order() {
    let opts = emb_stitch::PlanOptions::default();
    let plan = |d: &Design| emb_stitch::build_plan(d, &opts, &mut Default::default());
    type Order = fn(&mut Design);
    let orders: [(&str, Order); 4] = [
        ("as it is", |_| ()),
        ("fewer colors", |d| {
            d.optimize_color_changes();
        }),
        ("by color", |d| {
            d.group_by_color();
        }),
        ("less travel", |d| {
            let order = emb_stitch::order::optimized_order(d, &mut Default::default());
            d.sequence_in_order(&order);
        }),
    ];
    for (name, f) in orders {
        let [mut a, mut b] = [sewn(false), sewn(true)];
        f(&mut a);
        f(&mut b);
        let (a, b) = (plan(&a), plan(&b));
        assert_eq!(a.stitches.threads.len(), b.stitches.threads.len(), "{name}");
        assert_eq!(a.stitches.stitch_count(), b.stitches.stitch_count(), "{name}");
    }
}
