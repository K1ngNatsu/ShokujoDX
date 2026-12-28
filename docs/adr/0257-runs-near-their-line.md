# ADR 0257: Runs that stay near their line, and patterns of stitches

Date: 2026-12-26 · Status: Accepted (P25 Milestone 1).

## Context

A run had one stitch length. On a tight curve its stitches cut the corner:
round a circle of 3 mm, a stitch of 2.5 mm is 0.27 mm from the line. The
user could only make all stitches of the line shorter. The bean stitch had
one count (3), but the engine sews up to 9. The sculpture run had one
pattern. P25 also adds many settings to the project file, and an older
program drops a setting that it does not know, with no message.

## Decision

1. **The file version stays 1.** Each setting of P25 is a field with a
   default that is not in the file. An older program opens the design and
   sews it with the default stitches: the objects, their places and their
   colors are right. A newer version number would make the full design
   unreadable for a small difference. A design needs a newer version only
   when an older program would sew something wrong or lose an object.
2. **`RunningParams::curve_gap_mm`** is the largest distance of a stitch
   from the line (0: off, the stitches of before to the bit). A chord of a
   circle of radius r that is g from it has the length 2·√(2·r·g). The
   curve at a place is the turn of the line over 1.2 mm round it (with its
   sign, so the small steps of a traced line cancel), and the stitch length
   there is the smaller of the set length and the chord. The length changes
   by at most 0.5 mm for each mm of line. The needle points lie at even
   parts of the integral of 1 / length, so they are the same from both ends.
   Then each stitch is measured against its line, and one that is too far is
   halved. No step is shorter than 0.5 mm.
3. **The line is flattened finer** for a gap (a tenth of it): with the
   normal 0.05 mm, the line itself would use half of a gap of 0.1 mm, and
   each point of a circle of less than 1.5 mm would count as a corner.
4. The setting is for plain lines, backstitch and stem stitch (a stitch of
   these goes over two steps), sculpture runs, networks (redwork and
   branching) and ripples. Manual lines, motif runs, borders, cording,
   appliqué and underlay do not use it.
5. **`RunningParams::sculpt`** is the pattern of a sculpture run: two kinds
   of stitches, each with a length, how many times it sews and how many come
   in a row. Between two corners the pattern starts again, and all its
   stitches get longer or shorter by the same part, so that a whole number
   fits (the number whose length is nearest, as a ratio). With none, the
   run has the triple and single stitches of before.
6. `Run::times` has the number of times of each segment, and the plan turns
   it round with the points, as the marks of travel: the plan chooses the
   direction and the start after the points are made.
7. **Bean stitch**: a list from 1× to 9× in place of the box **Triple**.
8. Ink/Stitch files: `running_stitch_tolerance_mm` is the curve gap, only
   when the file has it, so a file without it reads as before. Lists of
   stitch lengths and of bean stitches with two kinds of stitches are a
   pattern, in both directions.

## Consequences

- A run round circles from 0.8 mm to 40 mm stays within gaps of 0.05 to
  0.2 mm (`a_run_round_a_small_circle_stays_near_its_line`), with at most
  about 1.4 times the fewest stitches.
- Round a curve of less than about 0.3 mm the gap can be larger, because no
  step is shorter than 0.5 mm.
- A backstitch still cuts a corner when the corner is the middle of one of
  its stitches, as before.
