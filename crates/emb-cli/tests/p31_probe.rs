//! The probes of phase P31 (decorative stitching). The ignored test
//! `old_designs` writes random designs with the settings of before the
//! phase, to compare two versions of `emb-cli`:
//!
//! `P31_OUT=<folder> cargo test --release -p emb-cli --test p31_probe --
//! --ignored old_designs`

use std::path::PathBuf;

use emb_geom::{Path, Point, math};
use emb_model::object::Accordion;
use emb_model::{
    ColumnPattern, Corner, Design, FillParams, FillPattern, LineBorder, Motif, MotifRun, ObjectKind, Rgb, RowEnds,
    RunPass, RunStyle, RunningParams, SatinGeometry, SatinParams, SplitPattern, Stamp, StampPlacement, project,
};

fn folder() -> PathBuf {
    let dir = std::env::var_os("P31_OUT").map_or_else(|| std::env::temp_dir().join("p31"), PathBuf::from);
    std::fs::create_dir_all(&dir).unwrap();
    dir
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

    fn point(&mut self, size: f64) -> Point {
        Point::new(self.between(-size, size), self.between(-size, size))
    }
}

/// A closed shape round `c` with straight and round sides, some narrow.
fn blob(r: &mut Random, c: Point, size: f64) -> Path {
    let n = 3 + r.below(7);
    let at = |r: &mut Random, k: usize| {
        let a = std::f64::consts::TAU * k as f64 / n as f64;
        let d = size * r.between(0.3, 1.0);
        c + Point::new(d * math::cos(a), d * math::sin(a))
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
    p.close()
}

/// An open or closed line.
fn line(r: &mut Random) -> Path {
    if r.below(4) == 0 {
        return blob(r, Point::ZERO, 20.0);
    }
    let mut p = Path::new().move_to(r.point(30.0));
    for _ in 0..1 + r.below(5) {
        p = if r.yes() {
            p.line_to(r.point(30.0))
        } else {
            p.cubic_to(r.point(30.0), r.point(30.0), r.point(30.0))
        };
    }
    p
}

fn accordion(r: &mut Random) -> Option<Accordion> {
    let all = Accordion::presets();
    (r.below(4) == 0).then(|| all[r.below(all.len())].1.clone())
}

fn old_column(r: &mut Random) -> SatinParams {
    let mut p = SatinParams::with_pattern(ColumnPattern::ALL[r.below(11)]);
    p.accordion = accordion(r);
    p.jagged_mm = if r.below(4) == 0 { r.between(0.2, 3.0) } else { 0.0 };
    p.hand_mm = if r.below(5) == 0 { r.between(0.1, 1.0) } else { 0.0 };
    p.repeats = if r.below(6) == 0 { 3 } else { 1 };
    p.auto_spacing = r.below(5) == 0;
    p.pull_percent = if r.below(5) == 0 { 10.0 } else { 0.0 };
    if r.yes() {
        let all = emb_model::split::split_patterns();
        p.split_pattern = Some(all[r.below(all.len())].clone());
        let all = emb_model::motif::builtin();
        p.motif = Some(all[r.below(all.len())].clone());
    }
    p
}

fn old_fill(r: &mut Random) -> FillParams {
    let all = FillPattern::all();
    let mut pattern = all[r.below(all.len())].clone();
    match &mut pattern {
        FillPattern::Radial { center } | FillPattern::Circular { center } => {
            *center = r.yes().then(|| r.point(25.0));
        }
        FillPattern::Motif {
            motif,
            length_mm,
            height_mm,
            stagger,
            gradient,
            globe,
            ..
        } => {
            let all = emb_model::motif::builtin();
            *motif = all[r.below(all.len())].clone();
            *length_mm = r.between(2.0, 12.0);
            *height_mm = r.between(2.0, 9.0);
            *stagger = r.between(0.0, 1.0);
            *gradient = r.between(0.3, 3.0);
            *globe = r.yes();
        }
        FillPattern::ProgramSplit { pattern, scale } | FillPattern::FlexiSplit { pattern, scale } => {
            let all = emb_model::split::split_patterns();
            *pattern = all[r.below(all.len())].clone();
            *scale = r.between(0.5, 3.0);
        }
        FillPattern::Florentine { guide } => *guide = (0..r.below(5)).map(|_| r.point(30.0)).collect(),
        FillPattern::Guided { guides } => {
            *guides = (0..r.below(4))
                .map(|_| (0..3).map(|_| r.point(30.0)).collect())
                .collect();
        }
        FillPattern::UserSplit { lines } => {
            *lines = (0..r.below(4))
                .map(|_| (0..3).map(|_| r.point(30.0)).collect())
                .collect();
        }
        _ => {}
    }
    let mut p = FillParams {
        angle_deg: r.between(0.0, 180.0),
        ..FillParams::default()
    }
    .with_pattern(pattern);
    p.accordion = accordion(r);
    p.trapunto = r.below(6) == 0;
    p.jagged_mm = if r.below(4) == 0 { r.between(0.2, 3.0) } else { 0.0 };
    p.hand_mm = if r.below(5) == 0 { r.between(0.1, 1.0) } else { 0.0 };
    p.row_ends = [RowEnds::Square, RowEnds::Slanted, RowEnds::Staggered { short_mm: 0.5 }][r.below(3)];
    p.pull_compensation_mm = r.between(0.0, 0.5);
    if r.below(3) == 0 {
        let all = emb_model::split::stamps();
        for _ in 0..1 + r.below(2) {
            p.stamps.push(StampPlacement {
                stamp: Stamp::clone(&all[r.below(all.len())]),
                center: r.point(15.0),
                size_mm: r.between(5.0, 30.0),
                angle_deg: r.between(-180.0, 180.0),
            });
        }
    }
    p
}

fn old_run(r: &mut Random) -> RunningParams {
    let mut p = RunningParams {
        stitch_length_mm: r.between(1.0, 4.0),
        repeats: [1, 1, 3, 5][r.below(4)],
        style: [
            RunStyle::Run,
            RunStyle::Backstitch,
            RunStyle::Stemstitch,
            RunStyle::Sculpture,
        ][r.below(4)],
        pass: [RunPass::Once, RunPass::Once, RunPass::Backtrack, RunPass::Branch][r.below(4)],
        hand_mm: if r.below(4) == 0 { r.between(0.1, 1.0) } else { 0.0 },
        ..RunningParams::default()
    };
    match r.below(5) {
        0 => p.cording = true,
        1 | 2 => {
            let all = emb_model::motif::builtin();
            p.motif = Some(MotifRun {
                length_mm: r.between(1.0, 12.0),
                height_mm: r.between(1.0, 9.0),
                gap_mm: if r.yes() { r.between(0.0, 4.0) } else { 0.0 },
                ..MotifRun::new(Motif::clone(&all[r.below(all.len())]))
            });
        }
        3 => {
            let column = old_column(r);
            p.border = Some(LineBorder {
                column,
                corner: [Corner::Mitre, Corner::Cap, Corner::Lap][r.below(3)],
                ..LineBorder::new(r.between(1.0, 6.0), ColumnPattern::Satin)
            });
        }
        _ => {}
    }
    p
}

fn old_kind(r: &mut Random) -> ObjectKind {
    match r.below(6) {
        0..=2 => {
            let c = r.point(10.0);
            let size = r.between(8.0, 30.0);
            ObjectKind::Fill {
                outer: blob(r, c, size),
                holes: if r.yes() {
                    vec![blob(r, c, size * 0.25)]
                } else {
                    Vec::new()
                },
                params: old_fill(r),
            }
        }
        3 => {
            let l = line(r);
            ObjectKind::Satin {
                geometry: SatinGeometry::from_centerline(&l, r.between(1.0, 9.0)),
                params: old_column(r),
            }
        }
        _ => ObjectKind::Running {
            path: line(r),
            params: old_run(r),
        },
    }
}

/// Old designs for the comparison with the program of before the phase.
#[test]
#[ignore = "writes designs to compare two programs"]
fn old_designs() {
    let dir = folder();
    let mut r = Random(31);
    // The default patterns are in the program of before too.
    assert!(!SplitPattern::default().rows.is_empty());
    for k in 0..600 {
        let mut d = Design::new("old");
        let threads = [d.add_thread("a", Rgb(200, 0, 0)), d.add_thread("b", Rgb(0, 0, 200))];
        for _ in 0..1 + r.below(2) {
            let kind = old_kind(&mut r);
            d.add_object(threads[r.below(2)], kind);
        }
        std::fs::write(dir.join(format!("old-{k:03}.embproj")), project::to_string(&d)).unwrap();
    }
}

/// The new settings of the phase on a kind with old settings.
fn new_settings(r: &mut Random, kind: &mut ObjectKind) {
    let share = |r: &mut Random| {
        let d = |r: &mut Random| std::array::from_fn(|_| r.between(0.0, 100.0));
        let layers: Vec<[f64; 5]> = (0..2 + r.below(3)).map(|_| d(r)).collect();
        let all = emb_model::RowShare::of_layers(&layers);
        Some(Box::new(all[r.below(all.len())]))
    };
    let look = |r: &mut Random| emb_model::HandLook {
        along_mm: r.between(0.0, 2.0),
        across_mm: r.between(0.0, 1.0),
        thick_percent: r.between(0.0, 100.0),
        look: r.below(9) as u32,
    };
    match kind {
        ObjectKind::Fill { params: p, .. } => {
            if r.yes() {
                p.layout = emb_model::PatternLayout {
                    center: r.yes().then(|| r.point(30.0)),
                    size_percent: r.between(20.0, 400.0),
                    turn_deg: r.between(-180.0, 180.0),
                    hole_mm: if r.yes() { r.between(0.0, 20.0) } else { 0.0 },
                };
            }
            p.even_density = r.yes();
            p.curve_profile = r.yes();
            p.share = if r.below(3) == 0 { share(r) } else { None };
            p.jagged_b_mm = r.yes().then(|| r.between(0.0, 3.0));
            if r.below(3) == 0 {
                *p.hand_look = look(r);
            }
        }
        ObjectKind::Satin { params: p, .. } => {
            p.share = if r.yes() { share(r) } else { None };
            p.jagged_b_mm = r.yes().then(|| r.between(0.0, 3.0));
            if r.below(3) == 0 {
                *p.hand_look = look(r);
            }
        }
        ObjectKind::Running { params: p, .. } => {
            p.cord.width_mm = r.between(0.4, 8.0);
            p.cord.hold_spacing_mm = r.between(0.8, 10.0);
            if r.below(3) == 0 {
                *p.hand_look = look(r);
            }
            if let Some(m) = &mut p.motif {
                m.fit_curves = r.yes();
                m.end_percent = r.between(10.0, 500.0);
            }
        }
        _ => {}
    }
}

fn plan(d: &Design) -> (emb_model::StitchDesign, std::time::Duration) {
    let start = std::time::Instant::now();
    let s = emb_stitch::build_plan(d, &Default::default(), &mut Default::default()).stitches;
    (s, start.elapsed())
}

fn sound(d: &Design, name: &str) -> usize {
    let (s, time) = plan(d);
    assert!(time.as_secs() < 20, "{name}: {time:?}");
    assert!(
        (s.records.iter()).all(|r| r.pos.x.abs() < 1e4 && r.pos.y.abs() < 1e4),
        "{name}: a stitch far away"
    );
    s.records.len()
}

/// Random designs with the new settings: they sew, the file gives them back,
/// the same design sews the same, and it sews mirrored and in hoopings.
#[test]
fn new_designs() {
    let n: usize = std::env::var("P31_RUNS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(60);
    let mut r = Random(3131);
    for k in 0..n {
        let mut d = Design::new("new");
        let t = d.add_thread("a", Rgb(200, 0, 0));
        let mut kind = old_kind(&mut r);
        let old = kind.clone();
        new_settings(&mut r, &mut kind);
        let id = d.add_object(t, kind);
        let name = format!("design {k}");
        let longest = |d: &Design| {
            let s = plan(d).0;
            let w = s
                .records
                .windows(2)
                .filter(|w| w[1].kind == emb_model::StitchKind::Stitch);
            w.map(|w| w[0].pos.distance(w[1].pos)).fold(0.0, f64::max)
        };
        if std::env::var_os("P31_LONG").is_some() {
            let mut before = Design::new("old");
            before.add_thread("a", Rgb(200, 0, 0));
            before.add_object(t, old);
            let (a, b) = (longest(&before), longest(&d));
            if b > a.max(7.5) + 0.5 {
                println!(
                    "{name}: {a:.1} -> {b:.1} {}",
                    project::to_string(&d).replace(['\n', ' '], "")
                );
            }
        }
        sound(&d, &name);
        let text = project::to_string(&d);
        let back = project::from_str(&text).unwrap();
        assert!(back.same_content(&d), "{name}: the file");
        assert_eq!(plan(&back).0.records, plan(&d).0.records, "{name}");
        d.transform_objects(&[id], &emb_geom::Transform::scale(-1.0, 1.0));
        sound(&d, &format!("{name}, mirrored"));
        let hoop = emb_model::HoopCatalog::builtin().get("topaz20_crown").unwrap().clone();
        for o in d.hoopings(&hoop) {
            sound(&o.design, &format!("{name}, a hooping"));
        }
    }
}

/// Files with wrong numbers in the new settings: the file is not read, or
/// the design sews in a short time.
#[test]
fn wrong_numbers_in_the_new_settings() {
    const KEYS: [&str; 24] = [
        "center",
        "size_percent",
        "turn_deg",
        "hole_mm",
        "from",
        "to",
        "along_mm",
        "across_mm",
        "thick_percent",
        "look",
        "width_mm",
        "hold_spacing_mm",
        "end_percent",
        "jagged_b_mm",
        "hand_mm",
        "length_mm",
        "height_mm",
        "percent",
        "size_mm",
        "angle_deg",
        "gap_x_mm",
        "gap_y_mm",
        "points",
        "stagger",
    ];
    fn spoil(v: &mut serde_json::Value, r: &mut Random, inside: bool) {
        match v {
            serde_json::Value::Object(m) => {
                for (k, v) in m.iter_mut() {
                    spoil(v, r, inside || KEYS.contains(&k.as_str()));
                }
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(|v| spoil(v, r, inside)),
            serde_json::Value::Number(_) if inside && r.below(4) == 0 => {
                let bad = [0.0, -1.0, 1e-9, 1e9, -1e9, 1e300, 1e6, 0.01];
                *v = serde_json::json!(bad[r.below(bad.len())]);
            }
            _ => {}
        }
    }
    let n: usize = std::env::var("P31_RUNS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(120);
    let mut r = Random(77);
    let mut read = 0;
    for k in 0..n {
        let mut d = Design::new("bad");
        let t = d.add_thread("a", Rgb(200, 0, 0));
        let mut kind = old_kind(&mut r);
        new_settings(&mut r, &mut kind);
        d.add_object(t, kind);
        let mut v: serde_json::Value = serde_json::from_str(&project::to_string(&d)).unwrap();
        spoil(&mut v["design"]["objects"], &mut r, false);
        let Ok(d) = project::from_str(&v.to_string()) else {
            continue;
        };
        read += 1;
        let start = std::time::Instant::now();
        let (s, _) = plan(&d);
        let time = start.elapsed();
        assert!(time.as_secs() < 10, "design {k}: {time:?}\n{v}");
        assert!(
            s.records.iter().all(|r| r.pos.x.is_finite() && r.pos.y.is_finite()),
            "design {k}\n{v}"
        );
    }
    assert!(read > 0);
}

/// A large fill (400 mm) of each new type: the time of its plan.
#[test]
#[ignore = "prints times"]
fn large_fills() {
    let round = Path::ellipse(Point::ZERO, 200.0, 150.0);
    for pattern in FillPattern::all() {
        for (name, change) in [
            ("plain", 0),
            ("layout", 1),
            ("even", 2),
            ("profile", 3),
            ("blend", 4),
            ("hand and stamps", 5),
        ] {
            let mut p = FillParams::default().with_pattern(pattern.clone());
            match change {
                1 => {
                    p.layout = emb_model::PatternLayout {
                        center: Some(Point::new(30.0, 20.0)),
                        size_percent: 60.0,
                        turn_deg: 20.0,
                        hole_mm: 10.0,
                    }
                }
                2 => p.even_density = true,
                3 => {
                    p.accordion = Some(Accordion::presets()[0].1.clone());
                    p.curve_profile = true;
                }
                4 => p.share = Some(Box::new(emb_model::RowShare::of_layers(&[[50.0; 5]])[0])),
                5 => {
                    p.hand_look.along_mm = 0.5;
                    p.hand_look.thick_percent = 20.0;
                    p.stamps = vec![StampPlacement {
                        stamp: emb_model::split::stamps()[0].clone(),
                        center: Point::ZERO,
                        size_mm: 100.0,
                        angle_deg: 0.0,
                    }];
                }
                _ => {}
            }
            let mut d = Design::new("large");
            let t = d.add_thread("a", Rgb(200, 0, 0));
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: round.clone(),
                    holes: Vec::new(),
                    params: p,
                },
            );
            let (s, time) = plan(&d);
            if time.as_millis() > 700 {
                let kind: String = format!("{pattern:?}").chars().take(40).collect();
                println!("{:6} ms {:7} {name} {kind}", time.as_millis(), s.records.len());
            }
        }
    }
}
