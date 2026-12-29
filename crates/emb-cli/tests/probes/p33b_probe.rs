//! The machine files of P33. `probe_p33b_settings` gives random designs random
//! file settings and a borer, writes each format and reads it back (`P33B_N`:
//! the number of designs, 600 if not given).

use emb_geom::{Point, Transform};
use emb_model::{
    Design, DesignObject, FunctionKind, MachineCatalog, NeedlePin, ObjectId, StitchFunction, StitchPlace, TrimMode,
};
use emb_stitch::{PlanOptions, StitchCache, build_plan};

/// The formats that the program wrote before P33.
const FORMATS: [&str; 10] = ["dst", "vp3", "pes", "pec", "exp", "jef", "xxx", "tbf", "tap", "u01"];

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = (self.0.wrapping_mul(6364136223846793005)).wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn below(&mut self, n: usize) -> usize {
        self.next() as usize % n.max(1)
    }

    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * (self.next() as f64 / (1u64 << 31) as f64)
    }
}

/// Objects of some designs of the corpus, with other functions, needles and
/// functions at stitches.
fn design(r: &mut Random, corpus: &[Design]) -> Design {
    let mut d = Design::new("random");
    for _ in 0..1 + r.below(3) {
        let from = &corpus[r.below(corpus.len())];
        let objects: Vec<DesignObject> = from.objects().iter().map(|o| (**o).clone()).collect();
        d.paste_objects(&objects, &from.threads);
        if r.below(3) == 0 {
            d.start_end = from.start_end;
        }
    }
    let ids: Vec<ObjectId> = d.objects().iter().map(|o| o.id).collect();
    d.transform_objects(&ids, &Transform::rotate_deg(r.between(-90.0, 90.0)));
    for &id in &ids {
        let thread = d.threads[r.below(d.threads.len())].id;
        let place = StitchPlace {
            at: Point::new(r.between(-40.0, 40.0), r.between(-40.0, 40.0)),
            along: r.between(0.0, 1.0),
            under: r.below(2) == 0,
        };
        let kinds = [
            FunctionKind::Trim,
            FunctionKind::Stop { note: "x".into() },
            FunctionKind::NeedleOut,
            FunctionKind::NeedleIn,
            FunctionKind::EmptyJumps { count: 3 },
            FunctionKind::EmptyStitches { count: 2 },
            FunctionKind::Color { thread },
        ];
        let Some(o) = d.object_mut(id) else { continue };
        if r.below(4) == 0 {
            o.functions.trim = [TrimMode::Always, TrimMode::Never, TrimMode::Jump, TrimMode::Hidden][r.below(4)];
        }
        o.functions.stop |= r.below(6) == 0;
        o.functions.slow |= r.below(6) == 0;
        if r.below(4) == 0 {
            let kind = kinds[r.below(kinds.len())].clone();
            o.stitch_functions.push(StitchFunction::new(place, kind));
        }
    }
    if r.below(3) == 0 {
        let thread = d.threads[r.below(d.threads.len())].id;
        d.needles.push(NeedlePin {
            thread,
            needle: 1 + r.below(12) as u8,
        });
    }
    d
}

