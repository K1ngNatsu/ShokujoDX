# ADR 0191: The reports after the first test of P24

Date: 2026-12-09 · Status: Accepted (the owner, 2026-12-09: the reports
of a test of the build of Milestone 5).

## Context

The owner tested the build of P24 Milestone 5 with the tester's files (a
DST of an umbrella and the SVG of the same design). The reports:

1. **A line where the shade starts.** On a satin in the 3D view, the
   light changed at a line along the column, not smoothly. The surface
   (ADR 0124) lays a stitch as a taut line over the heights under its
   middle line: the upper hull. The hull has corners (folds) where the
   thread leaves a thread under it, and the normal of the surface jumps
   there.
2. **The top of the umbrella lost a corner.** Recognize Objects made the
   star of stitches under the top finial (the knot of a tassel: stitches
   out from near one place and back) a satin or the underlay of the next
   column, so it sewed in a wrong place or not at all. The short wide
   column at the end of a rib was the underlay of the long column after
   it, also where it lay out of that column.
3. **Recognize Objects in the right-click menu,** only where it can be
   used.
4. **Merge Colors did nothing.** The Sequence panel showed the number of
   color changes that a grouping by color removes (blocks less threads),
   but the merge does not move an object under an object that it
   overlaps, and it compared boxes. In a design of many shapes all the
   boxes meet, so nothing moved.

## Decision

1. **A thread bends** (`surface::bend`). The taut line of a stitch gets
   two box means of `BEND_MM` (0.3 mm) on each side; the needle points
   stay. Where the rounded line goes into the threads under it by more
   than `SINK` (0.5) of its thickness, it is lifted: the lack, made wider
   by two means and meaned two times, so the lift has no corner and is
   never less than the lack. A thread is not a string with no stiffness.
2. **A fan stays stitches** (`part_objects::is_fan`). A pass of 8 stitches
   or more across is a fan when the needle points of one side are near one
   place: the median distance from their middle is less than 1 mm and
   less than 0.3 of that of the other side. A column has two rails along
   it, so its two sides have about the same size. A fan keeps its stitches
   at their place in the sew order, and the underlay that waits goes to
   the next top pass.
3. **A pass out of the column is not its underlay.** A lighter pass with
   less than 90 % of its needle points in the column of the next top pass
   is a column of its own (if it has the stitches across for one), else
   stitches.
4. **Stitches on top of an object stay** (`part_objects::with_objects`).
   A part that stays stitches goes with an object of its thread that
   covers it only if the object sews after it, or if it has 8 stitches or
   fewer (`FEW_STITCHES`). Stitches that sew after an object show on top
   of it. The records of a stitch object are in the order of the file.
5. **The object menu has Recognize Objects** when the command can be used
   (the condition of the ribbon command: stitch objects in the
   selection).
6. **Merge Colors compares areas** (`Design::optimize_color_changes`).
   Two objects overlap when their boxes meet and their areas meet: the
   area of a fill, satin or appliqué, the letters of lettering, a band of
   0.6 mm along a run or a stitch object, each 0.25 mm larger
   (`NEAR_MM`: the pull compensation and the edges). An object with no
   area overlaps all that its box meets. The number on the button is
   `Design::mergeable_color_changes`: the color changes that the merge
   removes (counted again after a change, not during a drag).

## Consequences

- The largest fold of a stitch over a run under it is 0.04 mm (0.15 mm
  before; the test `a_stitch_bends_round_a_run_under_it`). On the
  tester's DST and on columns of 1.5 to 8 mm the shade changes smoothly.
  The hashes of the pictures of the view bench changed.
- The tester's DST: the star under the top finial is stitches again, at
  its place; the end of the right rib is a satin of its own. Stitch
  objects 11 with 402 stitches (8 with 324 at Milestone 5), satins 142
  with 5,367 stitches (115 with 5,445). The area sewn again is 2,937 mm²
  of 2,971 mm² (2,902 mm²); cell by cell 5.5 % of the cells differ
  (6.3 %), 0.3 % with a tolerance of one cell (0.5 %).
- `tests/parts.rs`: the stitches of columns in a satin are 96.4 % (96.2 %);
  the measured columns have 305,164 stitches (303,966), and 96.9 % of them
  have the width and spacing of their source (97.1 %), more stitches in
  all. The other numbers do not change.
- The design from the tester's SVG (51 fills, 6 color blocks of 3
  threads): Merge Colors removes 2 color changes (none before). The third
  is a blue shape under a red one.
- Shortest Order (`emb_stitch::order`) still compares boxes.

## The audit of P24 (2026-12-09)

**Recognize Objects.**

- A wedge satin (a petal: a narrow inner end and a wide outer end) was a
  fan and stayed stitches. A fan now also has the needle points of its
  wide side `FAN_TURN` (120°) or more round the middle of its narrow side
  (`part_objects::is_fan`); a star goes round, a wedge does not. On the
  tester's DST the knot of the finial is still a fan (211° and 212°),
  and two places of 88° and 110° are columns again.
- A short pass of underlay with one turn out of its column (less than
  `INSIDE`, 90 %, in it) became a satin of its own. A pass is out of the
  column only with less than `OUT` (50 %) of its turns in it; between
  the two it stays with the column and is not a layer. With no column
  (`Column::new` fails), only the runs go out of it, as before ADR 0191.
- A few stitches (`FEW_STITCHES`) went with an object anywhere in the
  file. They go with it only next to it in the file (a tie at its start
  or its end), so a small knot sewn later on top stays. The box of the
  object is compared first, before its area is made.
- The stitches that stay sew in the order of the file (the window sorts
  the records of its stitch objects).

**Merge Colors.** A run with a border, a motif or cording, the cover of
appliqué and the pull compensation of fills and satins sew out of the
paths, and a merge could put an object under them. Each part of a cover
now reaches out by its stitches (`sequence::out_of_shape`) and half of
`NEAR_MM` (0.25 mm); the boxes that are compared first are the boxes of
the stitches (`sew_box`, with the guide of a ripple). A ripple and a cut
line have no cover: they overlap all that their box meets (a cut keeps
its place among them). Each part of lettering is an area of its own (two
parts that cross were out of the letter by the even-odd rule; no polygon
operation). A design with no color change to remove is not compared
(`avoidable_color_changes`). The test is
`covers_have_the_stitches_out_of_the_paths`.

A new object kind, or a setting that sews out of the paths of an object,
needs its reach in `out_of_shape`.
