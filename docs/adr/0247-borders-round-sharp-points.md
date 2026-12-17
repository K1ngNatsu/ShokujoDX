# ADR 0247: Borders round sharp points and from a corner

Date: 2026-12-17 · Status: Accepted (the owner's report of 2026-12-17).
Changes ADR 0192 (borders along closed lines).

## Context

The owner made a fill from a region of a sketch (a parallelogram with a
point of 26.6°) and added a satin border of 1 mm inside it with
**Border Trace**. The border at the point and along the slanted side did
not look as the borders of ADR 0192: its stitches went along the edges,
as a rope, and the point had spikes. The fill came from a sketch, but a
fill drawn with the same outline gets the same border: the cause is the
shape.

`SatinGeometry::from_closed_centerline` (ADR 0192) refused the line, so
the border sewed with `from_centerline`, which moves each point of the
line along the bisector of its corner (spikes, and the rails go back and
forth near a sharp point). A probe with triangles and a border of 1 mm
found two causes:

1. **A sharp point.** At each corner, a rung goes along the bisector
   from one rail to the other, if it is shorter than three widths. Round
   a point of 26.6°, the inside rail has its point half the width /
   sin(13.3°) = 2.2 mm from the corner of the line, and the outside rail
   its mitre 1 mm out: the rung is 3.2 mm. With no rung there, the rails
   do not go side by side between the rungs on each side of the point,
   and the check of ADR 0192 for a narrow part (`fans`) refused the line.
   Points of 20° and 26.6° failed.
2. **A line that starts at a corner.** The rails started at the point of
   each rail nearest the start of the line. At a corner, the rung along
   its bisector then went back round the start of the rails, and the
   column did not use it. Triangles of 50° and 60° failed (all their
   corners turn 115° or more). A polygon of Border Trace always starts at
   a corner. Squares passed the check, but their first corner also had
   no rung: the stitches went into the inside corner there, and did not
   turn as at the other corners.

## Decision

1. **The reach of a rung of a corner** (`corner_reach`) is the length of
   the bisector between the rails at that corner, with a quarter more:
   half the width × (1 / cos(turn / 2) + `MAX_MITER`). It is at least
   three widths, as before. A point of 26.6° and a border of 1 mm: 4.0 mm.
2. **A line that starts at a corner** (a turn of more than about 18°
   between two sides of at least half the width, as the corners of
   ADR 0192) has its rails start across the corner, where the bisector of
   the corner meets each rail (`ring_hit`). The start of the rails is
   then the rung of that corner, and the stitches turn before it as
   before the other corners (`band_rungs` takes the turn of the start).
   A line that starts on a side or on a curve starts as before.
3. The length of the turn round a corner is one function
   (`turn_length`), for the corners and for the start.

## Consequences

- The border of the report and its twin (the other fill of the logo)
  sew as satin across the border on all sides, and the stitches turn
  round the point. Triangles with points from 20° to 60° get their
  rails (tests `a_closed_line_with_a_sharp_point_has_offset_rails` and
  `a_closed_line_that_starts_at_a_corner_starts_across_it`).
- Round a sharp point the column is long at the bisector (3.2 mm for
  the border of the report). The fill under it covers the point; the
  mitre of the outside rail stops at `MAX_MITER` half widths (1 mm), as
  before.
- A border that starts at a corner starts at the outer corner, not on
  a side. The golden corpus: one border in each of five designs changes
  (`borders` 5 stitches less, `arrangements` the same number,
  `content-clipart` 2 more, `content-families` 7 less and its extent
  0.1 mm wider at the mitre of the first corner, `view-cutwork` 1 more).
  The longest stitch of `view-cutwork` is 3.88 mm in place of 3.68 mm:
  the rung along the long axis at the first point of the lens, as at its
  other point. The pictures of the view bench of `view-cutwork` are one
  pixel narrower.
