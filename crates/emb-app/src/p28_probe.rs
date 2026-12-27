//! The probe of the audit of P28 (`docs/design/roadmap.md`, "Audit of
//! P28"): long texts, Japanese and strange values on all the sheets and in
//! the names of the files, in each language.

use emb_model::order::{ColorCount, DesignStatus, OrderInfo, SizeCount};
use emb_render::page::{Op, Page, Paper};

use crate::app::AppState;
use crate::output::SheetKind;
use crate::test_util::Harness;

const LONG: &str = "Donaudampfschifffahrtselektrizitätenhauptbetriebswerkbauunterbeamtengesellschaft ";
const JA: &str = "渋谷区立総合スポーツセンター少年野球チーム後援会記念刺繍ワッペン";

/// A design with a value in each field, all of them `text` many times.
fn fill(st: &mut AppState, text: &str) {
    let long = text.repeat(6);
    st.doc.edit("Probe", |d| {
        d.name = long.clone();
        d.notes = text.repeat(40);
        d.status = Some(DesignStatus::ALL[3]);
        d.tags = (0..30).map(|k| format!("{text}{k}")).collect();
        for t in &mut d.threads {
            t.name = long.clone();
            t.brand = Some(long.clone());
            t.code = Some("1234567890".into());
            t.part = long.clone();
        }
        d.order = Some(OrderInfo {
            customer: long.clone(),
            number: long.clone(),
            garment: long.clone(),
            contact: long.clone(),
            sales_person: long.clone(),
            reference: long.clone(),
            ordered: long.clone(),
            due: long.clone(),
            placement: long.clone(),
            notes: text.repeat(40),
            sizes: (0..12)
                .map(|k| SizeCount {
                    size: format!("{text}{k}"),
                    count: 0,
                })
                .collect(),
            colors: (0..30)
                .map(|k| ColorCount {
                    color: format!("{k} {long}"),
                    counts: vec![100_000; 12],
                })
                .collect(),
            ..OrderInfo::default()
        });
        for k in 0..12 {
            d.add_colorway(format!("{k} {long}"));
        }
    });
    let r = &mut st.settings.report;
    r.company = long.clone();
    r.address = vec![long; 9].join("\n");
    r.terms = text.repeat(60);
    r.all_colorways = true;
}

/// Each text of the pages lies on its page.
fn check(pages: &[Page], what: &str) {
    assert!(!pages.is_empty() && pages.len() < 80, "{what}: {} pages", pages.len());
    for (k, p) in pages.iter().enumerate() {
        for op in &p.ops {
            if let Op::Rect { rect, .. } = op {
                assert!(
                    rect.min.x >= 0.0 && rect.max.x <= p.width_mm && rect.max.y <= p.height_mm - 5.0,
                    "{what}, page {}: a box at {rect:?}",
                    k + 1
                );
            }
            let Op::Text { at, text, size_pt, .. } = op else {
                continue;
            };
            // The number of a page is in the margin.
            assert!(
                at.x >= 4.0 && at.y >= 3.0 && at.y <= p.height_mm - 3.0,
                "{what}, page {}: {text} at {at:?}",
                k + 1
            );
            let end = at.x + emb_render::page::text_width_mm(text, *size_pt);
            assert!(
                end <= p.width_mm - 5.0,
                "{what}, page {}: {text:?} ends at {end:.1} of {}",
                k + 1,
                p.width_mm
            );
        }
        emb_render::pdf::write(std::slice::from_ref(p), "x");
    }
}

#[test]
fn long_and_japanese_texts_stay_on_all_the_sheets() {
    for lang in ["en", "de", "es", "ja"] {
        for text in [LONG, JA, "a\nb\tc\u{0}\"<&>;,"] {
            let mut h = Harness::new();
            let st = &mut h.st;
            crate::i18n::set_language(lang);
            fill(st, text);
            for paper in Paper::ALL {
                st.settings.output.paper = paper;
                for kind in [
                    SheetKind::Worksheet,
                    SheetKind::Approval,
                    SheetKind::Colorways,
                    SheetKind::Films,
                ] {
                    let pages = st.preview_pages_for_test(kind);
                    check(&pages, &format!("{lang} {kind:?} {paper:?} {:.8}", text));
                }
                if let Some(pages) = st.quote_sheet() {
                    check(&pages, &format!("{lang} quote {paper:?} {:.8}", text));
                }
            }
            crate::i18n::set_language("en");
        }
    }
}

#[test]
fn undo_takes_each_new_value_back() {
    let mut h = Harness::new();
    let st = &mut h.st;
    let before = emb_model::project::to_string(st.doc.design());
    // A design of today has none of the new keys.
    for key in [
        "\"part\"",
        "\"status\"",
        "\"tags\"",
        "\"no_sheet\"",
        "\"colors\"",
        "\"order\"",
    ] {
        assert!(!before.contains(key), "{key}");
    }
    fill(st, LONG);
    let text = emb_model::project::to_string(st.doc.design());
    let back = emb_model::project::from_str(&text).unwrap();
    assert_eq!(emb_model::project::to_string(&back), text, "the file keeps each value");
    st.doc.undo();
    assert_eq!(emb_model::project::to_string(st.doc.design()), before);
}

#[test]
fn settings_of_an_older_version_and_strange_values_open() {
    let s: crate::workspace::Settings = serde_json::from_str("{}").unwrap();
    assert_eq!(s.report, Default::default());
    assert!(s.output_profiles.is_empty() && s.output.name_prefix.is_empty());
    assert_eq!(s.bobbin_shares, Default::default());
    // Of a later version, or damaged: the other settings stay.
    let text = r#"{"dark_mode": false, "report": {"company": "A", "hidden": ["order", "moon"], "x": 1},
        "output": {"next_number": 4000000000, "number_digits": 200, "name_number": "only"},
        "bobbin_shares": {"fabrics": {"denim": 9e99}, "machines": {}}}"#;
    let s: crate::workspace::Settings = serde_json::from_str(text).unwrap();
    assert!(!s.dark_mode && s.report.company == "A");
    assert_eq!(s.bobbin_shares.of(Some("denim"), None), 0.8);
    let name = crate::output_names::output_name(&emb_model::Design::new("x"), &s.output, "x");
    assert_eq!(name, "4000000000");
}
