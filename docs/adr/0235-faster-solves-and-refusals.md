# ADR 0235: Faster solves and refusals of sketches

Date: 2026-12-15 · Status: Accepted (the owner's request of 2026-12-15:
"the items worth fixing next" of the audit of the work after v0.8.1).
Adds to ADR 0068 and 0226.

## Context

A change of a sketch that does not solve is refused (ADR 0225). The
refusal is the slowest change: the solve fails first, a new value goes
in sub-steps (ADR 0227), and the search for the conflict set (ADR 0226)
solves the constraints of the change again and again. In the probe of
the audit (200 seeds of 150 commands, sketches of up to about 40
curves), a refused constraint took up to 2.0 s, Scale 1.2 s, a value
1.2 s, Extend 1.1 s and a parameter 1.0 s (release build). The program
stops for that time.

A measure of the 40 slowest refusals (a probe that is not in the
repository) gave:

- The search for the conflict set took 300 to 1,900 ms: 55 to 75 quick
  solves, one after the other, each with 250 to 430 Newton steps. A
  solve far from its solution goes in long steps that the line search
  cuts; this is how the solver works (ADR 0068), and it is not changed
  here.
- The sub-steps of a value took about 250 ms; they have a limit of
  Newton steps already (ADR 0227).
- In each Newton step, about 80 % of the time was the matrix: the solver
  made `J W⁻¹ Jᵀ` in a `BTreeMap` again for each try of λ (1.5 tries for
  each step), and the Cholesky solution made its order (reverse
  Cuthill-McKee) and its envelope again for each matrix. The Jacobian
  made two new vectors for each equation in each step.

## Decision

1. The solve of a group makes the pattern of its matrices one time
   (`solve::Pattern`): the columns of each equation, the equations of
   each variable, the slot of each pair, and the order and envelope
   (`linalg::Envelope`). Each step fills the Jacobian in one buffer and
   adds `J W⁻¹ Jᵀ` one time; each try of λ copies it and adds λ to the
   diagonal. The entries are added in the same order as before, so each
   solve gives the same numbers to the last bit. The probe
   `probe_sketch_bits` (a hash of the bits of each point and radius
   after each step of 60 seeds, and of each refusal) gives the same hash
   before and after: `d704d2a3c6ecd1d1`, 413 refusals.
2. The search for the conflict set runs the solves of the next chunks
   at one time on threads (`conflict::lanes`: one for each processor, at
   most 8; `std::thread::scope`). It goes through the results in order,
   as the search one at a time: a chunk that holds stays, and at the
   first chunk that does not hold it takes the chunk out and starts the
   next round there (the results after it were for a set that the search
   no longer has). Thus the set does not depend on the number of
   processors. With one processor, the search is as before. Test:
   `the_conflict_set_is_the_same_with_each_number_of_threads`.

Not done: a change of the steps of the solver (it would change the
shape of each solve and needs its own measure), and a limit on the
search (the set that it names would not be the smallest).

## Results

On the 60 seeds of `probe_sketch_bits`: 126 s before, 48 s after (all
commands, with the same numbers). The probe of the robustness plan (200
seeds of 150 commands, with the fixes of ADR 0070 and 0231 of the same
day): 203 s (483 s at the audit). The slowest changes were refusals: a
constraint 296 ms (2.0 s at the audit), Scale 385 ms (1.2 s), an extend
359 ms (1.1 s), a value 348 ms (1.2 s), a parameter 252 ms (1.0 s), Auto
Dimension 108 ms (0.42 s); the longest drag 0.7 ms (1.4 ms). A computer
with 32 processors (8 lanes).

## Consequences

- All solves are about 2.5 times faster: changes, drags and the steps
  of a value. A drag of a large sketch is smoother.
- The search uses more processor time than the time that it takes: the
  solves after the first chunk that does not hold are not used.
- `emb-sketch` uses threads. A new search that runs solves at one time
  uses a result only for the state that a search one at a time has
  there, so that the result is the same on each computer.
- A change of the solver that must not change the numbers keeps the
  hash of `probe_sketch_bits`.
