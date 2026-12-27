//! The probe of the audit of P30 (`docs/design/roadmap.md`, "Audit of
//! P30"): random copies, arrangements, offsets, shapes and sections on
//! random designs, with undo, the file of the project and the stitches.
//! `P30_RUNS=<number> cargo test --release -p emb-app p30_probe` tries more.

use std::collections::HashSet;

use eframe::egui::Modifiers;
use emb_geom::region::Join;
use emb_geom::{BBox, Path, Point};
use emb_model::shape_library::{LibShape, ShapeMake};
use emb_model::{Design, FunctionKind, LineSides, ObjectKind, OffsetMake, OffsetTogether, Rgb, StitchPlace, TraceSpec};

use crate::arrangements::{ArrangeKind, ArrangeWindow};
use crate::draw::Tool;
use crate::sections::{ColumnSide, SectionType};
use crate::test_util::Harness;

struct Random(u64);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as f64 / (1u64 << 31) as f64
    }

    fn of(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }

    fn upto(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n.saturating_sub(1))
    }

    fn yes(&mut self) -> bool {
        self.next() < 0.5
    }

    fn point(&mut self) -> Point {
        Point::new(self.of(-50.0, 50.0), self.of(-50.0, 50.0))
    }

    /// A length, at times a wrong one.
    fn length(&mut self, wrong: bool) -> f64 {
        const WRONG: [f64; 6] = [0.0, -7.0, 1e9, -1e300, f64::NAN, f64::INFINITY];
        if wrong && self.next() < 0.3 {
            WRONG[self.upto(WRONG.len())]
        } else {
            self.of(0.2, 25.0)
        }
    }
}

fn trace(thread: emb_model::ThreadId) -> TraceSpec {
    TraceSpec {
        border_mm: 2.0,
        gap_mm: 1.0,
        stitch: Default::default(),
        thread,
        place: Default::default(),
        order: Default::default(),
    }
}

/// What must hold in each design.
fn check(d: &Design, what: &str) {
    let ids: HashSet<_> = d.objects().iter().map(|o| o.id).collect();
    assert_eq!(ids.len(), d.objects().len(), "{what}: two objects with one id");
    for o in d.objects() {
        for f in &o.stitch_functions {
            if let FunctionKind::Object { id } = &f.kind {
                assert!(ids.contains(id), "{what}: the object of a stop is not there");
            }
        }
    }
    for t in &d.border_traces {
        assert!(t.objects.iter().all(|i| ids.contains(i)), "{what}: a trace of nothing");
    }
    assert_eq!(emb_model::project::out_of_range(d, None), None, "{what}");
    let text = emb_model::project::to_string(d);
    let back = emb_model::project::from_str(&text).unwrap_or_else(|e| panic!("{what}: {e}"));
    assert_eq!(emb_model::project::to_string(&back), text, "{what}: the file");
}

fn random_design(h: &mut Harness, r: &mut Random) {
    h.st.doc.edit("probe", |d| {
        let threads = [d.add_thread("a", Rgb(200, 0, 0)), d.add_thread("b", Rgb(0, 0, 200))];
        for _ in 0..1 + r.upto(4) {
            let (a, b) = (r.point(), r.point());
            let kind = match r.upto(4) {
                0 | 1 => ObjectKind::Fill {
                    outer: Path::rect(BBox::from_points([a, b, a + Point::new(3.0, 3.0)]).unwrap()),
                    holes: Vec::new(),
                    params: Default::default(),
                },
                2 => ObjectKind::Running {
                    path: Path::through_points(&[(a, r.yes()), (r.point(), true), (b, false)], r.yes()),
                    params: Default::default(),
                },
                _ => ObjectKind::Satin {
                    geometry: emb_model::SatinGeometry::from_centerline(&Path::new().move_to(a).line_to(b), 3.0),
                    params: Default::default(),
                },
            };
            d.add_object(threads[r.upto(2)], kind);
        }
        let ids: Vec<_> = d.objects().iter().map(|o| o.id).collect();
        if ids.len() > 1 && r.yes() {
            let g = d.new_group_id();
            for id in &ids[..2] {
                d.object_mut(*id).unwrap().group = Some(g);
            }
        }
        if ids.len() > 2 && r.yes() {
            let at = d.object(ids[0]).unwrap().control_bbox().unwrap().center();
            d.insert_into(ids[0], StitchPlace::at(at), &ids[2..3]);
        } else if r.yes() {
            d.add_border_trace(&ids[..1], trace(threads[0])).ok();
        }
    });
}

