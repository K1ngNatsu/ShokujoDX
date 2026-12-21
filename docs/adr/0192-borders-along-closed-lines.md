# ADR 0192: Borders along closed lines

Date: 2026-12-09 · Status: Accepted (the owner's report of 2026-12-09).
Changed by ADR 0247 (the rung of a corner and the start of the rails).

## Context

The owner added a satin border with **Border Trace** round a logo of an
odd shape. The edges of the border were rough: they did not follow the
edge of the shape.

A border trace (ADR 0025) is a running line with a width (`LineBorder`):
the edge of the traced area moved out by the middle of the border. The
stitch engine sewed it with `SatinGeometry::from_centerline`, which moves
each point of the line by half the width along the bisector of its
corner. That is correct for a smooth line, but:

- where the line bends tighter than half the width (the inside of each
  round corner of a border outside the shape), the points of the inner
  rail go past each other, so the rail goes back and forth;
- where the line has small steps (the edge of a shape traced from a
  picture), each step is a corner: the mitre of each step is a spike in
  the rails, and a rung at each step turns the stitches.

A probe with a shape traced on a grid of 0.25 mm and a border of 3 mm (no
pull compensation, no underlay): needle points up to 1.4 mm from the edge
where they must be, and 274 stitches that crossed the stitch before them.

## Decision

1. **The rails of a closed line are offsets of the line.**
   `SatinGeometry::from_closed_centerline` makes the area of the closed
   line, moves its edge out and in by half the width (round joins, exact
   at curves and steps) and takes the two edges as the rails, the same
   way round as the line, rail B on its left as with `from_centerline`.
2. **Mitres only at corners.** A corner turns more than about 18° and
   its sides are at least half the width long (a small step or the short
   sides of a curve are not corners). The rail on the outside of a corner
   gets the mitre point when the sides are longer than the reach of the
   mitre (`mitre_wedges`, cut off at `MAX_MITER` half widths): a square
   border has sharp corners, and a border inside a shape covers its
   corners.
3. **Rungs.** Each corner of a rail has a rung along its bisector to the
   other rail: from corner to corner at a mitre, and to the middle of the
   curve round a sharp point. Between the corners, the outside rail (the
   longer one) has rungs at even steps of at most 2 mm to the nearest
   point of the other rail, but not along the turn before a corner: the
   column goes from the last step rung to the rung of the corner, so the
   stitches turn a little at a time and do not all go into one point (a
   fan of many needle points in one place, and with pull compensation a
   star of stitches past it). Only one rail has the steps, because the
   column has a pair of needle points at each rung: else a pattern with
   a large spacing (E stitch) gets its stitches nearer together.
4. **The turn before a corner** (the owner's request of 2026-12-10: the
   stitches turned in a short length, with a clear line where the turn
   started). Round a corner, the outside rail is longer than the inside
   rail by about the width times the tangent of half the turn (at most
   `MAX_MITER`). The turn starts where the inside rail is `corner_turn`
   (1.5) times that length from the corner, on each side of it. Along the
   turn, the outside rail goes at most 1 + 1 / 1.5 times as far as the
   inside rail, at the same rate all along, so the density stays almost
   the same. At a right angle of a 3 mm border, the turn starts 4.5 mm
   from the inside corner. A longer turn (2 or 3 times) was tried: the
   stitches lean along most of a side, as before this ADR.

   The value is a setting of each border (the owner's request of
   2026-12-10): `LineBorder::corner_turn`, from 0 to `MAX_TURN` (4),
   with `DEFAULT_TURN` (1.5). The properties of a line with a width show
   it as the **Corner turn** slider under **Corners**, for mitre corners
   only. With 0 the stitches turn at the corner (several rungs go into
   the inside corner). A file does not keep the default, so the files of
   earlier versions read as before. The Ink/Stitch writer warns for a
   value that is not the default (Ink/Stitch turns the stitches of a
   column in its own way).
5. **Order.** The rungs are put in order along rail A, and the longest
   chain of them that goes on along rail B is kept (a rung round the
   start of the rings goes back, and one bad rung does not stop the
   others). Rungs to one point go on by 0.001 mm from it, so the column
   (which takes a rung only if it goes on along both rails) keeps them.
6. **Where.** `border_runs` (a line with a width) uses it for each closed
   subpath with mitre corners: the borders of Border Trace, of Offsets,
   and a closed line with a column outline. Cap and lap corners, open
   lines, and a closed line whose band is not one ring (the line crosses
   itself, it splits when moved in, or it closes round a hole when moved
   out) keep `from_centerline`. Specks of area under 0.05 mm² where round
   joins meet are not parts or holes.

The same probe: every needle point within 0.02 mm of the outer edge and
within 0.25 mm of the inner edge, and no stitch that crosses (with the
usual pull compensation and underlay: 1, before 249). A star with sharp
points and round dips: the outer edge within 0.02 mm (before: up to
0.8 mm), and no stitch that crosses (before: 183). The satin frame of the
corpus design `borders` had its stitches at a slant along each side; now
they are square to the side and turn round each corner.

## Consequences

- Designs with a closed line with a width sew differently (the corpus
  designs with border traces and borders); the golden snapshots changed.
- The border of a sharp point covers the point of the shape: the inner
  edge is 0.4 mm inside the edge of the shape, and inside a sharp point
  that edge comes to a point farther in.
- Where a bay of the shape is narrower than the border, the outer edge
  comes to a point and the border fills the bay.
