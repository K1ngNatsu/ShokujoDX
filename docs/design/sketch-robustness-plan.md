# Plan: a robustness pass of the sketch engine

Date: 2026-12-14 · Status: Accepted by the owner on 2026-12-14, with
decision A (a change that does not solve is refused). Done on
2026-12-14: ADR 0224 to 0229, one commit for each milestone; the counts
are in "Counts of the probe".

## Goal

On 2026-12-14 the owner asked two questions: is the sketch engine of
SolidCraft (<https://github.com/tangency-labs/solidcraft>, MIT OR Apache-2.0, a
CAD program in pure Rust; its sketch crate is `crates/sketch`) more
robust than ours, and must we take code from it or clean up our own?

The comparison (commit `614710fde88ceef857150bfd9dd4f3b49eb6ce0f`) found
the same numerical core: damped Gauss-Newton steps (Levenberg-Marquardt)
of the smallest size, a Jacobian from central differences, a sparse
Cholesky solution, and the rank from a basis of rows. SolidCraft is more
robust in the layers round the core, and it has many more tests: 941 in
its sketch crate and about 1,230 for sketches in its engine, against 60
in `emb-sketch` and 33 in the sketch mode of the app.

We do not take its crate: it has about 79,000 lines and it is joined to
its own geometry kernel. We port the ideas that our sketches need, each
with a header (rule 4), and we make our own changes where a port is not
necessary. The sketch model and the project file do not change.

## Measures of 2026-12-14

A probe outside the repository ran the `emb-sketch` of today (debug
build) on seven cases. Each later milestone makes its cases into tests.

| # | Case | Result today |
| --- | --- | --- |
| a | A half circle with its two ends fixed; its radius dimension goes from 10 to 15 mm. | Before the change, the analysis calls the radius "repeated". The solve fails (error 2.5 mm) and keeps a radius of 12.5 mm; the analysis then calls the radius "in conflict". A solution exists: the center 11.18 mm off the chord. |
| b | A triangle with a fixed side and two distances; one distance goes 30 → 59.9 → 30 → 59.999 → 45 → 1 → 30 mm. | Each value solves, and the triangle keeps its turn. (The smallest steps keep it here.) |
| c | A triangle of lengths 10 and 10 mm gets a third length of 30 mm. | The solve fails, and the triangle stays flat: its three corners are on one line. The analysis names only the new length. |
| d | A point on a fixed line, 10 mm from a fixed point, at the foot of the perpendicular. | The analysis gives 1 free motion and calls the distance "repeated". The point cannot move (one solution). |
| e | A rectangle of 40 × 20 mm with a fillet of 5 mm; the height goes 20 → 6 → 4 → 2 → 20 mm. | At 4 and 2 mm the solve converges with no conflict, but the side line goes back past its corner: the shape folds over. At 20 mm it is correct again. |
| f | An arm of two lines of 30 mm from a fixed point; its hand is dragged. | A drag to 200 mm (out of reach) runs 500 steps and fails. The lengths are then 45 mm wrong, and they stay wrong. The next drag puts the elbow on the other side. |
| g | A line turns round its fixed end; a point on it is 10 mm from a fixed point, at the turning point. | The analysis shows the free end of the line and the line as fixed (green). A drag moves them. |

Also: ADR 0068 says that the solver stops after 100 steps; the code has
`MAX_STEPS` 500.

## The decision of the owner: a change that does not solve

Today a change whose solve fails keeps the best iterate (cases c and f).
A constraint that conflicts stays in the sketch (red), and the objects
made from the sketch are made again from that shape (ADR 0076).

- **A (recommended; the owner chose it on 2026-12-14).** The program refuses a change that does not solve.
  The sketch and the made objects stay as they were, there is no undo
  step, and the message names the constraints that conflict (they show
  red until the next change). A drag stops at the last position that
  solves. A value that only turns the shape over is refused too
  (Milestone 4). Red constraints and Relax stay for sketches of older
  files and of imports.
- **B.** The new constraint stays in the sketch (red), as today, but the
  shape does not change. Each drag of a part that the conflict holds
  then fails, until the user removes a constraint or uses Relax.

Why A: the made objects always come from a solved shape, the user sees
the cause at once, and no undo is necessary. Constraints that repeat
others and are true (gray) stay as today in both.

