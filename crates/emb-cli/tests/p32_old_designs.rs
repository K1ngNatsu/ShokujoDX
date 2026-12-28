//! A check for phase P32: random monograms, names of a team, name sheets and
//! typed key designs with only the settings of before the phase have the same
//! objects, the same file and the same stitches. The test writes one line for
//! each random design (a hash) and compares the lines with a file of an
//! earlier commit:
//! `EMB_OLD_DESIGNS=<file> cargo test --release -p emb-cli --test p32_old_designs -- --ignored --nocapture`
//! (the file is written if it is not there; make it with the commit before
//! your change).

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use emb_geom::Point;
use emb_letter::{AnyFont, bundled, keyboard, monogram, teamnames};
use emb_model::{
    BorderShape, BorderStitch, Design, FontRef, KeyboardCollection, Lettering, MonogramSpec, MonogramStyle,
    MonogramTemplate, ObjectKind, OrnamentPlace, OrnamentShape, Rgb, TeamNames,
};

/// A small random number maker with a fixed start (xorshift).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * ((self.next() >> 11) as f64 / (1u64 << 53) as f64)
    }
    fn one<T: Clone>(&mut self, v: &[T]) -> T {
        v[(self.next() % v.len() as u64) as usize].clone()
    }
}

/// The hash of the project file of `d` and of its stitches.
fn hash_of(d: &Design) -> u64 {
    let plan = emb_stitch::build_plan(d, &emb_stitch::PlanOptions::default(), &mut Default::default());
    let mut h = std::collections::hash_map::DefaultHasher::new();
    emb_model::project::to_string(d).hash(&mut h);
    for s in &plan.stitches.records {
        s.pos.x.to_bits().hash(&mut h);
        s.pos.y.to_bits().hash(&mut h);
        format!("{:?}", s.kind).hash(&mut h);
    }
    h.finish()
}

fn random_monogram(r: &mut Rng, font: &AnyFont) -> Design {
    let mut spec = MonogramSpec::new(font.source().font_ref());
    spec.style = r.one(&MonogramStyle::ALL);
    spec.height_mm = r.range(10.0, 70.0);
    spec.border.shape = r.one(&BorderShape::ALL);
    spec.border.stitch = r.one(&BorderStitch::ALL);
    spec.border.width_mm = r.range(0.5, 6.0);
    spec.border.margin_mm = r.range(0.0, 8.0);
    spec.ornaments.shape = r.one(&OrnamentShape::ALL);
    spec.ornaments.place = r.one(&OrnamentPlace::ALL);
    spec.ornaments.size_mm = r.range(2.0, 20.0);
    spec.letter_color = r.one(&[Rgb(25, 35, 90), Rgb(200, 0, 0)]);
    // Old files have only these keys.
    let spec: MonogramSpec = serde_json::from_str(&serde_json::to_string(&spec).unwrap()).unwrap();
    let text = r.one(&["JMK", "A", "AB", "SRW", "\u{c4}bc"]);
    let at = Point::new(r.range(-40.0, 40.0), r.range(-40.0, 40.0));
    let mut d = Design::new("mono");
    if let Some(m) = monogram::build(text, &spec, font.source(), at) {
        monogram::add_to_design(&mut d, text, &spec, m, at, None);
    }
    d
}

fn random_team(r: &mut Rng, font: &AnyFont) -> Vec<Design> {
    let mut d = Design::new("Team");
    let navy = d.add_thread("Navy", Rgb(25, 35, 90));
    let red = d.add_thread("Red", Rgb(200, 30, 45));
    let mut list = Vec::new();
    for (k, (text, y)) in [("NAME", -10.0), ("00", 25.0)].into_iter().enumerate() {
        let mut l = Lettering::new(text, font.source().font_ref(), r.range(8.0, 20.0), Point::new(0.0, y));
        l.justify = emb_model::Justify::Center;
        if k == 0 && r.next().is_multiple_of(2) {
            l.edit_mut(0).thread = Some(red);
        }
        emb_letter::relayout(&mut l, font.source());
        list.push(d.add_object(if k == 0 { navy } else { red }, ObjectKind::Lettering(Box::new(l))));
    }
    let mut tn: TeamNames = serde_json::from_value(serde_json::json!({
        "columns": [
            {"object": list[0], "title": "Name", "max_width_mm": r.range(30.0, 90.0)},
            {"object": list[1], "title": "Number"}
        ],
        "rows": []
    }))
    .unwrap();
    tn.import_text("Anna,7\nMaximiliana Longname,12\nLee,\nJo,3", false);
    tn.rows[0].quantity = 1 + (r.next() % 3) as u32;
    let mut fonts = |_: &FontRef| Some(font.clone());
    let mut out = vec![teamnames::row_design(&d, &tn, &tn.rows[1], &mut fonts).unwrap()];
    out.push(teamnames::layout_design(&d, &tn, &mut fonts, r.range(60.0, 300.0), r.range(2.0, 12.0)).unwrap());
    d.team_names = Some(tn);
    out.push(d);
    out
}

