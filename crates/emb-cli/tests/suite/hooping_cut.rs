//! Objects cut between hoopings, sewn together (P33 Milestone 5, ADR
//! 0332): the machine files of the hoopings back on the fabric, next to the
//! same design sewn in one piece.
//!
//! `EMB_CUT_PICTURES=<folder> cargo test --release -p emb-cli --test
//! hooping_cut -- --ignored` writes pictures of the joins with the 3D look.

use emb_geom::{BBox, Path, Point};
use emb_model::cross::{Cell, CrossStitch, Part};
use emb_model::hooping::{DEFAULT_MARGIN_MM, DEFAULT_OVERLAP_MM};
use emb_model::{
    Design, HoopCatalog, HoopingLayout, Lettering, ObjectKind, Rgb, SatinGeometry, SatinParams, StitchDesign,
    StitchKind, StitchRecord, ThreadId,
};
use emb_render::density::DensityMap;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn line(pts: &[Point]) -> Path {
    pts[1..].iter().fold(Path::new().move_to(pts[0]), |q, r| q.line_to(*r))
}

fn satin(geometry: SatinGeometry) -> ObjectKind {
    ObjectKind::Satin {
        geometry,
        params: SatinParams::default(),
    }
}

fn text(s: &str, height: f64, y: f64) -> ObjectKind {
    let font = emb_letter::bundled::embroidery("Round Sans").expect("bundled font");
    let mut l = Lettering::new(s, emb_letter::LetterSource::font_ref(&font), height, p(0.0, y));
    l.justify = emb_model::Justify::Center;
    emb_letter::relayout(&mut l, &font);
    ObjectKind::Lettering(Box::new(l))
}

/// The objects to cut, each on its own.
fn samples() -> Vec<(&'static str, ObjectKind)> {
    let wave: Vec<Point> = (0..=160)
        .map(|k| {
            let x = -160.0 + 2.0 * f64::from(k);
            p(x, 15.0 * emb_geom::math::sin(x / 25.0))
        })
        .collect();
    let mut cross = CrossStitch::new(p(-150.0, -20.0), 2.5);
    for row in 0..16 {
        for col in 0..120 {
            cross.cells.push(Cell {
                row,
                col,
                part: Part::Full,
            });
        }
    }
    let rows = ObjectKind::Fill {
        outer: Path::rect(BBox::from_center_size(Point::ZERO, 320.0, 40.0)),
        holes: Vec::new(),
        params: Default::default(),
    };
    vec![
        ("satin", satin(SatinGeometry::from_centerline(&line(&wave), 5.0))),
        (
            "satin-slant",
            satin(SatinGeometry::from_centerline(
                &line(&[p(-150.0, -60.0), p(150.0, 60.0)]),
                7.0,
            )),
        ),
        ("lettering", text("Embroidery", 45.0, 0.0)),
        ("letter", text("S", 420.0, 0.0)),
        ("cross", ObjectKind::CrossStitch(Box::new(cross))),
        ("stitches", stitches_of(rows)),
        (
            "stitches-satin",
            stitches_of(satin(SatinGeometry::from_centerline(&line(&wave), 5.0))),
        ),
    ]
}

fn design(kind: ObjectKind) -> Design {
    let mut d = Design::new("cut");
    d.add_thread("Blue", Rgb(40, 80, 170));
    d.add_object(ThreadId(0), kind);
    d
}

fn sew(d: &Design) -> StitchDesign {
    let (s, _) = emb_cli::stitches(&emb_cli::Input::Design(Box::new(d.clone())), None).unwrap();
    let back = d.from_hoop_transform();
    StitchDesign {
        records: s
            .records
            .iter()
            .map(|r| StitchRecord {
                pos: back.apply(r.pos),
                ..*r
            })
            .collect(),
        ..s
    }
}

/// The stitches of an object as one stitch object, as from a machine file.
fn stitches_of(kind: ObjectKind) -> ObjectKind {
    let d = emb_model::design_from_stitches(&sew(&design(kind)), "file");
    d.objects()[0].kind.clone()
}

