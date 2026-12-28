//! The probes of phase P27 (Lettering control).
//!
//! `write_pictures` draws words with the settings of the phase in the 3D
//! thread look, at a normal and a small size, to look at:
//! `EMB_P27_PICTURES=<folder> cargo test --release -p emb-cli --test p27_probe -- --ignored --nocapture write_pictures`

use emb_geom::Point;
use emb_letter::{AnyFont, LetterSource, bundled};
use emb_model::{
    Baseline, Design, Fit, FitWay, FontRef, Justify, LetterConnection, LetterOrder, Lettering, ObjectKind, Rgb,
    StitchKind,
};

fn font(name: &str) -> AnyFont {
    match name.strip_prefix("tt:") {
        Some(family) => AnyFont::TrueType(std::sync::Arc::new(bundled::font(family, "Bold").expect("a font"))),
        None => AnyFont::Embroidery(std::sync::Arc::new(bundled::embroidery(name).expect("a font"))),
    }
}

struct Scene {
    design: Design,
    thread: emb_model::ThreadId,
    y: f64,
}

impl Scene {
    fn new() -> Scene {
        let mut design = Design::new("P27");
        let thread = design.add_thread("Blue", Rgb(20, 60, 140));
        Scene { design, thread, y: 0.0 }
    }

    /// Adds a text under the ones before it.
    fn add(&mut self, text: &str, name: &str, height: f64, change: impl Fn(&mut Lettering)) {
        let f = font(name);
        let mut l = Lettering::new(text, FontRef::clone(&f.source().font_ref()), height, Point::ZERO);
        change(&mut l);
        emb_letter::relayout(&mut l, f.source());
        let b = ObjectKind::Lettering(Box::new(l.clone()))
            .control_bbox()
            .expect("letters");
        l.move_by(Point::new(-b.min.x, self.y - b.min.y));
        self.y += b.height() + 5.0;
        self.design.add_object(self.thread, ObjectKind::Lettering(Box::new(l)));
    }

    fn write(&self, file: &std::path::Path, px_per_mm: f64) {
        let plan = emb_stitch::build_plan(&self.design, &Default::default(), &mut Default::default());
        let trims = plan
            .stitches
            .records
            .iter()
            .filter(|r| r.kind == StitchKind::Trim)
            .count();
        let picture = emb_render::picture::design_picture(
            &self.design,
            &plan.stitches,
            plan.spans.iter().map(|s| (s.object, s.records.clone())),
            None,
            px_per_mm,
            2.0,
            Some(Rgb(240, 238, 230)),
            &emb_render::raster::Look::three_d(None),
        );
        std::fs::write(file, picture.png()).expect("the picture is written");
        println!(
            "{}: {} stitches, {trims} trims",
            file.display(),
            plan.stitches.stitch_count()
        );
    }
}

const FONTS: [&str; 5] = [
    "Block Sans",
    "Pacifico",
    "Slab Heavy",
    "Atkinson Hyperlegible",
    "tt:Lato",
];

#[test]
#[ignore = "writes pictures; run it by hand"]
fn write_pictures() {
    let dir = std::path::PathBuf::from(std::env::var("EMB_P27_PICTURES").expect("EMB_P27_PICTURES=<folder>"));
    std::fs::create_dir_all(&dir).expect("the folder is made");
    for (size, height, px) in [("normal", 14.0, 8.0), ("small", 6.0, 16.0)] {
        let fit = |way| {
            Some(Fit {
                length_mm: height * 6.4,
                way,
                only_longer: false,
            })
        };
        for (k, name) in FONTS.iter().enumerate() {
            let mut s = Scene::new();
            s.add("Maximiliane", name, height, |_| {});
            for way in FitWay::ALL {
                s.add("Maximiliane", name, height, |l| l.fit = fit(way));
                s.add("AVA", name, height, |l| l.fit = fit(way));
            }
            s.write(&dir.join(format!("fit-{size}-{k}.png")), px);
            let mut s = Scene::new();
            for slant in [-45.0, -20.0, 20.0, 45.0] {
                s.add("Hamburg", name, height, |l| l.slant_deg = slant);
            }
            for width in [60.0, 150.0] {
                s.add("Hamburg", name, height, |l| l.width_percent = width);
            }
            s.add("HAPPY\nBIRTHDAY\nTO YOU", name, height, |l| l.justify = Justify::Full);
            s.write(&dir.join(format!("shape-{size}-{k}.png")), px);
            let mut s = Scene::new();
            s.add("Fire Department\nNo. 7\nMilltown", name, height, |l| {
                l.baseline = Baseline::Badge {
                    rx_mm: height * 3.5,
                    ry_mm: height * 3.0,
                    middle_percent: 150.0,
                };
            });
            s.add("Round the oval", name, height, |l| {
                l.baseline = Baseline::Oval {
                    rx_mm: height * 4.0,
                    ry_mm: height * 2.0,
                    clockwise: true,
                    tilt_deg: 15.0,
                };
                l.justify = Justify::Center;
            });
            s.add("Upright letters", name, height, |l| {
                l.baseline = Baseline::Oval {
                    rx_mm: height * 5.0,
                    ry_mm: height * 4.0,
                    clockwise: true,
                    tilt_deg: 0.0,
                };
                (l.upright, l.justify) = (true, Justify::Center);
            });
            s.write(&dir.join(format!("round-{size}-{k}.png")), px);
        }
    }
}

/// The trims of `text` in `f` with the settings of `change`, the stitches
/// and the longest visible travel.
fn trims_of(text: &str, f: &AnyFont, height: f64, change: &dyn Fn(&mut Lettering)) -> (usize, usize) {
    let mut design = Design::new("P27");
    let thread = design.add_thread("Blue", Rgb(20, 60, 140));
    let mut l = Lettering::new(text, f.source().font_ref(), height, Point::ZERO);
    change(&mut l);
    emb_letter::relayout(&mut l, f.source());
    design.add_object(thread, ObjectKind::Lettering(Box::new(l)));
    let plan = emb_stitch::build_plan(&design, &Default::default(), &mut Default::default());
    let trims = plan
        .stitches
        .records
        .iter()
        .filter(|r| r.kind == StitchKind::Trim)
        .count();
    (trims, plan.stitches.stitch_count())
}

/// The trims of the test words in all fonts: in the order of the text, from
/// right to left, and joined along the baseline.
#[test]
#[ignore = "takes a minute; run it by hand"]
fn trims_of_the_orders() {
    const WORDS: [&str; 6] = ["Hamburg", "Willow", "TEAM", "Johnson", "Fire Dept", "The quick fox"];
    let mut all = [0; 3];
    let mut worse = Vec::new();
    let mut time = std::time::Duration::ZERO;
    let mut letters = 0;
    for (family, _) in bundled::EMBROIDERY {
        let Some(f) = bundled::embroidery(family) else { continue };
        let f = AnyFont::Embroidery(std::sync::Arc::new(f));
        let height = f
            .source()
            .size_range(Default::default())
            .map_or(15.0, |r| (r.0 * 1.5).min(r.1));
        for w in WORDS {
            let text = trims_of(w, &f, height, &|_| {}).0;
            let start = std::time::Instant::now();
            let left = trims_of(w, &f, height, &|l| l.order = LetterOrder::RightToLeft).0;
            time += start.elapsed();
            letters += w.len();
            let joined = trims_of(w, &f, height, &|l| l.connection = LetterConnection::Baseline).0;
            for (sum, n) in all.iter_mut().zip([text, left, joined]) {
                *sum += n;
            }
            if left > text || joined > text {
                worse.push(format!("{family} {w}: {text} -> {left}, joined {joined}"));
            }
        }
    }
    println!("text {}, right to left {}, joined {}", all[0], all[1], all[2]);
    println!("{} ms for each letter", time.as_millis() as f64 / letters as f64);
    println!("{} worse:\n{}", worse.len(), worse.join("\n"));
}

