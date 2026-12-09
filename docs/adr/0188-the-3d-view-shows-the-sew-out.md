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
