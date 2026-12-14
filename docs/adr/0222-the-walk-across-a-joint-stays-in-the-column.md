# ADR 0222: The walk across a joint stays in the column

Date: 2026-12-14 · Status: Accepted (a report of the owner, 2026-12-14).
Corrects ADR 0163 (less thread at the joints of letters).

## Context

The owner saw two short marks on the "E" of a logo (lettering from
shapes): stitches on the inside edge of the stem, over the gaps between
the bars. After **Break Apart** the marks were not there.

The "E" had two columns: the middle bar, and one column round the top
bar, the stem and the bottom bar. In a lettering object, a satin part
sews no underlay where another part of the letter lies, with
`JOINT_MARGIN_MM` (1 mm) round it (ADR 0163, `satin::underlay_off`).
The edge walk of the inside of the stem was in that margin from one bar
to the other. The walk that joined the points before and after was a
straight line between the inside corners of the stem. On the inside of
a bend that line is out of the column: it went 1 mm to the right of the
stem, over the gaps and over the middle bar, where no top stitch covers
it. **Break Apart** makes the parts objects of their own, with all their
underlay.

The corpus had 139 such walks: 399 mm of underlay out of its column,
the longest 8.3 mm in one walk. They were in the lettering of fonts too.

## Decision

- The walk across a left-out place goes along `Column::way_in`: the
  straight line if it stays in the column (tested at steps of
  `MIDDLE_STEP_MM` against the quads between the pairs of the column),
  else from the point to the middle line, along the middle line, and to
  the next point. The middle line is under the top stitches of the
  column.

## Consequences

- The marks on the "E" are not there: the walk goes from the bottom bar
  along the middle of the stem to the top bar.
- The corpus: 16 designs with lettering have 3 to 79 more stitches (a
  walk round a bend is longer than the straight line); the trims are
  the same. The travel that shows on the fabric goes down in one design
  (`embroidery-fonts-11`, 0.9 to 0.4 mm).
- The walk can still go over the part that is left out where the middle
  line goes over it (two columns that cross): it is under the top
  stitches of its own column there.
