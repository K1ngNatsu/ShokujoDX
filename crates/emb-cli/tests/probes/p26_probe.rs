//! Random designs with objects in objects, branches and functions at
//! stitches (P26). `P26_PROBE=<number>` tries more of them:
//! `P26_PROBE=1000 cargo test --release -p emb-cli --test probes p26_probe`.

use emb_geom::{Point, Transform};
use emb_model::{
    Design, DesignObject, Document, FunctionKind, ObjectId, ObjectKind, StitchFunction, StitchKind, StitchPlace,
    project,
};
use emb_stitch::{StitchCache, StitchPlan, build_plan, stitch_object};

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

fn plan(d: &Design, cache: &mut StitchCache) -> StitchPlan {
    build_plan(d, &Default::default(), cache)
}

/// Some objects of up to three designs of the corpus.
fn design(r: &mut Random, corpus: &[Design]) -> Design {
    let mut d = Design::new("");
    for _ in 0..1 + r.below(3) {
        let from = &corpus[r.below(corpus.len())];
        let objects: Vec<DesignObject> = from.objects().iter().map(|o| (**o).clone()).collect();
        d.paste_objects(&objects, &from.threads);
    }
    // Letters in threads of their own (P27, ADR 0297).
    if r.below(2) == 0 {
        while d.threads.len() < 3 {
            let n = d.threads.len() as u8;
            d.add_thread(format!("More {n}"), emb_model::Rgb(n * 90, 40, 160));
        }
        let threads: Vec<_> = d.threads.iter().map(|t| t.id).collect();
        let ids: Vec<ObjectId> = d.objects().iter().map(|o| o.id).collect();
        for id in ids {
            if let Some(ObjectKind::Lettering(l)) = d.object_mut(id).map(|o| &mut o.kind) {
                for index in l.letters.iter().map(|x| x.index).collect::<Vec<_>>() {
                    if r.below(3) == 0 {
                        l.edit_mut(index).thread = Some(threads[r.below(threads.len())]);
                    }
                }
            }
        }
    }
    d
}

fn change(r: &mut Random, d: &mut Design, ids: &[ObjectId]) {
    let some: Vec<ObjectId> = ids.iter().copied().filter(|_| r.below(3) == 0).collect();
    let (a, b) = (ids[r.below(ids.len())], ids[r.below(ids.len())]);
    let place = StitchPlace {
        at: Point::new(r.between(-40.0, 40.0), r.between(-40.0, 40.0)),
        along: r.between(0.0, 1.0),
        under: r.below(2) == 0,
    };
    let kind = match r.below(9) {
        0 | 1 => {
            let before = d.clone();
            if d.branch_objects(&some, r.between(0.0, 3.0)).is_ok() {
                order_stays(&before, d, &some);
            }
            return;
        }
        2 => {
            d.insert_into(a, place, &[b]);
            return;
        }
        3 => {
            d.transform_objects(&some, &Transform::rotate_deg(r.between(-90.0, 90.0)));
            return;
        }
        4 => {
            d.duplicate_objects(&some, Point::new(r.between(-9.0, 9.0), 0.0));
            return;
        }
        5 => {
            d.remove_object(a);
            return;
        }
        6 => FunctionKind::Object { id: b },
        7 => FunctionKind::Color {
            thread: d.threads[r.below(d.threads.len())].id,
        },
        _ => [
            FunctionKind::Trim,
            FunctionKind::Stop { note: "x".into() },
            FunctionKind::NeedleOut,
            FunctionKind::NeedleIn,
            FunctionKind::EmptyJumps { count: 3 },
            FunctionKind::EmptyStitches { count: 2 },
        ][r.below(6)]
        .clone(),
    };
    if let Some(o) = d.object_mut(a) {
        o.stitch_functions.push(StitchFunction::new(place, kind));
    }
}

