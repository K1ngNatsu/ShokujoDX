# ADR 0205: Round corners at each place on the pixel grid

Date: 2026-12-10 · Status: Accepted (the owner's request of 2026-12-10:
the sixth to eighth of eight improvements of the picture tools, the
corners of Trace).

## Context

Trace keeps a small round corner between two straight sides round (ADR
0202). Its test has the round square at one place on the pixel grid. A
measure at 16 places (steps of a quarter pixel) gave other numbers: of the
round corners with a radius of 4, 5, 6, 12 and 14 pixels, 1, 8, 12, 7 and
0 of 16 were round, with no kink of more than 10°. The causes:

- **The corner finder.** The turn over 4 pixel sides at a round corner of
  4 to 6 pixels is almost a right angle. At some places on the grid, the
  corner finder marked it as a sharp corner before the straight sides
  were found, so no round corner was tried.
- **The size.** A round corner was at most 8 pixels on a side. A larger
  staircase was a curve of its own, and the averaging of the points made
  a short one a line (a cut). In a tester logo, a side of the Z has a step
  of anti-aliasing 9 pixels from its corner, so the corner became a cut.
- **The fit.** The curve had to be within the tolerance of the chain (0.8
  pixels) of the middle of each pixel side. The middle of a side is up to
  half a pixel from the curve, and anti-aliasing adds steps: three round
  corners of the i of the logo were 0.88 to 1.03 pixels away.

What the pixels cannot tell (measured at 64 places on the grid):

- A round corner of 2 or 3 pixels is a step of one pixel: the same as a
  sharp corner with one pixel of anti-aliasing.
- A 45° cut of 3 or 4 pixels has the same staircase as a round corner of
  4 to 6 pixels. A round corner of up to 9 pixels has at most 8 runs of one
  side in a row; a cut of 6 pixels or more has at least 10.
- A round joint between a straight side and a slanted side turns less: at
  the ends of the diagonal of the Z (a turn of 33°), a round joint is 4 %
  of its radius from a sharp one, less than half a pixel.

## Decision

- `autotrace::drop_round_corners`: a corner that the corner finder marks
  is not a corner if it is in the staircase between two straight sides at
  a right angle whose round corner fits, with a staircase of at least
  `ROUND_DROP_MIN_PX` (2) pixels on each side. A step of one pixel stays a
  sharp corner.
- `ROUND_MAX_PX` is 12 (from 8).
- The fit limit is the tolerance of the chain and `ROUND_FIT_MORE` (0.25
  pixels), from `ROUND_FIT_MIN` (0.5) to `ROUND_FIT_MAX` (1.05).
- A staircase with more than `ROUND_SINGLE_RUNS_MAX` (8) runs of one side
  in a row is a 45° cut, not a round corner.
- Left as they are: round corners of 2 and 3 pixels (sharp), cuts of 3
  and 4 pixels (round), and joints with slanted sides.

## Consequences

- At 16 places on the grid, round corners of 4, 5, 6, 8 and 10 pixels are
  round at 5, 16, 16, 16 and 16 places (from 1, 8, 12, 16 and 16), of 12
  and 14 pixels at 11 and 12 (from 7 and 0). Sharp corners, and cuts of 1
  to 3 pixels, trace as before. A cut of 5 pixels is straight at 13 of 16
  places, of 6 pixels or more at each place. With no limit of the runs of
  one side, the size and the fit of now make the cuts of 5 and 6 pixels
  round (0 and 1 of 16 straight).
- The tester logo: the twelve right-angle corners of its "Zi" are round
  (four were cuts). An icon: the corners of its frame are round, and the
  sharp corners of its character stay sharp.
- Picture to Design gives the same objects and trims on the eleven tester
  pictures and the two logos; the stitches change by less than 0.4 %.
- The corpus design `autotrace`: the hole of its ring (a circle of a
  radius of 14 pixels) is four quarter curves (before: an octagon with
  straight sides of 8 pixels). The fill sews 2700 stitches (before: 2666;
  the golden snapshot changed), and its travel is 149 mm (before: 102 mm;
  the snapshot of travel that shows changed), all under its rows (0 mm
  shows, as before).
- Tests: `autotrace::tests::round_corners_are_round_at_each_place_on_the_grid`
  (it fails with the code of before: a kink of 56° at a radius of 5) and
  `small_round_corners_stay_round` (a radius of 7 and a cut of 5 pixels).
