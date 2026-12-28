# ADR 0315: Columns to one side of the line, and lines with sections

Status: accepted (P30 Milestone 5)

## Context

A column of fixed width had the drawn line in its middle. Users trace the
edge of a shape, so they want the line as the edge. A line with a run, then a
satin, then a run took three drawings that had to meet.

## Decision

- `Defaults::column_side` puts a new Column C to the left or the right of the
  drawn line, in the direction of the line. The program makes the middle line
  at half the width beside the drawn line (`emb_geom::parallel`, ADR 0317) and
  makes the usual column of it. The object has no new field, so an older
  program reads it and the file version stays. In Reshape, the middle line or
  the rails show, as for each column.
- Where the drawn line turns tighter than the width, the column cuts the
  corner. If nothing is left, or the column would fall into parts, there is no
  object, and a message says why. A section with no room goes, and the
  message says how many are missing.
- A line that crosses itself or comes back near itself (a signature) has the
  column on its side all along: `sections::InParts` halves the line where the
  line near the cut leaves room, until the line beside each part is whole, and
  joins them.
- A circle at the pointer shows the width and the side.
- **Section Line** is a new tool. Its state is a list of the sections
  that ended. The curve goes through all points, so a section does not change
  the shape of the line. Each section becomes a line object: a run, or a line
  with a width. They get the same thread, join at their ends
  (`join_to_last`), and are one group. All is one undo step.
- A section with no stitches makes no object, and no join goes over it.

## Consequences

A user changes one section later as each object of a group: with a
double-click. The sections do not stay connected when the user reshapes one
of them.