## Rules of the port

- SolidCraft is MIT OR Apache-2.0 (we use it under MIT). We port from commit
  `614710fde88ceef857150bfd9dd4f3b49eb6ce0f` only. Each ported function
  has a header comment with the source file, the commit and what we
  changed (rule 4). We translate it to our model (`Layout`, `Equation`,
  the ids); we do not copy it line for line. The comments are in
  ASD-STE100.
- `data/licenses/THIRD-PARTY.txt` (made by `tools/third-party-licenses.py`)
  gets a part "Ported code": SolidCraft, its license, the commit, the
  files, and the text of the license.
- ADR 0068 and the documentation of the crate say "no port of another
  solver". The first port changes these texts.
- `emb-sketch` stays on `emb-geom` only, with no `unsafe` code and no new
  dependency.
- Not in this plan: the decomposition into clusters (`decompose.rs`),
  NURBS, ellipses, conics, 3D curves, the work budgets of the browser
  build, links to a 3D model. Horizontal and vertical stay differences
  of coordinates, as SolidCraft keeps them for lines with ends: a row
  divided by the length makes a simple constraint nonlinear. The check
  for shrunk lines (Milestone 2) covers them. Our parallel,
  perpendicular, collinear and angle rows are already divided by the
  lengths.

## Order

The probe and the fuzz test come first, so each later milestone has its
measure. Milestone 2 comes before 3 (a refused change needs the names of
its conflict), and 4 before 6 (a drag uses the checks of 4). Each
milestone is one commit on main with its ADR (numbers from 0224, taken
when the milestone lands), its tests and its help. Nothing is pushed.

