//! A probe of phase P24 (the audit of P24): inputs that are hard or wrong
//! for the work of the phase.
//!
//! - Convert to Satin with more columns (`emb_letter::satin_columns`): long
//!   strokes, a ring that crosses itself, very small, very large and far
//!   shapes, many holes, many points, an open line, a point that is not a
//!   real number.
//! - Recognize Objects (`emb_art::part_objects`): no stitches, one stitch,
//!   all stitches on one point, a long random walk, a large star, a long
//!   satin, a large fill. Each stitch must go to one object only.
//! - The 3D surface (`emb_render::surface`): stitches of no length, a
//!   stitch of 100 mm, 40 layers of satin on one place.
//! - Merge Colors (`Design::optimize_color_changes`): large designs whose
//!   boxes meet and whose areas do not.
//!
//! Each case runs in a thread with a time limit.
//! `cargo test --release -p emb-cli --test probes p24_probe -- --ignored --nocapture`

use std::time::{Duration, Instant};

use emb_geom::{Path, Point};
use emb_model::{
    ConvertTo, CurrentProperties, Design, FillParams, ObjectKind, Rgb, SatinParams, StitchDesign, StitchRecord,
    ThreadId, VectorStyle, project,
};

/// Runs `f` in a thread with a stack of 16 MB and the time limit `limit`;
/// the text of the result, or the fault.
fn run(name: &str, limit: Duration, f: impl FnOnce() -> String + Send + 'static) -> Result<String, String> {
    let start = Instant::now();
    let job = std::thread::Builder::new().stack_size(16 << 20).spawn(f).unwrap();
    while !job.is_finished() && start.elapsed() < limit {
        std::thread::sleep(Duration::from_millis(5));
    }
    if !job.is_finished() {
        println!("{name}: over {limit:?}");
        return Err(format!("{name}: over {limit:?}"));
    }
    match job.join() {
        Ok(text) => {
            println!("{name}: {text}, in {:.2} s", start.elapsed().as_secs_f64());
            Ok(text)
        }
        Err(_) => {
            println!("{name}: PANIC");
            Err(format!("{name}: panic"))
        }
    }
}

fn circle(c: Point, r: f64, n: usize) -> Vec<Point> {
    (0..n)
        .map(|i| {
            let a = i as f64 * std::f64::consts::TAU / n as f64;
            Point::new(c.x + r * emb_geom::math::cos(a), c.y + r * emb_geom::math::sin(a))
        })
        .collect()
}

fn ring_path(rings: &[Vec<Point>]) -> Path {
    let mut p = Path::new();
    for r in rings {
        p = p.move_to(r[0]);
        for &q in &r[1..] {
            p = p.line_to(q);
        }
        p = p.close();
    }
    p
}

fn filled(rings: &[Vec<Point>]) -> ObjectKind {
    ObjectKind::Vector {
        path: ring_path(rings),
        style: VectorStyle {
            fill: Some(Rgb(200, 30, 45)),
            ..Default::default()
        },
    }
}

/// A band `w` mm wide along the points `line`.
fn band(line: &[Point], w: f64) -> Vec<Point> {
    let mut left = Vec::new();
    let mut right = Vec::new();
    for (k, &p) in line.iter().enumerate() {
        let a = line[k.saturating_sub(1)];
        let b = line[(k + 1).min(line.len() - 1)];
        let d = b - a;
        let l = d.length().max(1e-9);
        let n = Point::new(-d.y / l, d.x / l);
        left.push(p + n * (w / 2.0));
        right.push(p - n * (w / 2.0));
    }
    right.reverse();
    left.extend(right);
    left
}

