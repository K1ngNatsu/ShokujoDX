//! A probe of phase P25 (the audit of P25): the settings of stitch control
//! with random and with wrong values (not a number, infinite, negative,
//! very large), on closed, open, reversed and degenerate shapes.
//!
//! Each design must sew in a short time with a limited number of stitches,
//! each a real number and not far from its shape; two plans of one design
//! are the same; a design of real numbers is the same after its file; the
//! Ink/Stitch file of each one can be written.
//!
//! `cargo test --release -p emb-cli --test probes p25_probe -- --ignored --nocapture`

use std::time::{Duration, Instant};

use emb_geom::{Path, Point, Transform};
use emb_model::object::DensityStep;
use emb_model::{
    ColumnPattern, Corner, CornerLimits, Design, DirectionLine, FillParams, FillPattern, LineBorder, ObjectKind, Rgb,
    RowEnds, RowOffsets, RunPass, RunStyle, RunningParams, SatinGeometry, SatinParams, Sculpt, SculptPart, TieWhen,
    Ties, TrimMode, Underlay, UnderlayLayer, project,
};
use emb_stitch::{PlanOptions, StitchCache, build_plan};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        (self.next() >> 8) % n
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn yes(&mut self) -> bool {
        self.below(2) == 1
    }

    /// A value in the range, or (with `wrong`, one time in ten) one that a
    /// damaged file can have.
    fn value(&mut self, lo: f64, hi: f64, wrong: bool) -> f64 {
        if wrong && self.below(10) == 0 {
            // Few very large values: an object with one of them is refused.
            const WRONG: [f64; 12] = [
                f64::NAN,
                f64::NAN,
                -1.0,
                -1.0,
                0.0,
                0.0,
                1e-9,
                60.0,
                900.0,
                -900.0,
                f64::INFINITY,
                1e300,
            ];
            WRONG[self.below(12) as usize]
        } else {
            lo + (hi - lo) * self.unit()
        }
    }
}

/// A closed line, one time in two reversed, at times with no area.
fn closed(r: &mut Rng) -> Path {
    let p = Point::new;
    let mut pts = match r.below(6) {
        0 => vec![p(0.0, 0.0), p(20.0, 0.0), p(20.0, 14.0), p(0.0, 14.0)],
        1 => vec![
            p(0.0, 0.0),
            p(20.0, 0.0),
            p(20.0, 5.0),
            p(6.0, 5.0),
            p(6.0, 11.0),
            p(20.0, 11.0),
            p(20.0, 16.0),
            p(0.0, 16.0),
        ],
        2 => (0..40)
            .map(|i| {
                let a = f64::from(i) * std::f64::consts::TAU / 40.0;
                p(10.0 + 9.0 * a.cos(), 10.0 + 7.0 * a.sin())
            })
            .collect(),
        3 => (0..10)
            .map(|i| {
                let a = f64::from(i) * std::f64::consts::TAU / 10.0;
                let k = if i % 2 == 0 { 10.0 } else { 4.0 };
                p(10.0 + k * a.cos(), 10.0 + k * a.sin())
            })
            .collect(),
        4 => vec![p(0.0, 0.0), p(20.0, 0.0), p(20.0, 0.0), p(10.0, 0.0)],
        _ => vec![p(0.0, 0.0), p(20.0, 0.3), p(0.0, 0.6)],
    };
    if r.yes() {
        pts.reverse();
    }
    Path::polygon(&pts)
}

fn open(r: &mut Rng) -> Path {
    let p = Point::new;
    let mut pts = match r.below(5) {
        0 => vec![p(0.0, 0.0), p(20.0, 0.0)],
        1 => vec![p(0.0, 14.0), p(6.0, 0.0), p(12.0, 14.0), p(13.0, 0.0)],
        2 => vec![p(0.0, 0.0), p(20.0, 0.0), p(0.0, 0.0)],
        3 => vec![p(5.0, 5.0), p(5.0, 5.0)],
        _ => (0..60)
            .map(|i| p(f64::from(i) * 0.4, 6.0 + 5.0 * (f64::from(i) * 0.2).sin()))
            .collect(),
    };
    if r.yes() {
        pts.reverse();
    }
    pts[1..]
        .iter()
        .fold(Path::new().move_to(pts[0]), |path, q| path.line_to(*q))
}

fn underlay(r: &mut Rng, wrong: bool) -> Underlay {
    if r.yes() {
        return Underlay::Auto;
    }
    let layers = (0..r.below(if wrong { 40 } else { 4 }))
        .map(|_| {
            let (inset_mm, stitch_mm) = (r.value(-2.0, 2.0, wrong), r.value(0.0, 4.0, wrong));
            let spacing_mm = r.value(1.0, 4.0, wrong);
            match r.below(4) {
                0 => UnderlayLayer::CenterWalk { stitch_mm },
                1 => UnderlayLayer::EdgeWalk { inset_mm, stitch_mm },
                2 => UnderlayLayer::Zigzag { inset_mm, spacing_mm },
                _ => UnderlayLayer::Tatami {
                    inset_mm,
                    spacing_mm,
                    angle_deg: r.value(-180.0, 180.0, wrong),
                    stitch_mm,
                },
            }
        })
        .collect();
    Underlay::Custom(layers)
}

