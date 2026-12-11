# ADR 0197: Picture to Design takes its edges from the picture

Date: 2026-12-10 · Status: Accepted (the owner's report of 2026-12-10:
the logo of a test picture as artwork from the wizard had letters with
notches and cut corners, and the same picture from Trace Picture did not;
"Would the picture wizard be better off tracing the picture into a clean
SVG for basing its stitch work off of?").

## Context

The wizard simplifies the picture to a grid of the **Detail** (0.15 to
0.4 mm a pixel for a logo, ADR 0195), reduces it to a few colors and
removes specks. Its stitch step (`smart::digitize`) traced that grid.
Trace Picture traces the picture at its own pixels (up to 4,096 on a
side). A detail of 0.3 mm is 3 to 6 pixels of a usual logo picture, so
the shapes of the wizard had steps of 0.3 mm on each slanted side. The
smoothing of the trace (0.8 pixel of the grid) cannot remove a step that
large, and a corner between two steps became a notch or a cut corner.
The fault showed most in letters: 2 to 3 pixels of the grid across a
stroke.

A trace of the picture at its own pixels (a "clean SVG") has good edges,
but it does not have what the Simplify step gives: the colors that the
user chose and merged, and no specks, no noise and no soft edges of
anti-aliasing as areas of their own. The stitch step needs both.

## Decision

- **Two grids.** The simplified picture (the grid of the detail) decides
  the colors and the areas. A finer grid decides where their edges are
  (`smart::with_edges`): the size of the detail divided by a whole number,
  near `smart::EDGE_MM` (0.05 mm a pixel), but not finer than the pixels
  of the work picture (at most 1,200 on a side) and with at most 16
  million pixels.
- **The colors of the fine grid.** A pixel of the fine grid in a cell of
  the detail with no other color next to it takes the color of its cell.
  A pixel near an edge takes the nearest (CIELAB) of the colors of its
  cell and of the cells next to it, from the color of the picture at that
  place. So no color comes back that the Simplify step merged or removed.
  An edge pixel that two or fewer of its eight neighbors share (a sliver
  of a third color between two colors, a pixel of noise) takes the most
  common color round it.
- **The stitch step traces the fine grid.** `digitize` gets the fine grid,
  its transform to mm and the smallest area of the trace in fine pixels.
  The sizes of the stitch step (the line widths, the satin widths, the
  areas of details on top) are in mm, so they do not change.
- **Only flat art.** A picture with no main colors (a photo,
  `reduce::main_colors`) and a picture no finer than its detail stay on
  the grid of the detail.
- **Where.** The wizard (preview, Artwork only, Finish) and the picture
  bench call `with_edges` before `digitize`. The corpus design
  `smart-logo` simplifies at the size of its picture, so it does not
  change.

## Consequences

- On the logo of the report, the letters of the artwork have the straight
  sides and corners of Trace Picture. On a test triangle simplified at
  0.4 mm a pixel, the largest distance of the outline from the triangle
  went from 0.42 mm to 0.14 mm (the test
  `the_edges_of_flat_art_come_from_the_picture`).
- The time of the stitch step stays near what it was (the eleven test
  pictures: 0.01 to 3.9 s; the picture with ten colors went from 5.0 to
  3.9 s, a headphone figure from 0.4 to 1.5 s). The trace of the fine
  grid takes 10 to 60 ms.
- The number of objects can change: a letter with clean sides more often
  becomes lettering or satin columns, and a sliver at an edge is not an
  area of its own.
- The snapshot of the picture bench changed.
- The wizard keeps its steps. The answer to the question of the report is
  that the wizard already sews from vector shapes (the trace of its
  grid); the fault was the size of the grid that it traced, not the lack
  of vector shapes.
