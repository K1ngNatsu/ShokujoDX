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
