//! Machine files opened as stitch objects: each corpus design, written in
//! each format, read back, made into a design (`design_from_stitches`) and
//! stitched again, sews the same needle points.

use emb_cli::{Input, corpus, plan, stitches};
use emb_model::{StitchDesign, StitchKind, design_from_stitches};
use emb_stitch::PlanOptions;

/// Needle points in 0.1 mm (the file unit), in order.
fn needles(s: &StitchDesign) -> Vec<(i64, i64)> {
    s.records
        .iter()
        .filter(|r| r.kind == StitchKind::Stitch)
        .map(|r| ((r.pos.x * 10.0).round() as i64, (r.pos.y * 10.0).round() as i64))
        .collect()
}

fn count(s: &StitchDesign, k: StitchKind) -> usize {
    s.records.iter().filter(|r| r.kind == k).count()
}

#[test]
fn corpus_files_open_as_the_same_stitches() {
    for name in corpus::NAMES {
        let design = corpus::build(name).unwrap();
        let (s, _) = stitches(&Input::Design(Box::new(design)), None).unwrap();
        for ext in emb_formats::WRITE_EXTENSIONS {
            let bytes = emb_formats::write_machine(ext, &s, name, "20000101000000");
            // A SEW file has no room for more than 12 colors (ADR 0335).
            if bytes.is_none() && emb_formats::why_not_written(ext, &s, None).is_some() {
                assert_eq!(ext, "sew", "{name}");
                continue;
            }
            let bytes = bytes.unwrap();
            let file = emb_formats::read_machine(ext, &bytes).unwrap();
            let d = design_from_stitches(&file, name);
            let again = plan(&d, &PlanOptions::default()).stitches;
            let (mut sewn, mut got) = (needles(&file), needles(&again));
            // A stitch object has no second needle point in the same hole:
            // the empty stitches of a file go (ADR 0282).
            if name == "stitch-functions" {
                sewn.dedup();
                got.dedup();
            }
            assert_eq!(got, sewn, "{name}.{ext}");
            assert_eq!(
                count(&again, StitchKind::ColorChange),
                count(&file, StitchKind::ColorChange),
                "{name}.{ext}"
            );
            // JEF and SEW have no trims; the plan trims at the long jumps that the reader made trims.
            // A format with no stop writes a stop as a color change, and the
            // plan trims at each color change: a stop with no trim before it
            // (the stop of an appliqué) gets a trim.
            // (The trim is before the frame goes out, ADR 0304.)
            let kept: Vec<_> = s.records.iter().filter(|r| r.kind != StitchKind::FrameOut).collect();
            let untrimmed = kept
                .windows(2)
                .filter(|w| w[1].kind == StitchKind::Stop && w[0].kind != StitchKind::Trim)
                .count();
            let added = if count(&file, StitchKind::Stop) < count(&s, StitchKind::Stop) {
                untrimmed
            } else {
                0
            };
            if ext != "jef" && ext != "sew" {
                assert_eq!(
                    count(&again, StitchKind::Trim),
                    count(&s, StitchKind::Trim) + added,
                    "{name}.{ext}"
                );
            }
        }
    }
}
