# ADR 0282: Empty stitches, empty jumps and needle out

Date: 2026-12-27 · Status: Accepted (P26 Milestone 2).

## Context

Industrial machines take more commands than a stitch and a trim. An empty
stitch goes in the same hole again. An empty jump is a jump record with no
move: some machines use one or more of them as a command. And the frame can
move along a path with the needle out, for example round a part that is thick.
The program made none of these, and the writers left out each jump with no
move.

## Decision

1. These are functions at a stitch (ADR 0280): `FunctionKind::EmptyStitches`
   and `EmptyJumps` with a count (1 to 50), `NeedleOut` and `NeedleIn`. No new
   kind of record is needed: they are stitches and jumps in the plan.
2. **Empty stitches and jumps are at the needle point itself**, also at the
   first point (after the lock stitches) and the last one (before them). After
   a trim at the same stitch, the lock stitches come first and then the empty
   stitches.
3. **Needle out** makes jumps of the stitches after it, up to `NeedleIn` or
   the end of the object, one for each needle point, so that the frame follows
   the path. The next object always starts with the needle in: the machine
   jumps to its first stitch, so there is no needle point on the path. The
   thread is locked where the needle goes out, and again where it comes in,
   as for a trim: many machines cut at the jumps, and a PES or PEC file has a
   trim at the first of them (the audit of 2026-12-27; before, there were
   lock stitches only with a trim). An object with no lock stitches (Tie-In
   and Tie-Off off) has none there. In the middle of an object the program
   writes no trim: a trim at the same stitch does. An object with the
   needle out from its first stitch is a path of the frame: the machine trims
   before it, but not if the object before says that it never trims.
4. **The writers**: a jump at exactly the place of the record before it is a
   wanted one (`common::is_empty_jump`); the plan makes no other. DST, TAP, EXP,
   XXX and U01 write it. In JEF and TBF such a record means a trim, and PES, PEC
   and VP3 files are for machines that make their own jumps: there it is left
   out. A jump that only the rounding to 0.1 mm makes empty is left out in all
   formats, as before. VP3 has no jumps, so a path with the needle out is one
   straight move there.
5. **The program says what a file does not have**
   (`emb_formats::design_notes`): in Export, Output Design and its jobs, Send to
   USB, the email, the sheet of the hoopings, `emb-cli convert` and `output`,
   and the export tool for agents.
6. **A trim at a stitch in PES and PEC files.** These files have a trim only in
   the jump after it, and after a trim at a stitch the object goes on at the
   same place, with no jump. So the plan writes a jump with no move after such
   a trim. The PES and PEC writers write it as the trim; the others leave it
   out. With other functions at the same stitch the jump comes right after the
   trim, two trims are one, and there is no such jump where the machine moves
   after the trim, so no file gets a jump that nobody asked for.
   Where a color change or a stop comes right after a path with the needle
   out, a PES or PEC file has one needle point at the end of the path, as the
   format cannot have the change after a jump; the program says so.
   A JEF machine trims at a jump of more than 3 mm, so a JEF file cannot
   have the trim, and the program says so.
7. A design with **needle out** has file version 2 (ADR 0281): without it, the
   path would sew. Empty stitches and jumps do not need it.

## Consequences

- The reader of a DST file gives the empty stitches. As before, it takes three jumps in a row as a trim and leaves out jumps with no move,
  so empty jumps do not come back from a machine file. A stitch object has no
  second needle point in the same hole, so the empty stitches of a file that is
  opened go too, as before.
- A machine that trims at a number of jumps can trim on a path with the needle
  out. The sew-out kit asks for this on the machine of the owner.
- The exit test of the milestone (the owner's Tajima runs the files) is open:
  `tools/make-sewout-kit-p26.py` makes seven small DST files and a checklist.
