# ADR 0224: The fuzz test and the probe of sketches

Date: 2026-12-14 · Status: Accepted (the sketch robustness plan,
Milestone 1; `docs/design/sketch-robustness-plan.md`).

## Context

The owner asked if the sketch engine of SolidCraft (MIT OR Apache-2.0) is more
robust than ours. It has the same numerical core, but it is more robust
in the layers round the core, and it has many more tests. Our engine had
60 tests and one property test (random polygons). A probe found faults
that no test saw: a failed solve keeps a broken shape, a value edit
folds a fillet over, a drag out of reach leaves wrong lengths, and the
analysis shows parts fixed that can move. The plan of the robustness
pass needs a measure of these faults before each milestone and after it.

## Decision

1. **A fuzz test of sketch commands** (`emb-sketch`, `src/tests_fuzz.rs`):
   a small seeded generator (xorshift, no new dependency) makes
   sequences of the commands of sketch mode: the draw tools (with the
   snaps and hints of the Line tool, the rectangle and the slot as the
   tools make them), constraints and dimensions on random parts, value
   edits, a parameter, drags near and far, trim, extend, split, fillet,
   chamfer, offset, mirror, patterns, move, scale, delete, relax,
   automatic dimensions and driven dimensions. After each command the
   change goes through `Sketch::solve_change`, as in the app (since
   Milestone 5; a plain solve of a copy is checked too).
2. **What each step asserts** (true today): no panic; each point and
   radius finite; a JSON round trip gives the same sketch; a report that
   says "converged" has each equation under 10⁻⁸ (the probe counts
   these, see below); the analysis runs.
3. **What the probe counts** (`probe_sketch_robustness`, ignored; 1,000
   seeds of 150 commands in a release build): steps that make a true or
   new constraint untrue (the app must refuse these, decision A of the
   plan; the fuzz then puts the sketch back, as the app will), failed
   solves that move the shape, value edits that turn a corner of two
   lines over, steps that shrink a curve to a point or fling points far,
   and points that the analysis shows fixed but that a drag of 0.5 mm
   moves. It also gives the time of each command, and the results of the
   seven cases of the plan.
4. **Families** whose value edits must solve in their ranges: filleted
   rectangles, slots and triangles of distances
   (`value_edits_of_the_families_solve`).
5. Each later milestone makes its count an assertion and its cases
   tests. The counts go in the plan.
6. The idea of a fuzz test of random sketch commands comes from
   SolidCraft (`crates/engine/tests/unit/cmd/sketch_fuzz_tests.rs` at
   commit `614710fde88ceef857150bfd9dd4f3b49eb6ce0f`); the generator and
   the commands are our own.

## Consequences

- `cargo test` runs 4 seeds of 100 commands (about 5 s in a debug
  build). Most of the time is in solves that fail: they run all 500
  steps. Milestone 2 stops a solve that stalls far from a solution.
- The first probe (1,000 seeds of 150 commands, 840 s) counted 6,845
  steps that the app must refuse (5,997 of them moved the shape), 830
  folds, 898 curves shrunk or points flung, and 366 points shown fixed
  that move. It also found 3 solves that said "converged" with an
  equation of up to 0.55 mm: a circle that touches another got a radius
  below 0 (Milestone 2 fixes it). The counts are in the plan.
- ADR 0068 says 500 solver steps (it said 100; the code had 500).

## Audit (2026-12-14)

- After Milestones 4 to 6 the fuzz test took 20 s in a debug build (the
  plan asks for less than 10 s): a change can solve in steps, and a drag
  checks more. `cargo test` runs 3 seeds of 70 commands (about 6 s).
- Two more assertions. An accepted change keeps the text of its
  parameters, its expressions, its units and its label places (the
  steps of a value edit lost them, ADR 0227). A drag jumps if an
  orientation turns over both along the lines as they are and along
  their directions before the drag (a line can turn round in many
  steps, or back through its other end), or if an arc runs into its own
  start (ADR 0229).