fn arrange(r: &mut Random, wrong: bool) -> ArrangeWindow {
    let mut w = ArrangeWindow {
        kind: [
            ArrangeKind::Mirror,
            ArrangeKind::Array,
            ArrangeKind::Wreath,
            ArrangeKind::Kaleidoscope,
        ][r.upto(4)],
        mirror_h: r.yes(),
        mirror_v: r.yes(),
        mirror_gap_mm: r.length(wrong),
        rows: 1 + r.upto(4) as u32,
        columns: 1 + r.upto(4) as u32,
        gap_x_mm: r.length(wrong) - 8.0,
        gap_y_mm: r.length(wrong) - 8.0,
        count: 1 + r.upto(9) as u32,
        radius_mm: r.length(wrong),
        oval: r.yes(),
        across_mm: r.length(wrong),
        upright: r.yes(),
        merge: r.yes(),
        ..Default::default()
    };
    w.ways.by_centers = r.yes();
    w.ways.shift_mm = r.length(wrong);
    w.ways.mirror_h = r.yes();
    w.ways.mirror_v = r.yes();
    if wrong && r.next() < 0.1 {
        (w.rows, w.columns, w.count) = (u32::MAX, u32::MAX, u32::MAX);
    }
    w
}

/// One random work of the phase. Returns its name.
fn work(h: &mut Harness, r: &mut Random, wrong: bool) -> String {
    let ids: Vec<_> = h.st.doc.design().objects().iter().map(|o| o.id).collect();
    h.st.set_tool(Tool::Select);
    let some: Vec<_> = ids.iter().copied().filter(|_| r.next() < 0.7).collect();
    h.st.selection.set_all(some);
    match r.upto(7) {
        0 => {
            h.st.duplicate_selection();
            h.st.copy_again();
            "copies".into()
        }
        1 => {
            let w = arrange(r, wrong);
            h.st.arrange_selection(&w.arrangement(), w.merge);
            format!("{w:?}")
        }
        2 | 3 => {
            let sides = [LineSides::Left, LineSides::Right, LineSides::Both];
            let w = &mut h.st.artwork;
            w.beside = r.yes().then(|| sides[r.upto(3)]);
            w.spec.distance_mm = r.length(wrong) * if r.yes() { 1.0 } else { -1.0 };
            w.spec.count = 1 + r.upto(4) as u32;
            w.spec.spacing_mm = r.length(wrong);
            w.spec.corners = [Join::Round, Join::Miter, Join::Bevel][r.upto(3)];
            w.spec.make = [OffsetMake::Line, OffsetMake::Vector][r.upto(2)];
            w.spec.together = [OffsetTogether::Joined, OffsetTogether::Apart, OffsetTogether::Trimmed][r.upto(3)];
            let text = format!("{:?} {:?}", w.spec, w.beside);
            h.st.add_offsets();
            text
        }
        4 => {
            let d = &mut h.st.settings.defaults;
            d.library.shape = LibShape::ALL[r.upto(LibShape::ALL.len())];
            d.library.make = [ShapeMake::Line, ShapeMake::Column, ShapeMake::Fill, ShapeMake::Artwork][r.upto(4)];
            d.column_width_mm = r.length(wrong);
            let text = format!("{:?} {}", d.library, d.column_width_mm);
            h.st.set_tool(Tool::LibraryShape);
            h.st.click_library_shape(r.point());
            text
        }
        5 => {
            h.st.set_tool(Tool::Sections);
            let types: Vec<_> = (0..4).map(|_| SectionType::ALL[r.upto(6)]).collect();
            for t in &types {
                h.st.settings.defaults.column_side =
                    [ColumnSide::Left, ColumnSide::Center, ColumnSide::Right][r.upto(3)];
                h.st.settings.defaults.column_width_mm = r.length(wrong);
                for _ in 0..r.upto(4) {
                    let p = (r.point(), r.yes());
                    h.st.draw.points.push(p);
                }
                let d = h.st.settings.defaults.clone();
                h.st.draw.end_section(&d);
                h.st.settings.defaults.section = *t;
            }
            h.st.finish_drawing();
            format!("{types:?}")
        }
        _ => {
            h.st.set_tool(Tool::ColumnC);
            let d = &mut h.st.settings.defaults;
            d.column_side = [ColumnSide::Left, ColumnSide::Right][r.upto(2)];
            d.column_corner = [emb_model::Corner::Mitre, emb_model::Corner::Cap, emb_model::Corner::Lap][r.upto(3)];
            d.column_width_mm = r.length(wrong);
            let text = format!("column {:?} {}", d.column_side, d.column_width_mm);
            h.st.draw.points = (0..2 + r.upto(5)).map(|_| (r.point(), r.yes())).collect();
            h.st.finish_drawing();
            text
        }
    }
}

