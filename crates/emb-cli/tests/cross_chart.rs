//! The exit test of P34 Milestone 4 (ADR 0366): the printed chart shows each
//! cross and each line that the chart tools make at its place, and nothing
//! else.

use std::collections::{HashMap, HashSet};

use emb_cli::corpus;
use emb_geom::{BBox, Point};
use emb_model::ObjectKind;
use emb_model::cross::Part;
use emb_render::cross_chart::{self, ChartSpec, Extent};
use emb_render::page::{Op, Paper};

/// The size of a cell on the paper, and the first cell of a page.
const CELL_MM: f64 = 3.0;
const AT: (f64, f64) = (12.0 + 5.0, 12.0 + 12.0 + 5.0);

#[test]
fn the_chart_shows_each_new_stitch_at_its_place() {
    let d = corpus::cross_chart_tools();
    let (colors, cell_mm) = cross_chart::colors_of(&d, None).unwrap();
    assert_eq!(colors.len(), 3);
    let e = Extent::of(&colors).unwrap();
    assert_eq!((e.cols, e.rows), (40, 32));
    let spec = ChartSpec {
        title: "Chart".into(),
        paper: Paper::A4,
        cell_mm,
    };
    let pages = cross_chart::chart(&colors, &spec);
    assert_eq!(pages.len(), 2, "the key and one chart page");

    // What the design has: from the objects, not from the chart.
    let mut parts: HashMap<(i32, i32), Part> = HashMap::new();
    let mut lines: Vec<[Point; 2]> = Vec::new();
    let place = |x: f64, y: f64| {
        Point::new(
            AT.0 + (x - f64::from(e.col0)) * CELL_MM,
            AT.1 + (y - f64::from(e.row0)) * CELL_MM,
        )
    };
    for o in d.objects() {
        let ObjectKind::CrossStitch(x) = &o.kind else { panic!() };
        for c in &x.cells {
            assert!(parts.insert((c.col, c.row), c.part).is_none(), "one color for a cell");
        }
        for l in &x.lines {
            lines.push(l.map(|h| place(f64::from(h[0]) / 2.0, f64::from(h[1]) / 2.0)));
        }
    }
    let kinds: HashSet<Part> = parts.values().copied().collect();
    assert_eq!(kinds.len(), Part::all().len(), "the sampler has each part");

    // The colored areas and the lines of the chart page.
    let mut areas: Vec<BBox> = Vec::new();
    let mut drawn: Vec<(Point, Point, f64)> = Vec::new();
    for op in &pages[1].ops {
        match op {
            Op::Rect {
                rect, fill: Some(_), ..
            } => areas.push(*rect),
            // The cells of a three-quarter cross; a symbol is black.
            Op::Area { rings, fill } if *fill != emb_model::Rgb(0, 0, 0) && rings[0].len() == 3 => {
                let b = BBox::from_points(rings[0].iter().copied()).unwrap();
                if (b.width() - CELL_MM).abs() < 1e-9 {
                    areas.push(b);
                }
            }
            Op::Line { a, b, width_mm, .. } => drawn.push((*a, *b, *width_mm)),
            _ => {}
        }
    }
    let near = |a: Point, b: Point| a.distance(b) < 1e-6;
    assert_eq!(areas.len(), parts.len(), "one area for each cross");
    let has_line = |a: Point, b: Point, w: f64| {
        (drawn.iter()).any(|l| (l.2 - w).abs() < 1e-9 && (near(l.0, a) && near(l.1, b) || near(l.0, b) && near(l.1, a)))
    };
    for (&(c, r), &part) in &parts {
        let (x, y) = (f64::from(c), f64::from(r));
        // A quarter cross has the quarter of the cell at its corner.
        let want = match part {
            Part::Quarter(k) => {
                let (ox, oy) = k.offset();
                BBox::new(
                    place(x + ox / 2.0, y + oy / 2.0),
                    place(x + ox / 2.0 + 0.5, y + oy / 2.0 + 0.5),
                )
            }
            _ => BBox::new(place(x, y), place(x + 1.0, y + 1.0)),
        };
        assert!(
            areas.iter().any(|a| near(a.min, want.min) && near(a.max, want.max)),
            "{c} {r} {part:?}"
        );
        if let Part::HalfUp | Part::HalfDown = part {
            let [(a, b)] = part.legs()[..] else { panic!() };
            let (a, b) = (place(x + a.0, y + a.1), place(x + b.0, y + b.1));
            assert!(has_line(a, b, CELL_MM * 0.12), "{c} {r} {part:?}");
        }
    }
    assert!(lines.len() > 8);
    for [a, b] in &lines {
        assert!(has_line(*a, *b, 0.6), "{a:?} {b:?}");
    }
    let backstitch = drawn.iter().filter(|l| (l.2 - 0.6).abs() < 1e-9).count();
    assert_eq!(backstitch, lines.len());

    // For a look at the paper.
    if let Some(p) = std::env::var_os("EMB_CHART_PDF") {
        std::fs::write(p, emb_render::pdf::write(&pages, "Chart")).unwrap();
    }
}