/// A branch changes nothing in what lies over or under the objects that are
/// not selected.
fn order_stays(before: &Design, after: &Design, selected: &[ObjectId]) {
    let place = |d: &Design| {
        let p = plan(d, &mut StitchCache::default());
        let mut first = std::collections::HashMap::new();
        for (k, s) in p.spans.iter().enumerate() {
            first.entry(s.object).or_insert(k);
        }
        first
    };
    let (old, new) = (place(before), place(after));
    let inside = before.inserted();
    let area = |id: ObjectId| emb_model::shaping::area_of(&before.object(id)?.kind);
    for b in before
        .objects()
        .iter()
        .map(|o| o.id)
        .filter(|id| !selected.contains(id))
    {
        for &a in selected {
            if inside.contains_key(&a) || inside.contains_key(&b) || inside.values().any(|i| i.host == a) {
                continue;
            }
            let (Some(x), Some(y)) = (area(a), area(b)) else {
                continue;
            };
            let both: f64 = emb_geom::region::intersection(&x, &y).iter().map(|r| r.area()).sum();
            let order = |m: &std::collections::HashMap<ObjectId, usize>| Some(m.get(&a)? < m.get(&b)?);
            if both > 0.5
                && let (Some(was), Some(is)) = (order(&old), order(&new))
            {
                assert_eq!(was, is, "{a:?} and {b:?}: {both} mm²");
            }
        }
    }
}

fn check(d: &Design, cache: &mut StitchCache, r: &mut Random, what: &str) {
    let p = plan(d, cache);
    let again = plan(d, &mut StitchCache::default());
    assert!(
        p.stitches.records == again.stitches.records,
        "{what}: the cache gives another plan"
    );
    let finite = |q: Point| q.x.is_finite() && q.y.is_finite();
    assert!(p.stitches.records.iter().all(|r| finite(r.pos)), "{what}");
    assert!(
        p.spans.windows(2).all(|w| w[0].records.end <= w[1].records.start),
        "{what}"
    );
    assert!(
        p.functions.iter().all(|f| f.record < p.stitches.records.len()),
        "{what}"
    );
    // Each object with stitches is in the plan, with most of them.
    for o in d.objects().iter().filter(|o| o.kind.sews()) {
        let alone: usize = stitch_object(o, Point::ZERO).map_or(0, |s| s.runs.iter().map(|r| r.points.len()).sum());
        let own = p.spans.iter().filter(|s| s.object == o.id);
        let has: usize = own.map(|s| s.records.len()).sum();
        assert!(alone <= 5 || has > 0, "{what}: object {:?} does not sew", o.id);
        assert!(alone <= 200 || has * 10 > alone * 6, "{what}: {has} of {alone}");
    }
    // The place of a stitch gives the needle point there. (The plan cuts a
    // stitch that is too long: there it is one of its two ends.)
    let stitches: Vec<usize> = (p.spans.iter())
        .filter(|s| s.records.len() > 8)
        .flat_map(|s| s.records.start + 3..s.records.end - 3)
        .filter(|i| p.stitches.records[*i].kind == StitchKind::Stitch)
        .collect();
    if let Some(&at) = stitches.get(r.below(stitches.len()))
        && let Some((id, place)) = emb_stitch::function_place(d, cache, &p, at)
    {
        let to = d.output_transform().apply(place.at);
        assert!(
            to.distance(p.stitches.records[at].pos) < 12.2,
            "{what}: {id:?} {to:?} {:?}",
            p.stitches.records[at].pos
        );
    }
    let text = project::to_string(d);
    let back = project::from_str(&text).unwrap();
    assert!(project::to_string(&back) == text, "{what}: another file after a reload");
}

#[test]
fn objects_in_objects_branches_and_functions() {
    let corpus: Vec<Design> = (emb_cli::corpus::NAMES.iter())
        .filter_map(|n| emb_cli::corpus::build(n))
        .filter(|d| d.objects().len() < 40)
        .collect();
    let more = std::env::var("P26_PROBE").ok().and_then(|n| n.parse().ok());
    for seed in 0..more.unwrap_or(12) {
        let mut r = Random(seed * 104_729 + 7);
        let mut doc = Document::new(design(&mut r, &corpus));
        let ids: Vec<ObjectId> = doc.design().objects().iter().map(|o| o.id).collect();
        let before = project::to_string(doc.design());
        let mut cache = StitchCache::default();
        for step in 0..1 + r.below(6) {
            doc.edit("change", |d| change(&mut r, d, &ids));
            check(doc.design(), &mut cache, &mut r, &format!("seed {seed}, step {step}"));
        }
        while doc.undo().is_some() {}
        assert!(project::to_string(doc.design()) == before, "seed {seed}: undo");
    }
}
