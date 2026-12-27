//! Keyboard design collections (P4 Milestone 6, ADR 0020): typing with key
//! designs, a key design from objects, and the built-in collection.

use emb_geom::{BBox, Path, Point, Transform};
use emb_model::{FillParams, KeyDesign, KeyObject, KeyboardCollection, ObjectKind, Rgb, SatinGeometry, SatinParams};

use crate::embfont::EmbFont;

/// The objects of `text` typed with `k` at `height_mm` (the capital height),
/// with the baseline start at `at`, and the characters that have no key
/// design. A line break starts a new line below. The objects sew color by
/// color (in the order the colors first come), so the machine changes
/// color as few times as possible and a part of one key cannot sew over
/// the key before it in another color.
pub fn type_text(
    k: &KeyboardCollection,
    text: &str,
    height_mm: f64,
    spacing_mm: f64,
    at: Point,
) -> (Vec<(Rgb, ObjectKind)>, Vec<char>) {
    let s = height_mm / k.height_mm.max(1e-6);
    let mut out = Vec::new();
    let mut missing = Vec::new();
    for (line_no, line) in text.split('\n').enumerate() {
        let mut x = 0.0;
        let y = line_no as f64 * 1.4 * height_mm;
        for c in line.chars() {
            if c == ' ' {
                x += k.space_mm * s + spacing_mm;
                continue;
            }
            let Some(key) = k.key(c) else {
                if !missing.contains(&c) {
                    missing.push(c);
                }
                continue;
            };
            let t = Transform::scale(s, s).then(Transform::translate(at.x + x, at.y + y));
            for o in &key.objects {
                let mut kind = o.kind.clone();
                kind.transform(&t);
                // A key with more colors has an object for each of them: a
                // thread number in a letter is one of another design.
                if let ObjectKind::Lettering(l) = &mut kind {
                    l.forget_threads();
                }
                out.push((o.color, kind));
            }
            x += key.advance_mm * s + spacing_mm;
        }
    }
    let mut colors: Vec<Rgb> = Vec::new();
    for (c, _) in &out {
        if !colors.contains(c) {
            colors.push(*c);
        }
    }
    out.sort_by_key(|(c, _)| colors.iter().position(|x| x == c));
    (out, missing)
}

/// A key design from objects of a design: the bottom of the objects is the
/// baseline and their height becomes the design height `height_mm`.
pub fn key_from_objects(objects: &[(Rgb, ObjectKind)], height_mm: f64) -> Option<KeyDesign> {
    key_drawn_for(objects, height_mm, None)
}

/// [`key_from_objects`] for objects that are drawn for the capital height
/// `drawn_mm`: they keep their size next to the other keys (a small letter, a
/// letter with a flower over it). `None`: their own height.
pub fn key_drawn_for(objects: &[(Rgb, ObjectKind)], height_mm: f64, drawn_mm: Option<f64>) -> Option<KeyDesign> {
    let b = objects
        .iter()
        .filter_map(|(_, k)| k.control_bbox())
        .reduce(BBox::union)?;
    let s = height_mm / drawn_mm.unwrap_or(b.height()).max(1e-6);
    let t = Transform::translate(-b.min.x, -b.max.y).then(Transform::scale(s, s));
    let objects = objects
        .iter()
        .map(|(color, kind)| {
            let mut kind = kind.clone();
            kind.transform(&t);
            KeyObject { color: *color, kind }
        })
        .collect();
    Some(KeyDesign {
        advance_mm: b.width() * s + 0.12 * height_mm,
        objects,
    })
}

/// How far a key design goes below the baseline, in mm at the design height.
pub fn below_baseline(key: &KeyDesign) -> f64 {
    (key.objects.iter())
        .filter_map(|o| o.kind.control_bbox())
        .reduce(BBox::union)
        .map_or(0.0, |b| b.max.y)
}

/// Moves a key design so that it goes `below_mm` below the baseline (P32).
pub fn set_below_baseline(key: &mut KeyDesign, below_mm: f64) {
    let t = Transform::translate(0.0, below_mm - below_baseline(key));
    for o in &mut key.objects {
        o.kind.transform(&t);
    }
}

/// The built-in collections of letters that are designs (P32, ADR 0346).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    /// The letter in a square frame, as a toy block.
    Block,
    /// The letter on a filled disc with a border.
    Medal,
    /// The letter with a flower at its foot.
    Flower,
}

