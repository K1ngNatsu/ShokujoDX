//! The probes of phase P29 (pictures and appliqué). They write pictures
//! and files to look at, so they do not run with the other tests:
//!
//! `P29_OUT=<folder> cargo test --release -p emb-cli --test p29_probe --
//! --ignored --nocapture`

use std::path::PathBuf;

use emb_geom::{BBox, Path, Point};
use emb_model::applique::Cover;
use emb_model::{AppliqueParams, AppliquePiece, Design, ObjectKind, Rgb, project};

fn folder() -> PathBuf {
    let dir = std::env::var_os("P29_OUT").map_or_else(|| std::env::temp_dir().join("p29"), PathBuf::from);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A shape with a sharp point, a round side, a corner into the shape and
/// two holes.
fn shape() -> AppliquePiece {
    let p = Point::new;
    let outer = Path::new()
        .move_to(p(0.0, 0.0))
        .line_to(p(40.0, 0.0))
        .line_to(p(26.0, 14.0))
        .cubic_to(p(44.0, 14.0), p(44.0, 40.0), p(26.0, 40.0))
        .line_to(p(18.0, 60.0))
        .line_to(p(10.0, 40.0))
        .line_to(p(0.0, 40.0))
        .close();
    let holes = vec![
        Path::ellipse(p(28.0, 27.0), 5.0, 5.0),
        Path::rect(BBox::new(p(5.0, 15.0), p(15.0, 27.0))),
    ];
    AppliquePiece::new(outer, holes)
}

#[test]
#[ignore = "writes pictures to look at"]
fn covers() {
    let dir = folder();
    for k in Cover::ALL {
        let mut params = AppliqueParams {
            fabric: Some(Rgb(60, 110, 170)),
            ..Default::default()
        };
        params.set_cover_kind(k);
        if params.cover_edge.is_some() {
            params.cover_outside_mm = 0.4;
        }
        let mut d = Design::new(k.name());
        let t = d.add_thread("yellow", Rgb(250, 200, 60));
        d.background = Some(Rgb(235, 230, 220));
        d.add_object(
            t,
            ObjectKind::Applique {
                pieces: vec![shape()],
                params,
            },
        );
        let name = k.name().replace(' ', "-").to_lowercase();
        std::fs::write(dir.join(format!("cover-{name}.embproj")), project::to_string(&d)).unwrap();
    }
}

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = (self.0.wrapping_mul(6364136223846793005)).wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn below(&mut self, n: usize) -> usize {
        self.next() as usize % n.max(1)
    }

    fn yes(&mut self) -> bool {
        self.below(2) == 0
    }

    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * (self.next() as f64 / (1u64 << 31) as f64)
    }

    /// A length, sometimes a wrong one.
    fn length(&mut self, a: f64, b: f64) -> f64 {
        const WRONG: [f64; 6] = [0.0, -1.0, 1e-300, 1e300, -1e300, 1e6];
        match self.below(4) {
            0 => WRONG[self.below(WRONG.len())],
            _ => self.between(a, b),
        }
    }
}

/// A closed shape with straight and round sides, some of it very narrow.
fn blob(r: &mut Random, c: Point, size: f64) -> Path {
    let n = 3 + r.below(7);
    let at = |r: &mut Random, k: usize| {
        let a = std::f64::consts::TAU * k as f64 / n as f64;
        let d = size * r.between(0.1, 1.0);
        c + Point::new(d * emb_geom::math::cos(a), d * emb_geom::math::sin(a))
    };
    let mut p = Path::new().move_to(at(r, 0));
    for k in 1..n {
        let to = at(r, k);
        p = if r.below(3) == 0 {
            let (a, b) = (at(r, k), at(r, k));
            p.cubic_to(a, b, to)
        } else {
            p.line_to(to)
        };
    }
    if r.below(6) == 0 { p } else { p.close() }
}