/// The done-when of P27 Milestone 4 in short: from right to left and with
/// joins along the baseline, a word has not more trims than in the order of
/// the text, and the letters sew in the order that the setting says.
#[test]
fn the_other_orders_have_not_more_trims() {
    for (name, word) in [
        ("Atkinson Hyperlegible", "Hamburg"),
        ("Atkinson Hyperlegible", "Willow"),
        ("Slab Heavy", "Hamburg"),
        ("tt:Lato", "Johnson"),
    ] {
        let f = font(name);
        let text = trims_of(word, &f, 14.0, &|_| {}).0;
        let left = trims_of(word, &f, 14.0, &|l| l.order = LetterOrder::RightToLeft).0;
        let joined = trims_of(word, &f, 14.0, &|l| l.connection = LetterConnection::Baseline).0;
        assert!(left <= text, "{name} {word}: {text} -> {left}");
        assert!(joined < text, "{name} {word}: {text} -> {joined}");
    }
    // The first and the last stitch of each line tell the order.
    let f = font("Block Sans");
    let ends = |order, lines| {
        let mut l = Lettering::new("HIHI\nHIHI", f.source().font_ref(), 14.0, Point::ZERO);
        (l.order, l.line_order) = (order, lines);
        emb_letter::relayout(&mut l, f.source());
        let b = ObjectKind::Lettering(Box::new(l.clone()))
            .control_bbox()
            .expect("letters");
        let mut design = Design::new("P27");
        let thread = design.add_thread("Blue", Rgb(20, 60, 140));
        design.add_object(thread, ObjectKind::Lettering(Box::new(l)));
        let plan = emb_stitch::build_plan(&design, &Default::default(), &mut Default::default());
        let side = |p: Point| (p.x > b.center().x, p.y > b.center().y);
        let v: Vec<Point> = plan
            .stitches
            .records
            .iter()
            .filter(|r| r.kind == StitchKind::Stitch)
            .map(|r| r.pos)
            .collect();
        (side(v[0]), side(v[v.len() - 1]))
    };
    use emb_model::LineOrder::{BackAndForth, Down, Up};
    // (right, low) at the start and at the end.
    let of = |o, l| ends(o, l);
    assert_eq!(of(LetterOrder::Text, Down), ((false, false), (true, true)));
    assert_eq!(of(LetterOrder::Text, Up), ((false, true), (true, false)));
    assert_eq!(of(LetterOrder::Text, BackAndForth), ((false, false), (false, true)));
    assert_eq!(of(LetterOrder::RightToLeft, Down), ((true, false), (false, true)));
    assert_eq!(
        of(LetterOrder::RightToLeft, BackAndForth),
        ((true, false), (true, true))
    );
}

/// The orders in the 3D look, with the joins along the baseline.
#[test]
#[ignore = "writes pictures; run it by hand"]
fn write_order_pictures() {
    let dir = std::path::PathBuf::from(std::env::var("EMB_P27_PICTURES").expect("EMB_P27_PICTURES=<folder>"));
    std::fs::create_dir_all(&dir).expect("the folder is made");
    for (size, height, px) in [("normal", 14.0, 8.0), ("small", 6.0, 16.0)] {
        for (k, name) in FONTS.iter().enumerate() {
            let mut s = Scene::new();
            for word in ["Hamburg", "Willow"] {
                s.add(word, name, height, |_| {});
                s.add(word, name, height, |l| l.order = LetterOrder::RightToLeft);
                s.add(word, name, height, |l| l.connection = LetterConnection::Baseline);
            }
            s.write(&dir.join(format!("order-{size}-{k}.png")), px);
        }
    }
}

/// The stitch types of letters (Milestone 6) and the flourishes
/// (Milestone 7) in the 3D look.
#[test]
#[ignore = "writes pictures; run it by hand"]
fn write_type_and_flourish_pictures() {
    use emb_model::{ColumnPattern, FillPattern, Flourish, FlourishPlace, FlourishShape, SatinParams};
    let dir = std::path::PathBuf::from(std::env::var("EMB_P27_PICTURES").expect("EMB_P27_PICTURES=<folder>"));
    std::fs::create_dir_all(&dir).expect("the folder is made");
    for (k, name) in [(0, "Block Sans"), (1, "tt:Lato"), (2, "Pacifico")] {
        let mut s = Scene::new();
        for p in ColumnPattern::ALL {
            s.add("Robes", name, 25.0, |l| l.satin = SatinParams::with_pattern(p));
        }
        s.add("Robes", name, 25.0, |l| l.satin.jagged_mm = 1.5);
        s.write(&dir.join(format!("types-{k}.png")), 5.0);
        let mut s = Scene::new();
        for p in [
            FillPattern::Motif {
                motif: Default::default(),
                length_mm: 5.0,
                height_mm: 3.0,
                stagger: 0.5,
                gradient: 1.0,
                globe: false,
                more: Default::default(),
            },
            FillPattern::Contour,
            FillPattern::Offset,
            FillPattern::Stipple {
                style: Default::default(),
            },
            FillPattern::ProgramSplit {
                pattern: Default::default(),
                scale: 1.0,
            },
        ] {
            s.add("Rob", name, 50.0, |l| {
                l.stitch = emb_model::LetterStitch::Fill;
                l.fill = l.fill.with_pattern(p.clone());
            });
        }
        s.write(&dir.join(format!("fills-{k}.png")), 4.0);
        for (size, height, px) in [("normal", 15.0, 6.0), ("small", 6.0, 14.0)] {
            let mut s = Scene::new();
            for shape in FlourishShape::ALL {
                for place in [FlourishPlace::Sides, FlourishPlace::Under] {
                    s.add("Emily", name, height, |l| {
                        l.flourish = Some(Flourish {
                            shape,
                            place,
                            size_percent: 100.0,
                        });
                    });
                }
            }
            s.write(&dir.join(format!("flourish-{size}-{k}.png")), px);
        }
    }
}

/// P27 Milestone 6: under an open stitch type the travel of the font does
/// not sew, and each type sews with the text still a text.
#[test]
fn open_letters_have_no_travel_that_shows() {
    use emb_model::{ColumnPattern, SatinParams};
    let f = font("Block Sans");
    let points = |l: &Lettering| -> Vec<Point> {
        let mut design = Design::new("P27");
        let thread = design.add_thread("Blue", Rgb(20, 60, 140));
        design.add_object(thread, ObjectKind::Lettering(Box::new(l.clone())));
        emb_stitch::build_plan(&design, &Default::default(), &mut Default::default())
            .stitches
            .records
            .iter()
            .map(|r| r.pos)
            .collect()
    };
    for p in ColumnPattern::ALL {
        let mut l = Lettering::new("Robes", f.source().font_ref(), 25.0, Point::ZERO);
        l.satin = SatinParams::with_pattern(p);
        emb_letter::relayout(&mut l, f.source());
        assert_eq!(l.text, "Robes");
        let mut bare = l.clone();
        for x in &mut bare.letters {
            x.parts.retain(|k| !matches!(k, ObjectKind::Running { .. }));
            x.tuning.clear();
        }
        let (a, b) = (points(&l), points(&bare));
        assert!(a.len() > 100, "{p:?}");
        if p.is_open() {
            assert!(a == b, "{p:?}: the travel runs do not sew");
        } else {
            assert!(a != b, "{p:?}: the travel runs sew");
        }
        println!(
            "{p:?}: {} trims",
            trims_of("Robes", &f, 25.0, &|l| l.satin = SatinParams::with_pattern(p)).0
        );
    }
}

