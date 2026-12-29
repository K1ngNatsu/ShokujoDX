# Probes and sew-out kits

This file has the notes of one area of the project. The probes of the audits and the sew-out kits. The golden tests are in `AGENTS.md`. The rules for all work and the index of all the notes are in `AGENTS.md` (ADR 0237).

## Test programs

- The tests of `emb-cli` are in few programs, because each program takes long to link (17 minutes of a check on GitHub were the build). `crates/emb-cli/tests/suite` has the tests of the parts, `crates/emb-cli/tests/probes` has the probes of the audits. A new test file goes in one of the two folders and in the list of its `main.rs`. The programs with snapshots (golden, the benches, the letter faults, the travel that shows) and `damaged_files` (it changes the panic hook) stay on their own.
- A push runs three of the eleven ways to test the lessons (`ci.yml`). A tag and a run by hand on GitHub do all of them, and so does `cargo test --workspace`: run it before each push that changes the program.
- Before a release with new engine code: `python tools/planted-bugs.py` plants bugs in copies of the engine and says which ones no test finds.

## Probes

- A probe stays if it can find a fault: it has random or wrong values and it checks the result. Pictures and times of one audit do not go in the repository.
- Old designs stay the same: `EMB_OLD_DESIGNS=<file> cargo test --release -p emb-cli --test probes old_designs -- --ignored --nocapture` writes hashes of 10,000 random designs with the settings of earlier versions (lettering, names, stones, artwork, appliqué, decorative stitches and all machine files). When the file is there, it compares with it. Run it on the commit before your change, then on yours.
- The audit of P22 (the roadmap): the probes are `crates/emb-cli/tests/probes/p22_probe.rs` (`cargo test --release -p emb-cli --test probes p22_probe -- --ignored --nocapture probe_p22`, each case in a process of its own).
- The audit of P24: the probes are `crates/emb-cli/tests/probes/p24_probe.rs` (`cargo test --release -p emb-cli --test probes p24_probe -- --ignored --exact --nocapture probe_p24_<case>`).
- The audit of P27 (the roadmap): the probe is `crates/emb-cli/tests/probes/p27_probe.rs`; its tests run with all the others (`P27_PROBE=<number>` tries more random cases; the audit took 400).
- The audit of P25 (the roadmap): the probe is `crates/emb-cli/tests/probes/p25_probe.rs` (`cargo test --release -p emb-cli --test probes p25_probe -- --ignored --nocapture probe_p25_settings`; `PROBE_N` is the number of random designs, and `PROBE_SEED=<n>` with `probe_p25_one` shows one). A new setting of the stitches goes in its random values.
- The audit of P26: `crates/emb-cli/tests/probes/p26_probe.rs` tries random designs with objects in objects, branches and functions at stitches (12 of them in each test run; `P26_PROBE=1500 cargo test --release -p emb-cli --test probes p26_probe` tries more). A new `FunctionKind` goes in its `change`.
- The audit of P33, second part: `crates/emb-cli/tests/probes/p33b_probe.rs` (`cargo test --release -p emb-cli --test probes p33b_probe -- --ignored --nocapture probe_p33b_settings`; `P33B_N` is the number of random designs). A new file setting goes in its `settings`.
- The audit of P29: `crates/emb-cli/tests/probes/p29_probe.rs` tries random appliqués with random and wrong settings (`P29_PROBE=<number>`); `p29_files.rs` reads the frame-out back from each format. `crates/emb-app/src/p29_probe.rs` tries many large pictures (`P29_PICTURES=<number>`).
- The audit of P34: `crates/emb-cli/tests/probes/p34_probe.rs` tries random rhinestones with wrong values, random artwork with gradients and damaged copies of its files, and random steps of the cross-stitch tools with locked colors (`cargo test --release -p emb-cli --test probes p34_probe -- --ignored --nocapture`; `EMB_PROBE_N` is the number of random designs with stones). A new stone setting goes in its `bling`, and a new chart tool in its list of steps. `crates/emb-cli/tests/suite/cross_chart.rs` and `stone_files.rs` measure the chart and the template files (`EMB_CHART_PDF=<file>` writes the chart).
- The review of P31: `crates/emb-app/src/blend_seq.rs` tries random commands on blends in the program (60 rows of commands in each test run; `cargo test --release -p emb-app -- blend_seq --ignored --nocapture` tries 3,000). A new command that cuts, copies or changes objects goes in its list.

## Sew-out kits

- The sew-out kit of P17 is `out/p17-sewout` (not in the repository); `tools/make-sewout-kit.py` makes it from the fonts and the corpus designs (`shaped-text`, `content-families`, `content-clipart`, `embroidery-fonts-8`), and test sheets at the end of the columns of a font and above it (`large/`, ADR 0120).
- `tools/make-sewout-session.py` puts the designs of the kits that are still needed in one folder for a session, with a number in the order to sew them and a short list.
- Make it again after a change of the fonts, and change its checklist text in the tool.
- The kits of P20, P21, P22 and P23 are made by `tools/make-sewout-kit-p20.py`, `-p21.py`, `-p22.py` (the swatches of the satin lean and of the overlap of bands, from the corpus design `satin-lean-bands` with `emb-cli swatch`), `-p23.py`, `-p25.py` (the patches of the corpus design `stitch-control` and a sheet of swatches for each setting that is one number), `-p26.py` (seven small DST files for a Tajima, one for each function at a stitch, from the corpus design `stitch-functions`) and `-p29.py` (six small DST files of appliqué with the frame-out and each cover, from the corpus design `applique-steps`; it checks that no file reaches more than 46 mm from its middle); each kit goes to `out/p<phase>-sewout`.
- Section 2 of `docs/design/open-work.md` says which sew-outs are needed (the owner's question of 2026-12-16): only what thread and fabric do and the 3D view does not show. The needed designs of a session go to one numbered folder (`out/topaz20-sewout-<date>`).
- `p34_stone_shapes.rs` writes one picture of all stone shapes, flat, in 3D and tilted, to the file in `EMB_STONE_PICTURE`.
