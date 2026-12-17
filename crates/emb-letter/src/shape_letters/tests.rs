use emb_geom::{BBox, Point};
use emb_model::{LetterStitch, Lettering, ObjectKind};

use super::*;
use crate::bundled;

/// The outlines of the letters of `text` in a bundled font, as shapes in
/// mm (one shape for each letter), at capital height `cap_mm` from
/// `at`, as the font lays them out (no kerning).
fn outlines(family: &str, style: &str, text: &str, cap_mm: f64, at: Point) -> Vec<Vec<Vec<Point>>> {
    let f = bundled::font(family, style).unwrap();
    let s = cap_mm / f.cap_height;
    let mut x = 0.0;
    let mut out = Vec::new();
    for c in text.chars() {
        let Some(g) = f.glyph(c) else { continue };
        let rings: Vec<Vec<Point>> = f
            .contours(g)
            .into_iter()
            .map(|r| {
                r.into_iter()
                    .map(|p| Point::new(at.x + x + p.x * s, at.y + p.y * s))
                    .collect()
            })
            .collect();
        if !rings.is_empty() {
            out.push(rings);
        }
        x += f.advance(g) * s;
    }
    out
}

fn kinds(parts: &[ObjectKind]) -> (usize, usize) {
    let satins = parts.iter().filter(|p| matches!(p, ObjectKind::Satin { .. })).count();
    let runs = parts.iter().filter(|p| matches!(p, ObjectKind::Running { .. })).count();
    (satins, runs)
}

#[test]
fn dots_and_accents_are_parts_of_their_letters() {
    let shapes = outlines("Lato", "Bold", "Hiéj!", 20.0, Point::new(10.0, 50.0));
    let groups = find_letters(&shapes);
    assert_eq!(groups.len(), 1);
    let g = &groups[0];
    // H, i with its dot, e with its accent, j with its dot, ! with its dot.
    assert_eq!(
        g.letters.len(),
        5,
        "{:?}",
        g.letters.iter().map(|l| l.rings.len()).collect::<Vec<_>>()
    );
    assert_eq!(g.letters[1].rings.len(), 2, "the i and its dot");
    assert!(g.letters[2].rings.len() >= 3, "the e, its hole and its accent");
    // From left to right.
    let xs: Vec<f64> = g.letters.iter().map(|l| l.at.x).collect();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    // The capital height is the height of the tallest letter (the H), not
    // with the dot of the i.
    assert!((g.height_mm - 20.0).abs() < 0.5, "{}", g.height_mm);
    // The rings come back to their places in the design.
    let back = g.rings();
    let all: Vec<Point> = shapes.iter().flatten().flatten().copied().collect();
    let b1 = BBox::from_points(all.iter().copied()).unwrap();
    let b2 = BBox::from_points(back.iter().flatten().copied()).unwrap();
    assert!(b1.min.distance(b2.min) < 1e-9 && b1.max.distance(b2.max) < 1e-9);
}

fn circle(c: Point, r: f64) -> Vec<Point> {
    (0..64)
        .map(|i| {
            let a = i as f64 * std::f64::consts::TAU / 64.0;
            Point::new(c.x + r * emb_geom::math::cos(a), c.y + r * emb_geom::math::sin(a))
        })
        .collect()
}

/// A mark drawn into its letter (a cedilla that overlaps the C) is one area
/// with it, not a hole in it (the audit of 2026-12-07).
#[test]
fn a_mark_that_overlaps_its_letter_is_one_area_with_it() {
    let shapes = outlines("Lato", "Bold", "C", 20.0, Point::new(0.0, 30.0));
    let c = BBox::from_points(shapes[0].iter().flatten().copied()).unwrap();
    // A box under the middle of the C, 1 mm into it (the C is about 3 mm
    // thick there), drawn the other way round.
    let x = c.center().x;
    let cedilla = vec![
        Point::new(x - 1.0, c.max.y - 1.0),
        Point::new(x - 1.0, c.max.y + 4.0),
        Point::new(x + 1.0, c.max.y + 4.0),
        Point::new(x + 1.0, c.max.y - 1.0),
    ];
    let mut all = shapes.clone();
    all.push(vec![cedilla.clone()]);
    let groups = find_letters(&all);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].letters.len(), 1, "the cedilla is a mark of the C");
    let rings = &groups[0].letters[0].rings;
    let area = area_of(rings);
    let alone = area_of(&shapes[0]);
    // The C, and the 2 x 4 mm of the cedilla under it.
    assert!((area - (alone + 8.0)).abs() < 0.2, "{area} {alone}");
    // A mark that does not overlap keeps its rings.
    let groups = find_letters(&outlines("Lato", "Bold", "Hié", 20.0, Point::ZERO));
    let rings: usize = groups[0].letters.iter().map(|l| l.rings.len()).sum();
    let given: usize = outlines("Lato", "Bold", "Hié", 20.0, Point::ZERO)
        .iter()
        .map(Vec::len)
        .sum();
    assert_eq!(rings, given);
}