/// The done-when of P27 Milestone 5: a word with a thread for each letter
/// sews with the fewest color changes that keep the overlaps right, and the
/// machine file has the colors in that order.
#[test]
fn letters_of_more_threads_sew_with_the_fewest_changes() {
    let set = |text: &str, name: &str, threads: &[usize]| {
        let f = font(name);
        let mut design = Design::new("P27");
        let ids = [
            design.add_thread("Blue", Rgb(20, 60, 140)),
            design.add_thread("Red", Rgb(200, 20, 40)),
            design.add_thread("Gold", Rgb(230, 170, 30)),
        ];
        let mut l = Lettering::new(text, f.source().font_ref(), 20.0, Point::ZERO);
        for (i, &t) in threads.iter().enumerate() {
            if t > 0 {
                l.edit_mut(i).thread = Some(ids[t]);
            }
        }
        emb_letter::relayout(&mut l, f.source());
        let id = design.add_object(ids[0], ObjectKind::Lettering(Box::new(l)));
        (design, id)
    };
    let names = |d: &Design| -> Vec<String> {
        let plan = emb_stitch::build_plan(d, &Default::default(), &mut Default::default());
        assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
        plan.stitches.threads.iter().map(|t| t.name.clone()).collect()
    };
    // Letters that do not touch: one block for each thread.
    let (d, id) = set("HIHIHI", "Block Sans", &[0, 1, 2, 0, 1, 2]);
    assert_eq!(names(&d), ["Blue", "Red", "Gold"]);
    assert_eq!(d.object(id).unwrap().threads().len(), 3);
    assert_eq!(d.used_threads().len(), 3);
    // Script letters that overlap: each letter lies over the one before it, so
    // the colors sew in the order of the text.
    let (d, _) = set("anna", "Pacifico", &[0, 1, 0, 1]);
    let four = names(&d);
    println!("anna in Pacifico: {four:?}");
    // The stitches are those of the letters: the same number as with one
    // thread, but for the joins and the locks.
    let count = |d: &Design| {
        let plan = emb_stitch::build_plan(d, &Default::default(), &mut Default::default());
        plan.stitches.stitch_count() as f64
    };
    let (one, _) = set("HIHIHI", "Block Sans", &[]);
    let (six, _) = set("HIHIHI", "Block Sans", &[0, 1, 2, 0, 1, 2]);
    assert!((count(&six) / count(&one) - 1.0).abs() < 0.05);
    // A thread that all letters have is one block.
    let (d, _) = set("HI", "Block Sans", &[1, 1]);
    assert_eq!(names(&d), ["Red"]);
    // The file keeps it: version 2, and the same threads.
    let text = emb_model::project::to_string(&d);
    assert!(text.contains("\"version\": 2"));
    let back = emb_model::project::from_str(&text).expect("the file opens");
    assert_eq!(names(&back), ["Red"]);
    // A machine file has a color block for each thread.
    let (d, _) = set("HIHIHI", "Block Sans", &[0, 1, 2, 0, 1, 2]);
    let plan = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
    let changes = plan
        .stitches
        .records
        .iter()
        .filter(|r| r.kind == StitchKind::ColorChange)
        .count();
    assert_eq!(changes, 2);
    // Ink/Stitch: the letters of a thread come one after the other.
    let svg = emb_formats::inkstitch::write::write_inkstitch(
        &d,
        &emb_stitch::object::underlay_layers,
        &emb_stitch::object::sewn_parts,
    )
    .svg;
    let mut colors: Vec<&str> = svg.match_indices("#c81428").map(|m| m.1).collect();
    colors.dedup();
    assert_eq!(colors.len(), 1, "the red letters are red");
}

/// A letter whose parts have two threads: the parts of a thread sew
/// together, and a part over a part of another thread sews after it.
#[test]
fn the_parts_of_a_letter_have_their_threads() {
    let AnyFont::Embroidery(f) = font("Block Sans") else {
        panic!()
    };
    let mut f = (*f).clone();
    for l in f.letters.values_mut() {
        let n = l.parts.len();
        let colors: Vec<u32> = (0..n).map(|k| u32::from(k + 1 == n && n > 1)).collect();
        emb_model::letter_colors::set_colors(&mut l.tuning, &colors);
    }
    let mut design = Design::new("P27");
    let blue = design.add_thread("Blue", Rgb(20, 60, 140));
    let red = design.add_thread("Red", Rgb(200, 20, 40));
    let mut l = Lettering::new("HEH", f.font_ref(), 20.0, Point::ZERO);
    emb_letter::relayout(&mut l, &f);
    assert_eq!(l.colors(), [1]);
    let plain = l.clone();
    l.set_color_thread(1, Some(red));
    let id = design.add_object(blue, ObjectKind::Lettering(Box::new(l.clone())));
    let plan = emb_stitch::build_plan(&design, &Default::default(), &mut Default::default());
    let names: Vec<&str> = plan.stitches.threads.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Blue", "Red"], "the last part of each letter is on top");
    // A reshaped letter keeps the colors of its parts.
    l.keep_shape(1);
    emb_letter::relayout(&mut l, &f);
    assert_eq!(l.letters[1].tuning.last().map(|t| t.color), Some(1));
    // With no thread for the color, the letters sew as the font has them.
    if let Some(o) = design.object_mut(id) {
        o.kind = ObjectKind::Lettering(Box::new(plain));
    }
    let plan = emb_stitch::build_plan(&design, &Default::default(), &mut Default::default());
    assert_eq!(plan.stitches.threads.len(), 1);
}

/// Letters with threads of their own in the 3D look.
#[test]
#[ignore = "writes pictures; run it by hand"]
fn write_color_pictures() {
    let dir = std::path::PathBuf::from(std::env::var("EMB_P27_PICTURES").expect("EMB_P27_PICTURES=<folder>"));
    std::fs::create_dir_all(&dir).expect("the folder is made");
    let mut s = Scene::new();
    let red = s.design.add_thread("Red", Rgb(200, 20, 40));
    let gold = s.design.add_thread("Gold", Rgb(230, 170, 30));
    for name in ["Block Sans", "Pacifico", "tt:Lato"] {
        for height in [15.0, 8.0] {
            s.add("Hanna", name, height, |l| {
                l.edit_mut(1).thread = Some(red);
                l.edit_mut(3).thread = Some(red);
                l.edit_mut(4).thread = Some(gold);
                l.flourish = Some(Default::default());
                l.set_color_thread(emb_model::letter_colors::FLOURISH_COLOR, Some(gold));
            });
        }
    }
    s.write(&dir.join("colors.png"), 7.0);
}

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
    fn chance(&mut self, p: f64) -> bool {
        self.range(0.0, 1.0) < p
    }
}

/// A lettering with random settings of the phase. `wild`: also values that
/// no field of the program gives, as in a damaged file.
fn random_lettering(r: &mut Rng, wild: bool, threads: &[emb_model::ThreadId]) -> (Lettering, AnyFont) {
    use emb_model::{Flourish, FlourishPlace, FlourishShape, LineOrder, SpacingStep};
    let num = |r: &mut Rng, a: f64, b: f64| {
        if wild && r.chance(0.15) {
            r.one(&[0.0, -1.0, 1e-9, 1e6, -1e6, 1e300, 3000.0])
        } else {
            r.range(a, b)
        }
    };
    let f = font(r.one(&["Block Sans", "Pacifico", "tt:Lato", "tt:Tajawal", "Slab Heavy"]));
    let text = r.one(&[
        "Hanna",
        "NORTH\nStar\n1987",
        "office fly",
        "",
        " ",
        "\n\n",
        "x",
        "a\n\nb",
        "\u{645}\u{631}\u{62d}\u{628}\u{627}",
        "One\nlonger line\n3\nfour",
    ]);
    let mut l = Lettering::new(text, f.source().font_ref(), r.range(5.0, 30.0), Point::ZERO);
    l.slant_deg = if r.chance(0.4) { num(r, -45.0, 45.0) } else { 0.0 };
    if r.chance(0.4) {
        l.width_percent = num(r, 25.0, 400.0);
    }
    if r.chance(0.3) {
        l.spacing_table = (0..3)
            .map(|k| SpacingStep {
                letters: k * 3,
                spacing_mm: num(r, -1.0, 3.0),
            })
            .collect();
    }
    l.justify = r.one(&[Justify::Left, Justify::Center, Justify::Right, Justify::Full]);
    l.upright = r.chance(0.3);
    l.baseline = match r.next() % 5 {
        0 => Baseline::Oval {
            rx_mm: num(r, 10.0, 90.0),
            ry_mm: num(r, 10.0, 90.0),
            tilt_deg: num(r, -90.0, 90.0),
            clockwise: r.chance(0.5),
        },
        1 => Baseline::Badge {
            rx_mm: num(r, 10.0, 90.0),
            ry_mm: num(r, 10.0, 90.0),
            middle_percent: num(r, 30.0, 150.0),
        },
        2 => Baseline::Arc {
            radius_mm: num(r, 20.0, 120.0),
            clockwise: r.chance(0.5),
        },
        _ => Baseline::Straight,
    };
    if r.chance(0.4) {
        l.fit = Some(Fit {
            length_mm: num(r, 20.0, 150.0),
            way: r.one(&[FitWay::Spacing, FitWay::Width, FitWay::Size]),
            only_longer: r.chance(0.5),
        });
    }
    l.order = r.one(&[
        LetterOrder::Text,
        LetterOrder::CenterOut,
        LetterOrder::Closest,
        LetterOrder::RightToLeft,
    ]);
    l.line_order = r.one(&[LineOrder::Down, LineOrder::Up, LineOrder::BackAndForth]);
    l.connection = r.one(&[
        LetterConnection::Trim,
        LetterConnection::Jump,
        LetterConnection::Baseline,
    ]);
    if r.chance(0.5) {
        l.satin = emb_model::SatinParams::with_pattern(r.one(&emb_model::ColumnPattern::ALL));
    }
    if r.chance(0.4) {
        l.flourish = Some(Flourish {
            shape: r.one(&[
                FlourishShape::Swash,
                FlourishShape::Curl,
                FlourishShape::Scroll,
                FlourishShape::Leaves,
            ]),
            place: r.one(&[
                FlourishPlace::Sides,
                FlourishPlace::Start,
                FlourishPlace::End,
                FlourishPlace::Under,
            ]),
            size_percent: num(r, 25.0, 300.0),
        });
    }
    if r.chance(0.3) {
        l.underline = Some(emb_model::Underline::for_height(l.height_mm));
    }
    l.bold = r.chance(0.2);
    for i in 0..text.chars().count() {
        if r.chance(0.4) {
            l.edit_mut(i).thread = Some(r.one(threads));
        }
    }
    for c in [
        1,
        emb_model::letter_colors::FLOURISH_COLOR,
        emb_model::letter_colors::UNDERLINE_COLOR,
    ] {
        if r.chance(0.4) {
            l.set_color_thread(c, Some(r.one(threads)));
        }
    }
    emb_letter::relayout(&mut l, f.source());
    (l, f)
}