/// An appliqué with only the settings of before P29.
fn old_applique(r: &mut Random) -> ObjectKind {
    use emb_model::{ColumnPattern, applique::TackDown};
    let pieces = (0..1 + r.below(4))
        .map(|k| {
            let c = Point::new(r.between(-40.0, 40.0), r.between(-40.0, 40.0));
            let size = r.between(5.0, 30.0);
            let holes = if r.yes() {
                vec![blob(r, c, size * 0.3)]
            } else {
                Vec::new()
            };
            let mut p = AppliquePiece::new(blob(r, c, size), holes);
            p.layer = (k % 3) as u8 * r.below(2) as u8;
            p.open_edges = (0..r.below(3)).map(|_| r.below(6)).collect();
            p.fabric = r.yes().then_some(Rgb(9, 90, 30));
            p
        })
        .collect();
    let mut params = AppliqueParams {
        placement: r.below(4) > 0,
        placement_stitch_mm: r.between(1.0, 4.0),
        tack_down: [TackDown::Run, TackDown::Zigzag, TackDown::None][r.below(3)],
        tack_inset_mm: r.between(0.0, 2.0),
        trim_stop: r.below(4) > 0,
        cover: r.below(5) > 0,
        cover_width_mm: r.between(1.0, 6.0),
        cover_outside_mm: r.between(0.0, 2.0),
        ..Default::default()
    };
    params.cover_satin.spacing_mm = r.between(0.3, 1.0);
    params.cover_satin.pattern = [
        ColumnPattern::Satin,
        ColumnPattern::Satin,
        ColumnPattern::Zigzag,
        ColumnPattern::EStitch,
        ColumnPattern::Raised { layers: 3 },
    ][r.below(5)];
    ObjectKind::Applique { pieces, params }
}

fn old_design(r: &mut Random) -> Design {
    let mut d = Design::new("old");
    let threads = [d.add_thread("a", Rgb(200, 0, 0)), d.add_thread("b", Rgb(0, 0, 200))];
    for _ in 0..1 + r.below(3) {
        let kind = if r.below(4) == 0 {
            ObjectKind::Fill {
                outer: blob(r, Point::ZERO, 25.0),
                holes: Vec::new(),
                params: Default::default(),
            }
        } else {
            old_applique(r)
        };
        let id = d.add_object(threads[r.below(2)], kind);
        if let Some(o) = d.object_mut(id) {
            o.functions.stop = r.below(4) == 0;
        }
    }
    d.hoop.selection = emb_model::HoopSelection::Preset {
        id: "medium_130x180".into(),
    };
    d.hoop.angle_deg = [0.0, 0.0, 90.0, 33.0][r.below(4)];
    d
}

/// Old designs for the comparison with the program of before the phase (with
/// `emb-cli convert` and `output` of both).
#[test]
#[ignore = "writes designs to compare two programs"]
fn old_designs() {
    let dir = folder();
    let mut r = Random(29);
    for k in 0..400 {
        let d = old_design(&mut r);
        let text = project::to_string(&d);
        assert!(text.contains("\"version\": 1"), "{k}");
        std::fs::write(dir.join(format!("old-{k:03}.embproj")), text).unwrap();
    }
}