#[test]
fn a_shape_in_a_hole_is_part_of_its_letter() {
    // A zero with a dot in it: one letter.
    let c = Point::new(20.0, 20.0);
    let zero = vec![vec![circle(c, 10.0), circle(c, 7.0)], vec![circle(c, 2.0)]];
    let groups = find_letters(&zero);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].letters.len(), 1);
    assert_eq!(groups[0].letters[0].rings.len(), 3);
    // Text in a badge ring: each letter is a small part of the hole, so
    // the letters stay letters.
    let c = Point::new(50.0, 50.0);
    let mut badge = vec![vec![circle(c, 40.0), circle(c, 37.0)]];
    badge.extend(outlines("Lato", "Bold", "ABC", 8.0, Point::new(38.0, 54.0)));
    let letters: usize = find_letters(&badge).iter().map(|g| g.letters.len()).sum();
    assert_eq!(letters, 4);
}

#[test]
fn text_of_another_size_is_another_group() {
    let mut shapes = outlines("Lato", "Bold", "BIG", 30.0, Point::new(0.0, 40.0));
    shapes.extend(outlines("Lato", "Bold", "small.", 9.0, Point::new(0.0, 60.0)));
    let groups = find_letters(&shapes);
    assert_eq!(groups.len(), 2);
    // Round letters go a little over the capital height.
    assert!((groups[0].height_mm - 30.0).abs() < 1.0, "{}", groups[0].height_mm);
    assert_eq!(groups[0].letters.len(), 3);
    // The lower case letters with the full stop: the "l" is the tallest.
    assert_eq!(groups[1].letters.len(), 6);
    assert!(
        groups[1].height_mm > 8.0 && groups[1].height_mm < 11.0,
        "{}",
        groups[1].height_mm
    );
    // Two lines of the same size: the first line first.
    let mut shapes = outlines("Lato", "Bold", "AB", 20.0, Point::new(0.0, 80.0));
    shapes.extend(outlines("Lato", "Bold", "CD", 20.0, Point::new(0.0, 40.0)));
    let groups = find_letters(&shapes);
    assert_eq!(groups.len(), 1);
    let ys: Vec<f64> = groups[0].letters.iter().map(|l| l.at.y).collect();
    assert!(ys[0] < ys[2], "{ys:?}");
}

/// The baseline of a line is the line that its letters sit on, also when
/// most letters have descenders (the audit of 2026-12-07: in "egg" it was
/// the line of the descenders, and the capital height was too large), and
/// a comma under the line is a letter of the line (it was a line of its
/// own).
#[test]
fn the_baseline_is_where_the_letters_sit() {
    let base = 50.0;
    for (text, cap) in [
        ("egg", (13.0, 16.5)),
        ("Eggs", (19.5, 21.0)),
        ("gypsy", (13.0, 16.5)),
        ("Shapes", (19.5, 21.0)),
    ] {
        let groups = find_letters(&outlines("Lato", "Bold", text, 20.0, Point::new(0.0, base)));
        assert_eq!(groups.len(), 1, "{text}");
        let g = &groups[0];
        for y in lines_of(g) {
            assert!((y - base).abs() < 0.5, "{text}: a baseline at {y}, not {base}");
        }
        // With no capital, the capital height is the height of the letters
        // over the baseline (the x-height of Lato is about 0.72 of its
        // capital height).
        assert!(g.height_mm > cap.0 && g.height_mm < cap.1, "{text}: {}", g.height_mm);
    }
    // Words on an arc keep the middle bottom as the baseline: no letter
    // gets a baseline far from its bottom.
    let mut arc = Vec::new();
    for (i, c) in "ARCHES".chars().enumerate() {
        let dy = [6.0, 3.0, 1.0, 1.0, 3.0, 6.0][i];
        arc.extend(outlines(
            "Lato",
            "Bold",
            &c.to_string(),
            10.0,
            Point::new(9.0 * i as f64, base + dy),
        ));
    }
    let groups = find_letters(&arc);
    let g = &groups[0];
    assert_eq!(g.letters.len(), 6);
    let lines = lines_of(g);
    assert!(
        lines.iter().all(|&y| (y - lines[0]).abs() < 1e-9),
        "one line: {lines:?}"
    );
    assert!((lines[0] - (base + 3.0)).abs() < 0.6, "{lines:?}");
    // A comma under the line is a letter of the line: a comma with a long
    // tail (as in a serif font), whose head is less than half of it.
    let mut words = outlines("Lato", "Bold", "word", 20.0, Point::new(0.0, base));
    let end = BBox::from_points(words.iter().flatten().flatten().copied())
        .unwrap()
        .max
        .x;
    let x = end + 1.0;
    let comma: Vec<Point> = [
        (0.0, -1.6),
        (1.6, -1.6),
        (1.6, 0.6),
        (0.3, 4.5),
        (-0.1, 4.2),
        (0.5, 0.4),
        (0.0, 0.4),
    ]
    .iter()
    .map(|&(dx, dy)| Point::new(x + dx, base + dy))
    .collect();
    words.push(vec![comma]);
    words.extend(outlines("Lato", "Bold", "word", 20.0, Point::new(x + 6.0, base)));
    let groups = find_letters(&words);
    assert_eq!(groups.len(), 1);
    let g = &groups[0];
    assert_eq!(g.letters.len(), 9);
    for y in lines_of(g) {
        assert!((y - base).abs() < 0.5, "a baseline at {y}, not {base}");
    }
}

