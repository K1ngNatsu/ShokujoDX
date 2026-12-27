//! The probes of phase P27 (Lettering control).
//!
//! `write_pictures` draws words with the settings of the phase in the 3D
//! thread look, at a normal and a small size, to look at:
//! `EMB_P27_PICTURES=<folder> cargo test --release -p emb-cli --test p27_probe -- --ignored --nocapture write_pictures`

use emb_geom::Point;
use emb_letter::{AnyFont, bundled};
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
