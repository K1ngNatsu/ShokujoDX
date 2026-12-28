//! The independent review of P27 (ADR 0298): no two letters of a line cross,
//! on a badge, with a fit and with upright letters.

use emb_geom::region;
use emb_letter::bundled;
use emb_letter::layout::relayout;
use emb_model::{Baseline, Fit, FitWay, FontRef, Justify, Letter, LetterShape, Lettering, ObjectKind, shaping};

/// The pairs of letters of one line that lie on each other.
fn crossing(l: &Lettering) -> Vec<String> {
    let letters: Vec<&Letter> = l.letters.iter().filter(|x| !x.text.is_empty()).collect();
    let area = |x: &&Letter| {
        let parts = x.parts.iter().filter_map(shaping::area_of);
        parts.fold(Vec::new(), |a, b| region::union(&a, &b))
    };
    let areas: Vec<_> = letters.iter().map(area).collect();
    let mut out = Vec::new();
    for i in 0..letters.len() {
        for j in i + 1..letters.len() {
            let on: f64 = region::intersection(&areas[i], &areas[j])
                .iter()
                .map(|r| r.area())
                .sum();
            if letters[i].line == letters[j].line && on > 0.01 {
                out.push(format!("{}{} {on:.2}", letters[i].text, letters[j].text));
            }
        }
    }
    out
}

fn lettering(font: &str, text: &str, height: f64) -> Lettering {
    Lettering::new(text, FontRef::embroidery(font, ""), height, emb_geom::Point::ZERO)
}

fn none(wrong: Vec<String>) {
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_letters_of_a_badge_do_not_cross() {
    let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
    let texts = [
        "SINCE NINETEEN HUNDRED",
        "VOLUNTEER FIRE DEPT",
        "Established in 1987",
        "MILLTOWN",
        "BADGE",
        "Gypsy jogging",
    ];
    let mut wrong = Vec::new();
    for (rx_mm, ry_mm) in [(40.0, 30.0), (18.0, 45.0), (45.0, 18.0), (30.0, 30.0)] {
        for height in [10.0, 15.0, 20.0] {
            for text in texts {
                let mut l = lettering(bundled::DEFAULT_EMBROIDERY, &format!("{text}\n1\n{text}"), height);
                l.baseline = Baseline::Badge {
                    rx_mm,
                    ry_mm,
                    middle_percent: 100.0,
                };
                relayout(&mut l, &f);
                let c = crossing(&l);
                if !c.is_empty() {
                    wrong.push(format!("{rx_mm}x{ry_mm} {height} {text}: {c:?}"));
                }
            }
        }
    }
    none(wrong);
}

#[test]
fn a_fit_keeps_the_letters_apart() {
    let mut wrong = Vec::new();
    for font in ["Slab Heavy", bundled::DEFAULT_EMBROIDERY] {
        let f = bundled::embroidery(font).unwrap();
        for way in FitWay::ALL {
            for length_mm in [40.0, 70.0, 90.0, 100.0] {
                for own in [0.0, -0.4] {
                    let mut l = lettering(font, "Maximiliane Hill", 10.0);
                    l.letter_spacing_mm = own;
                    relayout(&mut l, &f);
                    let natural = crossing(&l).len();
                    l.fit = Some(Fit {
                        length_mm,
                        way,
                        only_longer: false,
                    });
                    relayout(&mut l, &f);
                    let c = crossing(&l);
                    if c.len() > natural {
                        wrong.push(format!("{font} {way:?} {length_mm} {own}: {natural} {c:?}"));
                    }
                }
            }
        }
    }
    none(wrong);
}

#[test]
fn upright_letters_do_not_cross_on_an_oval() {
    let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
    let mut wrong = Vec::new();
    for (rx_mm, ry_mm) in [(30.0, 45.0), (45.0, 30.0), (60.0, 60.0)] {
        for clockwise in [true, false] {
            for text in ["Up", "Up up", "Gypsy", "To Paul", "HEMDEN"] {
                for justify in [Justify::Center, Justify::Left] {
                    let mut l = lettering(bundled::DEFAULT_EMBROIDERY, text, 15.0);
                    l.baseline = Baseline::Oval {
                        rx_mm,
                        ry_mm,
                        clockwise,
                        tilt_deg: 0.0,
                    };
                    (l.upright, l.justify) = (true, justify);
                    relayout(&mut l, &f);
                    let c = crossing(&l);
                    if !c.is_empty() {
                        wrong.push(format!("{rx_mm}x{ry_mm} {clockwise} {justify:?} {text}: {c:?}"));
                    }
                }
            }
        }
    }
    none(wrong);
}

/// A file can have each number: the layout comes to an end, and a kept shape
/// with no height gives the letter of the font.
#[test]
fn wrong_values_of_a_file_come_to_an_end() {
    let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
    for spacing in [1e6, 1e300, -1e300, f64::NAN] {
        for baseline in [
            Baseline::Oval {
                rx_mm: 40.0,
                ry_mm: 30.0,
                clockwise: true,
                tilt_deg: 0.0,
            },
            Baseline::Badge {
                rx_mm: 40.0,
                ry_mm: 30.0,
                middle_percent: 100.0,
            },
        ] {
            let mut l = lettering(bundled::DEFAULT_EMBROIDERY, "Up and away\nB\nC", 10.0);
            (l.upright, l.letter_spacing_mm, l.baseline) = (true, spacing, baseline);
            relayout(&mut l, &f);
            l.fit = Some(Fit {
                length_mm: 50.0,
                way: FitWay::Spacing,
                only_longer: false,
            });
            relayout(&mut l, &f);
        }
    }
    let mut l = lettering(bundled::DEFAULT_EMBROIDERY, "AB", 10.0);
    relayout(&mut l, &f);
    let first = l.letters[0].parts.clone();
    for height_mm in [0.0, f64::NAN] {
        l.edit_mut(0).shape = Some(LetterShape {
            text: "A".into(),
            height_mm,
            parts: first.clone(),
            style: None,
            colors: Vec::new(),
        });
        relayout(&mut l, &f);
        let finite = |p: &ObjectKind| {
            p.paths()
                .flat_map(|p| p.points())
                .all(|p| p.x.is_finite() && p.y.is_finite())
        };
        assert!(l.parts().all(finite));
        assert_eq!(l.letters[0].parts, first);
    }
}