fn lines_of(g: &FoundGroup) -> Vec<f64> {
    g.letters.iter().map(|l| g.origin.y + l.at.y + l.baseline).collect()
}

/// The letters of a word from shapes are the letters of the font: the same
/// columns and travel runs in most letters (the exit test of Milestone 1).
#[test]
fn letters_from_shapes_are_the_letters_of_the_font() {
    let text = "Rabe";
    let f = bundled::font("Lato", "Bold").unwrap();
    let mut l = Lettering::new(text, f.font_ref(), 20.0, Point::ZERO);
    l.kerning = false;
    l.stitch = LetterStitch::Satin;
    let of_font = crate::layout(&l, &f);
    let shapes = outlines("Lato", "Bold", text, 20.0, Point::ZERO);
    let made = letters_from_shapes(&shapes);
    assert_eq!(made.len(), 1);
    let letters = &made[0].1.letters;
    assert_eq!(letters.len(), of_font.len());
    let mut same = 0;
    for (a, b) in of_font.iter().zip(letters) {
        let (fa, fb) = (kinds(&a.parts), kinds(&b.columns));
        if fa == fb {
            same += 1;
        } else {
            eprintln!("{}: font {fa:?}, shapes {fb:?}", a.text);
        }
        assert!(b.routed);
    }
    assert!(same + 1 >= of_font.len(), "{same} of {}", of_font.len());
}

/// The stitches and the trims of a lettering object, and the satin
/// columns and the travel runs of each letter.
fn sew(l: &Lettering) -> (usize, usize, Vec<(usize, usize)>) {
    let mut d = emb_model::Design::new("t");
    let id = d.add_object(emb_model::ThreadId(0), ObjectKind::Lettering(Box::new(l.clone())));
    let st = emb_stitch::stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap();
    let stitches = st.runs.iter().map(|r| r.points.len()).sum();
    let trims = st
        .runs
        .iter()
        .skip(1)
        .filter(|r| r.link != emb_stitch::RunLink::Travel)
        .count();
    let letters = l.letters.iter().map(|x| kinds(&x.parts)).collect();
    (stitches, trims, letters)
}

/// The middle of the box of all the parts of the letters of `l`, and the
/// parts of each letter.
fn parts_in_design(l: &Lettering) -> (Point, Vec<Vec<ObjectKind>>) {
    let points = l
        .letters
        .iter()
        .flat_map(|x| x.parts.iter())
        .flat_map(|p| p.paths().flat_map(|q| q.points().collect::<Vec<_>>()));
    let middle = BBox::from_points(points).map_or(Point::ZERO, |b| b.center());
    (middle, l.letters.iter().map(|x| x.parts.clone()).collect())
}