/// A collection of the letters of `font`, each with a drawing round it, all
/// with the baseline and the height of the letters.
pub fn picture_collection(
    font: &EmbFont,
    name: &str,
    look: Picture,
    letter: Rgb,
    drawing: [Rgb; 2],
) -> KeyboardCollection {
    let cap = font.cap_height_mm;
    let mut k = KeyboardCollection::new(name, cap);
    k.space_mm = font.space_mm;
    let object = |color: Rgb, kind: ObjectKind| KeyObject { color, kind };
    let border = |line: Path| ObjectKind::Satin {
        geometry: SatinGeometry::from_centerline(&line, 0.1 * cap),
        params: SatinParams::default(),
    };
    let area = |outer: Path| ObjectKind::Fill {
        outer,
        holes: Vec::new(),
        params: FillParams::default(),
    };
    for (c, l) in &font.letters {
        let Some(b) = (l.parts.iter())
            .filter_map(ObjectKind::control_bbox)
            .reduce(BBox::union)
        else {
            continue;
        };
        // The half size of the frame: the same for the most letters, so the
        // blocks of a word are equal.
        let half = match look {
            Picture::Block => (0.85 * cap).max(b.width() / 2.0 + 0.3 * cap),
            Picture::Medal => (0.95 * cap).max(emb_geom::math::hypot(b.width() / 2.0, 0.5 * cap) + 0.25 * cap),
            Picture::Flower => b.width() / 2.0 + 0.3 * cap,
        };
        let middle = Point::new(half + 0.05 * cap, -0.5 * cap);
        let mut objects = Vec::new();
        match look {
            Picture::Block => {
                let r = Point::new(half, half);
                objects.push(object(
                    drawing[0],
                    border(Path::rounded_rect(BBox::new(middle - r, middle + r), 0.2 * cap)),
                ));
            }
            Picture::Medal => {
                objects.push(object(drawing[0], area(Path::ellipse(middle, half, half))));
                objects.push(object(drawing[1], border(Path::ellipse(middle, half, half))));
            }
            Picture::Flower => {}
        }
        let t = Transform::translate(middle.x - b.center().x, 0.0);
        objects.extend(l.parts.iter().map(|p| {
            let mut kind = p.clone();
            kind.transform(&t);
            object(letter, kind)
        }));
        if look == Picture::Flower {
            // Over the left foot of the letter: two leaves, five petals and
            // the middle of the flower.
            let at = Point::new(middle.x - b.width() / 2.0, -0.08 * cap);
            let leaf = |angle: f64, from: f64, long: f64, wide: f64| {
                let e = Path::ellipse(Point::new(from + long, 0.0), long, wide);
                area(e.transformed(&Transform::rotate_deg(angle).then(Transform::translate(at.x, at.y))))
            };
            for a in [20.0, 160.0] {
                objects.push(object(drawing[1], leaf(a, 0.12 * cap, 0.12 * cap, 0.055 * cap)));
            }
            for i in 0..5 {
                let a = 72.0 * f64::from(i) - 90.0;
                objects.push(object(drawing[0], leaf(a, 0.03 * cap, 0.075 * cap, 0.065 * cap)));
            }
            objects.push(object(letter, area(Path::ellipse(at, 0.05 * cap, 0.05 * cap))));
        }
        k.keys.insert(
            c.to_string(),
            KeyDesign {
                // A gap of a tenth of the height between two borders.
                advance_mm: 2.0 * half + 0.2 * cap,
                objects,
            },
        );
    }
    k
}