fn convert_cases() -> Vec<(&'static str, ObjectKind)> {
    let wave: Vec<Point> = (0..=400)
        .map(|i| {
            let x = i as f64 * 0.5;
            Point::new(x, 10.0 * emb_geom::math::sin(x / 8.0))
        })
        .collect();
    let mut holes = vec![vec![
        Point::new(0.0, 0.0),
        Point::new(150.0, 0.0),
        Point::new(150.0, 150.0),
        Point::new(0.0, 150.0),
    ]];
    for i in 0..14 {
        for j in 0..14 {
            holes.push(circle(
                Point::new(8.0 + i as f64 * 10.0, 8.0 + j as f64 * 10.0),
                3.0,
                24,
            ));
        }
    }
    let many: Vec<Point> = (0..6000)
        .map(|i| {
            let a = i as f64 * std::f64::consts::TAU / 6000.0;
            let r = 40.0 + 3.0 * emb_geom::math::sin(a * 300.0);
            Point::new(r * emb_geom::math::cos(a), r * emb_geom::math::sin(a))
        })
        .collect();
    let far: Vec<Point> = band(&wave, 3.0)
        .into_iter()
        .map(|p| p + Point::new(900_000.0, 0.0))
        .collect();
    let open = ObjectKind::Vector {
        path: Path::new()
            .move_to(Point::ZERO)
            .line_to(Point::new(50.0, 0.0))
            .line_to(Point::new(50.0, 30.0)),
        style: VectorStyle {
            stroke: Some(Rgb(0, 0, 0)),
            stroke_mm: 2.0,
            ..Default::default()
        },
    };
    vec![
        ("a wave stroke 200 mm long, 3 mm wide", filled(&[band(&wave, 3.0)])),
        (
            "a bow tie (a ring that crosses itself)",
            filled(&[vec![
                Point::new(0.0, 0.0),
                Point::new(40.0, 20.0),
                Point::new(40.0, 0.0),
                Point::new(0.0, 20.0),
            ]]),
        ),
        ("a shape of 0.05 mm", filled(&[circle(Point::ZERO, 0.025, 12)])),
        (
            "a ring 900 mm across, 20 mm wide",
            filled(&[circle(Point::ZERO, 450.0, 720), circle(Point::ZERO, 430.0, 720)]),
        ),
        ("a box with 196 holes", filled(&holes)),
        (
            "a ring of 6,000 points",
            filled(&[many.clone(), circle(Point::ZERO, 30.0, 200)]),
        ),
        ("a stroke 900 m from the origin", filled(&[far])),
        ("an open line", open),
        (
            "a ring with a point that is not a real number",
            filled(&[vec![
                Point::new(0.0, 0.0),
                Point::new(f64::NAN, 5.0),
                Point::new(20.0, 3.0),
                Point::new(20.0, 0.0),
            ]]),
        ),
        (
            "a fill made again as satin",
            ObjectKind::Fill {
                outer: ring_path(&[band(&wave, 4.0)]),
                holes: Vec::new(),
                params: FillParams::default(),
            },
        ),
    ]
}

