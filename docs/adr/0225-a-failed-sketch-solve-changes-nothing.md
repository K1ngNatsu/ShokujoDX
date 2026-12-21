# ADR 0225: A failed sketch solve changes nothing

Date: 2026-12-14 · Status: Accepted (the sketch robustness plan,
Milestone 2, with decision A of the owner;
`docs/design/sketch-robustness-plan.md`). Changes ADR 0068 (solver) and
ADR 0069 (sketch mode). Changed by ADR 0226 and ADR 0229.

## Context

A solve that did not converge kept its best values. A triangle that got
lengths of 10, 10 and 30 mm stayed flat (its three corners on one
line), and a drag of an arm out of its reach left its lengths 45 mm
wrong. The objects made from the sketch were made again from that shape
(ADR 0076). `AppState::edit_sketch` did not read the report of the
solve, so the user saw no message; only Undo helped. The fuzz test of
ADR 0224 also found a solve that said "converged" with an equation of
0.55 mm: a circle that touches an arc got a radius below 0, and the
sketch keeps radii above 0.

## Decision

1. **A group that fails gets back its values.** `Sketch::solve` solves
   each group of equations that share variables. A group that does not
   converge, or whose values are not numbers, gets back the values that
   it had before the solve. `SolveReport` names the constraints that
   were not true where the group stopped (`failing`) and says that the
   values went back (`restored`).
2. **A solve that collapses fails.** A solve that makes a line or a
   radius of 10⁻³ mm or more less than 10⁻⁵ mm made a curve a point; a
   solve that moves a point more than 1,000 times the size of the sketch
   (with its largest value) threw it to a far solution. The groups of
   that curve or point get back their values, and the report says which
   (`collapse`). Ported from SolidCraft (MIT OR Apache-2.0),
   `crates/engine/src/cmd/sketch.rs` (`shrunk`, `flung`), commit
   `614710fde88ceef857150bfd9dd4f3b49eb6ce0f`.
3. **A radius stays above 0.** A group that converges with a radius
   below 0 solves again from the radius above 0, one time; if that does
   not give a radius above 0, the group failed.
4. **A solve that stalls stops.** A group stops when, over its last 20
   steps, its sum of squares went down by at most 10⁻⁵ of itself while
   its largest equation is more than 10⁻⁴ mm. Ported from SolidCraft
   (`STALL_ITERS`, `STALL_DECREASE`, `STALL_RESIDUAL` in
   `crates/sketch/src/solver.rs`, the same commit). A conflict that ran
   500 steps now stops after about 20.
5. **A drag that fails changes nothing.** `Sketch::drag_points` keeps the
   sketch as it was when neither the solve with the points held nor the
   weighted solve succeeds.
6. **A change that does not solve is refused** (decision A of the
   owner). `Sketch::solve_change(before)` solves after a change; if the
   solve collapses, or a constraint is not true after it that was true
   in `before` (or is new), the sketch is `before` again and the result
   is a `Refusal` (the constraints that cannot all be true, or the
   collapse). Constraints that were not true in `before` (a sketch of an
   older file with a conflict) do not refuse a change. `Sketch::untrue`
   lists the constraints whose equations are larger than 10⁻⁶.
7. **The app.** `AppState::edit_sketch` and `try_edit_sketch` make the
   change on a copy and call `solve_change`. A refused change makes no
   undo step and does not change the design; the message says
   "Not changed: these constraints cannot all be true: …" (with the
   constraints and their values), or that the constraints would make a
   curve a point, or that they have no solution near the shape. A drag
   stays at the last place that solved, with the message "The
   constraints do not let it go further." The Parameters window shows
   the refusal as its error; a template parameter with which the sketch
   does not solve is `ExprError::NoSolution`
   (`Design::set_sketch_parameter`).
8. **Conflicts in older sketches.** The analysis that the app shows also
   calls a constraint that is not true a conflict, where its row adds
   rank (the triangle above). Relax removes such constraints too.
   `Sketch::analyze` itself does not: it also runs on sketches that are
   not solved yet (automatic dimensions add constraints that are almost
   true).
9. Horizontal and vertical stay differences of coordinates (as in
   SolidCraft for lines with ends); the check of point 2 catches a line
   that they shrink.

## Consequences

- A sketch in the program is always solved, so the objects made from it
  come from a solved shape. Red constraints can come only from files of
  older versions; Relax is for them.
- The test `a_conflict_is_named` solves its rectangle first: a failed
  solve of a rectangle that was not solved left it as it was.
- The fuzz test asserts that a solve never makes a true constraint
  untrue, and that a refused change gives back the sketch as it was.
- Milestone 3 gives the refusal the smallest set of constraints that
  conflict, and shows them on the canvas.

## Audit (2026-12-14)

- A group of an older file that does not solve made each report "not
  converged". So a drag anywhere in such a sketch stopped, and the fold
  check and the steps of a value edit (ADR 0227) did not run. These
  checks now ask only that the solve collapsed nothing and made no
  constraint untrue that was not untrue before (`solve::holds_with`).
- The loop that gives back the groups that made a curve a point
  stopped after 8 groups: a ninth such group kept its point. It now
  runs until no such group is left.
- The fixes that hold the points of a drag are not constraints of the
  sketch: they are not in `SolveReport::failing`.