/// The exit test of P23 Milestone 1: the outlines of the letters of a font,
/// as shapes (moved and at another size), sew as the lettering of that font.
///
/// - At the capital height of the font, the steps are those of the font: the
///   same satin columns in each letter (one letter can differ: the outline
///   of a font is in whole units), the same trims (one more or less) and the
///   stitch count within 3 %.
/// - Shapes have no capital height: `find_letters` measures it from the
///   heights of the letters over their baseline. It is within 15 % of the
///   capital height of the font (the ascenders of a script font are taller
///   than its capitals), and at that height the letters sew almost the same:
///   two letters can differ, the trims one more or less, the stitch count
///   within 3 %.
/// - A letter whose font letter leaves a hole that shows gets a column more
///   as a shape (ADR 0240). It does not count in the letters that differ.
///   Since ADR 0245 the letters of fonts get columns for such holes too (the
///   "a" and the "r" of Anton had them), so this is now rare.
#[test]
fn shapes_sew_as_the_lettering_of_their_font() {
    let (cap, at) = (33.0, Point::new(37.0, -12.0));
    for (family, style) in [("Lato", "Bold"), ("Anton", "Regular"), ("Pacifico", "Regular")] {
        // No ligatures in these fonts ("ti" is one glyph in Lato).
        let text = "Hamburgefonsik";
        let f = bundled::font(family, style).unwrap();
        let mut font = Lettering::new(text, f.font_ref(), cap, Point::ZERO);
        font.kerning = false;
        crate::relayout(&mut font, &f);
        let (s1, t1, l1) = sew(&font);
        let shapes = outlines(family, style, text, cap, at);
        let mut groups = find_letters(&shapes);
        assert_eq!(groups.len(), 1, "{family}");
        let estimate = groups[0].height_mm;
        assert!((estimate / cap - 1.0).abs() < 0.15, "{family}: {estimate}");
        for (height, differ_max) in [(cap, 1), (estimate, 2)] {
            groups[0].height_mm = height;
            let made = make_letters(&groups, &AtomicBool::new(false), &AtomicUsize::new(0)).unwrap();
            let mut ours = Lettering::of_shapes(made.into_iter().next().unwrap(), groups[0].origin);
            // Any source: the letters come from the shapes.
            crate::relayout(&mut ours, &f);
            let (s2, t2, l2) = sew(&ours);
            eprintln!("{family} at {height:.2}: stitches {s1} {s2}, trims {t1} {t2}");
            assert_eq!(l1.len(), l2.len(), "{family}");
            let differ: Vec<_> = l1
                .iter()
                .zip(&l2)
                .enumerate()
                .filter(|(_, (a, b))| a.0 != b.0)
                .collect();
            // A letter whose font letter leaves a hole that shows gets a
            // column more as a shape (ADR 0240).
            let (from, font_parts) = parts_in_design(&font);
            let shift = parts_in_design(&ours).0 - from;
            let (mut holes, mut other) = (0, 0);
            for (i, _) in &differ {
                let parts: Vec<ObjectKind> = font_parts[*i]
                    .iter()
                    .map(|p| {
                        let mut p = p.clone();
                        p.transform(&emb_geom::Transform::translate(shift.x, shift.y));
                        p
                    })
                    .collect();
                if l2[*i].0 > l1[*i].0 && !holes_of(&shapes[*i], &parts).is_empty() {
                    holes += 1;
                } else {
                    other += 1;
                }
            }
            assert!(
                other <= differ_max,
                "{family} at {height}: {differ:?} ({holes} for holes)"
            );
            assert!(t1.abs_diff(t2) <= 1, "{family} at {height}: trims {t1} {t2}");
            let change = (s2 as f64 - s1 as f64).abs() / s1 as f64;
            assert!(change < 0.03, "{family} at {height}: stitches {s1} {s2}");
            // The letters are where the shapes are.
            let b1 = BBox::from_points(shapes.iter().flatten().flatten().copied()).unwrap();
            let points = ours
                .letters
                .iter()
                .flat_map(|l| l.parts.iter())
                .flat_map(|p| p.paths().flat_map(|q| q.points().collect::<Vec<_>>()));
            let b2 = BBox::from_points(points).unwrap();
            assert!(b1.center().distance(b2.center()) < 0.5, "{family}: {b1:?} {b2:?}");
        }
    }
}

/// The lettering of `text` in Lato Bold at capital height `cap` with no
/// kerning, and the lettering from its outlines as shapes at the capital
/// height of the font: the same letters at the same places.
fn font_and_shapes(text: &str, cap: f64) -> (crate::Font, Lettering, Lettering) {
    let f = bundled::font("Lato", "Bold").unwrap();
    let mut font = Lettering::new(text, f.font_ref(), cap, Point::ZERO);
    font.kerning = false;
    crate::relayout(&mut font, &f);
    let shapes = outlines("Lato", "Bold", text, cap, Point::ZERO);
    let mut groups = find_letters(&shapes);
    assert_eq!(groups.len(), 1);
    groups[0].height_mm = cap;
    let made = make_letters(&groups, &AtomicBool::new(false), &AtomicUsize::new(0)).unwrap();
    let mut ours = Lettering::of_shapes(made.into_iter().next().unwrap(), groups[0].origin);
    crate::relayout(&mut ours, &f);
    (f, font, ours)
}

/// The box of the parts of the letters of lettering.
fn letters_box(l: &Lettering) -> BBox {
    let points = l
        .letters
        .iter()
        .flat_map(|x| x.parts.iter())
        .flat_map(|p| p.paths().flat_map(|q| q.points().collect::<Vec<_>>()));
    BBox::from_points(points).unwrap()
}

