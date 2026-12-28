//! Font files of P32 (ADR 0340 to 0342): colors, appliqué pieces, versions of
//! a letter for large lettering, merged fonts and the settings of the
//! converter.

use std::collections::BTreeMap;

use emb_geom::{BBox, Path, Point};
use emb_letter::embfont::{EmbLetter, FontColor, LetterSize, convert, numbers_of_threads};
use emb_letter::special::{Special, set_up};
use emb_letter::{EmbFont, LetterSource, bundled, relayout};
use emb_model::{
    AppliqueParams, AppliquePiece, Design, LetterStitch, Lettering, ObjectId, ObjectKind, PartTuning, Rgb, StitchKind,
    project,
};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Path {
    Path::rect(BBox::new(Point::new(x0, y0), Point::new(x1, y1)))
}

fn fill(p: Path) -> ObjectKind {
    ObjectKind::Fill {
        outer: p,
        holes: Vec::new(),
        params: Default::default(),
    }
}

fn letter(parts: Vec<ObjectKind>, colors: &[u32]) -> EmbLetter {
    EmbLetter {
        advance_mm: 25.0,
        parts,
        fixed: false,
        tuning: (colors.iter())
            .map(|&color| PartTuning {
                color,
                ..Default::default()
            })
            .collect(),
        fill_parts: Vec::new(),
        sizes: Vec::new(),
    }
}

fn font(name: &str, letters: BTreeMap<char, EmbLetter>) -> EmbFont {
    EmbFont::from_letters(
        name,
        String::new(),
        25.0,
        35.0,
        8.0,
        (10.0, 100.0),
        letters,
        BTreeMap::new(),
    )
}

/// "A" and "B" as pieces of fabric, each with a hole and a line on it in the
/// color 1.
fn applique_font() -> EmbFont {
    let one = || {
        letter(
            vec![
                ObjectKind::Applique {
                    pieces: vec![AppliquePiece::new(
                        rect(0.0, -25.0, 20.0, 0.0),
                        vec![rect(7.0, -18.0, 13.0, -7.0)],
                    )],
                    params: AppliqueParams::default(),
                },
                ObjectKind::Running {
                    path: Path::new()
                        .move_to(Point::new(3.0, -3.0))
                        .line_to(Point::new(3.0, -22.0)),
                    params: Default::default(),
                },
            ],
            &[0, 1],
        )
    };
    let mut f = font("Fabric", BTreeMap::from([('A', one()), ('B', one())]));
    f.special = Some(Special::Applique);
    f.colors = vec![FontColor {
        color: 1,
        name: "Gold".into(),
        rgb: Rgb(200, 150, 30),
    }];
    f
}

fn design(f: &EmbFont, text: &str, height: f64) -> (Design, ObjectId) {
    let mut d = Design::new("p32");
    let t = d.add_thread("Navy", Rgb(20, 30, 90));
    let mut l = Lettering::new(text, f.font_ref(), height, Point::ZERO);
    relayout(&mut l, f);
    set_up(&mut d, &mut l, None, f, None);
    let id = d.add_object(t, ObjectKind::Lettering(Box::new(l)));
    (d, id)
}

fn count(d: &Design, kind: StitchKind) -> usize {
    let plan = emb_stitch::build_plan(d, &emb_stitch::PlanOptions::default(), &mut Default::default());
    plan.stitches.records.iter().filter(|r| r.kind == kind).count()
}

fn lettering(d: &mut Design, id: ObjectId) -> &mut Lettering {
    match &mut d.object_mut(id).unwrap().kind {
        ObjectKind::Lettering(l) => l,
        _ => panic!(),
    }
}

