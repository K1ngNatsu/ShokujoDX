# ADR 0263: Test swatches and the sew-out kit of stitch control

Date: 2026-12-26 · Status: Accepted (P25 Milestone 7).

## Context

The settings of P25 need a value for each fabric and thread. The test
swatches (ADR 0170) find such a value, but they knew only the settings of
before.

## Decision

1. `SwatchSetting` gets eight settings: the distance of a run from its
   curve, the random part of the rows, the pull in percent, the overlap of
   the parts of a satin fill, the spacing for the thread, the short stitches,
   the longest point of a mitre and the overlap of a lap. These are the
   settings that are one number and whose effect shows in a small patch.
2. The lists (own layers, the offset list, the table of the spacing) are not
   in it: they are not one number. The lock stitches are not in it: they are a
   machine function, not a setting of the stitches.
3. The window, `emb-cli swatch` and the MCP tool take their list from
   `SwatchSetting::ALL`; the unit of a value is `SwatchSetting::unit`.
4. The corpus design `stitch-control` has a patch for each setting of P25.
   `tools/make-sewout-kit-p25.py` makes the kit `out/p25-sewout` (not in the
   repository) from it: the design, eight sheets of swatches and a checklist.

## Consequences

- The labels in percent use the percent sign of the label font; a test looks
  for each sign in the font.
- The golden test and the bench of the travel that shows look at the corpus
  design, so a change of a setting of P25 shows there.