/// The exit test of P23 Milestone 2 (the settings): a change of the
/// settings of lettering from shapes makes its letters again from the kept
/// shapes, as the same change makes the letters of the font again.
#[test]
fn shapes_lettering_takes_the_settings_of_lettering() {
    let (f, font, ours) = font_and_shapes("Hamburgefonsik", 20.0);
    type Change = Box<dyn Fn(&mut Lettering)>;
    let changes: Vec<(&str, Change)> = vec![
        ("height", Box::new(|l| l.height_mm = 31.0)),
        ("satin", Box::new(|l| l.stitch = LetterStitch::Satin)),
        ("fill", Box::new(|l| l.stitch = LetterStitch::Fill)),
        ("bold", Box::new(|l| l.bold = true)),
        ("italic", Box::new(|l| l.italic = true)),
        (
            "envelope",
            Box::new(|l| {
                l.envelope = emb_model::Envelope {
                    shape: emb_model::EnvelopeShape::ArchOver,
                    amount: 0.4,
                }
            }),
        ),
        (
            "letter",
            Box::new(|l| {
                let e = l.edit_mut(3);
                e.offset = Point::new(1.0, -2.0);
                e.scale = 1.2;
                e.rotate_deg = 10.0;
            }),
        ),
    ];
    for (name, change) in changes {
        let (mut a, mut b) = (font.clone(), ours.clone());
        change(&mut a);
        change(&mut b);
        crate::relayout(&mut a, &f);
        crate::relayout(&mut b, &f);
        let (s1, t1, _) = sew(&a);
        let (s2, t2, _) = sew(&b);
        let (b1, b2) = (letters_box(&a), letters_box(&b));
        eprintln!(
            "{name}: stitches {s1} {s2}, trims {t1} {t2}, size {:.2}x{:.2} {:.2}x{:.2}",
            b1.width(),
            b1.height(),
            b2.width(),
            b2.height()
        );
        assert!((b1.height() - b2.height()).abs() < 0.5, "{name}: {b1:?} {b2:?}");
        if name == "bold" {
            // The letters of the shapes stay at their places in the logo
            // and get wider strokes; the letters of a font also get wider
            // advances.
            let w = letters_box(&ours).width();
            assert!(b2.width() > w && b2.width() < w + 3.0, "{name}: {w} {b2:?}");
        } else {
            assert!((b1.width() - b2.width()).abs() < 0.5, "{name}: {b1:?} {b2:?}");
        }
        assert!(t1.abs_diff(t2) <= 1, "{name}: trims {t1} {t2}");
        let change = (s2 as f64 - s1 as f64).abs() / s1 as f64;
        assert!(change < 0.03, "{name}: stitches {s1} {s2}");
    }
}

/// Made italic slants each letter from shapes about its baseline, as for
/// the letters of a font: a letter with a descender stays at its place.
#[test]
fn italic_letters_from_shapes_slant_about_the_baseline() {
    let (f, mut font, mut ours) = font_and_shapes("Hagen", 20.0);
    font.italic = true;
    ours.italic = true;
    crate::relayout(&mut font, &f);
    crate::relayout(&mut ours, &f);
    let boxes = |l: &Lettering| -> Vec<BBox> {
        l.letters
            .iter()
            .map(|x| {
                let points = x
                    .parts
                    .iter()
                    .flat_map(|p| p.paths().flat_map(|q| q.points().collect::<Vec<_>>()));
                BBox::from_points(points).unwrap()
            })
            .collect()
    };
    let (a, b) = (boxes(&font), boxes(&ours));
    assert_eq!(a.len(), b.len());
    for (i, (x, y)) in a.iter().zip(&b).enumerate() {
        assert!(
            (x.min.x - y.min.x).abs() < 0.3 && (x.max.x - y.max.x).abs() < 0.3,
            "letter {i}: {x:?} {y:?}"
        );
    }
}

/// The exit test of P23 Milestone 2 (the file): a design with lettering
/// from shapes saves and opens with the same letters and stitches, and its
/// letters made again from the kept shapes are the same.
#[test]
fn shapes_lettering_saves_and_opens_the_same() {
    let (f, _, ours) = font_and_shapes("Rabe", 15.0);
    let mut d = emb_model::Design::new("t");
    let thread = d.thread_for_color(emb_model::Rgb(20, 20, 20));
    let id = d.add_object(thread, ObjectKind::Lettering(Box::new(ours.clone())));
    let back = emb_model::project::from_str(&emb_model::project::to_string(&d)).unwrap();
    assert_eq!(back.object(id).unwrap().kind, d.object(id).unwrap().kind);
    let ObjectKind::Lettering(l) = &back.object(id).unwrap().kind else {
        panic!()
    };
    assert!(l.from_shapes());
    let mut again = (**l).clone();
    crate::relayout(&mut again, &f);
    assert_eq!(again.letters, ours.letters);
    // Made again with no font at all.
    let mut again = (**l).clone();
    assert!(crate::relayout_shapes(&mut again));
    assert_eq!(again.letters, ours.letters);
    assert_eq!(sew(l).0, sew(&ours).0);
}