/// The design in hoopings of the Crown hoop, and the files of all hoopings
/// on the fabric.
fn cut(d: &Design) -> (Vec<Design>, StitchDesign) {
    let hoop = HoopCatalog::builtin().get("topaz20_crown").unwrap().clone();
    let mut d = d.clone();
    d.hooping = HoopingLayout::auto(&d, &hoop, DEFAULT_OVERLAP_MM, DEFAULT_MARGIN_MM);
    d.hooping.as_mut().unwrap().marks = false;
    let mut all = StitchDesign::default();
    let mut out = Vec::new();
    for h in d.hoopings(&hoop) {
        assert!(h.warnings.is_empty(), "{:?}", h.warnings);
        let s = sew(&h.design);
        // Each stitch is in the field of its machine.
        let to = h.design.output_transform();
        for r in s.records.iter().filter(|r| r.kind == StitchKind::Stitch) {
            assert!(hoop.contains(to.apply(r.pos), 0.0), "{:?}", r.pos);
        }
        if !all.records.is_empty() {
            let pos = all.records[all.records.len() - 1].pos;
            all.records.push(StitchRecord::new(pos, StitchKind::ColorChange));
        }
        all.threads.extend(s.threads);
        all.records
            .extend(s.records.into_iter().filter(|r| r.kind != StitchKind::End));
        out.push(h.design);
    }
    (out, all)
}

/// Sewn together, the parts cover what the whole object covers, and the
/// join has no gap and no hard ridge.
#[test]
fn the_parts_agree_and_the_join_is_not_a_ridge() {
    for (name, kind) in samples() {
        let d = design(kind);
        let whole = sew(&d);
        let (parts, both) = cut(&d);
        assert!(parts.len() >= 2, "{name}");
        let (a, b) = (DensityMap::of(&whole).unwrap(), DensityMap::of(&both).unwrap());
        let (mut open, mut more, mut cells, mut worst) = (0, 0, 0, (0.0f64, Point::ZERO));
        for r in 0..a.rows {
            for c in 0..a.cols {
                let at = a.cell_center(c, r);
                let (x, y) = (a.layers_at(at), b.layers_at(at));
                if x >= 0.8 {
                    cells += 1;
                    // Less than a third of the thread of the whole object.
                    if y < x / 3.0 {
                        open += 1;
                    }
                }
                if y > x + worst.0 {
                    worst = (y - x, at);
                }
            }
        }
        for r in 0..b.rows {
            for c in 0..b.cols {
                let at = b.cell_center(c, r);
                // Thread where the whole object has none in the 3 × 3 cells.
                if b.layers_at(at) > 0.6 && a.layers_at(at) < 0.05 {
                    more += 1;
                }
            }
        }
        println!(
            "{name}: {} hoopings, {cells} cells, {open} open, {more} outside, max {:.1} (whole {:.1}), most more {:.1} at {:?}, {} and {} stitches",
            parts.len(),
            b.max_layers(),
            a.max_layers(),
            worst.0,
            worst.1,
            whole.stitch_count(),
            both.stitch_count(),
        );
        assert!(open <= 4, "{name}: {open} open cells");
        assert!(more <= 4, "{name}: {more} cells outside");
    }
}

/// Pictures of the joins: the whole object, and its parts together.
#[test]
#[ignore]
fn write_the_pictures_of_the_joins() {
    let dir = std::path::PathBuf::from(std::env::var("EMB_CUT_PICTURES").expect("set EMB_CUT_PICTURES"));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, kind) in samples() {
        let d = design(kind);
        let look = emb_cli::picture_look(&d, false);
        let whole = sew(&d);
        let (_, both) = cut(&d);
        let ext = d.view_extents().unwrap();
        // The place on the split line x = 0 (or y = 0) that has thread.
        let map = DensityMap::of(&both).unwrap();
        let at = (0..map.rows)
            .map(|r| p(0.0, map.cell_center(0, r).y))
            .find(|q| map.layers_at(*q) > 0.8)
            .unwrap_or(ext.center());
        for (kind, s) in [("whole", &whole), ("cut", &both)] {
            let segments = emb_render::segments(s);
            for (zoom, b, px) in [
                ("all", ext.expand(5.0), 4.0),
                (
                    "join",
                    BBox::from_center_size(at + p(0.0, if name == "letter" { 0.0 } else { 6.0 }), 36.0, 26.0),
                    24.0,
                ),
            ] {
                let pic =
                    emb_render::raster::picture_at_look(&segments, &[], b, px, 0.4, Some(Rgb(235, 232, 225)), &look);
                std::fs::write(dir.join(format!("{name}-{zoom}-{kind}.png")), pic.png()).unwrap();
            }
        }
    }
}
