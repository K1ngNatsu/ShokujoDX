//! A probe of phase P23 (the audit of P23): shapes that are hard or wrong
//! for Lettering from Shapes (`emb_letter::shape_letters`): long text,
//! shapes that are not letters, very small, very large and far shapes,
//! rings that cross themselves, rings with no area or with numbers that
//! are not real, and a word as one shape. For each case: the letters that
//! are found, the time to make them, the stitches of the lettering and
//! the check of the project file (`project::out_of_range`). Each case runs
//! in a thread with a time limit.
//! `cargo test --release -p emb-cli --test probes p23_probe -- --ignored --nocapture`

use std::time::{Duration, Instant};

use emb_cli::shapes_sheet;
use emb_geom::Point;
use emb_model::{Design, ObjectKind, Rgb, project};

type Shapes = Vec<Vec<Vec<Point>>>;

fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Point> {
    vec![
        Point::new(x, y),
        Point::new(x + w, y),
        Point::new(x + w, y + h),
        Point::new(x, y + h),
    ]
}

fn circle(c: Point, r: f64, n: usize) -> Vec<Point> {
    (0..n)
        .map(|i| {
            let a = i as f64 * std::f64::consts::TAU / n as f64;
            Point::new(c.x + r * emb_geom::math::cos(a), c.y + r * emb_geom::math::sin(a))
        })
        .collect()
}

fn text(family: &str, style: &str, text: &str, cap: f64, at: Point) -> Shapes {
    let f = emb_letter::bundled::font(family, style).expect("bundled font");
    shapes_sheet::text_shapes(&f, text, cap, at)
}

fn cases() -> Vec<(&'static str, Shapes)> {
    let mut long = Vec::new();
    for line in 0..5 {
        long.extend(text(
            "Lato",
            "Bold",
            "The quick brown fox jumps over the lazy dog 0123456789",
            8.0,
            Point::new(0.0, line as f64 * 14.0),
        ));
    }
    let lato = text("Lato", "Bold", "Shape", 20.0, Point::ZERO);
    let one_shape: Shapes = vec![lato.iter().flatten().cloned().collect()];
    let mut dots = Vec::new();
    for i in 0..30 {
        for j in 0..30 {
            dots.push(vec![circle(Point::new(i as f64 * 3.0, j as f64 * 3.0), 1.0, 16)]);
        }
    }
    let tiny: Shapes = (0..500)
        .map(|i| vec![circle(Point::new(i as f64 * 0.5, 0.0), 0.04, 8)])
        .collect();
    let mut bad = text("Lato", "Bold", "Ab", 20.0, Point::ZERO);
    bad.push(vec![vec![
        Point::new(f64::NAN, 0.0),
        Point::new(1.0, 1.0),
        Point::new(2.0, 0.0),
    ]]);
    bad.push(vec![vec![Point::new(0.0, 0.0), Point::new(5.0, 5.0)]]);
    bad.push(vec![vec![
        Point::new(0.0, 0.0),
        Point::new(5.0, 5.0),
        Point::new(10.0, 10.0),
    ]]);
    bad.push(vec![vec![Point::new(3.0, 3.0); 6]]);
    vec![
        ("long text: 5 lines of 54 characters at 8 mm", long),
        ("a word as one shape", one_shape),
        ("a box 100 x 60 mm", vec![vec![rect(0.0, 0.0, 100.0, 60.0)]]),
        (
            "a box with a round hole",
            vec![vec![
                rect(0.0, 0.0, 60.0, 60.0),
                circle(Point::new(30.0, 30.0), 20.0, 64),
            ]],
        ),
        (
            "a bow tie (a ring that crosses itself)",
            vec![vec![vec![
                Point::new(0.0, 0.0),
                Point::new(40.0, 20.0),
                Point::new(40.0, 0.0),
                Point::new(0.0, 20.0),
            ]]],
        ),
        ("900 dots of 2 mm (a halftone)", dots),
        ("500 dots of 0.08 mm", tiny),
        ("letters with bad rings", bad),
        (
            "a script word (Pacifico)",
            text("Pacifico", "Regular", "Hamburgefonstiv", 20.0, Point::ZERO),
        ),
        ("letters 400 mm high", text("Lato", "Bold", "AB", 400.0, Point::ZERO)),
        ("letters 2 mm high", text("Lato", "Bold", "Shapes 26", 2.0, Point::ZERO)),
        (
            "letters 2 km away",
            text("Lato", "Bold", "Far", 20.0, Point::new(2.0e6, 0.0)),
        ),
        ("no shapes", Vec::new()),
    ]
}

#[test]
#[ignore]
fn probe_p23() {
    let mut problems = Vec::new();
    for (name, shapes) in cases() {
        let start = Instant::now();
        let job = std::thread::Builder::new()
            .stack_size(16 << 20)
            .spawn(move || {
                let made = emb_letter::shape_letters::letters_from_shapes(&shapes);
                let took = start.elapsed();
                let letters: Vec<usize> = made.iter().map(|(_, l)| l.letters.len()).collect();
                let mut d = Design::new("probe");
                let th = d.add_thread("Navy", Rgb(25, 35, 90));
                for (origin, l) in made {
                    let mut l = emb_model::Lettering::of_shapes(l, origin);
                    emb_letter::relayout_shapes(&mut l);
                    d.add_object(th, ObjectKind::Lettering(Box::new(l)));
                }
                let range = project::out_of_range(&d, None);
                let sewn = if range.is_none() {
                    emb_cli::stitches(&emb_cli::Input::Design(Box::new(d)), None)
                        .map(|(s, _)| format!("{} stitches, {} trims", s.stitch_count(), s.trim_count()))
                        .unwrap_or_else(|e| format!("no stitches: {e}"))
                } else {
                    "not sewn".to_string()
                };
                (letters, took, range, sewn)
            })
            .unwrap();
        let limit = Duration::from_secs(120);
        while !job.is_finished() && start.elapsed() < limit {
            std::thread::sleep(Duration::from_millis(5));
        }
        if !job.is_finished() {
            println!("{name}: over {limit:?}");
            problems.push(format!("{name}: over {limit:?}"));
            continue;
        }
        match job.join() {
            Ok((letters, took, range, sewn)) => {
                println!(
                    "{name}: groups {letters:?}, made in {:.2} s, {}, {sewn}, in {:.2} s",
                    took.as_secs_f64(),
                    range.as_deref().unwrap_or("in range"),
                    start.elapsed().as_secs_f64()
                );
                if took > Duration::from_secs(30) {
                    problems.push(format!("{name}: slow"));
                }
            }
            Err(_) => {
                println!("{name}: PANIC");
                problems.push(format!("{name}: panic"));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
