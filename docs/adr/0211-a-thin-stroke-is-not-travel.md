# ADR 0211: A thin stroke of a letter is not travel

Date: 2026-12-11 · Status: Accepted (the owner's choice of 2026-12-11:
travel that shows on the tester pictures first).

## Context

The plan marks its travel stitches (ADR 0167), and the measure of travel
that shows uses the marks (Design info, View > Check > Travel That
Shows). In a letter with a route (`Letter::fixed`), the stitch engine
marks each run as travel: the route makes its runs under the parts that
sew later.

In the Auto stitch of a TrueType font or of lettering from shapes, the
layout sews a column narrower than 0.8 mm as a run along its middle (a
bean stitch when it is long; `glyph::thin_run`, ADR 0145). That run is
a stroke of the letter, but the stitch engine also marked it as travel.
On two tester pictures with small lettering from shapes, the measure
gave the strokes as travel that shows: 11.5 mm on top of stitches and
3.9 mm on the fabric on a curved line of text (a false warning in Design
info), 21.8 mm on the fabric in the letters of a logo.

## Decision

- `PartTuning::stroke`: a run part that is a stroke of the letter. The
  layout sets it for each column that its Auto step makes a run
  (`layout::auto_stitches`).
- The stitch engine does not mark a stroke of a fixed letter as travel.
  It keeps the direction of the route (`Run::fixed`), and a travel to
  its start stays travel.
- Font files do not change. The runs of a converted Ink/Stitch font stay
  travel: in such a font a run can be a line of the letter or travel
  under its columns.

## Consequences

- The stitches do not change; only the travel marks.
- The curved line of text: 0.2 mm on top of stitches and 1.3 mm on the
  fabric (no warning). The logo: 5.1 mm on the fabric, the longest piece
  2.0 mm (no warning). The other tester pictures do not change.
- The corpus design `lettering-from-shapes`: 72 mm of travel in place of
  79 mm, 0.1 mm on the fabric in place of 1.4 mm (the snapshot
  `travel_shows`).
- The travel that still shows in the logo is real: the route made a
  travel run under a column, and the layout then made that column a thin
  run, which covers only its middle line. It is in the open work.
- Tests: `object::tests::a_stroke_of_a_fixed_letter_is_not_travel`,
  `layout::tests::a_thin_column_that_sews_as_a_run_is_a_stroke`.