#[test]
#[ignore]
fn probe_p24_convert() {
    let mut problems = Vec::new();
    for (name, kind) in convert_cases() {
        let r = run(name, Duration::from_secs(120), move || {
            let t = Instant::now();
            let made = emb_letter::satin_columns::convert(&kind, ConvertTo::Satin, &CurrentProperties::default(), 3.0);
            let took = t.elapsed().as_secs_f64();
            let Some(made) = made else {
                return format!("nothing made in {took:.2} s");
            };
            let mut kinds = std::collections::BTreeMap::new();
            let mut d = Design::new("probe");
            let th = d.add_thread("Red", Rgb(200, 30, 45));
            for k in made {
                *kinds.entry(k.type_name()).or_insert(0) += 1;
                d.add_object(th, k);
            }
            let range = project::out_of_range(&d, None);
            let sewn = if range.is_none() {
                emb_cli::stitches(&emb_cli::Input::Design(Box::new(d)), None)
                    .map(|(s, _)| format!("{} stitches, {} trims", s.stitch_count(), s.trim_count()))
                    .unwrap_or_else(|e| format!("no stitches: {e}"))
            } else {
                "not sewn".to_string()
            };
            format!(
                "{kinds:?} in {took:.2} s, {}, {sewn}",
                range.as_deref().unwrap_or("in range")
            )
        });
        if let Err(e) = r {
            problems.push(e);
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// A little random-number generator, the same on each system.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn stitches(points: &[Point]) -> StitchDesign {
    StitchDesign {
        threads: vec![Default::default()],
        records: points.iter().map(|p| StitchRecord::stitch(p.x, p.y)).collect(),
    }
}

fn recognize_cases() -> Vec<(&'static str, StitchDesign)> {
    let mut g = Lcg(7);
    let mut walk = vec![Point::ZERO];
    for _ in 0..100_000 {
        let p = walk[walk.len() - 1];
        walk.push(Point::new(
            (p.x + (g.next() - 0.5) * 6.0).clamp(-100.0, 100.0),
            (p.y + (g.next() - 0.5) * 6.0).clamp(-100.0, 100.0),
        ));
    }
    let star: Vec<Point> = (0..2000)
        .flat_map(|k| {
            let a = k as f64 * 2.4;
            [
                Point::new(0.1 * (k % 3) as f64, 0.0),
                Point::new(6.0 * emb_geom::math::cos(a), 6.0 * emb_geom::math::sin(a)),
            ]
        })
        .collect();
    let satin: Vec<Point> = (0..50_000)
        .map(|k| {
            let x = k as f64 * 0.04;
            let y = 3.0 * emb_geom::math::sin(x / 40.0);
            Point::new(x, if k % 2 == 0 { y } else { y + 4.0 })
        })
        .collect();
    // Tatami rows 100 mm long, 0.4 mm apart, stitches of 3.5 mm.
    let mut fill = Vec::new();
    for row in 0..250 {
        let y = row as f64 * 0.4;
        let off = (row % 3) as f64 * 1.2;
        let mut xs: Vec<f64> = std::iter::once(0.0)
            .chain((0..).map(|k| off + k as f64 * 3.5).skip(1).take_while(|x| *x < 100.0))
            .chain(std::iter::once(100.0))
            .collect();
        if row % 2 == 1 {
            xs.reverse();
        }
        fill.extend(xs.into_iter().map(|x| Point::new(x, y)));
    }
    let mut jumps = stitches(&satin[..2000]);
    for k in 0..200 {
        jumps.records.push(StitchRecord::new(
            Point::new(k as f64 * 4.0, 900.0),
            emb_model::StitchKind::Jump,
        ));
        jumps.records.push(StitchRecord::stitch(k as f64 * 4.0, 900.0));
        jumps.records.push(StitchRecord::stitch(k as f64 * 4.0 + 1.0, 900.0));
    }
    vec![
        ("no stitches", stitches(&[])),
        ("one stitch", stitches(&[Point::ZERO])),
        (
            "1,000 stitches on one point",
            stitches(&vec![Point::new(5.0, 5.0); 1000]),
        ),
        ("a random walk of 100,000 stitches", stitches(&walk)),
        ("a star of 4,000 stitches round one point", stitches(&star)),
        ("a satin of 50,000 stitches", stitches(&satin)),
        ("tatami rows 100 x 100 mm", stitches(&fill)),
        ("a satin, then 200 jumps with two stitches each", jumps),
    ]
}

#[test]
#[ignore]
fn probe_p24_recognize() {
    let mut problems = Vec::new();
    for (name, s) in recognize_cases() {
        let r = run(name, Duration::from_secs(120), move || {
            let t = Instant::now();
            let parts = emb_art::parts::parts(&s);
            let made = emb_art::part_objects::objects(&s, &parts);
            let took = t.elapsed().as_secs_f64();
            // Each stitch record goes to one object only, and each stitch
            // to one.
            let mut seen = vec![0u32; s.records.len()];
            for m in &made {
                for r in &m.records {
                    for i in r.clone() {
                        seen[i] += 1;
                    }
                }
            }
            let twice = seen.iter().filter(|&&c| c > 1).count();
            let lost = s
                .records
                .iter()
                .zip(&seen)
                .filter(|(r, c)| r.kind == emb_model::StitchKind::Stitch && **c == 0)
                .count();
            let mut kinds = std::collections::BTreeMap::new();
            for m in &made {
                *kinds.entry(m.kind.type_name()).or_insert(0) += 1;
            }
            let text = format!(
                "{} parts, {kinds:?} in {took:.2} s, records twice {twice}, stitches lost {lost}",
                parts.len()
            );
            assert!(twice == 0 && lost == 0, "{text}");
            text
        });
        if let Err(e) = r {
            problems.push(e);
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

fn satin_object(a: Point, b: Point, w: f64) -> ObjectKind {
    let line = Path::new().move_to(a).line_to(b);
    ObjectKind::Satin {
        geometry: emb_model::SatinGeometry::from_centerline(&line, w),
        params: SatinParams::default(),
    }
}

#[test]
#[ignore]
fn probe_p24_surface() {
    let mut cases: Vec<(&'static str, Design)> = Vec::new();
    // Stitches of no length, and a stitch of 100 mm.
    let mut s = vec![Point::new(0.0, 0.0); 500];
    s.extend([
        Point::new(0.0, 0.0),
        Point::new(100.0, 0.0),
        Point::new(100.0, 0.0),
        Point::new(100.0, 2.0),
    ]);
    let pts = stitches(&s);
    cases.push((
        "500 stitches of no length and a stitch of 100 mm",
        emb_model::design_from_stitches(&pts, "zero"),
    ));
    // 40 satins on one place.
    let mut d = Design::new("layers");
    let th = d.add_thread("Black", Rgb(30, 30, 30));
    for _ in 0..40 {
        d.add_object(th, satin_object(Point::new(0.0, 0.0), Point::new(30.0, 0.0), 4.0));
    }
    cases.push(("40 satins on one place", d));
    // Narrow columns over a run, and very wide ones.
    let mut d = Design::new("widths");
    let th = d.add_thread("Black", Rgb(30, 30, 30));
    for (k, w) in [0.3, 0.6, 12.0].into_iter().enumerate() {
        let y = k as f64 * 20.0;
        d.add_object(
            th,
            ObjectKind::Running {
                path: Path::new().move_to(Point::new(0.0, y)).line_to(Point::new(30.0, y)),
                params: Default::default(),
            },
        );
        d.add_object(th, satin_object(Point::new(0.0, y), Point::new(30.0, y), w));
    }
    cases.push(("columns 0.3, 0.6 and 12 mm over runs", d));
    let mut problems = Vec::new();
    for (name, d) in cases {
        let r = run(name, Duration::from_secs(120), move || {
            let t = Instant::now();
            let laid = emb_cli::view::lay_design(&d);
            let lay = t.elapsed().as_secs_f64();
            let b = d.view_extents().unwrap().expand(2.0);
            let t = Instant::now();
            let s = laid.surface(b, 16.0);
            let surf = t.elapsed().as_secs_f64();
            let l = emb_render::sheen::light_values(&s, &Default::default(), None);
            let bad = l.rgba.iter().filter(|c| c.iter().any(|v| !v.is_finite())).count();
            format!(
                "laid in {lay:.2} s, surface {}x{} in {surf:.2} s, pixels that are not real {bad}",
                s.width, s.height
            )
        });
        if let Err(e) = r {
            problems.push(e);
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// Concentric rings: their boxes meet, their areas do not.
fn rings_design(rings: usize, threads: u32, points: usize) -> Design {
    let mut d = Design::new("rings");
    for t in 0..threads {
        d.add_thread(format!("T{t}"), Rgb((t * 7 % 255) as u8, 90, 120));
    }
    for k in 0..rings {
        let r = 5.0 + k as f64 * 1.0;
        d.add_object(
            ThreadId(k as u32 % threads),
            ObjectKind::Fill {
                outer: ring_path(&[circle(Point::ZERO, r + 0.15, points)]),
                holes: vec![ring_path(&[circle(Point::ZERO, r - 0.15, points)])],
                params: FillParams::default(),
            },
        );
    }
    d
}

#[test]
#[ignore]
fn probe_p24_merge() {
    let mut problems = Vec::new();
    let cases: Vec<(&'static str, Design)> = vec![
        ("600 rings of 64 points, 60 threads", rings_design(600, 60, 64)),
        ("2,000 rings of 32 points, 20 threads", rings_design(2000, 20, 32)),
        ("300 rings of 400 points, 30 threads", rings_design(300, 30, 400)),
        ("200 rings of 200 threads, then the same 200 again", {
            let mut d = rings_design(200, 200, 32);
            let more = rings_design(200, 200, 32);
            for o in more.objects() {
                d.add_object(o.thread, o.kind.clone());
            }
            d
        }),
    ];
    for (name, d) in cases {
        let r = run(name, Duration::from_secs(300), move || {
            let blocks = d.color_blocks().len();
            let t = Instant::now();
            let n = d.mergeable_color_changes();
            format!(
                "blocks {blocks}, avoidable {}, mergeable {n}, counted in {:.2} s",
                d.avoidable_color_changes(),
                t.elapsed().as_secs_f64()
            )
        });
        if let Err(e) = r {
            problems.push(e);
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
