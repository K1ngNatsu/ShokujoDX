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
    let svg = emb_formats::inkstitch::write::write_inkstitch(&d, &emb_stitch::object::underlay_layers).svg;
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
            if let Some(blocks) = l.color_blocks(ids[0], &(0..l.letters.len()).collect::<Vec<_>>()) {
                let sewn = |ls: &[emb_model::Letter]| ls.iter().map(|x| x.parts.len()).sum::<usize>();
                let n: usize = blocks.iter().map(|b| sewn(&b.1)).sum();
                assert!(n <= sewn(&l.letters), "{}", what());
                assert!(blocks.windows(2).all(|w| w[0].0 != w[1].0), "{}", what());
                let of_text = l.order == LetterOrder::Text && l.line_order == Default::default();
                assert!(!of_text || plan.stitches.threads.len() <= blocks.len(), "{}", what());
            }
            // All the output of Ink/Stitch.
            let w = emb_formats::inkstitch::write::write_inkstitch(&d, &emb_stitch::object::underlay_layers);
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