/// The audit of P27: random settings of all the milestones together.
#[test]
fn random_settings_together_are_right() {
    for wild in [false, true] {
        let mut r = Rng(if wild { 77 } else { 5 });
        // The full number only in a release build.
        for case in 0..if cfg!(debug_assertions) { 25 } else { 400 } {
            let mut d = Design::new("P27");
            let ids: Vec<_> = (0..4)
                .map(|k| d.add_thread(format!("T{k}"), Rgb(k * 60, 20, 200 - k * 40)))
                .collect();
            let start = std::time::Instant::now();
            let (l, f) = random_lettering(&mut r, wild, &ids);
            let what = || {
                let mut l = l.clone();
                l.letters.clear();
                l.satin.spacing_table.clear();
                format!(
                    "wild {wild}, case {case}: {}",
                    serde_json::to_string(&l).unwrap_or_default()
                )
            };
            // The layout of the letters again gives the same letters.
            let mut again = l.clone();
            emb_letter::relayout(&mut again, f.source());
            assert!(again == l, "a second layout changes: {}", what());
            d.add_object(ids[0], ObjectKind::Lettering(Box::new(l.clone())));
            let plan = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
            assert!(
                plan.stitches
                    .records
                    .iter()
                    .all(|x| x.pos.x.is_finite() && x.pos.y.is_finite()),
                "{}",
                what()
            );
            assert!(start.elapsed().as_secs_f64() < 20.0, "slow: {}", what());
            // A text that has letters sews, or the program says why not.
            assert!(
                l.letters.is_empty() || plan.stitches.stitch_count() > 0 || !plan.warnings.is_empty(),
                "nothing sews: {}",
                what()
            );
            // The file: it opens again with the same stitches, or the
            // program says that a value is out of its range.
            match emb_model::project::from_str(&emb_model::project::to_string(&d)) {
                Ok(back) => {
                    let p = emb_stitch::build_plan(&back, &Default::default(), &mut Default::default());
                    assert!(
                        p.stitches.records == plan.stitches.records,
                        "the file changes: {}",
                        what()
                    );
                }
                Err(e) => assert!(wild, "{e}: {}", what()),
            }
            if wild {
                continue;
            }
            // The threads of the plan are those of the parts.
            if let Some(blocks) = l.color_blocks(ids[0]) {
                let sewn = |ls: &[emb_model::Letter]| ls.iter().map(|x| x.parts.len()).sum::<usize>();
                let n: usize = blocks.iter().map(|b| sewn(&b.1)).sum();
                assert!(n <= sewn(&l.letters), "{}", what());
                assert!(blocks.windows(2).all(|w| w[0].0 != w[1].0), "{}", what());
                let of_text = l.order == LetterOrder::Text && l.line_order == Default::default();
                assert!(!of_text || plan.stitches.threads.len() <= blocks.len(), "{}", what());
            }
            // All the output of Ink/Stitch.
            let w = emb_formats::inkstitch::write::write_inkstitch(
                &d,
                &emb_stitch::object::underlay_layers,
                &emb_stitch::object::sewn_parts,
            );
            assert!(!w.svg.contains("NaN") && !w.svg.contains("inf"), "{}", what());
            // Mirror and turn: finite stitches, and about as many.
            let mut m = d.clone();
            let id = m.objects()[0].id;
            let t = emb_geom::Transform::scale(-1.0, 1.0).then(emb_geom::Transform::rotate_deg(40.0));
            if let Some(o) = m.object_mut(id) {
                o.kind.transform(&t);
            }
            let p = emb_stitch::build_plan(&m, &Default::default(), &mut Default::default());
            let (a, b) = (plan.stitches.stitch_count() as f64, p.stitches.stitch_count() as f64);
            assert!((a - b).abs() <= 0.1 * a.max(b) + 20.0, "mirror {a} -> {b}: {}", what());
        }
    }
}

