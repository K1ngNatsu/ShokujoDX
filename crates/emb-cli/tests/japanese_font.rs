//! A Japanese embroidery font (P20 Milestone 6, ADR 0146): the converter
//! with the Japanese characters of the test font of the lettering bench
//! (`tests/data/noto-sans-jp-bold-subset.ttf`, the reference set).

use emb_letter::{EmbFont, LetterSource};
use emb_model::LetterStitch;

#[test]
fn a_japanese_embroidery_font() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/noto-sans-jp-bold-subset.ttf");
    let font = emb_letter::Font::from_bytes(std::fs::read(path).expect("the test font"), 0).expect("a font");
    let chars = emb_letter::japanese::reference();
    let mut f = emb_letter::embfont::convert_with(&font, "Test JP", "", LetterStitch::Auto, &chars, false);
    assert!(f.has_cjk());
    // A letter for each character, and the space.
    assert_eq!(f.letters.len(), chars.len() + 1);
    // No fill letters: in Auto, wide columns are tatami columns, and the
    // font goes to 300 mm.
    assert_eq!(f.add_fill_letters(&font), 0);
    assert!(
        f.fill_letters.is_none() && f.max_height_mm >= 300.0,
        "{}",
        f.max_height_mm
    );
    // The score measures the Japanese characters (their two layers and
    // narrow columns).
    assert!(emb_letter::quality::measured_in(&f).contains(&'繍'));
    f.measure_quality(&font);
    let q = f.quality.expect("a score");
    assert!(
        q.score >= emb_letter::quality::LIMIT,
        "score {} {q:?} range {}-{}",
        q.score,
        f.min_height_mm,
        f.max_height_mm
    );
    assert!(q.overlap < 0.03, "two layers {}", q.overlap);
    // The height of Japanese text is the height of its characters.
    let h = LetterSource::character_height(&f).expect("the kanji");
    assert!(h > f.cap_height_mm, "{h} {}", f.cap_height_mm);
    // The font lists read the header of a large font only.
    let file = std::env::temp_dir().join(format!("emb-japanese-font-{}.embfont", std::process::id()));
    f.save(&file).expect("saved");
    let header = EmbFont::load_header(&file).expect("a header");
    let _ = std::fs::remove_file(&file);
    assert_eq!(header.family, "Test JP");
    assert_eq!(header.quality.map(|q| q.score), Some(q.score));
}

/// Japanese text as shapes (ADR 0217, 0218): kana and kanji of the test
/// font, as the outlines of a logo with no font, at 25 mm. Made as Latin
/// letters, the route of the tuned ends puts needle points out of the
/// outline at the ends of strokes; made as Japanese text (no tuning of the
/// ends, the split with bridges where it has fewer faults), none.
#[test]
fn japanese_text_as_shapes_keeps_the_ends_in_the_shapes() {
    use emb_cli::letter_faults::{self, CAP_MM};
    use emb_geom::{BBox, Point, Transform};
    use emb_model::ObjectKind;
    use std::sync::atomic::{AtomicBool, AtomicUsize};

    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/noto-sans-jp-bold-subset.ttf");
    let src = emb_letter::Font::from_bytes(std::fs::read(path).expect("the test font"), 0).expect("a font");
    // Characters whose ends went out in the measure of ADR 0217.
    let chars: Vec<char> = "うさとみめりアケスヤ生出".chars().collect();
    let s = CAP_MM / src.cap_height;
    let mut x = 0.0;
    let mut placed: Vec<(char, f64, Vec<Vec<Point>>, BBox)> = Vec::new();
    for &c in &chars {
        let g = src.glyph(c).expect("the character");
        let rings: Vec<Vec<Point>> = src
            .contours(g)
            .into_iter()
            .map(|r| r.into_iter().map(|p| Point::new(x + p.x * s, p.y * s)).collect())
            .collect();
        let b = BBox::from_points(rings.iter().flatten().copied()).unwrap();
        placed.push((c, x, rings, b));
        x += src.advance(g) * s;
    }
    let shapes: Vec<Vec<Vec<Point>>> = placed.iter().map(|(_, _, r, _)| r.clone()).collect();
    // The needle points out at the ends of the columns of all the letters.
    let ends_out = |japanese: bool| -> usize {
        let mut groups = emb_letter::shape_letters::find_letters(&shapes);
        for g in &mut groups {
            g.japanese = japanese;
        }
        let made =
            emb_letter::shape_letters::make_letters(&groups, &AtomicBool::new(false), &AtomicUsize::new(0)).unwrap();
        let mut parts: Vec<Vec<ObjectKind>> = vec![Vec::new(); placed.len()];
        for (g, letters) in groups.iter().zip(&made) {
            assert_eq!(letters.japanese, japanese);
            for (found, letter) in g.letters.iter().zip(&letters.letters) {
                let at = g.origin + found.at;
                let b = BBox::from_points(found.rings.iter().flatten().map(|&p| p + at)).unwrap();
                let k = placed
                    .iter()
                    .position(|(.., pb)| pb.expand(0.01).contains(b.center()))
                    .expect("the character of the letter");
                let to = Transform::translate(at.x - placed[k].1, at.y);
                for p in &letter.columns {
                    let mut p = p.clone();
                    p.transform(&to);
                    parts[k].push(p);
                }
            }
        }
        placed
            .iter()
            .zip(&parts)
            .map(|((c, ..), p)| {
                let m = letter_faults::measure(&c.to_string(), p, &letter_faults::outline(&src, *c));
                m.faults.spike_end
            })
            .sum()
    };
    let (latin, japanese) = (ends_out(false), ends_out(true));
    assert!(latin > 0, "the reason for the choice: {latin}");
    assert_eq!(japanese, 0);
}
