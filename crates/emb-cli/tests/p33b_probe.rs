//! The machine files of the corpus and of random designs, as one line of
//! hashes for each design and format (P33 Milestones 1 and 2): run it on two
//! commits and compare the files, to see that no file changed.
//!
//! `P33B_HASHES=<file> cargo test --release -p emb-cli --test p33b_probe --
//! --ignored`; `P33B_N` is the number of random designs (600).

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

#[test]
#[ignore = "a probe: it writes a file"]
fn probe_p33b_hashes() {
    let file = std::env::var("P33B_HASHES").expect("P33B_HASHES=<file>");
    let n = std::env::var("P33B_N").ok().and_then(|n| n.parse().ok()).unwrap_or(600);
    let corpus: Vec<(String, Design)> = (emb_cli::corpus::NAMES.iter())
        .filter_map(|n| Some((n.to_string(), emb_cli::corpus::build(n)?)))
        .collect();
    let small: Vec<Design> = (corpus.iter())
        .map(|(_, d)| d.clone())
        .filter(|d| d.objects().len() < 30)
        .collect();
    let machines = MachineCatalog::builtin().machines;
    let mut out = String::new();
    let mut line = |name: &str, d: &Design, k: usize| {
        let m = &machines[k % machines.len()];
        let plan = build_plan(d, &PlanOptions::for_machine(m), &mut StitchCache::default());
        let needles = emb_model::needles::plan_for(d, &plan.stitches, m, None);
        out.push_str(&format!(
            "{name} {} {:016x}",
            m.id,
            emb_cli::fingerprint(&plan.stitches)
        ));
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
        out.push_str(&format!(" project:{:016x}\n", hash(text.as_bytes())));
    };
    for (k, (name, d)) in corpus.iter().enumerate() {
        line(name, d, k);
    }
    for seed in 0..n {
        let mut r = Random(seed as u64 * 104_729 + 11);
        let d = design(&mut r, &small);
        line(&format!("random{seed}"), &d, seed);
    }
    std::fs::write(file, out).unwrap();
}