#[test]
fn the_letters_of_an_applique_font_are_one_applique() {
    let f = applique_font();
    let f = EmbFont::from_json(&f.to_json()).unwrap();
    assert!(f.to_json().contains("\"version\":2"));
    let (mut d, id) = design(&f, "ABBA", 25.0);
    // One stop for the fabric of the four letters, and one to cut it.
    assert_eq!(count(&d, StitchKind::Stop), 2);
    // The threads: the one of the object and the gold of the font.
    assert_eq!(d.threads.len(), 2);
    assert_eq!(d.threads[1].name, "Gold");
    assert_eq!(count(&d, StitchKind::ColorChange), 1);
    // The file needs the new program, and comes back the same.
    assert_eq!(project::version_of(&d), 2);
    let back = project::from_str(&project::to_string(&d)).unwrap();
    assert_eq!(back.object(id).unwrap().kind, d.object(id).unwrap().kind);
    // The fabric, the file for the cutter and the parts for Ink/Stitch.
    assert_eq!(emb_render::sheet::fabric_areas(&d).len(), 4);
    assert_eq!(emb_formats::cutter::pieces_of(&d, None).len(), 4);
    let parts = emb_stitch::object::sewn_parts(d.object(id).unwrap());
    let pieces: Vec<usize> = (parts.iter())
        .filter_map(|(_, k)| match k {
            ObjectKind::Applique { pieces, .. } => Some(pieces.len()),
            _ => None,
        })
        .collect();
    assert_eq!(pieces, [4], "one appliqué object for the four letters");
    // The steps of the lettering.
    let l = lettering(&mut d, id);
    let mut p = l.applique_params().unwrap().clone();
    p.trim_stop = false;
    p.cover_width_mm = 4.0;
    l.applique = Some(Box::new(p));
    l.apply_params();
    assert_eq!(count(&d, StitchKind::Stop), 1);
    // A new layout keeps them, and a turned text has its fabric turned.
    let l = lettering(&mut d, id);
    relayout(l, &f);
    assert_eq!(l.applique_params().unwrap().cover_width_mm, 4.0);
    // Another font takes the steps of the appliqué away.
    let block = bundled::embroidery("Block Sans").unwrap();
    let mut n = l.clone();
    n.font = block.font_ref();
    relayout(&mut n, &block);
    set_up(&mut d, &mut n, None, &block, Some(&f));
    assert!(n.applique.is_none() && n.part_threads.is_empty() && !n.has_applique());
}

/// A split line between and through letters of fabric: each hooping has its
/// letters, with stops for their fabric (P32).
#[test]
fn letters_of_fabric_in_two_hoopings() {
    use emb_model::hooping::{Hooping, HoopingLayout};
    let hoops = emb_model::HoopCatalog::builtin();
    let preset = hoops
        .hoops
        .iter()
        .find(|h| h.positions.is_empty() && h.width_mm >= 100.0)
        .unwrap();
    let f = applique_font();
    let (mut d, id) = design(&f, "ABBA", 25.0);
    let b = d.object(id).unwrap().control_bbox().unwrap();
    for x in [b.center().x, b.min.x + 0.3 * b.width()] {
        let line = vec![Point::new(x, b.min.y - 500.0), Point::new(x, b.max.y + 500.0)];
        let half = preset.width_mm / 2.0 - 5.0;
        let at = |x: f64| Hooping {
            center: Point::new(x, b.center().y),
            turned: false,
            position: None,
        };
        d.hooping = Some(HoopingLayout {
            hoop: preset.id.clone(),
            hoopings: vec![at(x - half + 15.0), at(x + half - 15.0)],
            splits: vec![line],
            overlap_mm: 0.0,
            join_mm: 0.0,
            margin_mm: 0.0,
            marks: false,
        });
        let outs = d.hoopings_of(&hoops).unwrap();
        assert_eq!(outs.len(), 2);
        let mut letters = 0;
        for o in &outs {
            assert_eq!(count(&o.design, StitchKind::Stop), 2, "{:?}", o.warnings);
            letters += emb_render::sheet::fabric_areas(&o.design).len();
        }
        assert_eq!(letters, 4, "each letter in one hooping");
    }
}

#[test]
fn applique_letters_with_wrong_values_do_no_harm() {
    let f = applique_font();
    let (mut d, id) = design(&f, "AB", 25.0);
    let l = lettering(&mut d, id);
    l.applique = Some(Box::new(AppliqueParams {
        cover_width_mm: 1e12,
        ..Default::default()
    }));
    l.apply_params();
    let plan = emb_stitch::build_plan(&d, &emb_stitch::PlanOptions::default(), &mut Default::default());
    assert!(
        plan.stitches.records.len() < 10,
        "an object that is too large does not sew"
    );
    // A font file with wrong numbers is refused.
    let wrong = |change: &dyn Fn(&mut EmbFont)| {
        let mut f = applique_font();
        change(&mut f);
        EmbFont::from_json(&f.to_json()).is_err()
    };
    assert!(wrong(&|f| f.colors[0].color = 0));
    assert!(wrong(&|f| f.colors[0].color = 5000));
    let size = |from_mm: f64| LetterSize {
        from_mm,
        parts: Vec::new(),
        fixed: false,
        tuning: Vec::new(),
    };
    assert!(wrong(&|f| f.letters.get_mut(&'A').unwrap().sizes = vec![size(-3.0)]));
    assert!(wrong(
        &|f| f.letters.get_mut(&'A').unwrap().sizes = vec![size(30.0), size(20.0)]
    ));
    assert!(wrong(&|f| {
        let mut s = size(30.0);
        s.parts = vec![fill(rect(0.0, 0.0, 1e9, 1.0))];
        f.letters.get_mut(&'A').unwrap().sizes = vec![s];
    }));
    assert!(wrong(&|f| {
        let ObjectKind::Applique { pieces, .. } = &mut f.letters.get_mut(&'A').unwrap().parts[0] else {
            panic!()
        };
        pieces[0].holes[0] = rect(0.0, 0.0, 1e9, 1.0);
    }));
}