/// ADR 0207: small letters near each other join with no trim. Lato Bold
/// "nnnn" at a capital height of 8 mm, each letter 0.9 mm nearer to the
/// one before (gaps of about 0.4 mm): each letter ends at its right stem,
/// and the next starts there. At 4 mm the stems are narrower than a satin
/// and sew as runs along their middle lines, which are 1 mm or more apart:
/// no join, so no letter changes its route for one.
#[test]
fn near_letters_join_with_no_trim() {
    let make = |cap: f64, nearer: f64| {
        let shapes: Vec<Vec<Vec<Point>>> = outlines("Lato", "Bold", "nnnn", cap, Point::ZERO)
            .into_iter()
            .enumerate()
            .map(|(k, rings)| {
                let dx = -nearer * k as f64;
                rings
                    .into_iter()
                    .map(|r| r.into_iter().map(|p| p + Point::new(dx, 0.0)).collect())
                    .collect()
            })
            .collect();
        let groups = find_letters(&shapes);
        assert_eq!(groups.len(), 1);
        let made = make_letters(&groups, &AtomicBool::new(false), &AtomicUsize::new(0)).unwrap();
        assert_eq!(made[0].letters.len(), 4);
        (groups, made)
    };
    let (groups, made) = make(8.0, 0.9);
    let letters = &made[0].letters;
    for k in 0..3 {
        assert!(
            joined(&letters[k], &letters[k + 1]),
            "{k}: {:?}",
            letter_jump(&letters[k], &letters[k + 1])
        );
    }
    let mut l = Lettering::of_shapes(made[0].clone(), groups[0].origin);
    crate::relayout_shapes(&mut l);
    let (_, trims, _) = sew(&l);
    assert_eq!(trims, 0);
    let (groups, made) = make(4.0, 0.0);
    assert!(
        line_joins(&groups[0], &sewing(&groups[0]))
            .iter()
            .any(|j| j.target.is_some())
    );
    let letters = &made[0].letters;
    for k in 0..3 {
        assert!(
            !joined(&letters[k], &letters[k + 1]),
            "{k}: {:?}",
            letter_jump(&letters[k], &letters[k + 1])
        );
    }
}

/// Make Letters Again (ADR 0215): the kept letters as found letters give
/// the letters of the engine again. With the same engine they are the same
/// letters (two lines: the last letter of a line has no next letter); a
/// letter with no columns (as an older version could make it) gets its
/// columns and its joins again, so the word sews with no trim.
/// ADR 0221: a line under a line that ends at the right sews from right to
/// left. The letters are laid out in that order, the route of each letter
/// goes from right to left, the near letters join as on a line from left to
/// right, and the needle goes a short way from one line to the next. A line
/// whose left end is nearer the end of the line before sews from left to
/// right.
#[test]
fn a_line_under_a_line_sews_from_right_to_left() {
    let line = |y: f64, dx: f64| -> Vec<Vec<Vec<Point>>> {
        outlines("Lato", "Bold", "nnnn", 8.0, Point::new(dx, y))
            .into_iter()
            .enumerate()
            .map(|(k, rings)| {
                let shift = Point::new(-0.9 * k as f64, 0.0);
                rings
                    .into_iter()
                    .map(|r| r.into_iter().map(|p| p + shift).collect())
                    .collect()
            })
            .collect()
    };
    let make = |second: f64| {
        let shapes: Vec<Vec<Vec<Point>>> = line(0.0, 0.0).into_iter().chain(line(20.0, second)).collect();
        let groups = find_letters(&shapes);
        assert_eq!(groups.len(), 1);
        let made = make_letters(&groups, &AtomicBool::new(false), &AtomicUsize::new(0)).unwrap();
        assert_eq!(made[0].letters.len(), 8);
        (groups, made)
    };
    let (groups, made) = make(0.0);
    assert_eq!(made[0].sew_order, vec![0, 1, 2, 3, 7, 6, 5, 4]);
    let letters = &made[0].letters;
    for (a, b) in [(0, 1), (1, 2), (2, 3), (7, 6), (6, 5), (5, 4)] {
        assert!(
            joined(&letters[a], &letters[b]),
            "{a} {b}: {:?}",
            letter_jump(&letters[a], &letters[b])
        );
    }
    // Where the route of each letter starts and ends.
    let x = |k: &ObjectKind, last: bool| part_edge(k, last).map(|[a, b]| a.midpoint(b).x).unwrap();
    for (i, l) in letters.iter().enumerate() {
        let (start, end) = (x(l.columns.first().unwrap(), false), x(l.columns.last().unwrap(), true));
        assert_eq!(start > end, i >= 4, "{i}: from {start:.2} to {end:.2}");
    }
    let mut l = Lettering::of_shapes(made[0].clone(), groups[0].origin);
    crate::relayout_shapes(&mut l);
    let order: Vec<usize> = l.letters.iter().map(|x| x.index).collect();
    assert_eq!(order, made[0].sew_order);
    let mut d = emb_model::Design::new("t");
    let id = d.add_object(emb_model::ThreadId(0), ObjectKind::Lettering(Box::new(l)));
    let st = emb_stitch::stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap();
    let moves: Vec<f64> = st
        .runs
        .windows(2)
        .filter(|w| w[1].link != emb_stitch::RunLink::Travel)
        .filter_map(|w| Some(w[0].points.last()?.distance(*w[1].points.first()?)))
        .collect();
    // One trim, from the end of the first line to the right end of the
    // second (20 mm under it; its left end is about 30 mm away).
    assert_eq!(moves.len(), 1, "{moves:?}");
    assert!(moves[0] < 22.0, "{moves:?}");
    // The second line 40 mm to the right: its left end is nearer.
    let (_, made) = make(40.0);
    assert!(made[0].sew_order.is_empty(), "{:?}", made[0].sew_order);
}

