//! Objects that go to another design (ADR 0319) sew there as in their own
//! one.

use emb_cli::{Input, corpus, stitches};
use emb_geom::Transform;
use emb_model::{Design, Document, ObjectId, Rgb, ThreadId};

/// Each design of the corpus, copied whole at its place to a design with the
/// same settings and other threads: the same stitches in the same colors.
#[test]
fn copies_in_another_design_sew_the_same() {
    let mut n = 0;
    for name in corpus::NAMES {
        let Some(a) = corpus::build(name) else { continue };
        let ids: Vec<ObjectId> = a.objects().iter().map(|o| o.id).collect();
        let mut b: Design = a.clone();
        for id in &ids {
            b.remove_object(*id);
        }
        b.border_traces.clear();
        b.shape_links.clear();
        b.sketch_links.clear();
        b.hooping = a.hooping.clone();
        for (k, t) in b.threads.iter_mut().enumerate() {
            t.id = ThreadId(k as _);
            t.color = Rgb(1, 2, k as u8);
            t.name = format!("x{k}");
        }
        let mut doc = Document::new(b);
        doc.edit("t", |d| d.copies_from(&a, &ids, &Transform::IDENTITY));
        let sewn = |d: &Design| stitches(&Input::Design(Box::new(d.clone())), None).map(|s| s.0);
        match (sewn(&a), sewn(doc.design())) {
            (Ok(x), Ok(y)) => {
                assert_eq!(x.records.len(), y.records.len(), "{name}");
                assert!(x.records == y.records, "{name}");
                let colors = |s: &emb_model::StitchDesign| {
                    s.threads.iter().map(|t| (t.name.clone(), t.color)).collect::<Vec<_>>()
                };
                assert_eq!(colors(&x), colors(&y), "{name}");
                n += 1;
            }
            (Err(_), Err(_)) => {}
            _ => panic!("{name}: one of the two has no stitches"),
        }
    }
    assert!(n > 20, "{n}");
}
