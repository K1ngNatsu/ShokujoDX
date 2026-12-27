//! A check for phase P27: lettering with only the settings of v0.9.0 has the
//! same letters, the same file and the same stitches as before the phase,
//! in all the fonts of the program. The test writes one line for each random
//! lettering (a hash of its file and of its stitches) and compares the
//! lines with a file of an earlier commit:
//! `EMB_OLD_LETTERS=<file> cargo test --release -p emb-cli --test p27_old_designs -- --ignored --nocapture`
//! (the file is written if it is not there).

use std::hash::{Hash, Hasher};

use emb_geom::{Point, Transform};
use emb_letter::{AnyFont, bundled};
use emb_model::{
    Baseline, Design, Envelope, EnvelopeShape, Justify, LetterConnection, LetterOrder, LetterStitch, Lettering,
    ObjectKind, Rgb, TextDirection, Underline,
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
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
    fn one<T: Clone>(&mut self, v: &[T]) -> T {
        v[(self.next() % v.len() as u64) as usize].clone()
    }
    fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }
}

const TEXTS: [&str; 10] = [
    "Anna",
    "Willow & Co",
    "TEAM\n2026",
    "office fly",
    "Tr\u{fc}b\u{e9} \u{c5}ke",
    "AVATAR",
    "One\nlonger line\n3",
    "x",
    "Hello World",
    "Mississippi",
];

fn random_lettering(r: &mut Rng, font: &AnyFont, text: &str) -> Lettering {
    let height = r.range(6.0, 45.0);
    let at = Point::new(r.range(-50.0, 50.0), r.range(-50.0, 50.0));
    let mut l = Lettering::new(text, font.source().font_ref(), height, at);
    l.character_height = r.chance(0.7);
    if r.chance(0.3) {
        l.letter_spacing_mm = r.range(-0.5, 3.0);
    }
    l.justify = r.one(&[Justify::Left, Justify::Center, Justify::Right]);
    l.line_spacing = r.one(&[1.0, 1.0, 0.8, 1.4]);
    l.kerning = r.chance(0.8);
    l.order = r.one(&[LetterOrder::Text, LetterOrder::CenterOut, LetterOrder::Closest]);
    l.connection = r.one(&[LetterConnection::Trim, LetterConnection::Trim, LetterConnection::Jump]);
    l.stitch = r.one(&[
        LetterStitch::Auto,
        LetterStitch::Auto,
        LetterStitch::Satin,
        LetterStitch::Fill,
    ]);
    l.bold = r.chance(0.15);
    l.italic = r.chance(0.2);
    l.mitre_corners = r.chance(0.2);
    if r.chance(0.2) {
        l.underline = Some(Underline::for_height(height));
    }
    l.fill.angle_deg = r.range(0.0, 179.0);
    match r.next() % 8 {
        0 => {
            l.baseline = Baseline::Arc {
                radius_mm: r.range(20.0, 120.0),
                clockwise: r.chance(0.5),
            }
        }
        1 => {
            l.baseline = Baseline::Circle {
                radius_mm: r.range(20.0, 120.0),
                clockwise: r.chance(0.5),
            }
        }
        2 => {
            l.envelope = Envelope {
                shape: r.one(&EnvelopeShape::ALL),
                amount: r.range(0.1, 0.5),
            }
        }
        3 => l.direction = r.one(&[TextDirection::Down, TextDirection::Up]),
        _ => {}
    }
    if r.chance(0.3) {
        let i = r.next() as usize % text.chars().count();
        let e = l.edit_mut(i);
        e.kern_mm = r.range(-1.0, 2.0);
        e.offset = Point::new(r.range(-1.0, 1.0), r.range(-1.0, 1.0));
        e.scale = r.range(0.7, 1.3);
        e.rotate_deg = r.range(-20.0, 20.0);
    }
    emb_letter::relayout(&mut l, font.source());
    l
}

fn hash_of(l: Lettering, turn: Option<Transform>) -> u64 {
    let mut d = Design::new("old");
    let t = d.add_thread("Black", Rgb(0, 0, 0));
    let mut kind = ObjectKind::Lettering(Box::new(l));
    if let Some(t) = &turn {
        kind.transform(t);
    }
    let id = d.add_object(t, kind);
    let plan = emb_stitch::build_plan(&d, &emb_stitch::PlanOptions::default(), &mut Default::default());
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(&d.object(id).unwrap().kind).unwrap().hash(&mut h);
    for s in &plan.stitches.records {
        s.pos.x.to_bits().hash(&mut h);
        s.pos.y.to_bits().hash(&mut h);
        format!("{:?}", s.kind).hash(&mut h);
    }
    h.finish()
}

#[test]
#[ignore = "compares with a file of an earlier commit; run it by hand"]
fn old_lettering_is_the_same() {
    let file = std::env::var("EMB_OLD_LETTERS").expect("EMB_OLD_LETTERS=<file>");
    let mut fonts: Vec<AnyFont> = bundled::EMBROIDERY
        .iter()
        .filter_map(|(f, _)| Some(AnyFont::Embroidery(std::sync::Arc::new(bundled::embroidery(f)?))))
        .collect();
    fonts.extend(
        bundled::fonts()
            .into_iter()
            .map(|f| AnyFont::TrueType(std::sync::Arc::new(f))),
    );
    let next = std::sync::atomic::AtomicUsize::new(0);
    let lines: Vec<String> = std::thread::scope(|scope| {
        let (fonts, next) = (&fonts, &next);
        let jobs: Vec<_> = (0..12)
            .map(|_| {
                std::thread::Builder::new()
                    .stack_size(16 << 20)
                    .spawn_scoped(scope, move || {
                        let mut out = Vec::new();
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(font) = fonts.get(i) else { return out };
                            let mut r = Rng(0x9E37_79B9_7F4A_7C15 ^ ((i as u64 + 1) * 7919));
                            for k in 0..40 {
                                let text = r.one(&TEXTS);
                                let l = random_lettering(&mut r, font, text);
                                let turn = r.chance(0.3).then(|| {
                                    Transform::rotate_deg(r.range(0.0, 360.0))
                                        .then(Transform::scale(r.one(&[1.0, -1.0, 1.4]), 1.0))
                                });
                                out.push(format!(
                                    "{} {k} {:016x}",
                                    font.source().font_ref().label(),
                                    hash_of(l, turn)
                                ));
                            }
                        }
                    })
                    .unwrap()
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    let mut lines = lines;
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
            println!("{} lettering objects are the same", lines.len());
        }
        Err(_) => {
            std::fs::write(&file, now).unwrap();
            println!("{} lines written", lines.len());
        }
    }
}
