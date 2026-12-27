# ADR 0292: Oval baselines, upright letters and text that fits in a length

Date: 2026-12-27 · Status: Accepted (P27 Milestone 2).

## Context

Text could stand on a line, an arc or a circle, and each letter turned with
the baseline. A long name got a smaller height by hand, or by the width of
Team Names. A name in a field of 90 mm needs a way that keeps the letters
sewable.

## Decision

- **Oval** (`Baseline::Oval`): two radii, the direction and a tilt. The
  distances go along the oval (Simpson's rule and Newton's method, no
  table), so the spaces between the letters are the same in each part of it.
  With two equal radii it is the circle, to the bit of the angle.
- **Upright letters** (`Lettering::upright`): the frame of a letter only
  moves. The letters step along the baseline until the next one is beside or
  above the letter before, so they do not touch on a steep slope.
- **Fit** (`Lettering::fit`): each line gets a length, measured on its
  stitches (with no side space of the first and the last letter). The user
  selects what changes first. The limits:
  - the space between the letters gets at most 3.5 % of the height smaller
    than the space of the font, and less if two letters are near to each
    other (their real shapes, ADR 0298);
  - the width goes from 70 % to 160 % of the width of the lettering;
  - the size stays in the size range of the font.
  A way at its limit gives the rest to the next way. A text that does not
  fit with all three gets smaller than the size range: it always fits, and
  the design check says that the letters are too small. The user sees a
  warning and not a text that is too long for its field.
- `Lettering::lines` keeps the size of each line that a fit changed, for the
  panel, the check and the shapes that a user keeps. The layout makes it.
- Stacked text and lettering from shapes have no fit.

## Consequences

`Lettering::height_mm` is the height that the user sets, also when a fit
makes a line smaller. Code that needs the height of the sewn letters uses
`Lettering::line_size`.