| # | Scope | Size | Exit test |
| --- | --- | --- | --- |
| 1 | **Probe and fuzz.** (a) The fuzz test `random_sketch_commands` in `emb-sketch` (`src/tests_fuzz.rs`): a small seeded generator (xorshift, no new dependency), 4 seeds of 100 commands in `cargo test` (24 seeds of 150 took too long in a debug build). The commands: the draw functions of the tools (lines, rectangles, circles, arcs, slots, polygons, splines), constraints and dimensions on random parts, value edits (× 0.2 to × 3), parameters, drags (near and far), trim, extend, split, fillet, chamfer, offset, mirror, patterns, move, scale, delete, relax and automatic dimensions. Seeded families too: polygons with their own dimensions, filleted rectangles, slots, triangles of distances, arms; their value edits in the solvable range must solve. (b) Assertions that are true today: no panic, all numbers finite, a JSON round trip gives the same sketch, a report that says "converged" has each equation under the tolerance. (c) The probe `probe_sketch_robustness` (ignored; 1,000 seeds in a release build) counts the rest: failed solves that change the shape, folds that are not refused, points flung far, lines shrunk to a point, parts shown fixed that a drag moves. Each later milestone makes its count an assertion. (d) ADR 0068 says 500 steps. | M | The fuzz test runs in less than 10 s (debug build). The counts of the probe go in this plan. |
| 2 | **A failed solve changes nothing** (our own change). (a) `Sketch::solve`, `drag_points` and the edits: a group whose solve fails gets back its values from before the solve. `SolveReport` names the constraints that are not true (`failing`) and says that the values went back. (b) A solve that shrinks a line or a radius from 10⁻³ mm or more to less than 10⁻⁵ mm, or moves a point more than 1,000 times the size of the sketch (with its largest value), also fails (port of `shrunk` and `flung` of `collapse_reason` in `crates/engine/src/cmd/sketch.rs`). (c) The app, with decision A: `AppState::edit_sketch` and `try_edit_sketch` read the report. A change that fails is refused, with a message and no undo step: constraints, dimensions, value edits, parameters, template parameters (`Design::set_sketch_parameter`), the transforms and the edits. A drag keeps the last position that solved. (d) Help: Colors, Dimensions, Drag and Relax, in the four languages. | M | Case c: the triangle keeps its shape, the change is refused, and the history gets no step. Case f: the lengths stay exact (error < 10⁻⁹ mm), and the next drag keeps the elbow on its side. The fuzz asserts that a failed step changes nothing. The app tests of Relax make their conflict in a sketch from a file. |
| 3 | **Conflicts with names** (port of `classify_rows` and `determined_by` in `crates/sketch/src/redundancy.rs`, and `conflict_probe` in `crates/engine/src/cmd/sketch.rs`). (a) The analysis: a repeated constraint names the constraints that it repeats; a constraint that is not true is in conflict also when its row adds rank (case c). (b) `Sketch::conflict_set`: the smallest set of the old constraints that cannot solve with the new constraint or value (remove each constraint in turn; keep it out if the sketch still cannot solve). Up to 64 constraints; a larger sketch gets the answer of the rows. (c) The app: the constraints of a refused change show red until the next change, and the message lists them ("… conflicts with: Length 10 mm, Length 10 mm"). The Properties panel and the tooltip of a gray mark name what it repeats. (d) Help: Constraints and Colors. | M | Case c names the two lengths of 10 mm and nothing more. A second width of a rectangle names the first width. A second vertical on a shared side names the vertical that it repeats. The set of a sketch with 64 constraints takes less than 50 ms (release build). |
| 4 | **Value edits keep the shape** (port of `Orient`, `orients`, `ValueEdit`, `continue_values`, `solve_in_steps`, `arc_senses`, `tangent_sense` and the `folded` report in `crates/sketch/src/solver.rs`), and **equations that keep their side** (our own change). (a) A value edit (a dimension, a parameter, a template parameter, Scale) keeps the orientations that the constraints leave open: the turn of each triangle of distances and lengths, the side of a circle that touches a line, which of two nested circles is inside, which way along a line a distance between two points on it goes, and the sense of the lines that touch an arc at its ends (fillets, slots). One solve first. If it fails or turns an orientation over, the values go there in steps: halved when a step fails, at least 1/64 of the edit; then 2, 4, 8 and 16 whole solves. A value that only turns the shape over is refused: "The new value turns the shape over at …". (b) Equations: the tangent of a line and a circle with no shared end, and the tangent of nested circles, keep the sign that they have at the start of the solve (smooth at 0; no flip in a drag). The arc length takes its sweep near the sweep at the start of the solve (no jump at 0° and 360°). (c) A tangent whose touch point is not on its arc gets a warning mark and a text in the status line. (d) Help: Dimensions and Parameters. | L | Case e: the heights of 4 and 2 mm are refused with the fillet named; 6 and 20 mm solve. A slot keeps round ends from × 0.2 to × 3 of its width. A circle that touches a line stays on its side when it is dragged across. An arc length near 360° and near 0° changes with no jump. The golden snapshots of `sketch-badge` and of the badge template (three sizes) do not change, or each change has a note. |
| 5 | **The analysis at turning points** (port of `Nearby`, `lifted_pose` and `nudge_arc_centres` in `crates/sketch/src/solver.rs`). The analysis also reads the rank a short step along the free motions, solved back with 8 Gauss-Newton steps: a point that moves there is not fixed. An arc whose center is on its chord (a half circle) is read with its center a little off the chord, and a solve that asks it for another radius starts there. | M | Case g: the end and the line are free (blue). Case a: the radius goes from 10 to 15 mm (the center 11.18 mm off the chord), and the analysis has no repeated radius. The analysis of the chain of 200 lines takes at most two times as long as today. Case d stays: a single solution at a turning point is not visible to a first-order analysis; this plan and the ADR say so. |
| 6 | **Drags that do not jump** (port of the drag plan in `crates/engine/src/cmd/sketch_drag.rs` and of `move_point_towards` in `crates/sketch/src/cursor.rs`). (a) A drag tries the whole move in one solve first, as today. It keeps that result when no check fails: solved, nothing shrunk or flung, no orientation of Milestone 4 turned over, no arc through its own start. (b) Else it goes in steps: each at most 1/4 of the smallest driving length or radius of the dragged parts, at least 0.001 mm, at most 64 steps. A step that fails is halved (at most 16 times), and the drag stops at the last good step. (c) When the pointer is where the points cannot go, they move toward it only along the free motions of the sketch (steps in the null space of the Jacobian, then back onto the constraints; at most 96 steps and 400 variables, else the weighted solve of today). (d) Help: Drag. | M | Case f: the hand stops at 60 mm from the fixed point, toward the pointer; the lengths are exact and the elbow stays on its side. A filleted rectangle dragged by a corner over its opposite side keeps each fillet in its corner. The test `two_hundred_curves_solve_fast_enough_for_a_drag` stays under 20 ms (release build; one solve). The fuzz drags have no jump. |
| 7 | **Audit.** The long fuzz (1,000 seeds, release build) has no fault. The counts of the probe after each milestone go in this plan. The feature table of `docs/design/p14-plan.md` gets the rows (conflicts with names, value edits that keep the shape, drags that stop at the edge). ADR 0068 gets its new Consequences, and `docs/design/open-work.md` the open points. | S | `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` are clean. |

