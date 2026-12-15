# ADR 0230: Sketch drags keep the far parts

Date: 2026-12-15 · Status: Accepted (the owner's report of 2026-12-15).
Changes ADR 0068 (point 5) and ADR 0229 (point 1).

## Context

The owner reported that a drag of a sketch with few constraints, made
to hold a shape before the dimensions, can make all the lines one line,
and that it is not clear where a drag goes. The solve of a drag gave the
smallest change of all the points together (the smallest step of
ADR 0068). With a shape whose size and turn are free, that change turns
the shape and makes it thin, not larger: a corner of a rectangle at an
angle (perpendicular and parallel sides) dragged 36 mm made a rectangle
of 2.8 mm that had turned 29°. Over many frames of a drag, the turn adds
up. A polygon on a construction circle folded its sides back and forth
onto one line, and a slot dragged at one end became a line with radius
0\. A probe of the drawing tools found 24 such drags in 308.

## Decision

1. **The far parts stay first** (`drag::keep_levels`). The parts of a
   sketch are its curves and the points on no curve. Two parts are next
   to each other when they share a point or a constraint. A part with a
   dragged point is at step 0, a part next to one at step 1, and so on.
   The solve of a drag first keeps the parts at step 1 or more:
   - a line keeps its straight line (its ends can slide along it);
   - a circle or an arc keeps its center and radius (its ends can slide
     on it);
   - a spline piece and a point keep all their points.
2. **Then less.** If that does not solve or does not pass the checks of
   ADR 0229, the next level keeps less. The levels are:
   - the lines keep only their directions (only the lines whose
     direction a constraint sets: horizontal, vertical, parallel,
     perpendicular, collinear, angle);
   - the lines are free;
   - only the centers of circles and arcs (and the points on no curve)
     stay.
   The same four levels then come for step 2, then for step 3. A level
   that keeps the same as the level before is not tried. Last, the drag
   keeps nothing (the drag of ADR 0229, with its steps).
3. **A held part is not a variable.** A point that the level holds (on
   two kept lines that cross, a kept center, a point on no curve, a
   point of a kept spline piece) and a kept radius are not variables of
   the solve. An equation of only such variables must
   be true, else the level fails at once. A level that keeps parts stops
   after 64 Newton steps, or when its error goes down less than 5 % in 50
   (`DRAG_STEP`).
4. The Move, Rotate and Scale tools (`transform_parts`) drag in the
   same way.
5. The copies of an associative pattern (ADR 0231) are at the step of
   the curve that they copy, so a level does not hold a copy that must
   follow its source.

## Consequences

- A corner of a rectangle at an angle drags its two sides; the opposite
  corner stays and the rectangle does not turn. A rectangle from its
  center grows round its center. A polygon on a construction circle
  turns and grows round its center and stays regular. A slot dragged by
  the center of one end turns round its other end and keeps its width.
  A point with no constraints moves alone, as before. Tests:
  `a_corner_of_a_loose_rectangle_drags_its_two_sides`,
  `a_rectangle_from_its_center_grows_round_its_center`,
  `a_polygon_turns_and_grows_round_its_center`,
  `a_slot_dragged_at_one_end_keeps_its_width`,
  `a_free_point_moves_alone`.
- A corner dragged across the opposite side turns the rectangle over
  (its mirror image), as in the reference CAD program. A drag that makes
  a curve a point still stops (ADR 0225).
- A level that does not solve costs a short solve. The drag of the end
  of a chain of 200 lines with a fixed start goes from 7 ms to 12 ms in a
  release build (the limit of the test is 20 ms); the fuzz test of the
  robustness plan goes from 6 s to 9 s in a debug build.
- This is our own rule, not a port. The idea that a drag changes the
  geometry far from the pointer the least is common in CAD programs; we
  have read no code of one.

## Audit (2026-12-15)

- A tie of a pattern put the copies at the step of each curve at its
  source points, so the other sides of a rectangle with a pattern of one
  side were at step 0 with the corner, and no level kept a part. Now a
  pattern record ties only its own curves (the source and the copies)
  to one step. Test:
  `a_rectangle_with_a_pattern_of_a_side_drags_its_two_sides`.
- The steps are counted on a graph with a node for each part and a
  node for each shared point, constraint and pattern, so a point or a
  constraint of n parts gives n edges, not n² (a circular pattern of
  400 spokes round a center gave 64 million).
- The check of the equations made again at the result fails the solve
  when an equation of held values only is not true (before, the check
  was skipped).
- `a_polygon_turns_and_grows_round_its_center` also checks that the
  corner gets to the pointer and that all constraints are true.
