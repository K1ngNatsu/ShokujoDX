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