/// The reviews of P26 and P27: random designs with objects that change their
/// thread inside, and lettering in more threads. No command for the order makes
/// more color changes in the plan, and the number that the panel shows is that
/// of the plan.
#[test]
fn the_order_of_colors_is_that_of_the_plan() {
    use emb_model::{FunctionKind, RunningParams, StitchFunction, StitchPlace};
    let mut r = Rng(4242);
    let f = font("Block Sans");
    let opts = emb_stitch::PlanOptions::default();
    let count = |d: &Design| {
        let p = emb_stitch::build_plan(d, &opts, &mut Default::default());
        p.stitches.threads.len()
    };
    let (mut fewer, mut said) = (0, 0);
    for case in 0..if cfg!(debug_assertions) { 40 } else { 600 } {
        let mut d = Design::new("P27");
        let ids: Vec<_> = (0..3)
            .map(|k| d.add_thread(format!("T{k}"), Rgb(k * 90, 20, 200)))
            .collect();
        // Apart, or over each other.
        let far = if r.chance(0.7) { 40.0 } else { 6.0 };
        for k in 0..2 + r.next() % 6 {
            let (x, y) = (k as f64 * far, 0.0);
            let own = r.one(&ids);
            if r.chance(0.35) {
                let mut l = Lettering::new("HIH", f.source().font_ref(), 10.0, Point::new(x, y));
                for i in 0..3 {
                    if r.chance(0.5) {
                        l.edit_mut(i).thread = Some(r.one(&ids));
                    }
                }
                emb_letter::relayout(&mut l, f.source());
                d.add_object(own, ObjectKind::Lettering(Box::new(l)));
                continue;
            }
            let path = emb_geom::Path::new()
                .move_to(Point::new(x, y))
                .line_to(Point::new(x + 20.0, y));
            let id = d.add_object(
                own,
                ObjectKind::Running {
                    path,
                    params: RunningParams::default(),
                },
            );
            let mut o = d.object(id).unwrap().clone();
            // The needle can start at each end: fixed here.
            (o.start, o.end) = (Some(Point::new(x, y)), Some(Point::new(x + 20.0, y)));
            for _ in 0..r.next() % 3 {
                let along = r.one(&[0.2, 0.5, 0.8]);
                let place = StitchPlace {
                    at: Point::new(x + 20.0 * along, y),
                    along,
                    under: false,
                };
                let thread = r.one(&ids);
                o.stitch_functions
                    .push(StitchFunction::new(place, FunctionKind::Color { thread }));
            }
            *d.object_mut(id).unwrap() = o;
        }
        // Objects inside others (P26, ADR 0284), a text or a line in each of
        // them, also one in one in one.
        if case % 2 == 1 {
            let all: Vec<_> = d.objects().iter().map(|o| o.id).collect();
            for _ in 0..1 + r.next() % 3 {
                let (host, guest) = (r.one(&all), r.one(&all));
                let o = d.object(host).unwrap();
                let (at, along) = match &o.kind {
                    ObjectKind::Lettering(_) => {
                        // A needle point in the middle of a color of the text.
                        let mut alone = Design::new("a");
                        alone.threads = d.threads.clone();
                        alone.add_object(o.thread, o.kind.clone());
                        let mut cache = Default::default();
                        let p = emb_stitch::build_plan(&alone, &opts, &mut cache);
                        let records = &p.stitches.records;
                        let sews = |k: &usize| records[*k].kind == emb_model::StitchKind::Stitch;
                        let k = (records.len() / 3 + r.next() as usize % (records.len() / 3)..records.len()).find(sews);
                        let Some(place) = k.and_then(|k| emb_stitch::function_place(&alone, &mut cache, &p, k)) else {
                            continue;
                        };
                        (place.1.at, place.1.along)
                    }
                    k => {
                        let b = k.control_bbox().unwrap();
                        let along = r.one(&[0.0, 0.35, 0.65, 1.0]);
                        (Point::new(b.min.x + 20.0 * along, b.min.y), along)
                    }
                };
                let place = StitchPlace {
                    at,
                    along,
                    under: false,
                };
                d.insert_into(host, place, &[guest]);
            }
        }
        let before = count(&d);
        let blocks = d.threads_in_a_row();
        // At the last needle point of a color of a text, only the plan knows
        // that no stitch of that color comes after the object there. The
        // difference that a command makes stays the same (below).
        let in_text = |o: &&std::sync::Arc<emb_model::DesignObject>| {
            matches!(o.kind, ObjectKind::Lettering(_)) && !o.stitch_functions.is_empty()
        };
        let unsure: usize = (d.objects().iter().filter(in_text))
            .map(|o| o.stitch_functions.len())
            .sum();
        assert!(
            (before..=before + unsure).contains(&blocks.len()),
            "case {case}: {} not {before}, the threads of the plan {}",
            blocks.len(),
            (d.objects().iter())
                .map(|o| format!("{:?} {:?} {:?}; ", o.thread, o.sew_threads(), o.stitch_functions))
                .collect::<String>()
        );
        let says = d.mergeable_color_changes();
        said += says;
        let mut one = d.clone();
        one.optimize_color_changes();
        assert_eq!(
            count(&one) + says,
            before,
            "case {case}: the number of the panel {says}: {}",
            (d.objects().iter())
                .map(|o| format!("{:?} {:?}; ", o.thread, o.sew_threads()))
                .collect::<String>()
        );
        let mut two = d.clone();
        two.group_by_color();
        assert!(count(&two) <= before, "case {case}: Group by Color {before}");
        fewer += before - count(&two);
        let mut three = d.clone();
        let quick = emb_model::quicker::QuickerToSew {
            fewer_color_changes: true,
            merge_threads: None,
            small_details_mm: None,
            gap_mm: None,
        };
        emb_model::quicker::apply(&mut three, &quick, &|_| 1);
        assert!(count(&three) <= before, "case {case}: Quicker to Sew");
        for order in [
            emb_stitch::order::optimized_order(&d, &mut Default::default()),
            emb_stitch::order::cap_order(&d),
        ] {
            let mut four = d.clone();
            four.sequence_in_order(&order);
            assert!(count(&four) <= before, "case {case}: the order {before}");
        }
    }
    assert!(said > 20 && fewer >= said, "{said} {fewer}");
}

/// A design with one lettering in the color blue (20, 60, 140).
fn one(text: &str, name: &str, height: f64, change: impl Fn(&mut Lettering, [emb_model::ThreadId; 2])) -> Design {
    let f = font(name);
    let mut d = Design::new("P27");
    let blue = d.add_thread("Blue", Rgb(20, 60, 140));
    let red = d.add_thread("Red", Rgb(200, 20, 40));
    let mut l = Lettering::new(text, f.source().font_ref(), height, Point::ZERO);
    change(&mut l, [blue, red]);
    emb_letter::relayout(&mut l, f.source());
    d.add_object(blue, ObjectKind::Lettering(Box::new(l)));
    d
}

/// The review of P27: the Ink/Stitch file and Break Apart have the parts that
/// the plan sews, in its order: no travel run of the font under an open
/// stitch type, and the letters from right to left.
#[test]
fn the_parts_of_a_lettering_are_those_that_sew() {
    use emb_model::{ColumnPattern, SatinParams};
    let runs = |d: &Design| {
        let parts = emb_stitch::object::sewn_parts(&d.objects()[0]);
        let is_run = |p: &&(_, ObjectKind)| matches!(p.1, ObjectKind::Running { .. });
        (parts.iter().filter(is_run).count(), parts.len())
    };
    let zigzag = |l: &mut Lettering, _| l.satin = SatinParams::with_pattern(ColumnPattern::Zigzag);
    let (open, all) = runs(&one("Hamburg", "Block Sans", 15.0, zigzag));
    let (dense, with) = runs(&one("Hamburg", "Block Sans", 15.0, |_, _| {}));
    assert_eq!(open, 0);
    assert_eq!(all, with - dense);
    assert!(dense > 5);
    let d = one("Hamburg", "Block Sans", 15.0, zigzag);
    let svg = emb_formats::inkstitch::write::write_inkstitch(
        &d,
        &emb_stitch::object::underlay_layers,
        &emb_stitch::object::sewn_parts,
    )
    .svg;
    assert!(!svg.contains("running_stitch"), "a run is back");
    // The order: with each setting, the objects of the parts sew the letters
    // one after the other as the plan does.
    for (order, connection) in [
        (LetterOrder::Text, LetterConnection::Trim),
        (LetterOrder::RightToLeft, LetterConnection::Trim),
        (LetterOrder::CenterOut, LetterConnection::Baseline),
        (LetterOrder::RightToLeft, LetterConnection::Baseline),
    ] {
        for lines in [emb_model::LineOrder::Down, emb_model::LineOrder::Up] {
            let d = one("HIM\nLID", "Block Sans", 15.0, |l, [_, red]| {
                (l.order, l.connection, l.line_order) = (order, connection, lines);
                l.edit_mut(1).thread = Some(red);
            });
            let mut parts = Design::new("parts");
            for t in &d.threads {
                parts.add_thread(t.name.clone(), t.color);
            }
            for (t, k) in emb_stitch::object::sewn_parts(&d.objects()[0]) {
                parts.add_object(t, k);
            }
            let ObjectKind::Lettering(l) = &d.objects()[0].kind else {
                panic!()
            };
            let boxes: Vec<_> = (l.letters.iter())
                .map(|x| {
                    x.parts
                        .iter()
                        .filter_map(|p| p.control_bbox())
                        .reduce(|a, b| a.union(b))
                        .unwrap()
                })
                .collect();
            // The letters in the order in which the needle comes to them.
            let way = |d: &Design| {
                let p = emb_stitch::build_plan(d, &Default::default(), &mut Default::default());
                let mut v: Vec<usize> = Vec::new();
                for r in p.stitches.records.iter().filter(|r| r.kind == StitchKind::Stitch) {
                    let in_it = |b: &emb_geom::BBox| b.expand(-0.3).contains(r.pos);
                    if let Some(k) = boxes.iter().position(in_it)
                        && !v.contains(&k)
                    {
                        v.push(k);
                    }
                }
                (v, p.stitches.threads.len())
            };
            let (a, b) = (way(&d), way(&parts));
            assert_eq!(a.0.len(), 6);
            assert_eq!(a, b, "{order:?} {connection:?} {lines:?}");
        }
    }
}

/// The review of P27: a color change at a stitch ends at the next letters
/// that have a thread of their own.
#[test]
fn a_color_change_does_not_take_the_threads_of_the_next_letters() {
    use emb_model::{FunctionKind, StitchFunction, StitchPlace};
    let mut d = one("HIHI", "Block Sans", 20.0, |l, [_, red]| {
        l.edit_mut(1).thread = Some(red);
        l.edit_mut(3).thread = Some(red);
    });
    let gold = d.add_thread("Gold", Rgb(230, 170, 30));
    let id = d.objects()[0].id;
    let ObjectKind::Lettering(l) = &d.objects()[0].kind else {
        panic!()
    };
    // In the middle of the third letter: the second of the blue block.
    let at = l.letters[2].parts[0].control_bbox().unwrap().center();
    let place = StitchPlace {
        at,
        along: 0.4,
        under: false,
    };
    let change = StitchFunction::new(place, FunctionKind::Color { thread: gold });
    d.object_mut(id).unwrap().stitch_functions.push(change);
    let plan = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
    let names: Vec<&str> = plan.stitches.threads.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Blue", "Gold", "Red"]);
    let threads: Vec<String> = (d.objects()[0].sew_threads().iter())
        .map(|t| d.thread(*t).unwrap().name.clone())
        .collect();
    assert_eq!(threads, names);
}

