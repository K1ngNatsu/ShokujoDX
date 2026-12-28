# ADR 0366: Chart tools for cross stitch

Status: accepted (P34 Milestone 4)

## Context

Cross stitch had a brush, an eraser and backstitch. A chart program also has
shapes, a flood fill, blocks and letters, and it can protect a color.

## Decision

- All tools work on cells: a list of columns and rows goes through
  `Design::cross_paint`. So the stitches, the chart and the file need nothing
  new, and an old program reads the design. The code is in
  `emb_model::cross_tools`.
- **Grid Shapes** draws lines, boxes and ellipses, as an outline of one cell or
  filled. A side has 1000 cells at most.
- **Fill Cells** takes the cells that touch at a side. An area of a color ends
  at another color or another kind of cross. An empty area ends at crosses and
  at backstitch lines along the sides of cells. An empty area that goes on to
  the outside is open: the tool says so and changes nothing. **Outline** puts
  backstitch round the area.
- **Select Cells** selects a box. A drag moves its cells, and a copy goes to each
  click. Mirror and turn also change the half, quarter and three-quarter
  crosses and the backstitch lines. A line goes with the box only if both its
  ends are in the box. The copy keeps its threads, so it can go in another
  design.
- **Grid Text** uses the letters of `emb_model::pixel_font` (7 cells high, our
  own drawing), with 1 to 20 cells for each dot.
- The lock of a color is the lock of its objects on the grid. A locked object did
  not lose cells before, but a new color could go on top of it, so a cell had two
  crosses. Now `cross_paint` leaves out the cells of locked objects on the same
  grid. A locked color cannot draw, either: the program says why.

## Consequences

- To Cross Stitch leaves a shape as it is when all its cells are locked.
- A cell can still have two crosses if two grids lie on each other.