/// Random and wrong values of the new settings: a design that opens gives a
/// plan, files and sheets in a short time, with no number that is none.
#[test]
fn wrong_settings_do_no_harm() {
    use emb_model::{CutLine, HoopSelection};
    let n = std::env::var("P29_PROBE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(150);
    let mut r = Random(2912);
    let mut opened = 0;
    for k in 0..n {
        let mut d = old_design(&mut r);
        for id in d.objects().iter().map(|o| o.id).collect::<Vec<_>>() {
            let Some(ObjectKind::Applique { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) else {
                continue;
            };
            params.set_cover_kind(Cover::ALL[r.below(5)]);
            params.cover_corners = r.yes();
            params.cover_width_mm = r.length(0.5, 8.0);
            params.cover_outside_mm = r.length(-2.0, 3.0);
            params.cover_prong_mm = r.length(0.5, 8.0);
            params.cover_satin.spacing_mm = r.length(0.2, 4.0);
            params.placement_outside_mm = r.length(-3.0, 5.0);
            params.placement_stitch_mm = r.length(1.0, 4.0);
            params.tack_inset_mm = r.length(-1.0, 2.0);
            params.tack_width_mm = r.length(0.5, 3.0);
            params.tack_spacing_mm = r.length(0.3, 3.0);
            params.cut_line = r.yes().then(|| CutLine {
                outside_mm: r.length(-3.0, 5.0),
                stitch_mm: r.length(1.0, 4.0),
            });
            params.frame_out = r.yes();
        }
        d.frame_out = r
            .yes()
            .then(|| Point::new(r.length(-90.0, 90.0), r.length(-90.0, 90.0)));
        if r.yes() {
            d.hoop.selection = HoopSelection::OpenField;
        }
        // Only a design that the program opens.
        let Ok(d) = project::from_str(&project::to_string(&d)) else {
            continue;
        };
        opened += 1;
        let start = std::time::Instant::now();
        let plan = emb_cli::plan(&d, &emb_cli::plan_options(&d, None).unwrap());
        let s = &plan.stitches;
        assert!(
            s.records.iter().all(|r| r.pos.x.is_finite() && r.pos.y.is_finite()),
            "{k}"
        );
        // The frame goes out only before a stop, inside of what sews or of the hoop.
        for (i, rec) in s.records.iter().enumerate() {
            if rec.kind == emb_model::StitchKind::FrameOut {
                use emb_model::StitchKind::{ColorChange, Stop};
                assert!(matches!(s.records[i + 1].kind, Stop | ColorChange), "{k}");
                assert!(
                    rec.pos.x.abs() <= 1000.0 && rec.pos.y.abs() <= 1000.0,
                    "{k}: {:?}",
                    rec.pos
                );
            }
        }
        for ext in emb_formats::WRITE_EXTENSIONS {
            if s.extents().is_some_and(|b| b.width() < 2000.0 && b.height() < 2000.0) {
                emb_formats::write_machine(ext, s, "x", "20000101000000").unwrap();
            }
        }
        let pieces = emb_render::pattern_sheet::pieces(&d);
        emb_render::pattern_sheet::pattern_sheets(&pieces, "x", Default::default());
        emb_formats::inkstitch::write::write_inkstitch(
            &d,
            &emb_stitch::object::underlay_layers,
            &emb_stitch::object::sewn_parts,
        );
        let took = start.elapsed().as_secs_f64();
        assert!(took < 20.0, "{k}: {took} s, {} records", s.records.len());
    }
    assert!(opened > n / 4, "{opened} of {n}");
}

/// Random appliqués in random hoops with a layout of more hoopings: the frame
/// goes out inside the field of each hooping, before each of its stops, and
/// the machine files of the hooping have the place.
#[test]
fn the_frame_out_in_random_hooping_layouts() {
    use emb_model::hooping::HoopingLayout;
    use emb_model::{HoopCatalog, Rotation, StitchKind};
    let n = std::env::var("P29_PROBE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(150);
    let hoops = HoopCatalog::builtin();
    let mut r = Random(331);
    let (mut layouts, mut outs, mut more) = (0, 0, 0);
    for k in 0..n {
        let mut d = Design::new("layout");
        let t = d.add_thread("a", Rgb(200, 0, 0));
        for _ in 0..2 + r.below(5) {
            let mut kind = old_applique(&mut r);
            if let ObjectKind::Applique { pieces, params } = &mut kind {
                pieces.truncate(1);
                let c = Point::new(r.between(-150.0, 150.0), r.between(-150.0, 150.0));
                let size = r.between(8.0, 25.0);
                pieces[0] = AppliquePiece::new(blob(&mut r, c, size), Vec::new());
                params.frame_out = true;
                params.cut_line = r.yes().then(Default::default);
            }
            d.add_object(t, kind);
        }
        d.rotation = [Rotation::Deg0, Rotation::Deg90, Rotation::Deg180, Rotation::Deg270][r.below(4)];
        d.frame_out = r
            .yes()
            .then(|| Point::new(r.length(-300.0, 300.0), r.length(-300.0, 300.0)));
        let hoop = &hoops.hoops[r.below(hoops.hoops.len())];
        let Some(l) = HoopingLayout::auto(&d, hoop, 5.0, 5.0) else {
            continue;
        };
        d.hooping = Some(l.clone());
        let Ok(d) = project::from_str(&project::to_string(&d)) else {
            continue;
        };
        layouts += 1;
        let parts = d.hoopings_of(&hoops).unwrap();
        more += usize::from(parts.len() > 1);
        for (i, h) in parts.iter().enumerate() {
            let field = l.hoopings[i].hoop_of(hoop);
            let options = emb_stitch::PlanOptions {
                hoop: Some(field.clone()),
                ..Default::default()
            };
            for opts in [emb_stitch::PlanOptions::default(), options] {
                let s = emb_stitch::build_plan(&h.design, &opts, &mut Default::default()).stitches;
                for (j, rec) in s.records.iter().enumerate() {
                    if rec.kind != StitchKind::FrameOut {
                        continue;
                    }
                    assert!(field.contains(rec.pos, 4.99), "{k} {i} {}: {:?}", hoop.id, rec.pos);
                    let next = s.records[j + 1].kind;
                    assert!(matches!(next, StitchKind::Stop | StitchKind::ColorChange), "{k}");
                    outs += 1;
                }
                if s.stitch_count() > 0 {
                    let bytes = emb_formats::write_machine("dst", &s, "x", "20000101000000").unwrap();
                    let back = emb_formats::read_machine("dst", &bytes).unwrap();
                    let stops = |s: &emb_model::StitchDesign| {
                        let halt =
                            |r: &&emb_model::StitchRecord| matches!(r.kind, StitchKind::Stop | StitchKind::ColorChange);
                        s.records.iter().filter(halt).count()
                    };
                    assert_eq!(stops(&back), stops(&s), "{k} {i}");
                }
            }
        }
    }
    assert!(
        layouts > n / 3 && more > n / 5 && outs > n,
        "{layouts} {more} {outs} of {n}"
    );
}

/// The time of a click of Fill with Fabric in a drawing with many lines that
/// cross.
#[test]
#[ignore = "measures the time"]
fn time_of_a_click_of_fill_with_fabric() {
    for n in [500, 2000, 6000] {
        let mut r = Random(4);
        let lines: Vec<emb_geom::Polyline> = (0..n)
            .map(|_| {
                let p = |r: &mut Random| Point::new(r.between(-150.0, 150.0), r.between(-150.0, 150.0));
                let a = p(&mut r);
                let long = r.between(5.0, 40.0);
                let turn = r.between(0.0, std::f64::consts::TAU);
                let b = a + Point::new(long * emb_geom::math::cos(turn), long * emb_geom::math::sin(turn));
                emb_geom::Polyline {
                    points: vec![a, b],
                    closed: false,
                }
            })
            .collect();
        for at in [Point::new(1.0, 2.0), Point::new(60.0, -40.0), Point::new(400.0, 0.0)] {
            let start = std::time::Instant::now();
            let piece = emb_model::applique_pieces::enclosed_piece(&lines, at);
            println!("{n} lines at {at:?}: {:?}, {}", start.elapsed(), piece.is_some());
        }
    }
}

/// With functions at stitches and the frame out at the stops, the plan says
/// the right record for each function and stop, and the canvas shows the
/// function at its stitch and not where the frame is.
#[test]
fn a_function_has_its_own_record_with_the_frame_out() {
    use emb_model::{FunctionKind, StitchFunction, StitchKind, StitchPlace};
    let n = std::env::var("P29_PROBE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(150);
    let mut r = Random(1507);
    let (mut seen, mut out) = (0, 0);
    for k in 0..n {
        let mut d = old_design(&mut r);
        let threads: Vec<_> = d.threads.iter().map(|t| t.id).collect();
        for id in d.objects().iter().map(|o| o.id).collect::<Vec<_>>() {
            let functions = (0..r.below(5))
                .map(|_| {
                    let at = Point::new(r.between(-50.0, 50.0), r.between(-50.0, 50.0));
                    let place = StitchPlace {
                        along: r.between(0.0, 1.0),
                        under: r.yes(),
                        ..StitchPlace::at(at)
                    };
                    let kind = match r.below(8) {
                        0 => FunctionKind::Stop { note: String::new() },
                        1 => FunctionKind::Stop { note: "note".into() },
                        2 => FunctionKind::Trim,
                        4 => FunctionKind::NeedleOut,
                        5 => FunctionKind::NeedleIn,
                        6 => FunctionKind::EmptyStitches { count: 3 },
                        7 => FunctionKind::EmptyJumps { count: 3 },
                        _ => FunctionKind::Color {
                            thread: threads[r.below(threads.len())],
                        },
                    };
                    StitchFunction::new(place, kind)
                })
                .collect();
            let o = d.object_mut(id).unwrap();
            o.stitch_functions = functions;
            if let ObjectKind::Applique { params, .. } = &mut o.kind {
                params.frame_out = true;
                params.cut_line = r.yes().then(Default::default);
            }
        }
        let plan = emb_cli::plan(&d, &emb_cli::plan_options(&d, None).unwrap());
        let s = &plan.stitches.records;
        out += s.iter().filter(|r| r.kind == StitchKind::FrameOut).count();
        for f in &plan.functions {
            let kind = &d.object(f.object).unwrap().stitch_functions[f.index].kind;
            let made = s[f.record].kind;
            let right = match kind {
                FunctionKind::Trim => made == StitchKind::Trim,
                FunctionKind::Color { .. } => made == StitchKind::ColorChange,
                FunctionKind::Stop { .. } => matches!(made, StitchKind::Stop | StitchKind::ColorChange),
                // (Empty stitches and the needle in: a record of the sewing.
                // Needle Out has the record after it.)
                _ => true,
            };
            assert!(right, "{k}: {kind:?} at {} is {made:?}", f.record);
            // The frame goes out to the back of the hoop, 85 mm from its
            // middle; no function is there.
            let place = plan.function_place(f).unwrap();
            let outs = s.iter().filter(|r| r.kind == StitchKind::FrameOut);
            assert!(
                outs.clone().all(|o| o.pos.distance(place) > 1.0),
                "{k}: {kind:?} {place:?}"
            );
            seen += 1;
        }
        for stop in &plan.stops {
            let made = s[stop.record].kind;
            assert!(
                matches!(made, StitchKind::Stop | StitchKind::ColorChange),
                "{k}: {stop:?} is {made:?}"
            );
        }
    }
    assert!(seen > n && out > n, "{seen} {out}");
}