/// The review of P27: outlines in an SVG file and vectors have the color of
/// each letter.
#[test]
fn outlines_have_the_colors_of_the_letters() {
    let d = one("HIH", "Block Sans", 20.0, |l, [_, red]| {
        l.edit_mut(1).thread = Some(red)
    });
    let color = |t| d.thread(t).unwrap().color;
    let vectors = emb_model::vector::object_vectors(&d.objects()[0], &color);
    let fills: Vec<_> = vectors
        .iter()
        .map(|v| match v {
            ObjectKind::Vector { style, .. } => style.fill,
            _ => None,
        })
        .collect();
    assert_eq!(fills, [Some(Rgb(20, 60, 140)), Some(Rgb(200, 20, 40))]);
    let svg = emb_render::svg::outlines(&d).unwrap();
    assert!(svg.contains("#143c8c") && svg.contains("#c81428"), "{svg}");
}

/// The review of P27: a file has version 2 when an older program would lose
/// a setting or refuse the file, and version 1 with no new setting.
#[test]
fn the_version_of_a_file_tells_the_new_settings() {
    type Change = Box<dyn Fn(&mut Lettering)>;
    let version = |change: &dyn Fn(&mut Lettering)| {
        let d = one("Ab c", "Block Sans", 20.0, |l, _| change(l));
        let text = emb_model::project::to_string(&d);
        assert!(emb_model::project::from_str(&text).is_ok());
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["version"].as_u64()
    };
    let oval = |upright: bool| {
        move |l: &mut Lettering| {
            l.upright = upright;
            l.baseline = Baseline::Arc {
                radius_mm: 80.0,
                clockwise: true,
            };
        }
    };
    let new: Vec<(&str, Change)> = vec![
        (
            "oval",
            Box::new(|l| {
                l.baseline = Baseline::Oval {
                    rx_mm: 60.0,
                    ry_mm: 40.0,
                    clockwise: true,
                    tilt_deg: 0.0,
                }
            }),
        ),
        (
            "badge",
            Box::new(|l| {
                l.baseline = Baseline::Badge {
                    rx_mm: 60.0,
                    ry_mm: 40.0,
                    middle_percent: 100.0,
                }
            }),
        ),
        ("justified", Box::new(|l| l.justify = Justify::Full)),
        ("right to left", Box::new(|l| l.order = LetterOrder::RightToLeft)),
        ("join", Box::new(|l| l.connection = LetterConnection::Baseline)),
        ("slant", Box::new(|l| l.slant_deg = 10.0)),
        ("width", Box::new(|l| l.width_percent = 120.0)),
        ("fit", Box::new(|l| l.fit = Some(Fit::default()))),
        ("flourish", Box::new(|l| l.flourish = Some(Default::default()))),
        ("upright", Box::new(oval(true))),
    ];
    for (name, change) in &new {
        assert_eq!(version(change), Some(2), "{name}");
    }
    let old: Vec<(&str, Change)> = vec![
        ("plain", Box::new(|_| {})),
        ("arc", Box::new(oval(false))),
        ("line order", Box::new(|l| l.line_order = emb_model::LineOrder::Up)),
        ("center out", Box::new(|l| l.order = LetterOrder::CenterOut)),
    ];
    for (name, change) in &old {
        assert_eq!(version(change), Some(1), "{name}");
    }
}

/// The review of P27: numbers of a damaged file do not fill the memory.
#[test]
fn a_huge_lettering_does_not_fill_the_memory() {
    for (height, spacing) in [(1e300, 0.0), (1e7, 0.0), (10.0, 1e300), (f64::NAN, 0.0)] {
        let mut d = one("Up", "Block Sans", 10.0, |l, _| l.flourish = Some(Default::default()));
        let id = d.objects()[0].id;
        let f = font("Block Sans");
        if let ObjectKind::Lettering(l) = &mut d.object_mut(id).unwrap().kind {
            (l.height_mm, l.letter_spacing_mm) = (height, spacing);
            emb_letter::relayout(l, f.source());
        }
        assert!(emb_model::project::out_of_range(&d, None).is_some());
        let w = emb_formats::inkstitch::write::write_inkstitch(
            &d,
            &emb_stitch::object::underlay_layers,
            &emb_stitch::object::sewn_parts,
        );
        assert!(w.svg.len() < 50_000_000);
    }
}
/// The review of P27: the columns of very wide letters get needle points on
/// their way (auto split), so no stitch on the top is long. (The zigzag
/// underlay has longer stitches, as in each column: the top covers it.)
#[test]
fn the_top_stitches_of_wide_letters_are_split() {
    for name in ["Block Sans", "Slab Heavy", "tt:Lato", "Pacifico"] {
        for (height, width) in [
            (20.0, 180.0),
            (30.0, 180.0),
            (50.0, 180.0),
            (50.0, 100.0),
            (30.0, 400.0),
        ] {
            let d = one("HOMER", name, height, |l, _| {
                l.width_percent = width;
                l.satin.underlay = emb_model::Underlay::None;
            });
            let p = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
            let stitch = |r: &emb_model::StitchRecord| r.kind == StitchKind::Stitch;
            // Two parts of a stitch are not of the same length. The first
            // stitch across a column, under it, can be long.
            let long = (p.stitches.records.windows(2))
                .filter(|w| stitch(&w[0]) && stitch(&w[1]))
                .filter(|w| w[0].pos.distance(w[1].pos) > 1.26 * emb_model::object::SATIN_SPLIT_MM)
                .count();
            assert!(long * 400 < p.stitches.records.len(), "{name} {height} {width}: {long}");
        }
    }
}

/// The stitches in each letter "I" are red and in all others blue. Gives the
/// number of color blocks.
fn check_colors(d: &Design, what: &str) -> usize {
    let plan = emb_stitch::build_plan(d, &Default::default(), &mut Default::default());
    let mut letters = Vec::new();
    for o in d.objects() {
        if let ObjectKind::Lettering(l) = &o.kind {
            for x in &l.letters {
                let b = (x.parts.iter().filter_map(|p| p.control_bbox())).reduce(|a, b| a.union(b));
                letters.push((x.text == "I", b.unwrap().expand(-0.4)));
            }
        }
    }
    assert!(letters.len() > 1, "{what}");
    // The stitches are from the center of the hoop.
    let back = d.output_transform().inverse().unwrap();
    let (mut block, mut seen) = (0, 0);
    for r in &plan.stitches.records {
        block += usize::from(r.kind == StitchKind::ColorChange);
        if r.kind != StitchKind::Stitch {
            continue;
        }
        if let Some((red, _)) = letters.iter().find(|x| x.1.contains(back.apply(r.pos))) {
            let name = &plan.stitches.threads[block].name;
            assert_eq!(name, if *red { "Red" } else { "Blue" }, "{what}: at {:?}", r.pos);
            seen += 1;
        }
    }
    assert!(seen > 100, "{what}: {seen}");
    plan.stitches.color_count()
}