fn random_keys(r: &mut Rng, k: &KeyboardCollection) -> Design {
    let k = KeyboardCollection::from_json(&k.to_json()).unwrap();
    let text = r.one(&["Anna", "AB C\nde", "2026"]);
    let (height, spacing) = (r.range(10.0, 60.0), r.range(-1.0, 4.0));
    let (objects, _) = keyboard::type_text(&k, text, height, spacing, Point::new(r.range(-9.0, 9.0), 5.0));
    let mut d = Design::new("keys");
    for (color, kind) in objects {
        let t = d.thread_for_color(color);
        d.add_object(t, kind);
    }
    d
}

#[test]
#[ignore = "compares with a file of an earlier commit; run it by hand"]
fn old_designs_are_the_same() {
    let file = std::env::var("EMB_OLD_DESIGNS").expect("EMB_OLD_DESIGNS=<file>");
    let fonts: Vec<AnyFont> = [
        "Block Sans",
        "Varsity",
        "Pacifico",
        "Anton Fill",
        "Fat Face Serif",
        "Itim",
    ]
    .into_iter()
    .map(|f| AnyFont::Embroidery(Arc::new(bundled::embroidery(f).unwrap())))
    .chain([AnyFont::TrueType(Arc::new(bundled::font("Lato", "Bold").unwrap()))])
    .collect();
    let shadow = keyboard::shadow_collection(
        &bundled::embroidery("Block Sans").unwrap(),
        "Shadow",
        Rgb(25, 35, 90),
        Rgb(180, 140, 40),
    );
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut lines: Vec<String> = std::thread::scope(|scope| {
        let (fonts, next, shadow) = (&fonts, &next, &shadow);
        let jobs: Vec<_> = (0..8)
            .map(|_| {
                std::thread::Builder::new()
                    .stack_size(16 << 20)
                    .spawn_scoped(scope, move || {
                        let mut out = Vec::new();
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if i >= 420 {
                                return out;
                            }
                            let mut r = Rng(0x9E37_79B9_7F4A_7C15 ^ ((i as u64 + 1) * 7919));
                            let font = &fonts[i % fonts.len()];
                            out.push(format!("mono {i} {:016x}", hash_of(&random_monogram(&mut r, font))));
                            if i % 4 == 0 {
                                for (k, d) in random_team(&mut r, font).iter().enumerate() {
                                    out.push(format!("team {i} {k} {:016x}", hash_of(d)));
                                }
                                out.push(format!("keys {i} {:016x}", hash_of(&random_keys(&mut r, shadow))));
                            }
                        }
                    })
                    .unwrap()
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    for t in MonogramTemplate::builtin(&FontRef::embroidery("Block Sans", "")) {
        let mut d = Design::new("template");
        let m = monogram::build("JMK", &t.spec, fonts[0].source(), Point::ZERO).unwrap();
        monogram::add_to_design(&mut d, "JMK", &t.spec, m, Point::ZERO, None);
        lines.push(format!(
            "template {} {:016x} {}",
            t.name,
            hash_of(&d),
            t.to_json().len()
        ));
    }
    lines.sort();
    let now = lines.join("\n");
    match std::fs::read_to_string(&file) {
        Ok(before) => {
            let other: Vec<(&str, &str)> = before.lines().zip(now.lines()).filter(|(a, b)| a != b).collect();
            assert!(
                other.is_empty() && before.lines().count() == lines.len(),
                "{} of {} are not the same: {:?}",
                other.len(),
                lines.len(),
                &other[..other.len().min(10)]
            );
            println!("{} designs are the same", lines.len());
        }
        Err(_) => {
            std::fs::write(&file, now).unwrap();
            println!("{} lines written", lines.len());
        }
    }
}