#[test]
fn the_kept_letters_are_made_again() {
    let (stop, done) = (AtomicBool::new(false), AtomicUsize::new(0));
    let mut shapes = outlines("Lato", "Bold", "Hab", 15.0, Point::ZERO);
    shapes.extend(outlines("Lato", "Bold", "ny", 15.0, Point::new(0.0, 30.0)));
    let groups = find_letters(&shapes);
    assert_eq!(groups.len(), 1);
    let made = make_letters(&groups, &stop, &done).unwrap();
    let found = found_again(&made[0]);
    assert_eq!(found.height_mm, groups[0].height_mm);
    assert_eq!(found.letters.len(), 5);
    for (a, b) in found.letters.iter().zip(&groups[0].letters) {
        assert_eq!((a.at, &a.rings, a.baseline), (b.at, &b.rings, b.baseline));
        assert!((a.advance - b.advance).abs() < 1e-9, "{} {}", a.advance, b.advance);
    }
    assert_eq!(make_letters(&[found], &stop, &done).unwrap(), made);

    // "nnnn" with gaps of about 0.4 mm: the letters join (ADR 0207).
    let shapes: Vec<Vec<Vec<Point>>> = outlines("Lato", "Bold", "nnnn", 8.0, Point::ZERO)
        .into_iter()
        .enumerate()
        .map(|(k, rings)| {
            let dx = -0.9 * k as f64;
            rings
                .into_iter()
                .map(|r| r.into_iter().map(|p| p + Point::new(dx, 0.0)).collect())
                .collect()
        })
        .collect();
    let groups = find_letters(&shapes);
    let made = make_letters(&groups, &stop, &done).unwrap();
    let mut older = made[0].clone();
    let second = &mut older.letters[1];
    second.columns.clear();
    second.routed = false;
    second.columns_cover = false;
    let mut l = Lettering::of_shapes(older.clone(), groups[0].origin);
    crate::relayout_shapes(&mut l);
    assert!(sew(&l).1 > 0);
    let again = make_letters(&[found_again(&older)], &stop, &done).unwrap();
    assert_eq!(again[0], made[0]);
    let mut l = Lettering::of_shapes(again[0].clone(), groups[0].origin);
    crate::relayout_shapes(&mut l);
    assert_eq!(sew(&l).1, 0);
}

/// The audit of 2026-12-14: the letters of a line are on one line also
/// where the middle of a letter is a rounding to the left of the middle of
/// the letter before (the two dots of a colon). The test of the middles
/// split "10:30" under a line in two lines, one from right to left and one
/// from left to right.
#[test]
fn the_dots_of_a_colon_are_on_one_line() {
    let letter = |x: f64, y: f64, w: f64, h: f64, baseline: f64| FoundLetter {
        at: Point::new(x, y),
        rings: vec![vec![
            Point::new(0.0, -h),
            Point::new(w, -h),
            Point::new(w, 0.0),
            Point::new(0.0, 0.0),
        ]],
        baseline,
        advance: w + 1.0,
    };
    let group = FoundGroup {
        origin: Point::ZERO,
        height_mm: 10.0,
        letters: vec![
            letter(0.0, 0.0, 5.0, 10.0, 0.0),
            letter(6.0, 0.0, 5.0, 10.0, 0.0),
            letter(12.0, 0.0, 5.0, 10.0, 0.0),
            letter(0.0, 20.0, 5.0, 10.0, 0.0),
            // The dots of the colon: the lower one a rounding to the left.
            letter(6.0, 16.0, 1.5, 1.5, 4.0),
            letter(6.0 - 1e-12, 20.0, 1.5, 1.5, 0.0),
            letter(9.0, 20.0, 5.0, 10.0, 0.0),
        ],
        japanese: false,
    };
    let sewn = sewing(&group);
    assert_eq!(sewn.line, vec![0, 0, 0, 1, 1, 1, 1]);
    assert_eq!(sewn.order, vec![0, 1, 2, 6, 5, 4, 3]);
}