/// The review of P27: letters in more threads in the other parts of the
/// program.
#[test]
fn letters_in_more_threads_go_through_the_program() {
    let lettering = |d: &Design| match &d.objects()[0].kind {
        ObjectKind::Lettering(l) => (**l).clone(),
        _ => panic!(),
    };
    let change = |d: &mut Design, f: &dyn Fn(&mut Lettering)| {
        let id = d.objects()[0].id;
        let src = font("Block Sans");
        if let ObjectKind::Lettering(l) = &mut d.object_mut(id).unwrap().kind {
            f(l);
            emb_letter::relayout(l, src.source());
        }
    };
    let base = one("HIHIH", "Block Sans", 20.0, |l, [_, red]| {
        l.edit_mut(1).thread = Some(red);
        l.edit_mut(3).thread = Some(red);
    });
    assert_eq!(check_colors(&base, "plan"), 2);
    // Thread use, quotes and needles count from the stitches.
    let plan = emb_stitch::build_plan(&base, &Default::default(), &mut Default::default());
    let s = &plan.stitches;
    let used = emb_model::thread_use::thread_use(s, 1.0);
    assert_eq!(used.colors.len(), 2);
    assert!(used.colors[0].top_mm > used.colors[1].top_mm);
    assert_eq!(emb_model::quote::Piece::of(s).colors, 2);
    let blocks = emb_model::needles::block_threads(s);
    let needles = emb_model::needles::assign(&blocks, 6, &Default::default(), &[]);
    assert_eq!(needles.blocks.len(), 2);
    assert_ne!(needles.blocks[0], needles.blocks[1]);
    // Another colorway: the red letters get its look.
    let mut d = base.clone();
    assert!(d.cycle_used_colors());
    let colors = |d: &Design| {
        let p = emb_stitch::build_plan(d, &Default::default(), &mut Default::default());
        p.stitches.threads.iter().map(|t| t.color).collect::<Vec<_>>()
    };
    let (mut a, b) = (colors(&base), colors(&d));
    a.reverse();
    assert_eq!(a, b);
    // A thread that only letters use stays in the list of the design.
    let mut d = base.clone();
    d.add_thread("Unused", Rgb(1, 2, 3));
    assert_eq!(d.remove_unused_threads(), 1);
    assert_eq!(check_colors(&d, "unused threads"), 2);
    // Paste in a design with other threads.
    let mut d = Design::new("other");
    for (name, color) in [
        ("Gold", Rgb(230, 170, 30)),
        ("Red", Rgb(200, 20, 40)),
        ("Blue", Rgb(20, 60, 140)),
    ] {
        d.add_thread(name, color);
    }
    let copy: Vec<_> = base.objects().iter().map(|o| (**o).clone()).collect();
    d.paste_objects(&copy, &base.threads);
    assert_eq!(check_colors(&d, "paste"), 2);
    assert!(emb_model::project::from_str(&emb_model::project::to_string(&d)).is_ok());
    // Near threads merge.
    let quick = emb_model::quicker::QuickerToSew {
        merge_threads: Some(500.0),
        small_details_mm: None,
        fewer_color_changes: true,
        gap_mm: None,
    };
    let mut d = base.clone();
    emb_model::quicker::apply(&mut d, &quick, &|_| 1);
    assert_eq!(colors(&d).len(), 1);
    // Repeats.
    let mut d = base.clone();
    d.repeat = Some(emb_model::RepeatSpec::side_by_side(&d, 5.0));
    d.make_repeats();
    assert!(d.objects().len() > 1);
    check_colors(&d, "repeats");
    d.optimize_color_changes();
    check_colors(&d, "repeats, fewer color changes");
    // Puff, Knockout, an open stitch type, turned and mirrored.
    let mut d = base.clone();
    change(&mut d, &|l| l.satin.puff = true);
    check_colors(&d, "puff");
    change(&mut d, &|l| {
        l.satin = emb_model::SatinParams::with_pattern(emb_model::ColumnPattern::Zigzag)
    });
    assert_eq!(check_colors(&d, "zigzag"), 2);
    let mut doc = emb_model::Document::new(base.clone());
    doc.edit("front", |d| {
        let b = d.objects()[0].control_bbox().unwrap();
        let t = d.objects()[0].thread;
        change(d, &|l| {
            l.knockout = Some(emb_model::Knockout {
                overlap_mm: 0.3,
                area: Vec::new(),
            })
        });
        let front = emb_geom::BBox::new(
            Point::new(b.min.x, b.center().y - 2.0),
            Point::new(b.max.x, b.center().y + 2.0),
        );
        d.add_object(
            t,
            ObjectKind::Vector {
                path: emb_geom::Path::rect(front),
                style: emb_model::VectorStyle::filled(Rgb(0, 0, 0)),
            },
        );
    });
    check_colors(doc.design(), "knockout");
    let mut d = base.clone();
    let ids: Vec<_> = d.objects().iter().map(|o| o.id).collect();
    d.transform_objects(&ids, &emb_geom::Transform::scale(-1.0, 1.0));
    assert_eq!(check_colors(&d, "mirror"), 2);
    // The text changes: the threads stay with their letters.
    let mut d = base.clone();
    change(&mut d, &|l| {
        l.retarget_edits("HHIHIH");
        l.text = "HHIHIH".into();
    });
    assert_eq!(check_colors(&d, "a new letter in front"), 2);
    change(&mut d, &|l| {
        l.retarget_edits("HHIH");
        l.text = "HHIH".into();
    });
    let l = lettering(&d);
    assert_eq!(l.edits.iter().filter(|e| e.thread.is_some()).count(), 1);
    check_colors(&d, "two letters less");
    // More hoopings: each part has the thread of its letters.
    let mut d = one("HIHIHIHIHIHI", "Block Sans", 40.0, |l, [_, red]| {
        (1..12).step_by(2).for_each(|i| l.edit_mut(i).thread = Some(red));
        l.justify = Justify::Center;
    });
    let hoops = emb_model::HoopCatalog::builtin();
    let hoop = hoops
        .hoops
        .iter()
        .find(|h| h.positions.is_empty() && h.width_mm > 180.0 && h.width_mm < 260.0);
    let hoop = hoop.unwrap().clone();
    d.hooping = emb_model::HoopingLayout::auto(&d, &hoop, 10.0, 5.0);
    let outs = d.hoopings(&hoop);
    assert!(outs.len() > 1);
    for o in &outs {
        check_colors(&o.design, "hooping");
    }
}

/// The review of P27: a new layout after a turn or a mirror gives the letters
/// at the same places. (After a scale, limits in mm make small differences:
/// the width of a made bold and of a flourish, the smallest radius of a line
/// inside an arc, the size at which a font takes other columns.)
#[test]
fn a_new_layout_after_a_turn_changes_nothing() {
    let mut r = Rng(31);
    let ids: Vec<_> = (0..4).map(emb_model::ThreadId).collect();
    for case in 0..if cfg!(debug_assertions) { 15 } else { 150 } {
        let (l, f) = random_lettering(&mut r, false, &ids);
        for t in [
            emb_geom::Transform::rotate_deg(r.range(-170.0, 170.0)),
            emb_geom::Transform::scale(-1.0, 1.0),
        ] {
            let mut k = ObjectKind::Lettering(Box::new(l.clone()));
            k.transform(&t);
            let ObjectKind::Lettering(a) = k else { panic!() };
            let mut b = (*a).clone();
            emb_letter::relayout(&mut b, f.source());
            assert_eq!(a.letters.len(), b.letters.len());
            for (x, y) in a.parts().zip(b.parts()) {
                let (p, q) = (x.control_bbox(), y.control_bbox());
                if let (Some(p), Some(q)) = (p, q) {
                    assert!(
                        p.min.distance(q.min) < 0.01 && p.max.distance(q.max) < 0.01,
                        "case {case}"
                    );
                }
            }
        }
    }
}

/// Badges, a tight fit and upright letters after the review (ADR 0298).
#[test]
#[ignore = "writes pictures; run it by hand"]
fn write_spacing_pictures() {
    let dir = std::path::PathBuf::from(std::env::var("EMB_P27_PICTURES").expect("EMB_P27_PICTURES=<folder>"));
    std::fs::create_dir_all(&dir).expect("the folder is made");
    let badge = |rx_mm: f64, ry_mm: f64| Baseline::Badge {
        rx_mm,
        ry_mm,
        middle_percent: 100.0,
    };
    let mut s = Scene::new();
    s.add(
        "SINCE NINETEEN HUNDRED\n1987\nSINCE NINETEEN HUNDRED",
        "Block Sans",
        10.0,
        |l| l.baseline = badge(40.0, 30.0),
    );
    s.add("FIRE DEPT\n1897\nMILLTOWN", "Block Sans", 10.0, |l| {
        l.baseline = badge(40.0, 30.0)
    });
    s.add("Gypsy\n1\nBADGE", "Block Sans", 10.0, |l| {
        l.baseline = badge(18.0, 45.0)
    });
    s.write(&dir.join("badges.png"), 7.0);
    let mut s = Scene::new();
    for length_mm in [70.0, 90.0] {
        s.add("Maximiliane Hill", "Slab Heavy", 10.0, |l| {
            l.fit = Some(Fit {
                length_mm,
                way: FitWay::Spacing,
                only_longer: false,
            });
        });
    }
    for text in ["Up", "Gypsy up"] {
        s.add(text, "Block Sans", 12.0, |l| {
            l.upright = true;
            l.justify = Justify::Center;
            l.baseline = Baseline::Oval {
                rx_mm: 30.0,
                ry_mm: 45.0,
                clockwise: true,
                tilt_deg: 0.0,
            };
        });
    }
    s.write(&dir.join("fit-upright.png"), 7.0);
}

