# ADR 0188: The 3D view shows the sew-out

Date: 2026-12-09 · Status: Accepted (the owner, 2026-12-09: P24, "the
display engine must more accurately represent height and outlines").

## Context

Two testers compared the 3D view with the consumer reference product and
with a sew-out of the same logo (P24, `docs/design/p24-plan.md`). In the
3D view, the stitches of the columns went past the outline of the shapes
by up to 0.4 mm. The sew-out was on the outline.

Two things made the difference:

- The surface (ADR 0124) drew each stitch as a thread with round ends
  past its needle points: each stitch looked half a thread width longer.
  On the fabric, the thread goes down into the needle hole.
- The view put the stitches at the needle points of the stitch file. The
  pull compensation of an object puts the needle points out (0.2 mm on
  each side of a satin column by default), because the fabric pulls the
  stitches in when they sew. The view showed the compensation, but not
  the pull that it cancels.

## Decision

1. **The ends of a thread.** In the tiles of the surface
   (`Laid::tile`), the round end of a thread stops at its needle point:
   the middle line of the round part is half a thread width shorter at
   each end. A stitch shorter than the thread is wide (a lock) is a round
   spot of the width of the thread, as before.
2. **The pull of the fabric.** `strand::marks` gives the record ranges
   of the satin columns, appliqué, fills, lettering and stitch objects a
   `Pull`. `strand::strands` moves their needle points in with
   `strand::pull_points`: the stitches that go on in one direction (each
   within 30° of the first) are a line; the ends of a line move in by the
   pull (at most a quarter of its length), and the points between them
   in proportion. A line of one stitch (a satin stitch, a row of a fill
   in a narrow place) has the pull of satin: the pull compensation of the
   base settings of a satin column (0.2 mm), because the base settings
   are for the base fabric (woven cotton), and `pull_mm` of the fabric of
   the design. A longer line has the pull of a fill
   (`strand::FILL_PULL_MM`, 0.1 mm, with the `pull_mm` of the fabric), but
   in a satin column and in appliqué the pull of satin. Runs and cross
   stitch have no pull.
3. **Only the view.** The stitch file, the stitch plan, the needle points
   on the canvas and the stitch list do not change. The surface, the
   tiles of the canvas, the pictures (ADR 0130), the product view and the
   tilt view show the pulled points. The fabric is found in the built-in
   catalog: a fabric of the user's `fabrics.toml` that is not in it pulls
   as woven cotton.

## Consequences

- A column with the base settings shows on its outline
  (`a_column_with_the_base_settings_shows_on_its_outline` in
  `tests/view_bench.rs`). On the tester's SVG at 100 mm, the thread more
  than 0.1 mm outside the outlines went from 15.8 % to 0.8 % of the
  thread of the satin columns and from 4.2 % to 1.1 % of the thread of
  the fills.
- A fill in a narrow place with no pull compensation shows narrower than
  its outline, as it sews. A column with too little pull compensation
  shows narrow: the view shows what the settings do.
- The snapshot `view_bench__pictures` changed (all the pictures with
  stitches).
- The pull is a model with two values. A measure of sew-outs on more
  fabrics can change them.

## Part 2: heights that show (P24 Milestone 3)

The testers saw the heights of the stitches in the pictures of the
reference product with no tilt view. In the 3D view a thread was almost
as light on its sides as on its top, and the highlight of the fibers lay
on all of each thread, so a black thread showed as a mid gray.

1. **The light of the room on a thread** is less (`sheen::AMBIENT` 0.45,
   `DIFFUSE` 0.778: a flat top in the default light keeps the color of
   its thread), and it comes from the sky over the surface: a slope gets
   the part `(1 + n.z) / 2` (`sheen::diffuse_in`; linear in the normal).
   So the sides of each thread are dark, and a column with its round
   stitches shows higher than a fill.
2. **The band of the highlight.** The highlight of the fibers
   (`sheen_of`) is multiplied by `sheen::gloss_in`: how much the slope
   faces the half vector of the light and the eye (a power of 8; 1 where
   it faces it). It is a band on the top of each thread, a little toward
   the light, at 1.5 times the highlight of the kind (`GLOSS_GAIN`). A
   dark thread stays dark, with a light line on each stitch.
3. **What is not thread** (the fabric, appliqué fabric, stones) keeps the
   light of P18 (`sheen::fabric_diffuse_in`): the fabrics were compared
   with photos (ADR 0127), and with more contrast the tone curve made a
   white fabric darker at a large zoom than at a small one.
4. **The zoom levels.** The tile channel `diffuse` holds the diffuse
   light times the gaps and the shadow, and the new channel `gloss` the
   band times them, both made at the detail (`Surface::finish`), so a
   zoom level has the mean of the light of its pixels (the mean of a
   product is not the product of the means).

The test `round_threads_show_and_a_dark_thread_stays_dark` keeps the
result; the tests of the zoom levels and of the eight satin angles keep
theirs. The snapshot `view_bench__pictures` changed again. A tile has 21
bytes for each pixel (20 before; the audit of P24 corrected the count).

## The audit of P24 (2026-12-09)

The pull moved points that do not pull in a sew-out: the step of a fill
along its edge (the ends of its rows slid along the edge), runs, bean
stitches (they left their needle holes), the runs of lettering and the
outlines of stitch objects. The bands of a column (ADR 0171) pull on one
line from two sides, so they got gaps.

1. `strand::pull_points` first finds the lines, then pulls only a line
   that goes back and forth with the lines next to it: a line next to
   it goes back (`BACK_COS`) with its free end `ZIG_MM` (4 mm) or nearer
   (the stitches of a satin, the rows of an open zigzag), or the line
   after the next goes back over a line of `ZIG_MM` or shorter (the rows
   of a fill and their step). A line that comes back into a needle hole
   of the line before it (`SAME_HOLE_MM`: a bean stitch, a lock) is not
   pulled. The step itself is not pulled.
2. A satin with an active band (`SatinParams::active_band`) gets no pull.
3. The bend of a stitch uses the vectors of its scratch (no new vector for
   each stitch). `Surface::bytes` counts 21 bytes for each pixel.

The test `steps_runs_and_bean_stitches_keep_their_places` keeps the
result (rows on a slant edge, a run, a bean stitch). The hashes of the
view bench changed (the runs, the steps and the bands of the reference
designs).

## Part 3: the round sides of a raised area (2026-12-09)

The owner compared the pictures of the reference product: a wide satin
is flat on top and darker at its round sides, more with more underlay.
In the 3D view the light across a satin was almost even. The heights
had the shape (a measure across a 6 mm satin: with no underlay flat at
0.2 mm, with an edge walk and a zigzag flat at about 0.45 mm with a
round side about 0.8 mm wide, with two zigzag layers a dome of 0.6 mm),
but the slopes of the round sides are small next to the round top of
each thread, so the light did not show them.

1. **The light of the room on a raised area.** `Surface::finish` makes
   the mean of the heights in `ROOM_RADIUS_MM` (1 mm; two means of half
   the radius, so a nearer height counts more) and its slope at each
   pixel. A thread gets the part `1 - ROOM_DARK × (1 - z)` of its light
   (`ROOM_DARK` 12, `z` the vertical part of the normal of that slope,
   at least `ROOM_MIN`, 0.5). The round top of each thread is not in the
   mean, so only the shape of the area shows: the sides of a satin with
   underlay are about 38 % darker than its middle, of a satin with no
   underlay about 22 %. It goes into the `diffuse` and `gloss` channels
   at the detail (with the gaps and the shadow), so the zoom levels keep
   their mean light. The apron of a block has the radius
   (`apron_for`).
2. **Tried and not kept.** A round side made again from the distance to
   the edge of the area changed the heights little: the heights had the
   round side already. A highlight of the fibers that goes as a fiber
   dips (round a side, into a needle hole) made only the side away from
   the light darker, and it was made at each zoom level, so the mean
   light of a dark design changed by 7 % between the levels.

The test `a_satin_with_underlay_is_darker_at_its_round_sides` keeps the
result (it fails with the light before). The snapshot
`view_bench__pictures` changed for all designs of the reference set. The
tile tests (`every_corpus_design_has_all_its_tiles`, `tile_budgets`) pass
with the larger apron.
