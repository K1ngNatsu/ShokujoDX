# ADR 0227: Sketch value edits keep the shape

Date: 2026-12-14 · Status: Accepted (the sketch robustness plan,
Milestone 4; `docs/design/sketch-robustness-plan.md`). Changes ADR 0068
and ADR 0225.

Corrected on 2026-12-21 (the review): item 6 says that the orientations of
signed constraints are not needed. This is true for a solve, but not for a
new value: an expression gave a positive value to a dimension that the
sketch keeps as a negative one, and the shape turned over. The value of an
expression now takes the sign of the value before it.

## Context

Constraints leave some orientations open: a triangle of three distances
has a mirror image, a circle that touches a line can be on either side,
a distance between two points on a line can go forward or back, and a
line that touches an arc at its end can go on from the arc or back over
it. The solve of a new value takes the nearest solution, and that can
be the other one: in case e of the plan (a rectangle of 40 × 20 mm with
a fillet of 5 mm), the heights of 4 and 2 mm "solved" with the side
line back past its corner, and the fuzz probe counted 837 such folds.
Three equations also had a jump or a kink that let a solve go to the
other side: the tangent of a line and a circle with no shared end and
the tangent of nested circles used an absolute value, and the arc
length jumped from 360° to 0°.

## Decision

1. **Orientations** (`orient.rs`): for the constraints of a sketch, the
   turn of each triangle of distances and lengths (coincident points
   are one corner; at most 1,024 triangles), which way along a line a
   distance between two points on the line goes, the side of a line
   that the center of a circle or arc that touches the line is on, and
   the sense of a line that touches an arc at an end of the arc (an arc
   with an arc length dimension is left out). Each with the constraints
   that set it (for the sense of a fillet: the tangent and the radius
   of the arc). An orientation of the sketch before the edit counts
   only where it is clear: an offset of 1/1,000 of its size.
2. **A value edit** (`Sketch::solve_change`, when the change is only new
   values of dimensions: a value, a parameter, a template parameter)
   solves once. If that solve does not solve, or turns an orientation
   over, the values go from the old to the new in sub-steps of 1/64 of
   the edit and more: each sub-step is solved from the one before; a
   sub-step that fails or turns an orientation over is halved, and the
   next one is two times larger (at most 2,000 Newton steps in all).
   Then 2, 4, 8 and 16 whole steps. An angle goes the short way round.
3. **A value that only turns the shape over is refused**:
   `Refusal::Fold` names the constraints of the orientations that it
   turns. The message is "Not changed: the new value turns the shape
   over at Tangent, Radius 5 mm."
4. **Equations that keep their side**: the tangent of a line and a
   circle with no shared end keeps the side of the line that the center
   has at the start of the solve; the tangent of two nested circles
   keeps which one is larger; the arc length takes the sweep nearest to
   the sweep at the start of the solve. The equations are made again
   for each solve, so "the start" is the sketch before each solve and
   each sub-step. Where the side does not change, the solutions are
   the same as before. Such an equation can be true where the sketch is
   not (an arc length of more than a whole turn: the end of the arc goes
   past its start). So after each solve the equations are made again at
   the result, and a group whose new equations are not true gets back
   its values (the fuzz probe found it).
5. **A tangent whose touch point is not on its arc**
   (`Sketch::off_arc_tangents`): a line or an arc that touches an arc
   at no shared end can touch the circle of the arc out of the arc. The
   app shows its mark violet and says it in the status line.
6. Ported from SolidCraft (MIT OR Apache-2.0),
   `crates/sketch/src/solver.rs` (`Orient`, `offset`,
   `reference_orientation`, `orients`, `ValueEdit`, `continue_values`,
   `solve_in_steps`, `tangent_sense`, `arc_senses`, `ORIENTED`,
   `SUBSTEPS`, `CONTINUATION_ITERS`, `EDIT_STEPS`, `MAX_TRIPLES`,
   `MAX_TRIPLE_WORK`), commit
   `614710fde88ceef857150bfd9dd4f3b49eb6ce0f`. Changed: our model; the
   orientations of signed constraints (horizontal and vertical
   distances, a distance to a line) are not needed, as their equations
   keep their sign; the sweep of an arc is not an orientation (its
   ends would swap); a fold names the constraints.

## Consequences

- Each solve makes its equations two times (at the start and at the
  result); this is small next to the steps of the solve.
- A value edit that the first solve does well costs the same as
  before. One that needs steps costs at most about 2,000 Newton steps
  and 30 whole solves.
- A value that cannot be is the slowest: the first solve, the
  sub-steps and the whole steps all fail before the refusal. In the
  probe (sketches of up to 24 curves) a refused value took up to about
  1 s, and a parameter that changes many values 1.5 s (release build).
- Scale, drags and the edits are not value edits: Milestone 6 gives the
  drags the same checks.
- An edit of a value through a state that folds (a fillet that grows
  past its side and back) is refused, also when the end state is good;
  the user changes the other value first.

## Audit (2026-12-14)

- The steps started from the sketch before the change and set only the
  new values: the other parts of the change (the text of a parameter, an
  expression, the units, a label place) were lost, and the next change
  of a parameter put the old values back (4 of 929 value edits in 60
  seeds of the probe). The result of the steps now gives only its points
  and curves to the changed sketch.
- A template value that only turns the shape over gives
  `ExprError::TurnsOver` ("this value only turns the shape over"), not
  the text of a value that cannot be.
- The sub-steps use at most 2,000 Newton steps, and the whole steps
  after them stop at about 4,000 in all (point 2 said 2,000 in all).
- Scale is not a value edit (Milestone 4 of the plan listed it): its
  dimensions and points change together, and its drag has the checks of
  ADR 0229.
