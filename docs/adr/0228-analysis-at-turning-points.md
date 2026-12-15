# ADR 0228: The sketch analysis at turning points

Date: 2026-12-14 · Status: Accepted (the sketch robustness plan,
Milestone 5; `docs/design/sketch-robustness-plan.md`). Changes ADR 0068
(point 6).

## Context

The analysis reads the rank of the rows of the Jacobian at the sketch as
it is. Where a constraint is at a turning point along a free motion,
that motion does not change it to first order. Two cases of the plan:

- g: a line turns round its fixed end, and a point on it is 10 mm from
  a fixed point, at the foot of the perpendicular. The line can turn
  (one way), but the analysis showed its free end and the line fixed
  (green), and a drag moved them.
- a: a half circle with its ends fixed. The center on the chord is a
  turning point of the radius: the analysis called a radius dimension
  "repeated", and a new radius did not solve (the solver had no
  direction to move the center off the chord).

## Decision

1. **A short step along the free motions.** For a group with free
   motions and fixed variables (at most 400 variables), the analysis
   takes a direction in the null space of its rows (a vector of weights
   from the golden ratio, less its part in the row basis), steps
   10⁻⁴ of the largest coordinate (at least 1 mm) along it, and solves
   back onto the equations of the group. If the rank there is the same,
   a variable is fixed only if it is fixed at both places. There, a
   variable is free if more than 10⁻¹² of it (squared) is out of the
   span of the rows (`NEARBY_FREE`): along a motion that was a turning
   point, a part moves in proportion to the step, so about 10⁻⁸ of it is
   out of the span.
2. **Half circles.** An arc with a driving radius or diameter whose
   center is on its chord (within 10⁻⁹ of the radius) is read with its
   center 10⁻³ of the radius off the chord, to the side away from the
   arc (so the arc stays a cap over its chord when it grows). A solve
   whose dimension asks such an arc for another radius starts there.
3. Ported from SolidCraft (MIT OR Apache-2.0),
   `crates/sketch/src/solver.rs` (`Nearby::determined`, `NEARBY_STEP`,
   `NEARBY_ITERS`, `chord_arcs`, `lifted_pose`, `nudge_arc_centres`,
   `ARC_LIFT`, `CHORD_TOL`), commit
   `614710fde88ceef857150bfd9dd4f3b49eb6ce0f`. Changed: the step goes
   back with our solver (not 8 Gauss-Newton steps), the null-space
   direction comes from our row basis, and a center that several arcs
   share gets the sum of their lifts.

## Consequences

- Case g: the end and the line show free (blue), and a drag turns the
  line. Case a: the radius is not repeated, and it goes from 10 to
  15 mm with the center 11.18 mm off the chord.
- The analysis of a group with fixed parts and free motions costs about
  two times as much (a second row basis and a solve): a chain of 190
  lines (380 variables) takes 31 ms in place of 15 ms (release build).
  The chain of 200 lines has 402 variables in one group, more than the
  limit, so its analysis does not change (18 ms).
- Case d of the plan stays: a point at the foot of a perpendicular,
  where the constraints allow one place only, is a single solution at a
  turning point. A first-order analysis does not see it: the analysis
  gives 1 free motion and calls the distance repeated.

## Audit (2026-12-14)

The probe still counts points that the analysis shows fixed and that a
drag of 0.5 mm moves (435 in 1,000 seeds). In the sketch that the audit
looked at, the analysis is right to first order: a held move of such a
point does not solve. But a second exact solution is 0.34 mm away, and
the equations stay below 10⁻⁶ mm on the way to it. The sketch is almost
singular: the rank test (10⁻⁷ of the length of a row) counts a very
small singular value as rank. With a test of 10⁻⁵ the sketch has 2 more
free motions. A looser test would change the colors of all sketches, so
it is left for later (`docs/design/open-work.md`).