/// The built-in collection: the letters of an embroidery font over a
/// shadow (the same letter moved down and right) in a second color.
pub fn shadow_collection(font: &EmbFont, name: &str, main: Rgb, shadow: Rgb) -> KeyboardCollection {
    let mut k = KeyboardCollection::new(name, font.cap_height_mm);
    k.space_mm = font.space_mm;
    let d = 0.06 * font.cap_height_mm;
    let step = Transform::translate(d, d);
    for (c, letter) in &font.letters {
        if letter.parts.is_empty() {
            continue;
        }
        let mut objects: Vec<KeyObject> = letter
            .parts
            .iter()
            .map(|p| {
                let mut kind = p.clone();
                kind.transform(&step);
                KeyObject { color: shadow, kind }
            })
            .collect();
        objects.extend(letter.parts.iter().map(|p| KeyObject {
            color: main,
            kind: p.clone(),
        }));
        k.keys.insert(
            c.to_string(),
            KeyDesign {
                advance_mm: letter.advance_mm + d,
                objects,
            },
        );
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundled;

    #[test]
    fn typing_with_a_collection() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let k = shadow_collection(&f, "Shadow", Rgb(0, 0, 0), Rgb(200, 0, 0));
        assert!(k.keys.len() > 90);
        let (objs, missing) = type_text(&k, "AB ☃", 20.0, 1.0, Point::new(10.0, 30.0));
        assert_eq!(missing, ['☃']);
        let a = k.key('A').unwrap().objects.len();
        let b = k.key('B').unwrap().objects.len();
        assert_eq!(objs.len(), a + b);
        // Two colors: the shadow first, then the letter, for each key.
        assert_eq!(objs[0].0, Rgb(200, 0, 0));
        let bb = objs
            .iter()
            .filter_map(|(_, k)| k.control_bbox())
            .reduce(BBox::union)
            .unwrap();
        assert!((bb.max.y - 30.0).abs() < 2.5, "on the baseline: {bb:?}");
        assert!(bb.height() > 19.0 && bb.height() < 24.0, "{bb:?}");
        // Drawn for a height: the size stays next to the other keys. The place
        // under the baseline and back.
        let mut key = key_drawn_for(&objs, 50.0, Some(20.0)).unwrap();
        let height = |k: &KeyDesign| {
            let b = k
                .objects
                .iter()
                .filter_map(|o| o.kind.control_bbox())
                .reduce(BBox::union);
            b.unwrap().height()
        };
        assert!((height(&key) - bb.height() * 2.5).abs() < 1e-6);
        set_below_baseline(&mut key, 7.0);
        assert!((below_baseline(&key) - 7.0).abs() < 1e-9 && (height(&key) - bb.height() * 2.5).abs() < 1e-6);
        // The collections with drawings: each key has its letter on the
        // baseline, and the keys do not touch.
        for look in [Picture::Block, Picture::Medal, Picture::Flower] {
            let k = picture_collection(&f, "x", look, Rgb(0, 0, 0), [Rgb(1, 0, 0), Rgb(2, 0, 0)]);
            assert!(k.keys.len() > 90, "{look:?}");
            for (name, key) in &k.keys {
                let b = (key.objects.iter())
                    .filter_map(|o| o.kind.control_bbox())
                    .reduce(BBox::union)
                    .unwrap();
                assert!(
                    b.min.x > -0.12 * k.height_mm && b.max.x < key.advance_mm + 0.12 * k.height_mm,
                    "{look:?} {name} {b:?}"
                );
                assert!(key.objects.iter().all(|o| emb_model::project::kind_in_range(&o.kind)));
                // The frames of two keys have a gap, and a square one has no
                // point at a corner.
                if look != Picture::Flower {
                    let cap = k.height_mm;
                    assert!(key.advance_mm - b.width() > 0.05 * cap, "{look:?} {name}: no gap");
                    let ObjectKind::Satin { geometry, .. } = &key
                        .objects
                        .iter()
                        .rfind(|o| o.color == Rgb(1, 0, 0) || o.color == Rgb(2, 0, 0))
                        .unwrap()
                        .kind
                    else {
                        panic!("{look:?} {name}: no border")
                    };
                    let (m, r) = (b.center(), 0.5 * b.width() - 0.03 * cap);
                    let spur = |p: Point| (p.x - m.x).abs() > r && (p.y - m.y).abs() > r;
                    assert!(
                        !geometry.rail_a.points().chain(geometry.rail_b.points()).any(spur),
                        "{look:?} {name}: a point"
                    );
                }
            }
        }
        // A key design from objects: the bottom left at the origin, at the design height.
        let key = key_from_objects(&objs, 50.0).unwrap();
        let kb = key
            .objects
            .iter()
            .filter_map(|o| o.kind.control_bbox())
            .reduce(BBox::union)
            .unwrap();
        assert!(kb.min.x.abs() < 1e-9 && kb.max.y.abs() < 1e-9 && (kb.height() - 50.0).abs() < 1e-9);
    }
}