## Counts of the probe

The counts go here when each milestone lands (1,000 seeds of 150
commands, release build: 150,000 steps). "Not solved": steps after
which a constraint that was true, or a new one, is not true (decision A
refuses these). "Shape changed": of those, the steps whose failed solve
moved the shape. "Converged, not true": a report that says converged
with an equation that is not true. The chain drag is the test
`two_hundred_curves_solve_fast_enough_for_a_drag` (release build).

| After | Not solved | Shape changed | Folds not refused | Flung or shrunk | Parts shown fixed that move | Converged, not true | Chain drag (ms) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Milestone 1 | 6,845 | 5,997 | 830 | 898 | 366 | 3 | 8.2 |
| Milestone 2 | 5,570 refused | 3 | 837 | 369 refused | 571 | 0 | 10.8 |
| Milestone 5 | 5,448 refused | 0 | 767 (145 refused) | 356 refused | 439 | 0 | — |
| Milestone 6 | 5,323 refused | 4 | 599 (248 refused) | 374 refused | 420 | 0 | 9 |
| Audit | 5,457 refused | 2 | 591 (223 refused) | 362 refused | 435 | 0 | 7 |

Milestone 1: the engine refused 36,119 commands (an error, no change);
the probe took 840 s. The families made 2,304 value edits: all solved,
none turned over. The cases: a, c, e, f and g as in the table of
measures.

Milestone 2: the probe took 473 s (a failed solve stops when it
stalls). The steps that do not solve are refused, and the sketch stays
as it was; the 3 left in "Shape changed" are steps where a constraint
that was not true before stays not true and the other groups solve. 8
edits (not solves) made a curve shorter than 0.00001 mm: a trim at a
crossing very near the end of a line (an open point). More parts show
fixed that move (571) because more steps are kept. Case c: the shape is
kept; case f: the lengths stay exact and the hand stays where it was
(Milestone 6 moves it to the edge of its reach).

Milestone 3 changes no count: it names the conflicts. Case c names the
two lengths of 10 mm. The set of a strip of 12 cells (51 constraints,
one group) takes about 3 ms (release build); the worst case, a chain of
32 lines where each of the 32 lengths is a part of the set, about
130 ms (ADR 0226).

Milestone 4: the probe of then solved each step before
`Sketch::solve_change`, so a new value did not go through the steps of
ADR 0227 (157 value edits turned an orientation over, and no fold was
refused). Milestone 5 fixes the probe: each step solves as the app
does. The value edits of the families also go through `solve_change`
now: none refused, none turned over. A slot keeps round ends with a
length from 0.2 to 3 times its width.

Milestone 5: case g shows the free end and the line free (blue), and
case a takes the radius of 15 mm (the center 11.18 mm off the chord;
the radius is not repeated). The analysis of the chain of 200 lines
does not change (402 variables, more than the limit of the step); a
chain of 190 lines takes 31 ms in place of 15 ms.

Milestone 6: case f stops the hand 60 mm from the fixed point, toward
the pointer, with exact lengths, and the elbow stays on its side; a
filleted rectangle dragged by a corner over its fixed corner keeps its
fillets; a circle that touches a line, dragged across it, stays on its
side (the measure of Milestone 4 that needs drags). The chain of 200
lines drags in 9 ms (one solve). The fuzz test asserts that no drag
turns an orientation over or takes an arc round through its start. A
drag in the fuzz test takes 1 to 11 ms on average, at most about
120 ms (ADR 0229).

