# Probes and sew-out kits

This file has the notes of one area of the project. The probes of the audits and the sew-out kits. The golden tests are in `CLAUDE.md`. The rules for all work and the index of all the notes are in `CLAUDE.md` (ADR 0237).

## Probes

- The audit of P22 (the roadmap): the probes are `crates/emb-cli/tests/p22_probe.rs` (`cargo test --release -p emb-cli --test p22_probe -- --ignored --nocapture probe_p22`, each case in a process of its own).
- The audit of P24: the probes are `crates/emb-cli/tests/p24_probe.rs` (`cargo test --release -p emb-cli --test p24_probe -- --ignored --exact --nocapture probe_p24_<case>`).

## Sew-out kits

- The sew-out kit of P17 is `out/p17-sewout` (not in the repository); `tools/make-sewout-kit.py` makes it from the fonts and the corpus designs (`shaped-text`, `content-families`, `content-clipart`, `embroidery-fonts-8`), and test sheets at the end of the columns of a font and above it (`large/`, ADR 0120).
- Make it again after a change of the fonts, and change its checklist text in the tool.
