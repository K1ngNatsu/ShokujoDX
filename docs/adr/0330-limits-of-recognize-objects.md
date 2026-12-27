# ADR 0330: Limits of Recognize Objects

Date: 2026-12-26 · Status: Accepted (owner: "Work through P25-P33"; phase
P33, Milestone 3)

## Context

Recognize Objects (ADR 0131 to 0134, 0190, 0191) decides with fixed
numbers what is a satin column, a fill or a line. The numbers are right
for most files. But a shop has its own rules: a satin of 9 mm catches on
clothes, so it must be a fill; an open fill of 3 mm is a decorative line;
a file with long satin stitches and no jump codes breaks at 12.5 mm.

There are about 80 numbers in the modules. Most of them have no meaning
for a user (the angle of a leg, the part of the needle holes of a bean
stitch).

## Decision

- **Seven limits** (`emb_art::parts::Limits`): the widest satin, the
  longest stitch, the closest and the widest rows of a fill, the angle of
  the rows, the shortest line and the fewest stitches of an object. The
  other numbers stay fixed.
- **The standard value is today's value.** The longest stitch is 12.5 mm
  and the row angle 12°. The program had no number for the others, so
  their standard value is 0: no limit. The functions without limits call
  the functions with the standard limits.
- **An object out of a limit becomes a simpler kind, or stays stitches.**
  A column wider than the limit is rows when its stitches are at one
  angle; the fill then has the normal stitch length, because rows of one
  long stitch are what the user does not want. A column that turns has no
  one angle, so it stays stitches. Rows too far apart become a line along
  their needle points. No stitch is lost. For the longest stitch, only a
  long stitch that is alone is a move; two long stitches one after the
  other, of about the same length, sew (a wide satin), and they stay.
- **The window follows.** The limits are in a closed part of the window,
  with Standard Values. A change makes the objects again on a thread, one
  job at a time; the result of an old value does not show after a new one.
  Make Objects waits for the result, so the user sees it
  first. An object of the same stitches keeps its check mark.
- **The settings keep the limits** at Make Objects. Open with "Recognize
  objects when a file opens" and View > Stitch Parts use them. The check
  of machine files does not: its findings must not depend on them.

## Consequences

- The exit tests of the recognition (`parts.rs`, `outlines.rs`) did not
  change.
- Values of a changed settings file go in their range
  (`Limits::in_range`).
- The width limit counts the mean width of a column, so a letter with one
  wide end stays a satin.