#[test]
fn a_letter_has_versions_for_large_lettering() {
    let small = letter(vec![fill(rect(0.0, -25.0, 10.0, 0.0))], &[]);
    let mut f = font("Sizes", BTreeMap::from([('I', small)]));
    assert!(f.to_json().contains("\"version\":1"), "no new thing: version 1");
    let large = letter(
        vec![fill(rect(0.0, -25.0, 10.0, -13.0)), fill(rect(0.0, -12.0, 10.0, 0.0))],
        &[0, 2],
    );
    assert!(f.set_letter_size('I', 40.0, Some(large)));
    assert!(!f.set_letter_size('X', 40.0, None), "no such letter");
    let f = EmbFont::from_json(&f.to_json()).unwrap();
    assert!(f.to_json().contains("\"version\":2"));
    let parts = |height: f64| {
        let mut l = Lettering::new("I", f.font_ref(), height, Point::ZERO);
        relayout(&mut l, &f);
        (l.letters[0].parts.len(), l.letters[0].tuning.len())
    };
    assert_eq!([parts(39.9), parts(40.0), parts(90.0)], [(1, 0), (2, 2), (2, 2)]);
    // The size of one letter counts too.
    let mut l = Lettering::new("II", f.font_ref(), 30.0, Point::ZERO);
    l.edit_mut(1).scale = 1.5;
    relayout(&mut l, &f);
    assert_eq!([l.letters[0].parts.len(), l.letters[1].parts.len()], [1, 2]);
    let mut f = f;
    f.set_letter_size('I', 40.0, None);
    assert!(f.to_json().contains("\"version\":1"));
}

