# ADR 0332: Satin, lettering, cross stitch and stitches are cut between hoopings

Date: 2026-12-26 · Status: Accepted (owner: "Work through P25-P33"; phase
P33, Milestone 5). It changes the steps 3 and 4 of ADR 0032.

## Context

A fill and a line that do not fit one hooping were cut at the split lines.
A satin column, a lettering, a cross stitch and a stitch object went whole
to one hooping with a warning, and a part of them was outside the hoop.

## Decision

- **Whole if possible.** An object of these kinds that does not fit the
  hooping with most of it goes whole to another hooping where it fits. No
  join is better than a hidden join.
- **The cut is the cheapest way.** A column and a row of stitches are
  short steps. A step in its zone costs nothing, a step in the field of
  another hooping costs its length, a step outside the field 1,000 times
  its length, and a change of the hooping 15 mm for a column and 5 mm for
  stitches. So the cut is at the split line, and it moves only where a
  part does not fit. A column along the split line stays in one hooping.
- **Satin column.** Both rails are cut at the same stitch, and the rungs
  stay, so each part has the stitch direction of the whole column. The
  settings stay; an accordion profile goes on over the cut. A ring gets no
  cut at its start. All parts sew from the start to the end of the column:
  with parts in two directions, the light fell on them in different ways
  and the join showed in the picture. A column with stitches longer than
  the field (a letter of 40 cm) is cut along its length: each hooping gets
  a part of each stitch.
- **The overlap of a column is the join overlap** (1 mm as standard), half
  of it on each side of the cut, and never more. An error of 0.3 mm in the
  hooping then leaves no gap. In this short part the thread is two times
  as thick: 6.2 layers against 3.3 in the density map, as a satin on a
  fill. We tried a more open spacing there with an accordion profile (5.0
  layers), but the profile rounds the spacing of all of the column, and
  the rows of the parts can meet and leave a gap. A smaller overlap is not
  safe. The user can set it.
- **Lettering** is cut between letters. Each hooping gets a lettering
  object with its letters and all of the settings. A letter that fits no
  hooping is cut in its parts, and stays a letter: the knockout, the order
  and the tuning of its parts keep working. The travel lines of a letter
  in a fixed order stay out, because the column that hides one can be in
  another hooping.
- **Cross stitch** is cut along its grid, with no overlap: the holes are
  the same. The rows of each part start at the cut, because the turn at
  the far end of a row goes along a cell side and shows. A line on the
  grid that is too long is cut at a grid point.
- **Stitch objects** are cut at needle points, with no overlap: the two
  parts have the same needle point. A stitch across the split line goes to
  the earlier hooping, and the later one covers its end. In a fill the cut
  follows the needle points of the rows, so it is not a straight line.
  From row to row the needle goes on with one stitch of 4 mm or less, else
  with a trim. Each cut end gets two tie stitches of 0.6 mm in the thread
  direction. The switches for ties stay off, because the file has its own.

- **The sew order stays** (amendment, the independent audit). The machine
  sews all of hooping 1 before hooping 2, so an object that is not in the
  hooping of its zone can cover an object that must be on top of it. The
  program looks at the design in cells of 0.5 mm: in each cell, the object
  that sews last must be the last object of the design there. If not (2 mm²
  or more, the join overlap does not count), the object outside its zone
  goes to the first of its hoopings (if it must be below) or to the last
  one (if it must be on top): whole if it fits, else cut. If this is not
  sufficient, it is cut at the split line, and then the other object
  changes too. If the order is still wrong, a warning names the two
  objects. A letter on a fill that is cut is an example: the letter over
  the split line now goes to the later hooping. A design where no object
  covers another in the wrong order does not change.
- **All parts of a long stitch** (amendment). With a split line in the form
  of an S, a stitch longer than the field can go through one zone two
  times. Each part sews, as a column of its own. Before, only the longest
  part did.
- **A band of a column cut along its length** (amendment) is made before
  the cut: the parts are of the column of the band, with no band, and each
  part has its own underlay.
- **A trim in a stitch object** (amendment) stays between the lines where
  the file has it. The stitch of 4 mm or less over a cut does not go over a
  trim.

## Consequences

- An old design with hoopings that had the warning "does not fit the hoop
  and cannot be split" now gets a cut or the object in another hooping.
  All others have the result of before. The warning stays for a column
  with a rail of no length.
- A project file of one hooping has a lettering with some of its letters,
  but all of its text: a change of the text there makes all letters again.
- A test sews the parts together and compares them with the whole object
  for seven objects: no place is open, no thread is outside. The needle
  points of cut columns are less than 0.06 mm from the whole column.
