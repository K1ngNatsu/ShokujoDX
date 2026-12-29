//! HUS and SEW files (P33 Milestone 6, ADR 0335) of the corpus: our reader
//! gives back what the stitch plan has.

use emb_formats::{read_machine, why_not_written, write_machine};
use emb_geom::Point;
use emb_model::{StitchDesign, StitchKind};
use emb_stitch::{PlanOptions, StitchCache, build_plan};

/// The places of the records of `kind`, in the 0.1 mm of the files.
fn places(s: &StitchDesign, kind: StitchKind) -> Vec<(i64, i64)> {
    let units = |p: Point| ((p.x * 10.0).round() as i64, (p.y * 10.0).round() as i64);
    s.records
        .iter()
        .filter(|r| r.kind == kind)
        .map(|r| units(r.pos))
        .collect()
}

fn count(s: &StitchDesign, kind: StitchKind) -> usize {
    s.records.iter().filter(|r| r.kind == kind).count()
}

#[test]
fn the_corpus_comes_back_from_hus_and_sew_files() {
    let (mut written, mut full) = (0, 0);
    for name in emb_cli::corpus::NAMES {
        let Some(d) = emb_cli::corpus::build(name) else {
            continue;
        };
        let plan = build_plan(&d, &PlanOptions::default(), &mut StitchCache::default()).stitches;
        let changes = count(&plan, StitchKind::ColorChange) + count(&plan, StitchKind::Stop);
        for ext in ["hus", "sew"] {
            let Some(bytes) = write_machine(ext, &plan, name, "20260101000000") else {
                assert!(ext == "sew" && changes >= 12, "{name}.{ext}");
                assert!(
                    why_not_written(ext, &plan, None).is_some_and(|w| w.contains("12")),
                    "{name}"
                );
                full += 1;
                continue;
            };
            assert_eq!(why_not_written(ext, &plan, None), None, "{name}.{ext}");
            let back = read_machine(ext, &bytes).unwrap();
            assert!(
                places(&back, StitchKind::Stitch) == places(&plan, StitchKind::Stitch),
                "{name}.{ext}: other needle points"
            );
            assert_eq!(count(&back, StitchKind::ColorChange), changes, "{name}.{ext}");
            assert_eq!(back.threads.len(), changes + 1, "{name}.{ext}");
            if ext == "hus" {
                assert_eq!(count(&back, StitchKind::Trim), count(&plan, StitchKind::Trim), "{name}");
            }
            // Two threads one after the other are two entries of the table.
            let mut block = 0;
            let mut thread = 0;
            for r in &plan.records {
                block += usize::from(matches!(r.kind, StitchKind::ColorChange | StitchKind::Stop));
                if r.kind == StitchKind::ColorChange {
                    thread += 1;
                    if let (Some(a), Some(b)) = (plan.threads.get(thread - 1), plan.threads.get(thread))
                        && a.color != b.color
                    {
                        assert_ne!(back.threads[block - 1].name, back.threads[block].name, "{name}.{ext}");
                    }
                }
            }
            written += 1;
        }
    }
    assert!(written > 150 && full > 0, "{written} {full}");
}

/// A design with no stitches, one stitch, and a jump of 3 m.
#[test]
fn small_and_wide_designs() {
    let rec = |x, kind| emb_model::StitchRecord::new(Point::new(x, 0.0), kind);
    let lists = [
        vec![],
        vec![rec(0.0, StitchKind::End)],
        vec![rec(0.0, StitchKind::Stitch), rec(0.0, StitchKind::End)],
        vec![rec(-1500.0, StitchKind::Stitch), rec(1500.0, StitchKind::Stitch)],
    ];
    for records in lists {
        let s = StitchDesign {
            threads: Vec::new(),
            records,
        };
        for ext in ["hus", "sew"] {
            let back = read_machine(ext, &write_machine(ext, &s, "t", "").unwrap()).unwrap();
            assert_eq!(
                places(&back, StitchKind::Stitch),
                places(&s, StitchKind::Stitch),
                "{ext}"
            );
        }
    }
}