#[test]
fn merged_fonts_have_the_letters_of_both() {
    let block = bundled::embroidery("Block Sans").unwrap();
    let mut a = block.clone();
    a.letters.retain(|c, _| "AB V".contains(*c));
    a.kerning.retain(|k, _| k.chars().all(|c| "AB V".contains(c)));
    a.colors = vec![FontColor {
        color: 1,
        name: "Red".into(),
        rgb: Rgb(200, 0, 0),
    }];
    let mut b = applique_font();
    b.letters
        .insert('Z', letter(vec![fill(rect(0.0, -50.0, 10.0, 0.0))], &[1]));
    // The second font is at another height.
    b.cap_height_mm = 50.0;
    b.kerning.insert("AZ".into(), -4.0);
    b.kerning.insert("Zq".into(), -4.0);
    let old = a.letters[&'A'].clone();
    let mut m = a.clone();
    assert_eq!(m.merge(&b, false), 1);
    assert_eq!(m.letters[&'A'], old, "the letters of the first font stay");
    let z = &m.letters[&'Z'];
    let height = z.parts[0].control_bbox().unwrap().height();
    assert!((height - m.cap_height_mm).abs() < 0.02, "{height}");
    // Color 1 is red in the first font: the gold of the other one is new.
    assert_eq!(z.tuning[0].color, 2);
    assert_eq!(m.colors.iter().map(|c| c.color).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(m.kerning.get("AZ"), Some(&(-2.0 * m.cap_height_mm / 25.0)));
    assert!(!m.kerning.contains_key("Zq"));
    let back = EmbFont::from_json(&m.to_json()).unwrap();
    assert_eq!(back.letters, m.letters);
    let mut m = a.clone();
    assert_eq!(m.merge(&b, true), 3);
    assert_ne!(m.letters[&'A'], old);
    assert_eq!(m.letters[&'V'], a.letters[&'V']);
}

#[test]
fn the_threads_of_a_drawn_letter_become_the_colors_of_the_font() {
    let t = |s: &str, rgb: Rgb| (s.to_string(), rgb);
    let (navy, gold, red) = (Rgb(0, 0, 90), Rgb(200, 150, 30), Rgb(200, 0, 0));
    let mut colors = Vec::new();
    let a = numbers_of_threads(&[t("Navy", navy), t("Gold", gold), t("Navy", navy)], &mut colors);
    assert_eq!(a, [0, 1, 0]);
    // The next letter starts with the gold one, and has one more.
    let b = numbers_of_threads(&[t("Gold", gold), t("Navy", navy), t("Red", red)], &mut colors);
    assert_eq!(b, [1, 0, 2]);
    assert_eq!(
        colors.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
        ["Gold", "Red"]
    );
}

#[test]
fn a_foam_font_sews_over_foam_and_gives_it_back() {
    let block = bundled::embroidery("Block Sans").unwrap();
    let mut foam = block.clone();
    foam.family = "Foam".into();
    foam.special = Some(Special::Foam);
    let (mut d, id) = design(&foam, "HI", 40.0);
    assert!(lettering(&mut d, id).satin.puff);
    let mut l = lettering(&mut d, id).clone();
    set_up(&mut d, &mut l, None, &block, Some(&foam));
    assert!(!l.satin.puff);
    // Foam that the user chose stays with another usual font.
    l.satin.puff = true;
    set_up(&mut d, &mut l, None, &block, Some(&block));
    assert!(l.satin.puff);
    assert_eq!(d.threads.len(), 1, "no threads for a font with no colors");
}

#[test]
fn the_settings_of_the_converter_change_the_columns() {
    use emb_letter::stroke::Finder;
    let source = bundled::font("Graduate", "Regular").unwrap();
    let chars = ['H', 'L', 'E', 'N', 'S'];
    let made = |f: Finder| {
        let font = source.with_finder(f);
        let f = convert(&font, "T", "", LetterStitch::Satin, &chars);
        let columns = |c: char| f.letters[&c].parts.len();
        (f.letters.clone(), chars.map(columns))
    };
    let standard = made(Finder::default());
    let plain = convert(&source, "T", "", LetterStitch::Satin, &chars);
    assert_eq!(standard.0, plain.letters, "the standard settings change nothing");
    let serifs = made(Finder {
        plain_serifs: true,
        ..Default::default()
    });
    assert!(serifs.1[0] < standard.1[0], "H: {} and {}", serifs.1[0], standard.1[0]);
    // An "L" with a break angle over 90 degrees is one column.
    let lato = bundled::font("Lato", "Bold").unwrap();
    let n = |break_deg: f64| {
        let f = Finder {
            break_deg,
            ..Default::default()
        };
        convert(&lato.with_finder(f), "T", "", LetterStitch::Satin, &['L']).letters[&'L']
            .parts
            .len()
    };
    assert_eq!((n(70.0), n(120.0)), (2, 1));
    for f in [
        Finder {
            mitre: false,
            ..Default::default()
        },
        Finder {
            overlap: 0.3,
            ..Default::default()
        },
    ] {
        assert!(made(f).0 != standard.0, "{f:?}");
    }
}

/// Each number of a JSON value, in its order.
fn numbers<'a>(v: &'a mut serde_json::Value, out: &mut Vec<&'a mut serde_json::Value>) {
    match v {
        serde_json::Value::Number(_) => out.push(v),
        serde_json::Value::Array(a) => a.iter_mut().for_each(|v| numbers(v, out)),
        serde_json::Value::Object(m) => m.values_mut().for_each(|v| numbers(v, out)),
        _ => {}
    }
}