fn satin(r: &mut Rng, wrong: bool) -> SatinParams {
    let table = r.below(if wrong { 40 } else { 5 });
    SatinParams {
        auto_spacing: r.yes(),
        spacing_table: (0..table)
            .map(|_| DensityStep {
                width_mm: r.value(0.0, 10.0, wrong),
                percent: r.value(50.0, 200.0, wrong),
            })
            .collect(),
        thread_percent: r.value(70.0, 180.0, wrong),
        repeats: if wrong {
            r.below(1 << 32) as u32
        } else {
            r.below(6) as u32
        },
        short_distance_mm: r.value(0.0, 0.8, wrong),
        short_percent: r.value(0.0, 40.0, wrong),
        underlay: underlay(r, wrong),
        ..SatinParams::with_pattern(if r.yes() {
            ColumnPattern::Satin
        } else {
            [
                ColumnPattern::Raised { layers: 2 },
                ColumnPattern::Zigzag,
                ColumnPattern::EStitch,
                ColumnPattern::Square,
            ][r.below(4) as usize]
        })
    }
}

fn kind(r: &mut Rng, wrong: bool) -> ObjectKind {
    match r.below(4) {
        0 => {
            let pattern = match r.below(4) {
                0 => FillPattern::Columns {
                    column: ColumnPattern::Satin,
                },
                1 => FillPattern::all()[r.below(FillPattern::all().len() as u64) as usize].clone(),
                _ => FillPattern::Tatami,
            };
            let offsets = r.below(if wrong { 200 } else { 6 });
            ObjectKind::Fill {
                outer: closed(r),
                holes: if r.yes() {
                    vec![Path::ellipse(Point::new(10.0, 8.0), 2.5, 2.0)]
                } else {
                    Vec::new()
                },
                params: FillParams {
                    angle_deg: r.value(0.0, 180.0, false),
                    underlay: underlay(r, wrong),
                    underlay_by_section: r.yes(),
                    row_offsets: match r.below(3) {
                        0 => None,
                        1 => Some(RowOffsets::Step {
                            forward_percent: r.value(0.0, 100.0, wrong),
                            back_percent: r.value(0.0, 100.0, wrong),
                        }),
                        _ => Some(RowOffsets::List {
                            offsets_percent: (0..offsets).map(|_| r.value(0.0, 100.0, wrong)).collect(),
                        }),
                    },
                    row_random_percent: r.value(0.0, 100.0, wrong),
                    row_ends: match r.below(3) {
                        0 => RowEnds::Square,
                        1 => RowEnds::Slanted,
                        _ => RowEnds::Staggered {
                            short_mm: r.value(0.0, 2.0, wrong),
                        },
                    },
                    pull_b_mm: r.yes().then(|| r.value(0.0, 1.0, wrong)),
                    pull_percent: r.value(0.0, 10.0, wrong),
                    section_overlap_mm: r.value(0.0, 3.0, wrong),
                    travel_margin_mm: r.value(0.0, 3.0, wrong),
                    direction: (r.below(3) == 0).then(|| DirectionLine {
                        points: vec![Point::new(-1.0, 5.0), Point::new(10.0, 3.0), Point::new(22.0, 6.0)],
                        angle_deg: 90.0,
                        rest_angle_deg: r.yes().then(|| r.value(0.0, 180.0, wrong)),
                    }),
                    ..FillParams::default().with_pattern(pattern)
                },
            }
        }
        1 => ObjectKind::Satin {
            geometry: SatinGeometry::from_centerline(&open(r), r.value(1.0, 9.0, false)),
            params: satin(r, wrong),
        },
        2 => {
            let path = if r.yes() { closed(r) } else { open(r) };
            let border = LineBorder {
                column: satin(r, wrong),
                corner: [Corner::Mitre, Corner::Cap, Corner::Lap][r.below(3) as usize],
                limits: CornerLimits {
                    angle_deg: r.value(5.0, 170.0, wrong),
                    mitre: r.value(1.0, 5.0, wrong),
                    lap_percent: r.value(0.0, 150.0, wrong),
                },
                ..LineBorder::new(r.value(1.0, 6.0, false), ColumnPattern::Satin)
            };
            ObjectKind::Running {
                path,
                params: RunningParams {
                    border: Some(border),
                    ..RunningParams::default()
                },
            }
        }
        _ => {
            let part = |r: &mut Rng| SculptPart {
                stitch_mm: r.value(1.0, 4.0, wrong),
                times: if wrong {
                    r.below(1 << 32) as u32
                } else {
                    r.below(10) as u32
                },
                in_a_row: if wrong {
                    r.below(1 << 32) as u32
                } else {
                    r.below(5) as u32
                },
            };
            let sculpt = Sculpt {
                first: part(r),
                second: part(r),
            };
            ObjectKind::Running {
                path: if r.yes() { closed(r) } else { open(r) },
                params: RunningParams {
                    curve_gap_mm: r.value(0.0, 0.5, wrong),
                    repeats: if wrong {
                        r.below(1 << 32) as u32
                    } else {
                        r.below(10) as u32
                    },
                    style: [
                        RunStyle::Run,
                        RunStyle::Backstitch,
                        RunStyle::Stemstitch,
                        RunStyle::Sculpture,
                    ][r.below(4) as usize],
                    pass: [
                        RunPass::Once,
                        RunPass::Backtrack,
                        RunPass::Repeat,
                        RunPass::Redwork,
                        RunPass::Branch,
                    ][r.below(5) as usize],
                    sculpt: r.yes().then_some(sculpt),
                    ..RunningParams::default()
                },
            }
        }
    }
}

