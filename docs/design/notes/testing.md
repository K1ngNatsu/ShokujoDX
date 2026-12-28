# Probes and sew-out kits

This file has the notes of one area of the project. The probes of the audits and the sew-out kits. The golden tests are in `CLAUDE.md`. The rules for all work and the index of all the notes are in `CLAUDE.md` (ADR 0237).

## Probes

- The audit of P22 (the roadmap): the probes are `crates/emb-cli/tests/p22_probe.rs` (`cargo test --release -p emb-cli --test p22_probe -- --ignored --nocapture probe_p22`, each case in a process of its own).
- The audit of P24: the probes are `crates/emb-cli/tests/p24_probe.rs` (`cargo test --release -p emb-cli --test p24_probe -- --ignored --exact --nocapture probe_p24_<case>`).
- The audit of P27 (the roadmap): the probe is `crates/emb-cli/tests/p27_probe.rs`; its tests run with all the others, and the ignored ones write 3D pictures of words (`EMB_P27_PICTURES=<folder>`).
- The audit of P25 (the roadmap): the probe is `crates/emb-cli/tests/p25_probe.rs` (`cargo test --release -p emb-cli --test p25_probe -- --ignored --nocapture probe_p25_settings`; `PROBE_N` is the number of random designs, and `PROBE_SEED=<n>` with `probe_p25_one` shows one). A new setting of the stitches goes in its random values.
- The audit of P26: `crates/emb-cli/tests/p26_probe.rs` tries random designs with objects in objects, branches and functions at stitches (12 of them in each test run; `P26_PROBE=1500 cargo test --release -p emb-cli --test p26_probe` tries more). A new `FunctionKind` goes in its `change`.
- The audit of P33, second part: `crates/emb-cli/tests/p33b_probe.rs` (`cargo test --release -p emb-cli --test p33b_probe -- --ignored --nocapture probe_p33b_settings`; `P33B_N` is the number of random designs). A new file setting goes in its `settings`. `probe_p33b_hashes` compares the bytes of two commits (`machine-files.md`).
- The audit of P29: `crates/emb-cli/tests/p29_probe.rs` tries random appliqués with random and wrong settings (`P29_PROBE=<number>`), and its ignored test `old_designs` writes random old designs to compare two versions of `emb-cli`; `p29_files.rs` reads the frame-out back from each format. `crates/emb-app/src/p29_probe.rs` tries many large pictures (`P29_PICTURES=<number>`).
- The review of P31: `crates/emb-app/src/blend_seq.rs` tries random commands on blends in the program (60 rows of commands in each test run; `cargo test --release -p emb-app -- blend_seq --ignored --nocapture` tries 3,000). A new command that cuts, copies or changes objects goes in its list.

## Sew-out kits

- The sew-out kit of P17 is `out/p17-sewout` (not in the repository); `tools/make-sewout-kit.py` makes it from the fonts and the corpus designs (`shaped-text`, `content-families`, `content-clipart`, `embroidery-fonts-8`), and test sheets at the end of the columns of a font and above it (`large/`, ADR 0120).
- `tools/make-sewout-session.py` puts the designs of the kits that are still needed in one folder for a session, with a number in the order to sew them and a short list.
- Make it again after a change of the fonts, and change its checklist text in the tool.
- The kits of P20, P21, P22 and P23 are made by `tools/make-sewout-kit-p20.py`, `-p21.py`, `-p22.py` (the swatches of the satin lean and of the overlap of bands, from the corpus design `satin-lean-bands` with `emb-cli swatch`), `-p23.py`, `-p25.py` (the patches of the corpus design `stitch-control` and a sheet of swatches for each setting that is one number), `-p26.py` (seven small DST files for a Tajima, one for each function at a stitch, from the corpus design `stitch-functions`) and `-p29.py` (six small DST files of appliqué with the frame-out and each cover, from the corpus design `applique-steps`; it checks that no file reaches more than 46 mm from its middle); each kit goes to `out/p<phase>-sewout`.
- Section 2 of `docs/design/open-work.md` says which sew-outs are needed (the owner's question of 2026-12-16): only what thread and fabric do and the 3D view does not show. The needed designs of a session go to one numbered folder (`out/topaz20-sewout-<date>`).
- Old monograms, name sheets and typed keys against an earlier commit: `crates/emb-cli/tests/p32_old_designs.rs` writes the hashes to the file in `EMB_OLD_DESIGNS`, or compares with it when it is there (as `p27_old_designs.rs` with `EMB_OLD_LETTERS`).
