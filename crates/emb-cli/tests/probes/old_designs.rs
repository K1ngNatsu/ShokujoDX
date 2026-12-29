//! Old designs stay the same: random designs with only the settings of an
//! earlier version give the same project text, stitches, machine files, sheets
//! and pictures. The test writes a line of hashes for each design and compares
//! the lines with those of another commit:
//!
//! `EMB_OLD_DESIGNS=<file> cargo test --release -p emb-cli --test probes
//! old_designs -- --ignored --nocapture`
//!
//! Run it on the commit before your change (it writes the file), then on
//! yours, with the same version of Rust. Do this after a change of the plan, of
//! a file format or of the lettering that must not change old designs.

mod lettering;
mod names;
mod stones;

use std::hash::{Hash, Hasher};

use emb_model::{Design, project};

fn hash(v: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// The lines of designs of a probe.
fn lines(name: &str, designs: &[Design]) -> Vec<String> {
    (designs.iter().enumerate())
        .map(|(k, d)| {
            let plan = emb_stitch::build_plan(d, &Default::default(), &mut Default::default());
            let text = project::to_string(d);
            format!(
                "{name} {k} {:016x} {:016x}",
                emb_cli::fingerprint(&plan.stitches),
                hash(&text)
            )
        })
        .collect()
}

#[test]
#[ignore = "compares with a file of an earlier commit; run it by hand in a release build"]
fn old_designs_are_the_same() {
    let file = std::env::var("EMB_OLD_DESIGNS").expect("EMB_OLD_DESIGNS=<file>");
    let mut now: Vec<String> = std::thread::scope(|s| {
        let jobs = [
            s.spawn(lettering::lines),
            s.spawn(names::lines),
            s.spawn(stones::lines),
            s.spawn(super::p33b_probe::old_lines),
            s.spawn(|| lines("applique", &super::p29_probe::old_designs())),
            s.spawn(|| lines("decorative", &super::p31_probe::old_designs())),
        ];
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    now.sort();
    let Ok(before) = std::fs::read_to_string(&file) else {
        std::fs::write(&file, now.join("\n")).unwrap();
        println!("{} lines written", now.len());
        return;
    };
    let other: Vec<(&str, &String)> = before.lines().zip(&now).filter(|(a, b)| a != b).collect();
    assert!(
        other.is_empty() && before.lines().count() == now.len(),
        "{} of {} are not the same: {:#?}",
        other.len(),
        now.len(),
        &other[..other.len().min(10)]
    );
    println!("{} designs are the same", now.len());
}