/// The audit of 2026-12-14: the letters of a script font join to the right,
/// so two lines of "minimum" in Pacifico got three more trims when the
/// second line sewed from right to left. A line sews from right to left
/// only if that gives no more trims.
#[test]
fn a_line_from_right_to_left_has_no_more_trims() {
    let shapes: Vec<Vec<Vec<Point>>> = outlines("Pacifico", "Regular", "minimum", 10.0, Point::ZERO)
        .into_iter()
        .chain(outlines("Pacifico", "Regular", "minimum", 10.0, Point::new(0.0, 25.0)))
        .collect();
    let groups = find_letters(&shapes);
    assert_eq!(groups.len(), 1);
    let done = AtomicUsize::new(0);
    let made = make_letters(&groups, &AtomicBool::new(false), &done).unwrap();
    assert_eq!(
        done.load(std::sync::atomic::Ordering::Relaxed),
        letters_to_make(&groups)
    );
    let plain = Sewing::reading(&groups[0]);
    let other = make_sewn(&groups, std::slice::from_ref(&plain), &AtomicBool::new(false), &done).unwrap();
    let plain = shape_letters_of(&groups[0], other.into_iter().next().unwrap(), plain);
    let trims_of = |s: &ShapeLetters| {
        let mut l = Lettering::of_shapes(s.clone(), groups[0].origin);
        crate::relayout_shapes(&mut l);
        sew(&l).1
    };
    let (chosen, reading) = (trims_of(&made[0]), trims_of(&plain));
    assert!(chosen <= reading, "{chosen} trims against {reading} in reading order");
}

/// The open parts of `letter` that a circle of [`GAP_RADIUS_MM`] fits in
/// (holes that show): the parts of its outline that its columns do not
/// cover, their areas in mm².
fn holes_that_show(letter: &ShapeLetter) -> Vec<f64> {
    holes_of(&letter.outline, &letter.columns)
}

/// The parts of the outline `rings` that the satin columns of `parts` do not
/// cover and that a circle of [`GAP_RADIUS_MM`] fits in, their areas in mm².
fn holes_of(rings: &[Vec<Point>], parts: &[ObjectKind]) -> Vec<f64> {
    use emb_geom::region::{self, Join, Region};
    let glyph: Vec<Region> = crate::glyph::regions(rings)
        .into_iter()
        .map(|(o, h)| Region::new(o, h))
        .collect();
    let satins: Vec<&emb_model::SatinGeometry> = parts
        .iter()
        .filter_map(|c| match c {
            ObjectKind::Satin { geometry, .. } => Some(geometry),
            _ => None,
        })
        .collect();
    // The quads between the pairs across each column, all the same way
    // round (a column can cross itself), as the letter fault bench.
    let mut quads: Vec<Vec<Point>> = Vec::new();
    for g in &satins {
        let pairs = emb_stitch::satin::Column::new(g)
            .map(|c| c.pairs(0.05))
            .unwrap_or_default();
        quads.extend(pairs.windows(2).map(|w| vec![w[0].0, w[1].0, w[1].1, w[0].1]));
    }
    for q in &mut quads {
        if region::ring_signed_area(q) < 0.0 {
            q.reverse();
        }
    }
    region::difference(&glyph, &region::fill_nonzero(&quads))
        .iter()
        .filter(|p| !region::offset(std::slice::from_ref(*p), -GAP_RADIUS_MM, Join::Miter).is_empty())
        .map(Region::area)
        .collect()
}

/// A hole between the columns of a shape gets a column (ADR 0240), though
/// the columns cover enough of the letter for Auto and the hole is a small
/// part of it. The foot of the "a" of Anton as a shape (with an "H", so
/// that the capital height is that of the font) had no stitches: the column
/// of the stem ends in a slanted cut, and the 16.9 mm² under it stayed open
/// (the font letter has the same hole). A tester's logo, a word in a script
/// whose letters touch, had such a hole of 14 mm²: the second pass of the
/// stroke finder ran only on a letter that the columns covered less than
/// 85 % of, and a part less than 3 % of the letter was a notch.
#[test]
fn a_hole_between_the_columns_of_a_shape_gets_a_column() {
    let made = letters_from_shapes(&outlines("Anton", "Regular", "Ha", 25.0, Point::new(0.0, 0.0)));
    let letters: Vec<&ShapeLetter> = made.iter().flat_map(|(_, s)| &s.letters).collect();
    assert_eq!(letters.len(), 2);
    assert!(letters[1].columns_cover, "the a sews as columns");
    for l in letters {
        let holes = holes_that_show(l);
        assert!(holes.is_empty(), "holes {holes:?} mm²");
    }
}