/// A wrong number in a font file, a monogram or a collection of keys is
/// refused, or the file sews with no crash and in a short time (P32).
#[test]
fn wrong_numbers_in_the_files_do_no_harm() {
    use emb_model::{KeyboardCollection, MonogramSpec, MoreBorder, Ornament, OrnamentShape, OrnamentSpot};
    let block = bundled::embroidery("Block Sans").unwrap();
    let gold = Rgb(200, 150, 30);
    let mut spec = MonogramSpec::new(block.font_ref());
    spec.border.shape = emb_model::BorderShape::Circle;
    spec.more_borders = vec![MoreBorder {
        border: spec.border,
        column: Default::default(),
        color: gold,
    }];
    let mut own = Ornament::new(OrnamentShape::Star, OrnamentSpot::Top, gold);
    own.design = vec![emb_model::OrnamentPart {
        loose: None,
        kind: fill(rect(0.0, 0.0, 5.0, 5.0)),
        color: gold,
    }];
    spec.more_ornaments = vec![own, Ornament::new(OrnamentShape::Heart, OrnamentSpot::Left, gold)];
    let mut keys = KeyboardCollection::new("k", 20.0);
    let objects = [(gold, fill(rect(0.0, 0.0, 8.0, 20.0)))];
    let key = emb_letter::keyboard::key_from_objects(&objects, 20.0).unwrap();
    keys.keys.insert("A".into(), key);
    let sew = |d: &Design| {
        emb_stitch::build_plan(d, &emb_stitch::PlanOptions::default(), &mut Default::default());
    };
    let start = std::time::Instant::now();
    let files = [
        applique_font().to_json(),
        serde_json::to_string(&spec).unwrap(),
        keys.to_json(),
    ];
    for (which, text) in files.iter().enumerate() {
        let mut v: serde_json::Value = serde_json::from_str(text).unwrap();
        let n = {
            let mut all = Vec::new();
            numbers(&mut v, &mut all);
            all.len()
        };
        for i in 0..n {
            for bad in [1e300, -1e300, 1e7, -5.0, 0.0, 1e-300] {
                let mut v = v.clone();
                let mut all = Vec::new();
                numbers(&mut v, &mut all);
                *all[i] = serde_json::json!(bad);
                let text = v.to_string();
                match which {
                    0 => {
                        if let Ok(f) = EmbFont::from_json(&text) {
                            sew(&design(&f, "AB", 25.0).0);
                        }
                    }
                    1 => {
                        // The program checks a spec before it builds it.
                        let Ok(s) = serde_json::from_str::<MonogramSpec>(&text) else {
                            continue;
                        };
                        if !s.is_right() {
                            continue;
                        }
                        let Some(m) = emb_letter::monogram::build("ABC", &s, &block, Point::ZERO) else {
                            continue;
                        };
                        let mut d = Design::new("m");
                        emb_letter::monogram::add_to_design(&mut d, "ABC", &s, m, Point::ZERO, None);
                        if project::out_of_range(&d, None).is_none() {
                            sew(&d);
                        }
                    }
                    _ => {
                        if let Ok(k) = KeyboardCollection::from_json(&text) {
                            let mut d = Design::new("k");
                            for (c, o) in emb_letter::keyboard::type_text(&k, "A A", 25.0, 1.0, Point::ZERO).0 {
                                let t = d.thread_for_color(c);
                                d.add_object(t, o);
                            }
                            if project::out_of_range(&d, None).is_none() {
                                sew(&d);
                            }
                        }
                    }
                }
                let s = start.elapsed().as_secs();
                assert!(s < 240, "file {which}, number {i}, {bad}: too slow");
            }
        }
    }
}

/// Knockout cuts the fabric of appliqué letters, and an outline keeps all its
/// stitches outside the cut (the review of P32).
#[test]
fn knockout_cuts_fabric_and_outlines() {
    use emb_model::{CutArea, Knockout};
    let points = |d: &Design| -> Vec<Point> {
        let plan = emb_stitch::build_plan(d, &emb_stitch::PlanOptions::default(), &mut Default::default());
        (plan.stitches.records.iter())
            .filter(|r| r.kind == StitchKind::Stitch)
            .map(|r| r.pos)
            .collect()
    };
    // A piece of fabric with an edge of satin, and a satin outline.
    let block = bundled::embroidery("Block Sans").unwrap();
    let outline = emb_letter::special::make(&block, emb_letter::special::Look::SatinOutline, "Outline").unwrap();
    for (f, height) in [(applique_font(), 60.0), (outline, 40.0)] {
        let (mut d, id) = design(&f, "AB", height);
        let whole = points(&d);
        let b = d.object(id).unwrap().control_bbox().unwrap();
        // A band over the middle of the letters.
        let band = emb_geom::BBox::from_center_size(b.center(), b.width() + 20.0, 0.25 * b.height());
        lettering(&mut d, id).knockout = Some(Knockout {
            overlap_mm: 0.0,
            area: vec![CutArea::from_region(&emb_geom::region::Region::new(
                vec![
                    band.min,
                    Point::new(band.max.x, band.min.y),
                    band.max,
                    Point::new(band.min.x, band.max.y),
                ],
                Vec::new(),
            ))],
        });
        let cut = points(&d);
        // Needle points on the edge, pull compensation and locks.
        let inside = |p: &&Point| band.expand(-1.0).contains(**p);
        let outside = |p: &&Point| !band.expand(3.0).contains(**p);
        let (before, after) = (whole.iter().filter(inside).count(), cut.iter().filter(inside).count());
        assert!(before > 50 && after * 50 < before, "{}: {before} and {after}", f.family);
        let (before, after) = (whole.iter().filter(outside).count(), cut.iter().filter(outside).count());
        assert!(after * 10 > before * 8, "{}: {before} and {after}", f.family);
    }
}