fn hash(bytes: &[u8]) -> u64 {
    (bytes.iter()).fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The machine files of the corpus and of random designs: a line of hashes
/// for each design (`old_designs`).
pub fn old_lines() -> Vec<String> {
    let corpus: Vec<(String, Design)> = (emb_cli::corpus::NAMES.iter())
        .filter_map(|n| Some((n.to_string(), emb_cli::corpus::build(n)?)))
        .collect();
    let small: Vec<Design> = (corpus.iter())
        .map(|(_, d)| d.clone())
        .filter(|d| d.objects().len() < 30)
        .collect();
    let machines = MachineCatalog::builtin().machines;
    let mut lines = Vec::new();
    let mut line = |name: &str, d: &Design, k: usize| {
        let m = &machines[k % machines.len()];
        let plan = build_plan(d, &PlanOptions::for_machine(m), &mut StitchCache::default());
        let needles = emb_model::needles::plan_for(d, &plan.stitches, m, None);
        let mut out = format!("files {name} {} {:016x}", m.id, emb_cli::fingerprint(&plan.stitches));
        for ext in FORMATS {
            let bytes = emb_formats::write_machine_with(
                ext,
                &plan.stitches,
                "probe",
                "20260101000000",
                Some(m),
                needles.as_ref(),
            );
            out.push_str(&format!(" {ext}:{:016x}", hash(&bytes.unwrap())));
        }
        let text = emb_model::project::to_string(d);
        out.push_str(&format!(" project:{:016x}", hash(text.as_bytes())));
        lines.push(out);
    };
    for (k, (name, d)) in corpus.iter().enumerate() {
        line(name, d, k);
    }
    for seed in 0..600 {
        let mut r = Random(seed as u64 * 104_729 + 11);
        let d = design(&mut r, &small);
        line(&format!("random{seed}"), &d, seed);
    }
    lines
}

/// Random settings of the files. Some are out of range.
fn settings(r: &mut Random, m: &emb_model::MachineProfile) -> emb_model::FileSettings {
    let mut yes = |n: usize| r.below(n) == 0;
    let mut f = emb_model::FileSettings {
        start_stop: yes(3),
        end_trim: yes(2),
        end_stop: yes(3),
        end_mark: yes(3),
        no_trims: yes(3),
        no_speeds: yes(3),
        color_stop: yes(5),
        ..Default::default()
    };
    f.start_jumps = [0, 0, 1, 7, 255][r.below(5)];
    f.start_stitches = [0, 0, 1, 7, 255][r.below(5)];
    f.end_jumps = [0, 0, 1, 7, 255][r.below(5)];
    f.shortest_mm = [None, Some(0.8), Some(-1.0), Some(f64::NAN), Some(1e9)][r.below(5)];
    f.borer_needle = [None, Some(1), m.needles, Some(0), Some(200)][r.below(5)];
    f.borer_offset_mm = [0.0, 12.0, -3.5, f64::INFINITY][r.below(4)];
    f
}

#[test]
#[ignore = "a probe: it takes a minute"]
fn probe_p33b_settings() {
    let n = std::env::var("P33B_N").ok().and_then(|n| n.parse().ok()).unwrap_or(600);
    let small: Vec<Design> = (emb_cli::corpus::NAMES.iter())
        .filter_map(|n| emb_cli::corpus::build(n))
        .filter(|d| d.objects().len() < 30)
        .collect();
    let machines = MachineCatalog::builtin().machines;
    let mut written = std::collections::BTreeMap::new();
    let (mut standard, mut shorter, mut shortest, mut left_out, mut locks) = (0, 0, 0, 0, 0);
    for seed in 0..n {
        let mut r = Random(seed as u64 * 7_919 + 5);
        let mut d = design(&mut r, &small);
        if r.below(2) == 0 {
            let ids: Vec<ObjectId> = d.objects().iter().map(|o| o.id).filter(|_| r.below(3) == 0).collect();
            d.make_borer(&ids, 1.0);
        }
        let mut m = machines[seed % machines.len()].clone();
        m.default_format = emb_formats::WRITE_EXTENSIONS[r.below(12)].into();
        m.file = settings(&mut r, &m);
        let plan = build_plan(&d, &PlanOptions::for_machine(&m), &mut StitchCache::default());
        let s = &plan.stitches;
        let needles = emb_model::needles::plan_for(&d, s, &m, None);
        // The borer and the threads do not share a needle.
        if let (Some(p), Some(borer)) = (&needles, m.borer()) {
            for (i, needle) in p.blocks.iter().enumerate() {
                assert_eq!(*needle == borer, s.threads[i].borer, "{seed}: block {i}");
            }
        }
        // The numbers of the objects and the stops are of the records.
        assert!(plan.spans.iter().all(|o| o.records.end <= s.records.len()), "{seed}");
        let points = |s: &emb_model::StitchDesign| -> Vec<Point> {
            (s.records.iter())
                .filter(|r| r.kind == emb_model::StitchKind::Stitch)
                .map(|r| r.pos)
                .collect()
        };
        // The plan with the standard settings (and the same borer): the
        // settings change what they say and nothing else.
        let set = m.file.for_plan(&m.default_format);
        let mut plain = m.clone();
        plain.file = emb_model::FileSettings {
            borer_needle: m.borer(),
            ..Default::default()
        };
        let before = build_plan(&d, &PlanOptions::for_machine(&plain), &mut StitchCache::default()).stitches;
        let (old, new) = (points(&before), points(s));
        if m.shortest_stitch_mm() == m.min_stitch_length_mm {
            let more = if old.is_empty() {
                0
            } else {
                usize::from(set.start_stitches)
            };
            // With no trim, no jump or no speed code before it, a stitch
            // shorter than the shortest one of the machine can go.
            let short =
                |p: &[Point], k: usize| k > 0 && k < p.len() && p[k].distance(p[k - 1]) < m.min_stitch_length_mm;
            let (new, mut i, mut j) = (&new[more..], 0, 0);
            while i < new.len() || j < old.len() {
                // With no trim, an object can end with lock stitches where it
                // had one short stitch after a trim (that one is held by the
                // lock stitches of its start).
                let more_locks = set.no_trims
                    && i > 0
                    && i + 3 < new.len()
                    && new[i + 3] == new[i - 1]
                    && new[i + 1] == new[i - 1]
                    && new[i].distance(new[i - 1]) < 1.0;
                if new.get(i) == old.get(j) {
                    (i, j) = (i + 1, j + 1);
                } else if more_locks && !short(&old, j) {
                    (i, locks) = (i + 4, locks + 1);
                } else {
                    assert!(
                        short(&old, j) && (set.no_trims || set.no_speeds),
                        "{seed} {:?}: other needle points from {i} ({:?}) and {j} ({:?}, after {:?})",
                        m.file,
                        new.get(i),
                        old.get(j),
                        j.checked_sub(1).map(|j| old[j]),
                    );
                    (j, left_out) = (j + 1, left_out + 1);
                }
            }
            standard += 1;
        } else if m.shortest_stitch_mm() < m.min_stitch_length_mm {
            // Shorter lock stitches: the next object can start at another
            // place, so its needle points are other ones.
            shorter += 1;
        } else {
            // A stitch that goes leaves no gap longer than the setting.
            let mm = m.shortest_stitch_mm().max(0.5);
            let cell = |p: &Point| ((p.x / mm).floor() as i64, (p.y / mm).floor() as i64);
            let cells: std::collections::HashSet<_> = new.iter().map(cell).collect();
            for p in &old {
                let (x, y) = cell(p);
                let near = (-1..=1).any(|i| (-1..=1).any(|j| cells.contains(&(x + i, y + j))));
                assert!(near, "{seed}: no stitch near {p:?} with {mm} mm");
            }
            shortest += 1;
        }
        for ext in emb_formats::WRITE_EXTENSIONS {
            let bytes = emb_formats::write_machine_with(ext, s, "probe", "20260101000000", Some(&m), needles.as_ref());
            let Some(bytes) = bytes else {
                assert!(
                    ext == "sew" && emb_formats::why_not_written(ext, s, Some(&m)).is_some(),
                    "{seed} {ext}"
                );
                continue;
            };
            let back = emb_formats::read_machine(ext, &bytes).unwrap_or_else(|e| panic!("{seed} {ext}: {e}"));
            // The sequence that the user types has an entry for each code.
            if let Some(p) = needles.as_ref().filter(|_| ["dst", "exp", "tap"].contains(&ext)) {
                let codes = |r: &&emb_model::StitchRecord| {
                    matches!(r.kind, emb_model::StitchKind::ColorChange | emb_model::StitchKind::Stop)
                };
                let n = back.records.iter().filter(codes).count();
                assert_eq!(n + 1, p.sequence().len(), "{seed} {ext} {:?}", m.file);
            }
            // A file for a machine with no borer has no cuts of it.
            let without = emb_model::file_settings::without_borer(s, true).filter(|_| m.borer_in(ext).is_none());
            let own = points(without.as_ref().map_or(s, |w| &w.0));
            let moved = m.file_for_writer(ext).borer_offset_mm != 0.0 && s.threads.iter().any(|t| t.borer);
            // These formats have each needle point at its place (the others
            // move the design or add points: `check-writers.py`).
            if !["dst", "exp", "jef", "hus", "sew", "tap"].contains(&ext) || (moved && ext == "dst") {
                continue;
            }
            let read = points(&back);
            assert_eq!(read.len(), own.len(), "{seed} {ext} {:?}", m.file);
            let far = (read.iter().zip(&own)).map(|(a, b)| a.distance(*b)).fold(0.0, f64::max);
            assert!(far < 0.11, "{seed} {ext}: {far}");
            *written.entry(ext).or_insert(0) += 1;
        }
    }
    println!(
        "{written:?}, {standard} with the needle points of the standard plan ({left_out} short stitches less, {locks} ends with more lock stitches), {shortest} with a longer shortest stitch, {shorter} with a shorter one (not compared)"
    );
}
