# ADR 0214: A run goes along a sewn edge in place of a trim

Date: 2026-12-11 · Status: Accepted (the owner's request of 2026-12-11:
the trims inside the route of a large satin area). Changes ADR 0189 (the
route of Convert to Satin).

## Context

Convert to Satin (and the satin areas of Picture to Design, ADR 0194)
routes the columns of one area as one letter: the router finds the order
and the directions with the fewest trims, and a travel run goes only
under the columns that sew after it (`route::Router::passable`). The
anime drawing of the testers had 17 trims inside the routes of five large
areas of hair (jumps up to 44 mm), and the black logo of the testers had
trims inside its large areas too.

The hair strands touch at their sides. After a column, the needle is at
its end, often a free end with no column that sews later near it. The
way to the next column goes back along the column that was just sewn,
and the router did not let a run go there: it made a trim.

A wider beam search (48 and 200 routes in place of 12) gave 4 to 6 trims
in place of 7 in the two largest areas: the order was not the cause. With
runs along the sewn edges in the search of the order too, the drawing had
91 trims, but the stitch step took 1.5 times as long.

## Decision

- A travel run can also go along the edge of a column sewn before it, at
  most 0.3 mm in from its edge (`SEWN_EDGE_MM`) and at most
  `SEWN_EDGE_PART` (0.35) of its half width: where the satin stitches
  turn. The measure of travel that shows (ADR 0167, 0178) takes travel
  there as hidden in the turns, and the stitch engine sends the joins of
  fixed letters along the edges at the same distance (`object::along_edges`).
- A step along a sewn edge costs `SEWN_COST` (10) times a step under a
  column that sews later, so a run goes under the columns where it can.
- Only the links of the chosen order that are trims try such a run
  (`LetterJoins::sewn_edge`, `Router::sewn_edge`); the search of the
  order does not change. The cells of the map, the joins and the shared
  search of the router are kept apart for the two kinds of run.
- Only Convert to Satin (`shape_letters::convert_columns`) sets it. The
  routes of fonts, of lettering in TrueType fonts and of lettering from
  shapes do not change.

## Consequences

- The tester pictures: the drawing has 93 trims in place of 101 (141 more
  stitches), the black logo 40 in place of 49 (156 more stitches), and
  another picture 8 in place of 14. The other pictures do not change; no
  more travel shows. The stitch step takes as long as before.
- The golden snapshots, the picture bench and the snapshot of travel that
  shows do not change: their satin areas have no trim that a run along an
  edge takes.
- The trims between the areas of one color stay (77 of the 93 trims of
  the drawing are between pieces of one color), and 11 of the 25 links
  inside the routes of the drawing that were trims have no way along the
  edges either.
- Test: `route::tests::a_run_goes_along_the_edge_of_a_sewn_column_in_place_of_a_trim`
  (a "#" of four columns that go past the crossings: 3 trims without the
  runs, none with them; each point of a run is under a column that sews
  later or at the edge of a column sewn before).
