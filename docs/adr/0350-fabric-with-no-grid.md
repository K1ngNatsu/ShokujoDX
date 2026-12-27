# ADR 0350: A fabric shows no grid of its repeat

Date: 2026-12-27 · Status: Accepted (request of the owner).

## Context

A fabric is one repeat of about 16 mm (ADR 0127). Its loops and fibers are
random in the repeat, but the repeats are all the same. On a large area (a
towel in the kiosk, a hoodie, a large hoop) the eye sees the same spots again
and again, in a grid.

A larger repeat only makes the grid larger, and it needs much memory: a
repeat of 64 mm has 16 times the texels.

## Decision

1. The repeat stays. It shows in **patches** (`fabric::Patches`): the corners
   of a grid of triangles are the middles of the patches, about 11 mm from
   each other. Each patch moves the repeat by another amount, from a hash.
2. Where patches meet, their values go into each other in a narrow edge. For
   loops, fibers and leather, the mean of two places is flatter than each of
   them, so the difference from the mean gets the gain 1/√(sum of the squares
   of the weights). Then the edges do not show.
3. In a weave, a patch moves only by whole turns of the threads (4 for a
   twill, 2 for a plain weave), and there is no gain. The threads go on
   straight, and only the loose fibers and the heather change.
4. A patch moves by whole texels of its zoom level. A part of a texel would
   make one patch less sharp than the next one.
5. On the canvas, in the 3D look and in the relief of a pile, the patches
   repeat after 4 repeats (about 64 mm), so that one texture has them all. On
   a product (`Shade::at_free`) they never repeat.

## Consequences

- The tests measure how much the light of a place is as the light one, two
  and three repeats away: it was more than 0.99, and it is less than 0.25.
- A texture of the canvas has 2048 texels on each side at the largest zoom
  (16 MB) and takes about 45 ms, one time for each zoom level and color.
- The picture of a fabric from a photo of the user (ADR 0301) is not changed.
- The stitches do not change.
