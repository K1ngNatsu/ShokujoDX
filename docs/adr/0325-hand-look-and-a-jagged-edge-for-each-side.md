# ADR 0325: The parts of the hand look, and a jagged edge for each side

Date: 2026-12-27 · Status: Accepted (P31 Milestone 6).

## Context

The hand-stitch effect had one value: each needle point moves by up to this
much in a random direction. The jagged edge had one value for both sides.

## Decision

- `HandLook` (`emb_model::cord`) goes with `hand_mm` on lines, columns and
  fills. `along_mm` moves the needle points along their stitches (at most
  40 % of the shorter stitch beside the point, so no stitch goes back),
  `across_mm` moves them across, and `thick_percent` of the stitches of 1 mm
  or more sew three times (`Run::times`; travel stays thin). `look` is the
  number of the random look.
- `jagged_b_mm` on columns and fills is the jagged edge of rail B or of the
  far end of the rows. `None` is as the other side. The sides change places
  with the pull compensation of side B when an object is mirrored or its
  sides are swapped.
- All random amounts come from the index of the point and a fixed seed, so
  the same object always sews the same way (ADR 0003).

## Consequences

- `hand_mm` stays as it was, with the same stitches.
- The parts of the look do not move the points of stitches that repeat (bean
  stitches): their needle holes stay together. `hand_mm` still does.
- Thicker stitches do not go with a line style that repeats its stitches.
- Ink/Stitch has none of this: a warning on writing.
- File version 2 with a value that changes the stitches (ADR 0281).