Milestone 7 (the audit): the probe after Milestone 6 (1,000 seeds,
1,587 s; each step now has a plain solve for the checks and the change
as the app makes it) has no fault: no value edit turned an orientation
of ADR 0227 over, no drag jumped, no converged solve left an equation
that is not true, and the 2,304 value edits of the families all solved
with no turn. The folds that stay (599) are corners that no constraint
holds: free parts that go through a straight angle as a value changes;
248 value edits were refused as folds. The 4 changes in "Shape changed"
are steps where a constraint that was not true before stays not true
and the other groups solve. The cases: a takes the radius of 15 mm; c
keeps its shape and names the two lengths; e is refused as a fold (a
plain solve still folds it); f stops the hand at (60, 0) with exact
lengths; g shows the free end free. Case d stays a known limit
(`docs/design/open-work.md`). The longest changes in the probe were
refusals (the time of `solve_change`): a constraint 2.2 s, a value
1.8 s, a parameter 1.2 s, an extend 1.0 s.

## Second audit (2026-12-14)

Three reviews of the code (the solver and the conflict sets; the
orientations, the analysis and the drags; the app and the texts) and a
check of the measures of this plan found the faults below. Each has a
test now.

| Fault | Fix |
| --- | --- |
| The steps of a value edit started from the sketch before the change and set only the new values: the text of a parameter, an expression, the units or a label place of the change were lost, and the next change of a parameter put the old values back (4 of 929 value edits in 60 seeds). | The steps give only their points and curves to the changed sketch (ADR 0227). The fuzz test checks it. |
| A group of an older file that does not solve stopped each drag in the sketch, the fold check and the steps of a value edit. | The checks ask for no collapse and no new constraint that is not true (`solve::holds_with`, ADR 0225). |
| The same group stopped the search for the conflict set and was named in a new refusal; the search got slower with the size of the sketch (64 ms with 400 other lines). | The search solves only the groups of the change, and a refusal names only them (ADR 0226). |
| In an older file with a group that collapses, each change was refused. | A collapse that the sketch has also without the change does not refuse it. |
| The loop that gives back the groups that collapse stopped after 8 groups. | It runs until none is left. |
| A point that no motion can move (at a distance from two fixed points) went to its mirror place when it was dragged toward it. | A move is kept only if the sketch halfway solves back near the middle (our own check, ADR 0229). |
| A line turned round (a half turn, or an end dragged past the other end) made a circle that touches it jump to the other side, or stopped the drag with a line of 5 µm. | The checks read each line in its sense of the last good step, and the solve keeps the side of the circle as it was (ADR 0229). |
| An arc whose sweep changes by more than half a turn in many steps stopped the drag. | The sweeps of the last good step, with `SWEEP_EPS` (a port; the header named it, the code did not have it). |
| The edge of a circle had a plain solve: no checks and no message. | `Sketch::drag_radius`. |
| A drag in which no step was good said "converged". | It reports the sketch as it is. |
| App: the red of a refused change came back after an undo; the messages of Relax, Delete and the removal of constraints hid a refusal; the panel found what each gray row repeats at each frame of a drag; the message of a drag that stops stayed after the part got to the pointer. | Fixed in `emb-app/src/sketch/`. |
| The help said "Remove it, or use Relax" for each red constraint. | The help of the colors also names the red of a refused change (four languages). |
| A template value that only turns the shape over got the text of a value that cannot be. | `ExprError::TurnsOver` (three translations). |
| The fuzz test took 20 s in a debug build (Milestone 1 asks for less than 10 s). | 3 seeds of 70 commands: about 6 s. |

Not as the plan says: Milestone 4 (a) names Scale as a value edit. Scale
changes the dimensions and the points together; its drag has the checks
of ADR 0229 (ADR 0227, audit).

The probe after the fixes (1,000 seeds of 150 commands, release build,
1,702 s): 5,457 steps refused as not solved; 2 steps that changed the
shape (a constraint that was not true before stays not true, and the
other groups solve); 591 folds of corners that no constraint holds, and
223 value edits refused as folds; 362 collapses refused; no value edit
that turned an orientation over; 435 parts shown fixed that a drag
moves; no report "converged" with an equation that is not true. The
2,304 value edits of the families all solved with no turn, and the
cases are as after Milestone 6. The longest changes: a value 1.6 s, a
constraint 1.1 s, Scale 1.1 s, a parameter 1.0 s; the longest drag
48 ms.

