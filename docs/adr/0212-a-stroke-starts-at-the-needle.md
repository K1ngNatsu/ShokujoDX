# ADR 0212: A stroke of a letter starts at the needle

Date: 2026-12-11 · Status: Accepted (the owner's choice of 2026-12-11:
the travel that still showed after ADR 0211).

## Context

After ADR 0211, the letters of a logo of the testers still had 5.1 mm
of travel on the fabric (the longest piece 2.0 mm), and a curved line of
text 1.5 mm. The open work gave the cause as a travel run of the route
under a column that the Auto stitch makes a thin run. The records of the
longest piece showed another cause.

In a letter with a route (`Letter::fixed`), a part starts where the part
before it ends. If the first needle point of a part is nearer than
`MIN_TRAVEL_MM` to the needle, the letter sewer took it out, and the plan
joined the needle to the next point with a travel stitch. For a stroke
that is a bean stitch (a thin column sewn as a run, ADR 0145), the plan
makes the bean from the points of the run: the first segment of the
stroke was the link, one travel stitch and not three. The stroke had a
gap of one thread at its start, and the travel of the route next to it
(the lead from the letter before, up the leg of the letter) was not
covered.

## Decision

- The first needle point of a stroke (`PartTuning::stroke`) that is the
  needle goes to the needle; it is not taken out. The first segment is a
  segment of the stroke: a bean stroke sews it three times, and it is
  not travel.
- A travel run of the route and a column keep the rule of before: their
  first point is taken out. A travel run then keeps its way along the end
  edge of the part before and the start edge of the next one
  (`object::along_edges`); with its first point at the needle, that way
  was lost (one stitch fewer and a stitch off the edge in the corpus
  design `embroidery-fonts`).

A trial moved the points of the travel runs that lie in a thin column
onto its stroke. It took 0.2 mm more off the logo, and 2 more trims when
the ends of the runs moved too; it was left out.

## Consequences

- The logo: 0.7 mm of travel on the fabric in place of 5.1 mm, 18 more
  stitches, no new trim. The curved line of text: 0 mm in place of
  1.5 mm, 18 more stitches. The other tester pictures do not change.
- The golden snapshots do not change. The snapshot `travel_shows`: the
  corpus design `lettering-from-shapes` has 70 mm of travel in place of
  72 mm and none on the fabric (the first stitch of a stroke is not
  travel; its stitches do not change).
- Test: `object::tests::a_bean_stroke_from_the_needle_sews_its_first_stitch_three_times`
  (it failed with one pass).
