# ADR 0322: Carving stamps of the user, and stamps on satin

Date: 2026-12-27 · Status: Accepted (P31 Milestone 3).

## Context

There were 39 built-in stamps, and they worked only on tatami and
program-split fills. The user could not make a stamp.

## Decision

- `Stamp::from_drawing` makes a stamp from lines in mm, and gives the place
  where they are drawn. The window **My Patterns** has the stamps of the user
  too (`.embstamp` files in the folder `stamps`, limits as in ADR 0321).
  **Carve into the Fill** presses a drawing into the largest selected object
  and removes the objects of the drawing, in one undo step.
- `SatinParams::stamps` has the stamps of a column, also of the column of a
  line with a width. `emb_stitch::stamps::pressed` puts needle points into
  the finished top stitches where they cross the lines, at least 0.5 mm from
  other needle points. So all other settings of the column stay the same.
- A fill of satin or a flexi split presses its stamps in only with
  `FillParams::stamps_on_satin`. A file of before could have stamps there
  that did not sew, and it must sew the same.
- Stamps are places in the design: a style, Copy Properties and Current
  Properties leave them out.
- A mirror mirrors the drawing of a stamp too. Before, it only turned the
  stamp, which was wrong for a drawing that is not symmetric.

## Consequences

- The stitch types that have no stitches from side to side (zigzag, E stitch,
  coil, motif and others) have no stamps.
- Stamps on satin give file version 2 (ADR 0281). A stamp of the user on a
  tatami does not.
