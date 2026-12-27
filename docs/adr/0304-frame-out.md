# ADR 0304: Frame out before the stops of an appliqué

Date: 2026-12-27 · Status: accepted · Phase: P29 Milestone 4

## Context

At the stop to place or to cut the fabric, the needle is over the work. The
operator of a machine with a fixed head cannot get at the fabric. The frame
must come out, and go back to the exact place.

## Decision

- `AppliqueParams::frame_out` asks for it, for each stop of the object. The
  place is one for the full design, `Design::frame_out`: the needle in mm from
  the middle of the hoop **as the hoop is on the machine**. `None` is Auto:
  the middle of the back of the hoop, 5 mm inside the field, so the frame
  comes as far to the operator as it can.
- **Limits**: the plan puts the place inside the sewing field of the hoop, also
  with round corners or an oval. In a hooping of a layout it is the field of
  that position. With no hoop, or a hoop that the program does not know (an
  own hoop in the command line tool), the place stays in the box of the
  design: the frame then goes only where it goes anyway.
- **In the plan**: tie-off and trim, a record of the new kind
  `StitchKind::FrameOut`, the stop, and a jump to the first stitch of the next
  step. The next step has lock stitches at its start. When the stop is a color
  change, the move goes before the color change. There is no move before the
  first stitch of the design, as there is no stop.
- `FrameOut` is a kind of its own, and not a jump, so that the size of the
  design, the pictures and the hoop check do not count the place.
- **Files**: DST, EXP, JEF, XXX, TBF, TAP and U01 have the move as jumps. In
  PES and PEC a change after a jump needs a needle point there (ADR 0282), and
  VP3 has no jumps: these files have no move, and
  `emb_formats::design_notes` says so in each window and command that writes.
  HUS and SEW have jumps, but no public text says how these machines put a
  design in the hoop, and no machine has read our files (ADR 0335). A place on
  one side only could move all of the design. So they have no move, with the
  same note, until a machine shows it.
- **No trims** (ADR 0333) keeps the trim before the move: else the frame pulls a
  thread over the fabric. The offset of a borer (ADR 0334) is not on the move,
  also when the stop is the color change after the cuts.
- **The hoop in a JEF file**: the machine puts the design in the middle of its
  hoop, and the header names the smallest hoop that holds the records. With
  the frame out, that is the hoop that holds two times the farthest place on
  each axis, as the place is on one side only. The sizes in the headers of
  DST, TBF, U01 and XXX count from the start on each side, so they are right.
- The record of a stop is at the place of the frame. The canvas shows a
  function at a stitch where its stitch is (`StitchPlan::function_place`).
- An Ink/Stitch file has no move; there is a note.
- A design with it has file version 2.

## Consequences

- The place is right only if the hoop on the machine is the hoop of the
  design. The help says so.
- A machine with its own frame-out function goes out two times if both are on.
- The test on the Tajima of the owner is open: `tools/make-sewout-kit-p29.py`
  makes six small DST files and a checklist. The kit has its place 45 mm from
  the middle, and refuses to write a file that goes farther than 46 mm.