fn design(r: &mut Rng, wrong: bool) -> Design {
    let mut d = Design::new("probe");
    let t = d.add_thread("Black", Rgb(0, 0, 0));
    for i in 0..=r.below(3) {
        let mut k = kind(r, wrong);
        k.transform(&Transform::translate(i as f64 * 25.0, 0.0));
        let id = d.add_object(t, k);
        let f = &mut d.object_mut(id).unwrap().functions;
        f.trim = [
            TrimMode::Auto,
            TrimMode::Always,
            TrimMode::Never,
            TrimMode::Hidden,
            TrimMode::Run,
            TrimMode::Jump,
        ][r.below(6) as usize];
        f.ties = Ties {
            when: match r.below(3) {
                0 => TieWhen::Trim,
                1 => TieWhen::Always,
                _ => TieWhen::Far {
                    over_mm: r.value(0.0, 20.0, wrong),
                },
            },
            stitches: if wrong {
                r.below(256) as u8
            } else {
                2 * r.below(5) as u8
            },
            length_mm: r.value(0.0, 3.0, wrong),
        };
    }
    d.travel_stitch_mm = r.yes().then(|| r.value(0.5, 12.0, wrong));
    d
}

/// The faults of the design with the seed `seed`.
fn check(seed: u64, wrong: bool) -> Vec<String> {
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let d = design(&mut r, wrong);
    let mut faults = Vec::new();
    let start = Instant::now();
    let plan = build_plan(&d, &PlanOptions::default(), &mut StitchCache::default());
    let took = start.elapsed();
    if took > Duration::from_secs(2) {
        faults.push(format!("{:.1} s", took.as_secs_f64()));
    }
    let recs = &plan.stitches.records;
    if recs.len() > 400_000 {
        faults.push(format!("{} records", recs.len()));
    }
    if let Some(p) = recs.iter().find(|p| !p.pos.x.is_finite() || !p.pos.y.is_finite()) {
        faults.push(format!("not a number: {p:?}"));
    }
    // The shapes are in (0, 0) to (100, 20); a sharp mitre goes out most. A
    // wrong pull compensation of 900 mm sews as it says.
    let out = if wrong { 2000.0 } else { 30.0 };
    if let Some(p) = recs
        .iter()
        .find(|p| !(-out..=100.0 + out).contains(&p.pos.x) || !(-out..=20.0 + out).contains(&p.pos.y))
    {
        faults.push(format!("far away: {p:?}"));
    }
    if build_plan(&d, &PlanOptions::default(), &mut StitchCache::default()).stitches != plan.stitches {
        faults.push("two plans are not the same".into());
    }
    if !wrong {
        match project::from_str(&project::to_string(&d)) {
            Ok(back) => {
                if build_plan(&back, &PlanOptions::default(), &mut StitchCache::default()).stitches != plan.stitches {
                    faults.push("not the same after its file".into());
                }
            }
            Err(e) => faults.push(format!("its file: {e}")),
        }
    }
    let _ = emb_formats::inkstitch::write::write_inkstitch(
        &d,
        &emb_stitch::object::underlay_layers,
        &emb_stitch::object::sewn_parts,
    );
    faults
}

#[test]
#[ignore = "a probe of the audit of P25"]
fn probe_p25_settings() {
    let n: u64 = std::env::var("PROBE_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000);
    let next = std::sync::atomic::AtomicU64::new(0);
    let faults = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    let wrong = i % 2 == 1;
                    let found =
                        std::panic::catch_unwind(|| check(i + 1, wrong)).unwrap_or_else(|_| vec!["PANIC".into()]);
                    if !found.is_empty() {
                        faults
                            .lock()
                            .unwrap()
                            .push(format!("{i} (wrong {wrong}): {}", found.join("; ")));
                    }
                }
            });
        }
    });
    let faults = faults.into_inner().unwrap();
    println!("{n} designs, {} with a fault", faults.len());
    for f in faults.iter().take(40) {
        println!("  {f}");
    }
    assert!(faults.is_empty());
}

#[test]
#[ignore = "one design of the probe of P25 (PROBE_SEED)"]
fn probe_p25_one() {
    let Ok(i) = std::env::var("PROBE_SEED") else {
        println!("PROBE_SEED=<number> is not set");
        return;
    };
    let i: u64 = i.parse().unwrap();
    let wrong = i % 2 == 1;
    let mut r = Rng((i + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for o in design(&mut r, wrong).objects() {
        println!("{:?}", o.kind);
    }
    println!("{:?}", check(i + 1, wrong));
}