#[test]
fn random_work_with_undo_and_files() {
    let runs = std::env::var("P30_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);
    for run in 0..runs {
        let mut r = Random(run * 7919 + 13);
        let mut h = Harness::empty();
        random_design(&mut h, &mut r);
        check(h.st.doc.design(), "the start");
        let wrong = run % 2 == 1;
        for step in 0..4 {
            let before = emb_model::project::to_string(h.st.doc.design());
            let state = h.st.doc.state_id();
            let settings = h.st.settings.clone();
            let what = format!("run {run}, step {step}: {}", work(&mut h, &mut r, wrong));
            check(h.st.doc.design(), &what);
            let after = emb_model::project::to_string(h.st.doc.design());
            let changed = h.st.doc.state_id() != state;
            assert!(changed || after == before, "{what}: a change with no step");
            assert!(!changed || after != before, "{what}: a step with no change");
            if changed {
                let copies = what.contains("copies");
                h.st.doc.undo();
                if copies {
                    h.st.doc.undo();
                }
                assert_eq!(emb_model::project::to_string(h.st.doc.design()), before, "{what}: undo");
                h.st.doc.redo();
                if copies {
                    h.st.doc.redo();
                }
                assert_eq!(emb_model::project::to_string(h.st.doc.design()), after, "{what}: redo");
            }
            h.st.settings = settings;
        }
        if run % 6 < 2 {
            let d = h.st.doc.design();
            let plan = emb_stitch::build_plan(d, &emb_stitch::PlanOptions::default(), &mut Default::default());
            assert!(plan.stitches.records.iter().all(|s| s.pos.is_finite()), "run {run}");
        }
    }
}

/// A drag with Ctrl on a design with all links, then the same again.
#[test]
fn a_copy_of_a_copy_keeps_the_links() {
    let mut h = Harness::empty();
    let a = crate::test_util::rect_at(&mut h, 0.0);
    h.st.doc.edit("t", |d| {
        let t = d.objects()[0].thread;
        d.add_border_trace(&[a], trace(t)).unwrap();
    });
    let map = h.map();
    let at = |x: f64| map.to_screen(Point::new(x, 10.0));
    h.st.select_all();
    let key = Modifiers::COMMAND;
    crate::manipulate::begin_drag(&mut h.st, &map, at(10.0), key);
    crate::manipulate::update_drag(&mut h.st, &map, at(60.0), key);
    crate::manipulate::end_drag(&mut h.st, &map);
    h.st.copy_again();
    let d = h.st.doc.design();
    check(d, "the copies");
    assert_eq!(d.border_traces.len(), 3);
}

/// Writes a project with each shape of the library as a line, a column and
/// a fill, and columns to one side and sections, to look at:
/// `P30_SHEET=<file.embproj> cargo test -p emb-app shape_sheet -- --ignored`.
#[test]
#[ignore = "writes a file to look at"]
fn write_shape_sheet() {
    let Ok(file) = std::env::var("P30_SHEET") else { return };
    let mut h = Harness::empty();
    let place = |i: usize, make: usize| {
        let (column, row) = ((i % 13) as f64, (i / 13 * 3 + make) as f64);
        Point::new(column * 26.0 - 160.0, row * 26.0 - 160.0)
    };
    for (i, &shape) in LibShape::ALL.iter().enumerate() {
        for (k, make) in [ShapeMake::Line, ShapeMake::Column, ShapeMake::Fill]
            .into_iter()
            .enumerate()
        {
            let d = &h.st.settings.defaults;
            let b = shape.own_box(place(i, k), 21.0);
            let kind = emb_model::shape_library::object(
                shape,
                b,
                make,
                &h.st.doc.design().current,
                d.safe_width_mm().min(2.0),
                Rgb(0, 0, 0),
            );
            h.st.add_drawn(kind.unwrap());
        }
    }
    let y = 165.0;
    let zig = |x: f64| -> Vec<(Point, bool)> {
        vec![
            (Point::new(x, y), false),
            (Point::new(x + 15.0, y - 12.0), false),
            (Point::new(x + 25.0, y), true),
            (Point::new(x + 40.0, y - 8.0), true),
            (Point::new(x + 50.0, y), false),
        ]
    };
    for (k, side) in [ColumnSide::Left, ColumnSide::Center, ColumnSide::Right]
        .into_iter()
        .enumerate()
    {
        h.st.set_tool(Tool::ColumnC);
        h.st.settings.defaults.column_side = side;
        h.st.draw.points = zig(-160.0 + 60.0 * k as f64);
        h.st.finish_drawing();
        h.st.set_tool(Tool::Line);
        h.st.draw.points = zig(-160.0 + 60.0 * k as f64);
        h.st.finish_drawing();
    }
    for (k, side) in [ColumnSide::Center, ColumnSide::Right].into_iter().enumerate() {
        h.st.set_tool(Tool::Sections);
        h.st.settings.defaults.column_side = side;
        let types = [
            SectionType::Run,
            SectionType::Satin,
            SectionType::EStitch,
            SectionType::Zigzag,
        ];
        let points = zig(30.0 + 60.0 * k as f64);
        h.st.draw.points.push(points[0]);
        for (p, t) in points[1..].iter().zip(types) {
            h.st.settings.defaults.section = t;
            h.st.draw.points.push(*p);
            let d = h.st.settings.defaults.clone();
            h.st.draw.end_section(&d);
        }
        h.st.finish_drawing();
    }
    let d = h.st.doc.design();
    emb_model::project::save(d, std::path::Path::new(&file)).unwrap();
}
