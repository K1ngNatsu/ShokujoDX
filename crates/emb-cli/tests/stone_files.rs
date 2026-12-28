//! The files of the rhinestone template (P34 Milestone 2, ADR 0362 to 0364):
//! the size of each hole is measured in the file that a cutter gets.

use emb_geom::{BBox, Point};
use emb_model::bling::{STONE_SIZES, Stone, TemplateFiles};
use emb_model::{Bling, BlingLayout, Design, ObjectKind, Rgb, StoneShape, project};

const MORE: f64 = 0.3;

/// The stones of the test: each round size, and each shape at some sizes.
fn stones() -> Vec<Stone> {
    let mut all: Vec<Stone> = (STONE_SIZES.iter())
        .map(|(ss, _)| Stone {
            ss: *ss,
            ..Stone::default()
        })
        .collect();
    for shape in StoneShape::ALL.into_iter().filter(|s| !s.is_round()) {
        let usual = Stone::default().with_shape(shape);
        for k in [0.6, 1.0, 2.5] {
            let mut s = usual.clone();
            s.width_mm *= k;
            s.length_mm *= k;
            all.push(s);
        }
    }
    all
}

/// A design with one stone in each object, 40 mm apart, each at `deg`.
fn design(stones: &[Stone], deg: f64) -> Design {
    let mut d = Design::new("holes");
    let t = d.add_thread("Stones", Rgb(0, 0, 0));
    for (i, s) in stones.iter().enumerate() {
        let points = vec![Point::new(40.0 * (i % 8) as f64, 40.0 * (i / 8) as f64)];
        let mut b = Bling::new(s.clone(), BlingLayout::Stones { points });
        b.turn_deg = deg;
        d.add_object(t, ObjectKind::Bling(Box::new(b)));
    }
    d
}

/// The outlines of the closed shapes of a file, from our own readers of
/// artwork (usvg reads the SVG).
fn holes(ext: &str, bytes: &[u8]) -> Vec<Vec<Point>> {
    let r = emb_formats::artwork::import_artwork(ext, bytes, true).unwrap();
    (r.objects.iter())
        .flat_map(|o| o.kind.paths().flat_map(|p| p.flatten(0.0005)).collect::<Vec<_>>())
        .filter(|l| l.closed || l.points.first() == l.points.last())
        .map(|l| l.points)
        .collect()
}

/// The exit test of the milestone: each stone goes in its hole with the
/// clearance all round, and the hole is not larger than that.
#[test]
fn holes_of_the_files_fit_their_stones() {
    let dir = std::env::temp_dir().join(format!("emb-stone-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let all = stones();
    for deg in [0.0, 33.0] {
        let d = design(&all, deg);
        let from = dir.join("holes.embproj");
        project::save(&d, &from).unwrap();
        let d = project::load(&from).unwrap();
        let placed = d.stones();
        assert_eq!(placed.len(), all.len());
        for ext in ["svg", "dxf"] {
            let path = dir.join(format!("holes.{ext}"));
            let paper = emb_render::page::Paper::A4;
            let (files, n) = emb_cli::write_stone_templates(&d, &path, MORE, TemplateFiles::One, paper).unwrap();
            assert_eq!((files.len(), n), (1, all.len()));
            let holes = holes(ext, &std::fs::read(&path).unwrap());
            assert_eq!(holes.len(), all.len(), "{ext}: only the holes are closed");
            let mid = |p: &[Point]| BBox::from_points(p.iter().copied()).unwrap();
            let center = |h: &Vec<Point>| mid(h).center();
            // The file has its own origin. The first stone is round, and its
            // hole is the one at the upper left.
            let first = (holes.iter())
                .min_by(|a, b| (center(a).x + center(a).y).total_cmp(&(center(b).x + center(b).y)))
                .unwrap();
            let by = center(first) - placed[0].at;
            for s in &placed {
                let stone = mid(&s.outline());
                let hole = (holes.iter())
                    .min_by(|a, b| {
                        let far = |h: &Vec<Point>| center(h).distance(stone.center() + by);
                        far(a).total_cmp(&far(b))
                    })
                    .unwrap();
                let name = format!("{ext} {deg}° {}", s.stone.file_label());
                let gap = |p: Point| {
                    let n = hole.len();
                    (0..n)
                        .map(|k| p.distance_to_segment(hole[k], hole[(k + 1) % n]))
                        .fold(f64::INFINITY, f64::min)
                };
                // A heart has a corner that goes in: its hole is rounder
                // there. A star has five.
                let most = match s.stone.shape {
                    StoneShape::Heart | StoneShape::Star => 0.3 + 0.05 * s.stone.width_mm,
                    _ => MORE / 2.0 + 0.04,
                };
                for p in s.outline() {
                    let g = gap(p + by);
                    assert!(g > MORE / 2.0 - 0.04 && g < most, "{name}: {g}");
                }
                let hole = mid(hole);
                // A tip gets a short corner, so the hole goes out a little more there.
                for d in [hole.width() - stone.width(), hole.height() - stone.height()] {
                    assert!(d > MORE - 0.05 && d < MORE + 0.5, "{name}: {d}");
                }
                if s.stone.shape.is_round() {
                    let d = s.stone.diameter_mm() + MORE;
                    assert!((hole.width() - d).abs() < 0.01, "{name}: {}", hole.width());
                }
            }
        }
    }
    std::fs::remove_dir_all(dir).ok();
}

/// A file for each color: together they have each stone one time, and their
/// marks are at the same places.
#[test]
fn files_for_each_color_lie_on_each_other() {
    let dir = std::env::temp_dir().join(format!("emb-stone-colors-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut all = stones();
    for (i, s) in all.iter_mut().enumerate() {
        let (name, color) = emb_model::bling::STONE_COLORS[i % 3];
        (s.name, s.color) = (name.into(), color);
    }
    let d = design(&all, 0.0);
    for ext in ["svg", "dxf", "pdf"] {
        let path = dir.join(format!("c.{ext}"));
        let paper = emb_render::page::Paper::A4;
        let (files, _) = emb_cli::write_stone_templates(&d, &path, MORE, TemplateFiles::Colors, paper).unwrap();
        let names: Vec<String> = (files.iter())
            .map(|f| f.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["Crystal", "Black", "Gold"].map(|c| format!("c {c}.{ext}")));
        assert!(!path.exists());
        if ext == "pdf" {
            continue;
        }
        let mut n = 0;
        let mut marks: Vec<Vec<Point>> = Vec::new();
        for f in &files {
            let bytes = std::fs::read(f).unwrap();
            n += holes(ext, &bytes).len();
            let r = emb_formats::artwork::import_artwork(ext, &bytes, true).unwrap();
            let open = |o: &emb_formats::svg::ImportedObject| {
                o.kind
                    .paths()
                    .flat_map(|p| p.flatten(0.01))
                    .filter(|l| !l.closed)
                    .collect::<Vec<_>>()
            };
            let ends = r.objects.iter().flat_map(open).flat_map(|l| l.points).collect();
            marks.push(ends);
        }
        assert_eq!(n, all.len(), "{ext}");
        assert!(marks[0].len() >= 16, "{ext}: four crosses");
        let page = |m: &Vec<Point>| BBox::from_points(m.iter().copied()).unwrap();
        for m in &marks {
            assert!((page(m).width() - page(&marks[0]).width()).abs() < 1e-3, "{ext}");
        }
    }
    std::fs::remove_dir_all(dir).ok();
}
