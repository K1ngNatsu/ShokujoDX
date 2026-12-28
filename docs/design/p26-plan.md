# Plan: machine functions and stitch editing (phase P26)

Date: 2026-12-27 · Status: approved with the parity plan
(`parity-plan.md`).

## Goal

A user who gets a machine file, or who has a design that does not sew as it
must, needs to change it at the stitch: a stop in the middle of an object,
a color change with no split, a group of needle points that moves. The
machine has functions that the program did not write: empty stitches, empty
jumps, moves with the needle out. And one color in one object sews with
fewer trims.

## Rules of the phase

- A design with none of the new settings gives the same stitches, the same
  files and the same project file, to the bit. A probe compares random
  designs with the program before the phase.
- One object can sew with more than one thread, and more than one object can
  sew inside another one. All that reads the plan (sheets, thread use,
  needles, files, views) takes the threads from the records, not from the
  objects.
- An older program must not sew something wrong with no message (ADR 0281).

## Milestones

1. **Functions at a stitch** (ADR 0280): a stop with a note, a trim and a
   color change at one stitch of an object, with no split. A function has a
   place on the fabric, and the plan puts it at the nearest needle point.
   Exit: a reshape of the object keeps the stop at the nearest stitch.
2. **Empty stitches, empty jumps and needle out** (ADR 0282): more functions
   at a stitch. DST first; each other format writes what it can, and the
   check and the export say what it cannot. Exit: a machine runs the test
   file (`tools/make-sewout-kit-p26.py`) as planned.
3. **Edit stitches** (ADR 0283): needle points in a box, move and delete
   together, the Stitch List with a filter by length, and a stitch count for
   raw stitches. Exit: a machine file with 20,000 stitches stays quick.
4. **Insert and join** (ADR 0284): an object that sews inside another
   object, and Closest Join as a switch while drawing. Exit: no extra trim
   when the thread is the same.
5. **Branching** (ADR 0285): runs, satins and fills of one color as one
   branched object with an overlap. Exit: no trim inside the test branch.
6. **Select and convert** (ADR 0286): select by each stitch type, and a
   satin column to a run along its center. Exit: each stitch type of the
   program is in the list.

Then the audit of the phase.

## State

Milestone 1 is done in software (2026-12-27): functions at a stitch for
stops, trims and color changes, with commands at the stitch cursor, a list in
Object Properties, marks on the canvas, and the texts in the Stitch List, the
player and the Sequence. Scripts and agents have them too. 600 random designs
with no function (2.8 million records) give the same plans, the same bytes in
nine machine formats and the same project files as before the phase.

Milestone 2 is done in software (2026-12-27): empty stitches, empty jumps and
needle out. DST, TAP, EXP, XXX and U01 files have all of them; the export says
what another format leaves out. Open: the run on the owner's Tajima, with the
seven files of `tools/make-sewout-kit-p26.py`.

Milestone 3 is done (2026-12-27): Reshape selects many nodes with a box and
moves and deletes them together, the Stitch List filters by length and edits
the stitches of stitch objects, and Stitch Count gives raw stitches a target
count. With 20,000 stitches a frame takes 3 to 8 ms, also with 10,000 needle
points selected (the table in ADR 0283).

Milestone 4 is done (2026-12-27): objects sew inside another object at the
stitch cursor, with travel stitches and no trim up to 12 mm for the same
thread, and Join While Drawing is Closest Join as a switch.

Milestone 5 is done (2026-12-27): Branching joins lines, columns and fills
of one thread with an overlap; the corpus design `branched-objects` sews with
no trim inside it.

Milestone 6 is done (2026-12-27): By Type has each stitch type of the
program, and To Center Line makes a line of a column.

The audit is done (2026-12-27): "Audit of P26" in the roadmap.