One drag counted as a jump: on the way, a line of 2 mm went down to
0.08 mm and its ends passed each other, so the measure reads a point on
the line as turned over along it. Nothing moved far.

The parts shown fixed that a drag moves: in the sketch that the audit
looked at, the analysis is right to first order (a held move of the
point does not solve), but a second exact solution is 0.34 mm away, and
the equations stay below 10⁻⁶ mm on the way to it. The sketch is almost
singular, and the rank test (10⁻⁷ of the length of a row) counts the
very small singular value as rank. A looser test would change the
colors of all sketches; it is not a part of this pass
(`docs/design/open-work.md`).

## Drags that keep the far parts (2026-12-15)

The owner reported that a drag of a shape with few constraints made its
sides one line. ADR 0230 keeps the far parts of a drag first. The probe
after it (200 seeds of 150 commands, release build, 471 s; the patterns
of ADR 0231 not yet in it): no drag jumped, no value edit turned an
orientation over, no converged report with an equation that is not
true, and no failed solve that changed the shape; 131 folds of corners
that no constraint holds, and 50 value edits refused as folds; 55
collapses refused; 125 parts shown fixed that a drag moves (the measure
of the rank, open in `docs/design/open-work.md`). The 2,304 value edits
of the families all solved with no turn, and the cases are as after the
second audit. The longest drag was 2 ms (48 ms before). The fuzz test
takes about 9 s in a debug build (6 s before), and the chain of 200
lines drags in 12 ms (the limit is 20 ms).

## Audit of the work after v0.8.1 (2026-12-15)

The probe after the audit of ADR 0230 to 0234 (200 seeds of 150
commands, release build, 483 s; with the patterns of ADR 0231, whose
copies now refuse trim, extend, split, fillet and chamfer): no drag
jumped, no value edit turned an orientation over, no converged report
with an equation that is not true, no failed solve that changed the
shape, and no edit that made a curve a point. 7,265 commands refused,
1,171 changes that did not solve (refused), 125 folds of corners that
no constraint holds and 52 value edits refused as folds, 55 collapses
refused, 112 parts shown fixed that a drag moves. The 2,304 value edits
of the families all solved with no turn, and the cases are as after the
second audit (a: the radius of 15 mm; c: the shape kept; e: refused as
a fold; f: the hand at (60, 0); g: the free end free). The longest
changes were refusals: a constraint 2.0 s, Scale 1.2 s, a value 1.2 s,
an extend 1.1 s, a parameter 1.0 s. The longest drag was 1.4 ms (the
drag levels tie only the curves of a pattern now; 26 ms in the probe
before the fix).

After the fixes of the same day (ADR 0235: the pattern of the matrices
made one time and the conflict search on threads, with the same
numbers; ADR 0231: copies on top of each other refused; ADR 0070: no
trim piece shorter than 0.001 mm), 203 s: the same checks are clean
(no drag jump, no turn, no converged report with an equation that is
not true, no failed solve that changed the shape, no edit that made a
curve a point); 7,275 refused, 1,163 not solved, 124 folds and 52 value
edits refused as folds, 56 collapses, 99 parts shown fixed that a drag
moves (the refused patterns and trims change the steps after them). The
families and the cases are as before. The longest refusals: Scale
385 ms, an extend 359 ms, a value 348 ms, a constraint 296 ms, a
parameter 252 ms; the longest drag 0.7 ms.

## Risks

- **Slower value edits.** Steps cost time only when the first solve
  fails or turns the shape over: at most 64 sub-steps and about 4,000
  Newton steps for each edit (with the whole steps). A drag keeps its single solve when no check fails.
- **A value with a solution that the solver does not reach.** The
  message then has no conflict set: "The program did not find this
  shape from the shape that you have. Drag the shape nearer, then try
  again." The steps of Milestone 4 make this rare.
- **Older files** with conflicts open as they are: red, with Relax.
- **Golden snapshots.** `sketch-badge`, the badge template sizes and the
  SVG logo sketch. The equations with a sign give the same solutions
  when the side does not change; a change gets a note in the commit.
- **The shared checkout.** This work changes only `crates/emb-sketch`,
  `crates/emb-app/src/sketch/`, the sketch part of `crates/emb-model`,
  their tests, the help topic `sketch` with its translations, the
  translation files and the documents of this plan.
