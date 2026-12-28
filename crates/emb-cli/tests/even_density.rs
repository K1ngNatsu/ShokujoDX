//! The exit test of P31 Milestone 5 (ADR 0324): the density map of the curved
//! fills with even density.

use emb_geom::{BBox, Path, Point, math};
use emb_model::{Design, FillParams, FillPattern, ObjectKind, Rgb, Underlay};
use emb_render::density::DensityMap;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn at(r: f64, deg: f64) -> Point {
    let (s, c) = math::sin_cos_deg(deg);
    p(r * c, r * s)
}

/// A square, a circle, a shape with holes, a thin neck, a star and a crescent.
fn shapes() -> Vec<(&'static str, Path, Vec<Path>)> {
    let disc = |r: f64, c: Point| Path::polygon(&(0..90).map(|i| c + at(r, f64::from(i) * 4.0)).collect::<Vec<_>>());
    let neck: Vec<Point> = (0..=60)
        .map(|i| {
            let x = f64::from(i);
            p(x, -4.0 - 12.0 * (x / 30.0 - 1.0).powi(2))
        })
        .chain((0..=60).rev().map(|i| {
            let x = f64::from(i);
            p(x, 4.0 + 12.0 * (x / 30.0 - 1.0).powi(2))
        }))
        .collect();
    let star: Vec<Point> = (0..10)
        .map(|i| at(if i % 2 == 0 { 30.0 } else { 13.0 }, f64::from(i) * 36.0))
        .collect();
    let crescent: Vec<Point> = (-60..=60)
        .map(|i| at(30.0, f64::from(i) * 2.0))
        .chain((-60..=60).rev().map(|i| at(22.0, f64::from(i) * 2.0) + p(5.0, 0.0)))
        .collect();
    vec![
        ("square", Path::rect(BBox::new(p(0.0, 0.0), p(45.0, 45.0))), vec![]),
        ("circle", disc(25.0, p(0.0, 0.0)), vec![]),
        (
            "holes",
            Path::rect(BBox::new(p(-30.0, -20.0), p(30.0, 20.0))),
            vec![disc(7.0, p(-14.0, 2.0)), disc(5.0, p(12.0, -6.0))],
        ),
        ("neck", Path::polygon(&neck), vec![]),
        ("star", Path::polygon(&star), vec![]),
        ("crescent", Path::polygon(&crescent), vec![]),
    ]
}

/// The fills of the test: contour, radial, one guide, and two guides that
/// come together.
fn fills(b: &BBox) -> Vec<(&'static str, FillPattern)> {
    let (w, h) = (b.width(), b.height());
    let wave: Vec<Point> = (0..=60)
        .map(|i| {
            let t = f64::from(i) / 60.0;
            p(b.min.x + w * t, b.center().y + h * 0.18 * math::sin(t * 6.0))
        })
        .collect();
    let fan = vec![
        vec![p(b.min.x, b.min.y), p(b.max.x, b.center().y - h * 0.08)],
        vec![p(b.min.x, b.max.y), p(b.max.x, b.center().y + h * 0.08)],
    ];
    vec![
        ("contour", FillPattern::Contour),
        ("radial", FillPattern::Radial { center: None }),
        ("bent rows", FillPattern::Florentine { guide: wave.clone() }),
        ("one guide", FillPattern::Guided { guides: vec![wave] }),
        ("two guides", FillPattern::Guided { guides: fan }),
    ]
}

/// The layers of the cells at least 2 mm in the shape: the 5th percentile,
/// the mean, the 95th percentile and the most.
fn spread(kind: &ObjectKind) -> (f64, f64, f64, f64) {
    let mut d = Design::new("even");
    let t = d.add_thread("Red", Rgb(200, 0, 0));
    d.add_object(t, kind.clone());
    let plan = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
    let map = DensityMap::of(&plan.stitches).expect("stitches");
    let ObjectKind::Fill { outer, holes, .. } = kind else {
        unreachable!()
    };
    let rings: Vec<Vec<Point>> = std::iter::once(outer)
        .chain(holes)
        .flat_map(|q| q.flatten(0.05))
        .map(|l| l.points)
        .collect();
    let region = emb_geom::region::Region::new(rings[0].clone(), rings[1..].to_vec());
    let inner = emb_geom::region::offset(&[region], -2.0, emb_geom::region::Join::Round);
    let mut v: Vec<f64> = (0..map.rows)
        .flat_map(|r| (0..map.cols).map(move |c| (c, r)))
        .map(|(c, r)| map.cell_center(c, r))
        .filter(|q| inner.iter().any(|g| g.contains(*q)))
        .map(|q| map.layers_at(q))
        .collect();
    v.sort_by(f64::total_cmp);
    let pick = |f: f64| v[((v.len() - 1) as f64 * f) as usize];
    (
        pick(0.05),
        v.iter().sum::<f64>() / v.len() as f64,
        pick(0.95),
        v[v.len() - 1],
    )
}

#[test]
fn the_density_map_is_even() {
    let mut bad = Vec::new();
    for (shape, outer, holes) in shapes() {
        let b = outer.control_bbox().unwrap();
        for (name, pattern) in fills(&b) {
            let fill = |even| {
                let params = FillParams {
                    underlay: Underlay::None,
                    spacing_mm: 0.4,
                    even_density: even,
                    ..FillParams::default().with_pattern(pattern.clone())
                };
                spread(&ObjectKind::Fill {
                    outer: outer.clone(),
                    holes: holes.clone(),
                    params,
                })
            };
            let ((lo, mean, hi, most), before) = (fill(true), fill(false));
            println!(
                "{shape:9} {name:10} {lo:.2} {mean:.2} {hi:.2} {most:.2}   before {:.2} {:.2} {:.2} {:.2}",
                before.0, before.1, before.2, before.3
            );
            // One even layer of rows 0.4 mm apart is 1.
            if lo < 0.7 || hi > 1.4 || most > 2.6 || !(0.9..1.2).contains(&mean) {
                bad.push(format!("{shape} {name}: {lo:.2} {mean:.2} {hi:.2} {most:.2}"));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The time of large fills (run it by hand with `--ignored --nocapture`).
#[test]
#[ignore = "a measure of the speed, not a test"]
fn speed_of_large_fills() {
    let outer = Path::polygon(
        &(0..180)
            .map(|i| at(150.0 + 20.0 * f64::from(i % 2), f64::from(i) * 2.0))
            .collect::<Vec<_>>(),
    );
    for (name, pattern) in fills(&outer.control_bbox().unwrap()) {
        for even in [false, true] {
            let start = std::time::Instant::now();
            let _ = spread(&ObjectKind::Fill {
                outer: outer.clone(),
                holes: Vec::new(),
                params: FillParams {
                    underlay: Underlay::None,
                    even_density: even,
                    ..FillParams::default().with_pattern(pattern.clone())
                },
            });
            println!("{name} even {even}: {:?}", start.elapsed());
        }
    }
}
