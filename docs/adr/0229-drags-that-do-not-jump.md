# ADR 0229: Sketch drags that do not jump

Date: 2026-12-14 · Status: Accepted (the sketch robustness plan,
Milestone 6; `docs/design/sketch-robustness-plan.md`). Changes ADR 0068
(point 5) and ADR 0225.

## Context

A drag solved the whole move at once: first with the dragged points
held at the pointer, else with a large weight on them. A long move can
go to another solution (a fillet that turns over, the elbow of an arm
on the other side), and since ADR 0225 a drag out of reach changed
nothing: the hand of an arm stayed where it was when the pointer went
past its reach (case f of the plan).

## Decision

1. **The whole move first.** The drag keeps the result of the solve
   with the points held at the pointer when it solves, nothing
   collapses (ADR 0225), no orientation of ADR 0227 turns over and no
   arc goes round through its own start (its sweep changes by more than
   half a turn). Each solve of a drag makes its equations from the
   sketch before the move (`solve_from`), so an equation that keeps a
   side (ADR 0227) keeps the side of the sketch, not that of the
   pointer. (Changed by ADR 0230: the whole move is tried first with the
   far parts kept, level by level, then with no part kept.)
2. **Else in steps** along the move: each at most 1/4 of the smallest
   length, distance or radius that the constraints set (at least
   0.001 mm, at most 64 steps). Each step is solved with the points
   held, from the step before, and must pass the same checks. A short
   move from a solved sketch takes a few Newton steps when it can be,
   so the solve of a step stops after 64 Newton steps, or when it goes
   down less than 5 % in 50 (`DRAG_STEP`). A step that fails is halved
   (at most 16 times); the drag stops at the last good step.
3. **Toward a pointer out of reach**: from there, the points go toward
   the pointer (at most 96 moves): the whole way first, else one step,
   and the weighted solve puts each move back onto the constraints with
   the smallest change. The sketch slides along its free motions while
   a move gets nearer (at least 10⁻⁶ mm) and passes the checks.
4. `SolveReport::stopped` says that the points did not get to the
   pointer; the app shows "The constraints do not let it go further."
5. Ported from SolidCraft (MIT OR Apache-2.0),
   `crates/engine/src/cmd/sketch_drag.rs` (`STEP_FRACTION`, `MIN_STEP`,
   `MAX_STEPS`, `HALVINGS`, the plan of the steps and `smallest_size`,
   the check of an arc through its start) and `crates/sketch/src/cursor.rs`
   (`move_point_towards`, its `MAX_STEPS`), commit
   `614710fde88ceef857150bfd9dd4f3b49eb6ce0f`. Changed: a move toward
   the pointer is put back onto the constraints by our weighted solve,
   not by an explicit step in the null space of the Jacobian.

## Consequences

- A circle that touches a fixed line, dragged by its center far across
  the line, slides along the line to the place nearest to the pointer
  (a measure of Milestone 4 of the plan, which needs these drags). A
  rectangle with three fillets, dragged by a corner over its fixed
  corner, keeps each fillet in its corner.
- Case f: the hand stops 60 mm from the fixed point, toward the
  pointer, with exact lengths, and the elbow stays on its side.
- A drag that the whole move does well costs one solve, as before (the
  chain of 200 lines: 9 ms in a release build). A drag that needs steps
  costs more: in the fuzz test (sketches of up to 24 curves, drags of
  up to 100 mm to random places) a drag took 1 to 11 ms on average and
  at most about 120 ms (release build). In the app each frame drags from
  the frame before, so most frames are short moves.
- The orientations are those of the sketch where the drag starts; a
  drag of many frames starts each frame from the frame before.

## Audit (2026-12-14)

- **No jump to another solution.** A point that no motion can move (at
  a distance from two fixed points) went to its mirror place when it was
  dragged toward it: the held solve found the other solution, and such
  a shape has no orientation of ADR 0227. A move is now kept only if the
  sketch halfway (each value at the middle of the move) solves back near
  the middle, with the dragged points at their middles (our own check,
  `DragChecks::continuous`). Along a free motion the middle is near the
  way; between two separate solutions it is not. The check is not made
  where a line has no length halfway (a line that turns round through
  its end).
- **Lines that turn round.** The side of a line that a circle touches,
  and which way a point is along a line, were read along the direction
  of the line. A line turned by a half turn, or with an end dragged past
  its other end, has the other direction: the circle jumped to the other
  side, or the drag stopped with a line of 5 µm. A solve of a drag now
  keeps the side of the circle as it was for a line that the move turns
  round (`Layout::flip`), and the checks read each line in its sense of
  the last good step (`orient::senses_after`).
- **Arcs.** The check of an arc through its start compared the sweep
  with the start of the drag, so an arc whose sweep changes by more than
  half a turn in many steps stopped the drag. It now compares with the
  last good step, as SolidCraft does (`sweep_wrapped`): a change of half
  a turn less 10⁻⁶ or more (`SWEEP_EPS`), or a sweep that gets to 0 or
  to a whole turn.
- A held solve that does not solve leaves the dragged points where they
  were: a step is kept only with the points at their places.
- The edge of a circle is a drag too (`Sketch::drag_radius`): it does not
  turn the shape over, it stops where the constraints do not let the
  radius go, and the message says so.
- A drag in which no step was good reports the sketch as it is (it said
  "converged" also with a group that does not solve).
- The cost: the check halfway is one more solve for each kept move. The
  drag of the chain of 200 lines took about 7 ms (release build), and
  the longest drag of the probe 48 ms.
