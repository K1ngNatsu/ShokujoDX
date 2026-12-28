# ADR 0324: Curved fills with even density

Date: 2026-12-27 · Status: Accepted (P31 Milestone 5).

## Context

The rows of a contour fill keep a fraction of the way from side to side, so
they come close together where the shape is narrow. The lines of a radial
fill are up to two times too dense, and rows that follow a line are too dense
where the line is steep or where two guide lines come together. The density
map showed up to 7.7 layers in the test shapes, where one layer is even.

## Decision

`FillParams::even_density` is for contour, radial, guided and Florentine
fills (`emb_stitch::even`):

- Contour: the rows are the lines at half a spacing, one and a half and so on
  from the middle line of the shape. Each row is made from the row before
  (an offset of the area round the line), so the time does not grow with the
  corners of the line. The rows end at the edge of the shape.
- One guide line (also Florentine): the same, from the guide line.
- Between two guide lines, the rows have an order: the middle, the quarters,
  the eighths and so on. A row sews where the way between the guides has room
  for its place in the order. So the rows change from the one line to the
  other, and their number changes with the width.
- Radial: the same order round the center. Line `k` starts at the radius
  `k * spacing / 2π`, where the circle has room for `k` lines.

A new design keeps the setting off, as before, but **Fill Between Lines** has
it on. This command makes a guided fill from two open lines. **Bend Rows**
and **Follow Lines** take several fills: each fill gets a copy of the lines,
and the rows of all of them are at the same places.

## The test

`crates/emb-cli/tests/even_density.rs` makes the density map of five fills in
six shapes (a square, a circle, a shape with holes, a narrow neck, a star and
a crescent). In the cells at least 2 mm in the shape, 90 % have 0.8 to 1.4
layers, the mean is 0.98 to 1.1, and no cell has more than 2.2.

## Consequences

- The rows of an even contour fill do not all follow the edge of the shape.
- Rows that end in the shape make more turns. A fill 340 mm wide with one of
  these types takes at most 1.3 s on the computer of the developer (3 s
  between two guide lines).
- Ink/Stitch has parallels of a guide line (`guided_fill_strategy` 1): the
  writer and the reader use it. For the other types there is a warning.
- File version 2 with the setting (ADR 0281).