/// The program that sews a design refuses a file of a later version, and says
/// so (the review of P32).
#[test]
fn a_file_of_a_later_version_does_not_sew() {
    let dir = std::env::temp_dir().join(format!("emb-later-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (d, _) = design(&applique_font(), "AB", 25.0);
    let text = project::to_string(&d);
    let now = format!("\"version\": {}", project::version_of(&d));
    assert!(text.contains(&now), "{}", &text[..200]);
    let path = dir.join("later.embproj");
    std::fs::write(&path, text.replacen(&now, "\"version\": 99", 1)).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_emb-cli"))
        .arg("stitch")
        .arg(&path)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        !out.status.success() && said.contains("newer than this program"),
        "{said}"
    );
    std::fs::remove_dir_all(dir).ok();
}

/// A lettering in a key from a file names threads of another design: it
/// types with no thread that is not there (the review of P32).
#[test]
fn a_key_with_a_lettering_has_no_thread_of_another_design() {
    let (mut d, id) = design(&applique_font(), "A", 25.0);
    let gold = d.threads[1].id;
    let l = lettering(&mut d, id);
    l.edit_mut(0).thread = Some(gold);
    let objects = [(Rgb(1, 2, 3), d.object(id).unwrap().kind.clone())];
    let mut keys = emb_model::KeyboardCollection::new("k", 20.0);
    let key = emb_letter::keyboard::key_from_objects(&objects, 20.0).unwrap();
    keys.keys.insert("A".into(), key);
    let keys = emb_model::KeyboardCollection::from_json(&keys.to_json()).unwrap();
    let mut new = Design::new("new");
    for (c, o) in emb_letter::keyboard::type_text(&keys, "AA", 25.0, 1.0, Point::ZERO).0 {
        let t = new.thread_for_color(c);
        new.add_object(t, o);
    }
    assert_eq!(new.objects().len(), 2);
    project::checked_string(&new).expect("it can be saved");
}

/// The steps and the covers of P29 on the letters of an appliqué font, with a
/// knockout: the file for the cutter, the pattern sheet and the stitches agree.
#[test]
fn the_new_steps_of_applique_on_letters_of_fabric() {
    use emb_model::{CutArea, CutLine, Knockout, applique::Cover};
    let f = applique_font();
    for cover in Cover::ALL {
        for (outside, cut_line, frame_out) in [(0.0, None, false), (2.0, Some(1.0), true), (-1.0, Some(0.0), false)] {
            let name = format!("{cover:?}, {outside}, {cut_line:?}");
            let (mut d, id) = design(&f, "AB", 60.0);
            let l = lettering(&mut d, id);
            let mut p = l.applique_params().unwrap().clone();
            p.placement_outside_mm = outside;
            p.cut_line = cut_line.map(|outside_mm| CutLine {
                outside_mm,
                ..Default::default()
            });
            p.frame_out = frame_out;
            p.set_cover_kind(cover);
            l.applique = Some(Box::new(p.clone()));
            l.apply_params();
            assert_eq!(project::version_of(&d), 2, "{name}");
            let back = project::from_str(&project::to_string(&d)).unwrap();
            assert_eq!(back.object(id).unwrap().kind, d.object(id).unwrap().kind, "{name}");
            // One stop for the fabric and one to cut it, for both letters.
            assert_eq!(count(&d, StitchKind::Stop), 2, "{name}");
            assert_eq!(count(&d, StitchKind::FrameOut), if frame_out { 2 } else { 0 }, "{name}");
            let width = |d: &Design| {
                let pieces = emb_formats::cutter::pieces_of(d, None);
                let sheet = emb_render::pattern_sheet::pieces(d);
                assert_eq!(pieces.len(), sheet.len(), "{name}");
                for (a, b) in pieces.iter().zip(&sheet) {
                    assert_eq!(a.rings.len(), b.rings.len(), "{name}");
                }
                let b = emb_geom::BBox::from_points(pieces[0].rings.iter().flatten().copied()).unwrap();
                (pieces.len(), b.width())
            };
            let grown = 48.0 + 2.0 * cut_line.unwrap_or(0.0);
            let (n, w) = width(&d);
            assert!(n == 2 && (w - grown).abs() < 0.1, "{name}: {n} pieces, {w} mm");
            // A band through the holes of the letters: each is two pieces.
            let b = d.object(id).unwrap().control_bbox().unwrap();
            let band = emb_geom::BBox::from_center_size(b.center(), b.width() + 20.0, 12.0);
            let ring = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, y)| band.center() + Point::new(x * band.width() / 2.0, y * band.height() / 2.0));
            lettering(&mut d, id).knockout = Some(Knockout {
                overlap_mm: 0.0,
                area: vec![CutArea::from_region(&emb_geom::region::Region::new(
                    ring.to_vec(),
                    Vec::new(),
                ))],
            });
            assert_eq!(width(&d).0, 4, "{name}");
            assert_eq!(emb_render::sheet::fabric_areas(&d).len(), 4, "{name}");
            let plan = emb_stitch::build_plan(&d, &emb_stitch::PlanOptions::default(), &mut Default::default());
            // The pull compensation of a column goes a little farther.
            let free = band.expand(-0.7);
            let wrong = (plan.stitches.records.iter())
                .filter(|r| r.kind == StitchKind::Stitch && free.contains(r.pos))
                .count();
            // The line on the fabric (color 1) is cut too, and nothing sews there.
            assert_eq!(wrong, 0, "{name}");
            assert!(plan.stitches.stitch_count() > 300, "{name}");
        }
    }
}