/// P26 and P27 together: lettering in more threads that sews inside another
/// object, an object inside a text, functions in a text, and Branching near a
/// text.
#[test]
fn colored_letters_go_with_objects_in_objects_functions_and_branches() {
    use emb_model::{FunctionKind, ObjectId, StitchFunction, StitchKind, StitchPlace};
    let plan = |d: &Design| emb_stitch::build_plan(d, &Default::default(), &mut Default::default());
    let colors = |d: &Design| -> Vec<String> {
        let p = plan(d);
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
        p.stitches.threads.iter().map(|t| t.name.clone()).collect()
    };
    let square = |x: f64, y: f64, w: f64| ObjectKind::Fill {
        outer: emb_geom::Path::rect(emb_geom::BBox::from_center_size(Point::new(x, y), w, w)),
        holes: Vec::new(),
        params: Default::default(),
    };
    // HIM with a red I, blue as the object.
    let text = || {
        one("HIM", "Block Sans", 15.0, |l, [_, red]| {
            l.edit_mut(1).thread = Some(red);
        })
    };
    let middle = |d: &Design, id: ObjectId| d.bbox_of(&[id]).unwrap().center();

    // The text in a green square: green, blue, red, green.
    let mut d = text();
    let word = d.objects()[0].id;
    let green = d.add_thread("Green", Rgb(20, 160, 60));
    let at = middle(&d, word);
    let host = d.add_object(green, square(at.x, at.y, 60.0));
    let place = StitchPlace {
        at,
        along: 0.5,
        under: false,
    };
    assert_eq!(d.insert_into(host, place, &[word]), 1);
    let want = ["Green", "Blue", "Red", "Green"];
    assert_eq!(colors(&d), want);
    let named = |d: &Design| -> Vec<String> {
        let name = |t| d.thread(t).unwrap().name.clone();
        d.threads_in_a_row().into_iter().map(name).collect()
    };
    assert_eq!(named(&d), want);
    assert_eq!(d.mergeable_color_changes(), 0);
    // A red square on its own cannot take a change away; a green one can.
    let far = d.add_object(green, square(80.0, 0.0, 10.0));
    let mut two = d.clone();
    assert!(!two.optimize_color_changes());
    assert_eq!(colors(&two), want);
    two.remove_object(far);
    // The file, a copy and a turn.
    let back = emb_model::project::from_str(&emb_model::project::to_string(&d)).unwrap();
    assert_eq!(colors(&back), want);
    let mut copy = d.clone();
    let new = copy.duplicate_objects(&[host, word], Point::new(0.0, 80.0));
    assert_eq!(copy.inserted()[&new[1]].host, new[0]);
    assert_eq!(named(&copy).len(), 7);
    let mut turned = d.clone();
    turned.transform_objects(&[host, word], &emb_geom::Transform::rotate_deg(30.0));
    assert_eq!(colors(&turned), want);
    // Break Apart of the text: its parts sew in the square, with their threads.
    let mut parts = d.clone();
    let sewn = emb_stitch::object::sewn_parts(d.object(word).unwrap());
    let ids = parts.replace_with_parts(word, sewn);
    assert!(ids.iter().all(|id| parts.inserted()[id].host == host));
    assert_eq!(colors(&parts), want);
    // The Ink/Stitch file has each of them.
    let w = emb_formats::inkstitch::write::write_inkstitch(
        &d,
        &emb_stitch::object::underlay_layers,
        &emb_stitch::object::sewn_parts,
    );
    for t in &d.threads {
        assert!(
            w.svg.to_lowercase().contains(&t.color.to_hex().to_lowercase()),
            "{}",
            t.name
        );
    }

    // A green square in the red letter, and one in the last blue letter.
    let base = text();
    let letter = |d: &Design, k: usize| match &d.object(word).unwrap().kind {
        ObjectKind::Lettering(l) => {
            let parts = &l.letters[k].parts;
            let b = parts.iter().filter_map(|p| p.control_bbox()).reduce(|a, b| a.union(b));
            b.unwrap().center()
        }
        _ => panic!(),
    };
    for (k, along, want) in [
        (1, 0.8, vec!["Blue", "Red", "Green", "Red"]),
        (2, 0.4, vec!["Blue", "Green", "Blue", "Red"]),
    ] {
        let mut d = base.clone();
        let green = d.add_thread("Green", Rgb(20, 160, 60));
        let small = d.add_object(green, square(0.0, 40.0, 6.0));
        let place = StitchPlace {
            at: letter(&d, k),
            along,
            under: false,
        };
        assert_eq!(d.insert_into(word, place, &[small]), 1);
        assert_eq!(colors(&d), want, "letter {k}");
        assert_eq!(named(&d), want, "letter {k}");
        // The text in parts keeps the square in it.
        let sewn = emb_stitch::object::sewn_parts(d.object(word).unwrap());
        d.replace_with_parts(word, sewn);
        assert_eq!(d.inserted().len(), 1);
        assert_eq!(colors(&d), want, "parts of letter {k}");
    }

    // Functions in the red letter: all of them are in the plan, the thread
    // comes back after them, and the needle goes in again.
    let mut d = base.clone();
    let at = letter(&d, 1);
    let place = |dy: f64, along: f64| StitchPlace {
        at: Point::new(at.x, at.y + dy),
        along,
        under: false,
    };
    let list = &mut d.object_mut(word).unwrap().stitch_functions;
    list.push(StitchFunction::new(
        place(-4.0, 0.8),
        FunctionKind::Stop { note: "A".into() },
    ));
    list.push(StitchFunction::new(place(-2.0, 0.8), FunctionKind::Trim));
    list.push(StitchFunction::new(
        place(0.0, 0.8),
        FunctionKind::EmptyStitches { count: 3 },
    ));
    list.push(StitchFunction::new(place(3.0, 0.8), FunctionKind::NeedleOut));
    list.push(StitchFunction::new(place(1.0, 0.8), FunctionKind::NeedleIn));
    let p = plan(&d);
    // (The I sews from its foot up.)
    assert_eq!(p.functions.len(), 5);
    assert_eq!(p.stitches.threads.len(), 2);
    let count = |p: &emb_stitch::StitchPlan, k| p.stitches.records.iter().filter(|r| r.kind == k).count();
    let plain = plan(&base);
    assert_eq!(count(&p, StitchKind::Stop), 1);
    assert_eq!(p.stitches.trim_count(), plain.stitches.trim_count() + 1);
    assert!(count(&p, StitchKind::Jump) > count(&plain, StitchKind::Jump));
    assert!(p.stop_notes(&d)[0].contains('A'));

    // Branching of two blue squares with a text between them that lies on the
    // second one: the text stays on top, and it keeps its colors.
    let mut d = Design::new("branch");
    d.threads = base.threads.clone();
    let blue = d.threads[0].id;
    let at = middle(&base, word);
    let a = d.add_object(blue, square(at.x - 40.0, at.y, 20.0));
    let b = d.add_object(blue, square(at.x, at.y, 62.0));
    let word = d.add_object(blue, base.objects()[0].kind.clone());
    let c = d.add_object(blue, square(at.x - 40.0, at.y + 30.0, 45.0));
    let made = d.branch_objects(&[a, b, c], 1.0);
    let order: Vec<ObjectId> = plan(&d).spans.iter().map(|s| s.object).collect();
    let first = |id: ObjectId| order.iter().position(|x| *x == id);
    assert!(first(b) < first(word), "{made:?}: {order:?}");
    assert_eq!(colors(&d).last().map(String::as_str), Some("Red"), "{made:?}");
    let on_word = d.together(&[b, c]);
    assert!(on_word.ids.len() + on_word.left.len() >= 2);
}
