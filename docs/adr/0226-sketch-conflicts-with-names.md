# ADR 0226: Sketch conflicts with names

Date: 2026-12-14 · Status: Accepted (the sketch robustness plan,
Milestone 3; `docs/design/sketch-robustness-plan.md`). Changes ADR 0225.

## Context

Since ADR 0225 the program refuses a change of a sketch that does not
solve. The message listed the constraints that were not true where the
solve stopped. These are not always the cause: in a triangle of lengths
10 and 10 mm, a third length of 30 mm made only the new length untrue,
and the user did not see which old constraints it conflicts with. A
gray mark (a constraint that repeats others) did not say what it
repeats.

## Decision

1. **The smallest set of a conflict** (`Sketch::conflict_set`). For a
   refused change, the constraints that it adds or gives a new value
   are "new". The candidates are the other constraints (not driven) of
   the groups of variables of the new ones. The sketch must solve with
   no candidates and not solve with all of them. Then chunks of
   candidates are taken out while the rest still does not solve; the
   chunks get smaller (halves) down to one constraint. A constraint
   without which the sketch solves stays: it is a part of the set, and
   it stays one in a smaller set too. What stays is a set from which no
   constraint can go (a deletion filter). Up to `CONFLICT_SET_MAX` (64)
   candidates; a larger sketch, or a change with no new constraint (a
   move of parts), gets the list of ADR 0225. Ported from SolidCraft
   (MIT OR Apache-2.0), `conflict_probe` in
   `crates/engine/src/cmd/sketch.rs`, commit
   `614710fde88ceef857150bfd9dd4f3b49eb6ce0f`; changed: only the
   candidates of the groups of the new constraints, chunks in place of
   one constraint at a time, and the next two points.
   - The solves of the search stop sooner when they stall: less than
     5 % down in 50 steps (`QUICK_STALL`). In a conflict the sum of
     squares goes down slowly for hundreds of steps (the stall test of
     ADR 0225, 10⁻⁵ in 20 steps, does not stop it), and a solve that
     can be true goes down fast. The set that the search finds gets a
     full solve: if it solves, the search gives no set.
   - The search moves each point 0.005 to 0.015 mm before its solves. A
     solve from a shape at a turning point does not find the way off
     it: in a strip of cells, the top line of a cell with no horizontal
     constraint can tilt to a new length, but not from where it is
     horizontal.
2. **The refusal names them**: `Refusal::ConflictsWith { new, with }`.
   The message is "Not changed: Length 30 mm cannot be true with
   Length 10 mm, Length 10 mm." The constraints of the set (and a
   dimension whose new value was refused) show red on the canvas and in
   the Properties panel until the next change of the design
   (`AppState::refused_constraints`).
3. **What a repeated constraint repeats** (`Sketch::repeats`): the rows
   of the other constraints of its group (the arcs first, then the
   constraints in their order) go into an orthonormal basis; the rows
   of the constraint must be in its span. The combination comes from
   the Cholesky solution of the Gram matrix of the rows that make the
   basis; the constraints with a part in it are what it repeats. A
   group with more than 400 variables gets no names. Ported from
   SolidCraft, `classify_rows` and `determined_by` in
   `crates/sketch/src/redundancy.rs` (the same commit); changed: our
   rows and a Gram solution in place of its elimination.
4. **The app** shows the names in a tooltip of a gray mark on the
   canvas and of a gray constraint in the Properties panel ("It
   repeats: Vertical, Vertical."), from a cache for each state of the
   design (`AppState::sketch_repeats`).
5. The analysis (`Sketch::analyze`) keeps its rule: a dependent row of
   an untrue constraint is a conflict, and the app adds the constraints
   that are not true (ADR 0225, point 8).

## Consequences

- A refusal takes more time: a solve for each chunk. The set of a
  strip of 12 cells (51 constraints in one group) and a top line that
  is too long takes about 3 ms in a release build; a chain of 32 lines
  and a distance from end to end that is too long, where each of the 32
  lengths is a part of the set, about 130 ms (each part needs its own
  solve that succeeds).
- The deletion filter finds one smallest set; another set can exist
  (two different causes). The message names the one that the order of
  the sketch gives.
- A solve that cannot reach a solution that exists counts as "does not
  solve", so the set can have a constraint too many in a sketch that
  is far from its solution. A change starts from a solved sketch, so
  this is rare.
- Where three or more constraints repeat each other (two vertical sides
  and a parallel between them), each names the others: any one of them
  is a combination of the rest.

## Audit (2026-12-14)

- The search for the set solved the whole sketch at each try. A group
  of an older file that does not solve stopped the search, and the time
  grew with the size of the sketch (64 ms for the strip of 12 rods with
  400 other lines). The search now solves only the constraints of the
  groups of the change and moves only their points.
- A refusal with no set named the constraints that were not true in all
  groups, also those of a group of an older file that has nothing to do
  with the change. It now names only those of the groups of the change.

## Amendment (2026-12-15)

The search runs the solves of the next chunks at one time on threads
(ADR 0235). It uses a result only for the set of the search, so the set
is the same with each number of threads.