/// The settings of the machine files (P33) on the letters of an appliqué font:
/// with no trims the stops stay, and the needles that the user types have an
/// entry for each stop.
#[test]
fn letters_of_fabric_with_no_trims_and_the_needle_sequence() {
    use emb_model::{FileSettings, MachineCatalog, MachineProfile, needles::plan_for};
    let f = applique_font();
    for frame_out in [false, true] {
        let (mut d, id) = design(&f, "AB", 40.0);
        let l = lettering(&mut d, id);
        let mut p = l.applique_params().unwrap().clone();
        p.frame_out = frame_out;
        l.applique = Some(Box::new(p));
        l.apply_params();
        for no_trims in [false, true] {
            let m = MachineProfile {
                default_format: "dst".into(),
                file: FileSettings {
                    no_trims,
                    ..Default::default()
                },
                ..MachineCatalog::builtin().get("tajima").unwrap().clone()
            };
            let opts = emb_stitch::PlanOptions::for_machine(&m);
            let s = emb_stitch::build_plan(&d, &opts, &mut Default::default()).stitches;
            let count = |s: &emb_model::StitchDesign, k| s.records.iter().filter(|r| r.kind == k).count();
            let what = format!("no trims {no_trims}, frame out {frame_out}");
            let trims = count(&s, StitchKind::Trim);
            // Before the frame goes out, there is always a trim (ADR 0304).
            match (no_trims, frame_out) {
                (true, false) => assert_eq!(trims, 0, "{what}"),
                _ => assert!(trims > 0, "{what}"),
            }
            assert_eq!(count(&s, StitchKind::Stop), 2, "{what}");
            let p = plan_for(&d, &s, &m, None).unwrap();
            assert_eq!(p.sequence_text(), "1, 1 (stop), 1 (stop), 2", "{what}");
            // The file has a code for each entry after the first one.
            let bytes = emb_formats::write_machine_with("dst", &s, "t", "20260101000000", Some(&m), Some(&p)).unwrap();
            let back = emb_formats::read_machine("dst", &bytes).unwrap();
            let codes = count(&back, StitchKind::ColorChange) + count(&back, StitchKind::Stop);
            assert_eq!(codes + 1, p.sequence().len(), "{what}");
            assert_eq!(
                count(&back, StitchKind::Stitch),
                count(&s, StitchKind::Stitch),
                "{what}"
            );
        }
    }
}
