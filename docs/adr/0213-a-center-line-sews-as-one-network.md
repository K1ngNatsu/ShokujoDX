# ADR 0213: A center line sews as one network

Date: 2026-12-11 · Status: Accepted (the owner's request of 2026-12-11:
the trims between the pieces of one color in a busy drawing).

## Context

The anime drawing of the testers makes 118 trims in Picture to Design.
The open work gave 84 of them as trims between the pieces of one color.
A count of all the trims of the plan showed more:

- 84 trims between two objects of one color. Of the 67 between two
  areas, only 3 have another area of the color that could start within
  the trim distance (2 mm) of where the needle stops. The areas of one
  color are apart, with colors that sew before them between them. An
  order of the areas of each color does not help: a nearest-neighbor
  order of the areas (with the real end of each area from the stitch
  engine) gave 119 trims, and Shortest order 113 (140 with no overlap
  rule, as it breaks the routes of the satin areas).
- 19 trims inside line art runs. A center line (Click to Stitch, and line
  art in Picture to Design) is one running object with the middle line of
  each stroke of the area as a subpath. The subpaths sew in the order of
  the stroke finder, and the needle jumps from branch to branch.

The stroke finder ends a stroke where it meets another stroke, about half
a width from the middle line of the other. Two strokes that make a corner
both end before the corner.

## Decision

- A center line with more than one middle line has the run pass
  Branching (`RunPass::Branch`): the stitch engine sews the lines that
  touch as one network (`emb_stitch::network`).
- The middle lines of the strokes touch (`click::joined_ends`): an open
  end goes on to the nearest point of the middle line of another stroke,
  if that is at most the width of its stroke at the end (`JOIN_WIDTHS`)
  and not the end of that line (a junction). Else, with the nearest end
  of another middle line at most 1.5 widths away (`CORNER_WIDTHS`), it is
  a corner: both lines go on to the point where they cross, if that is at
  most 1.5 widths from each end, else this end goes to the other end. Each
  point of a join, 0.2 mm apart, must be in the area, so a join does not
  cross an opening. Each corner is joined one time.
- Branching sews each line one time and the fewest lines two times, so
  that the walk is one path (an Euler path). The nodes where an odd number
  of lines meet are the ends of the branches: the walk starts at the one
  nearest to the needle, the shortest ways (along the lines) between pairs
  of the others, nearest pairs first, are sewn two times, and the one that
  stays is the end. A ring sews one time round. Before, the walk went
  depth first, with each line out and back but the path to the farthest
  node: a ring was sewn mostly two times. A part with more than
  `MAX_PAIRED` (400) such nodes keeps that walk. Redwork does not change.
- The network walk sews a bean stitch (`RunningParams::repeats`) on the
  first pass of each line; the pass back is one time. Before, the walk
  did not sew the bean stitch.
- The walk uses a stack in place of recursion, as the lines of a picture
  can make a deep tree (ADR 0077). Lines whose boxes do not meet are not
  compared for crossings.

## Consequences

- The drawing: 101 trims in place of 118 (2 inside runs in place of
  19), 33 fewer stitches. Another picture of the testers: 13 trims in
  place of 15, 4 more stitches. The other pictures do not change their
  trims; no travel shows.
- The snapshot `bench__picture_bench`: the large picture has 4 trims in
  place of 5 and 2 more stitches; the line art has 9 more stitches (its
  square is one ring with sharp corners, not four lines with a travel
  stitch at each corner). The golden snapshots do not change.
- A Branching object of the user sews a ring one time, and a Branching or
  Redwork object with a bean stitch now sews the bean stitch.
- The trims between the areas of one color stay. The next idea of the
  open work: the trims inside the route of one large satin area (17 in the
  drawing).
- Tests: `click::tests::a_center_line_with_branches_sews_with_no_trim`
  (it failed with the subpaths sewn one by one),
  `network::tests::a_bean_stitch_sews_the_first_pass_of_each_line` and
  `network::tests::branching_sews_a_ring_one_time` (it failed with the
  depth-first walk).
