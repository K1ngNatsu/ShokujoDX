# ADR 0202: Trace keeps small round corners

Date: 2026-12-10 · Status: Accepted (the owner's request of 2026-12-10:
the fifth of five fixes of the picture tools).

## Context

Trace keeps a long run of pixel sides in one direction as a straight
side, and the curves next to it start in its direction (ADR 0196). At a
round corner of radius `r` pixels, a straight side goes on into the
curve while the pixel row of the curve is the same: about `√r` pixels.
The rest of the corner, between the two straight sides, is a short
staircase. It is within the tolerance of its chord, so it became one
line: a 45° cut, with a kink of 45° at each end.

A square of 40 pixels with round corners, traced with the default
settings:

| Radius, px | Before |
|---|---|
| 1.5 or less | A sharp corner (right: the pixels show no curve) |
| 2 and 3 | Two sharp corners 1 pixel apart |
| 4 to 8 | One 45° cut of 2.8 to 7.1 pixels |
| more | A curve |

In the tester pictures, the plates of three icons and the corners of the
letters of a logo had round corners and became 45° cuts.

## Decision

Between two straight sides at a right angle, a staircase that goes only
along the two sides, at most `ROUND_MAX_PX` (8) pixels from their corner
on each side, is a round corner (`autotrace::round_corner`):

- Its radius is `r` with `r - √r` = the size of the staircase on that
  side (a staircase of 5 pixels: about 7.8). The straight sides end `r`
  from their corner; each side gives at most half of its length.
- The corner is a cubic curve with the handles of a quarter circle
  (`ROUND_HANDLE`, 0.5523 of `r`), so the outline has no kink.
- It is used only if the curve is within the tolerance of the chain
  (`ROUND_FIT_MIN` 0.5 to `ROUND_FIT_MAX` 0.8 pixels) from the middle of
  each pixel side of the staircase; else the corner is as before.
- A loop that starts on a straight side can start at the end of its last
  round corner (`piece` gives its start point).

## Consequences

- The plates of the three icons and the letters of the logo have round
  corners, as in the pictures. Sharp corners (the letter F of an icon,
  the corners of a box) stay sharp.
- In pixels, a 45° cut of up to about 6 pixels is the same as a round
  corner, so it becomes round. A longer cut stays straight.
- A radius of 2 or 3 pixels is still two sharp corners 1 pixel apart:
  the corner finder marks them before the straight sides are found.
- Picture to Design gives the same objects and trims on the eleven
  tester pictures (the stitches change by less than 0.5 %). The picture
  bench does not change.
- Test: `autotrace::tests::small_round_corners_stay_round` (radii 4 to
  8: no kink, and within 0.6 pixels of the round square; a cut of 12
  pixels stays a line). With no round corners it fails (a kink of 45°).
