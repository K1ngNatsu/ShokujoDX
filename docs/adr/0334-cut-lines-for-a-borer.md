# ADR 0334: Cut lines for a borer

Date: 2026-12-27 · Status: Accepted as a test (P33 Milestone 2; owner: "Work
through P25-P33"). It becomes a full function when a tester cuts clean holes.

## Context

A borer is a knife on a needle bar of a multi-needle machine. It makes the
holes of eyelets. The program had cut lines for the needles of the cutwork
kits of home machines (ADR 0051), but none for a borer.

What is public:

- The manuals of the maker for the boring device of Tajima machines (the
  user's manual of BORING DEVICE II, 2016, and the manual of a machine family)
  say: the device is on a needle bar, and the user sets the bar on the panel.
  When the machine changes to this bar, it moves the frame 12 mm to the front,
  because the knife is 12 mm from the needle. Other settings of the machine
  leave this move out ("as the data is") or take the offset of the data out and
  add their own.
- The instruction manual of a Barudan machine says: the user types the number
  of the needle that has the borer.
- No public description of DST, TBF, U01 or of another format, and no part of
  pyembroidery, has a code for a borer.

## Decision

1. **No code of our own.** Borer in is the color change to the needle bar of
   the borer. Borer out is the next color change.
2. **Formats: DST and TBF (Tajima), U01 (Barudan).** For the others no public
   text says how the machine finds the borer, also not for TAP (Happy) and EXP
   (Melco). The notes of the export say that, and that the file must not be
   sewn.
3. **The borer is a color** (`Thread::borer`). A design is a list of color
   blocks, so each part of the program (the sew order, the player, the sheets,
   the hoopings) keeps the block. It is no thread: it uses no thread and is not
   in the list to buy, a new shape of its color does not get it, a thread chart
   and a merge of colors leave it out.
4. **Specialty > Cutwork, kit Borer (test)**: the selected lines stay at their
   place in the sew order and become cut lines with this color. There are no
   lock stitches and no trims: there is no thread, and each of them is a cut
   more. The needle bar goes up at the jumps between the lines. A machine whose
   format has no borer keeps the trims, as for the cutwork kits.
5. **The needle bar is in the machine settings** (`FileSettings::borer_needle`).
   No thread goes on it, also not one that the user gave this needle. Without
   it, the file has a normal needle there, and the notes of TBF and U01 say so.
   A DST file has no needles: the user types the sequence of the worksheet.
6. **The offset of the knife is 0 in the file** as standard, because the machine
   adds it. A machine with the setting "as the data is" needs it in the file
   (`borer_offset_mm`, DST and TBF only): the cuts move to the back by the
   offset, so the frame goes to the front, with a jump there and back. The
   canvas shows the holes at their real places. The size of the design in the
   header of the file has the moved cuts, and the program does not check that
   the moved frame stays in the field of the machine.
7. **The project file has version 2** when it has a borer: an older version
   would sew the lines with a needle and a thread.

8. **The cuts keep their place in the color order.** A border sews over the edge
   of a hole after the cut. So **Group by Color** groups the colors only between
   the cuts, and a design with all the names of a list has in each copy the
   order stitches, cut, stitches (the cuts of all copies in as few blocks as
   possible). This also counts for an object that has a cut line inside it
   (ADR 0284). Optimize Color Changes never moves an object over what it
   overlaps.

## Consequences

- The window and the help say that it is a test. The tester must check: the
  machine changes to the borer at the block, the holes are at the right place
  with the offset by the machine and by the file, and the thread before and
  after the block is cut.
- A DST file has long jumps as several jump records. A machine that cuts the
  thread after some jumps can start its trimmer between two holes. The manuals
  do not say what it does on the bar of the borer.
- Files of the program with no borer are the same to the byte.
