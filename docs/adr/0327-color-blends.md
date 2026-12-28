# ADR 0327: Color blends that share their rows

Date: 2026-12-27 · Status: Accepted (P31 Milestone 7).

## Context

A blend had two or more layers, each with an accordion profile from dense to
open. Each layer chose its rows with no look at the others. So some rows were
sewn in two colors, other places stayed open, and each layer had a first and
a last row, also where its color has no part. The densities had only a start
and an end, the user had to make each blend by hand, and nothing showed the
stitches and the trims that a blend costs. The accordion profile did nothing
on the curved fills and on motif fills.

## Decision

- **The layers share the rows** (`emb_model::blend::RowShare`, the setting
  `share` of a fill and of a satin column). Each layer has a density in
  percent at five places. The layers get parts of the range from 0 to 100 one
  after the other. Row `k` has the number `k · φ` without its whole part (`φ`
  is the golden ratio), and the layer whose part has this number sews the
  row. So where the densities are 100 % together, each row has exactly one
  color, and the rows of each layer are spread evenly. More than 100 % starts
  again at 0 (rows with two colors); less leaves rows open.
- A blend is made for the types with rows or rings: tatami, the split
  patterns, column fills, offset, spiral, circular, contour, Florentine,
  guided and motif fills, and satin columns of the satin types.
- **32 ready-made blends** in our own colors, all with 100 % together, and the
  **blends of the user** (`My Blends`, files with the ending `.embblend` in
  the folder `blends`, in My Assets and its packages). A file has limits: 2 to
  8 layers, densities from 0 to 100 %, names of 60 characters, 2 MB.
- A blend goes on a shape in its own colors (a color that the design does not
  have is a new thread) or in the nearest threads of the design. The first
  layer keeps the underlay, also when the layers change their places. The
  layer next to a removed layer takes its rows.
- The Blends window shows the stitches and the trims of the shape in one color
  and of the blend, before and after the blend is made. A thread counts them
  from a plan of this object only.
- **Density profiles** sew on offset, spiral, circular, contour, Florentine,
  guided and motif fills. An old file can have a profile there that did
  nothing, so the setting `curve_profile` says that it sews.
- An import in My Assets does not write over a pattern, a motif, a stamp or a
  blend of the user with the same file name: the new file gets a number. (ADR
  0328: this holds for each kind, and for the name in the file.)

## Consequences

- An old blend sews as before to the bit. When the user changes one of its
  densities, all its layers get shares.
- A design needs no copy of the blend: its layers have all the settings. So a
  design from another computer shows its blends.
- With even density, the rows of a curved fill have no order from one side to
  the other: such a fill has no profile and no blend.
- Where a contour fill comes together in a point, each layer goes to the
  point.
- Ink/Stitch has no shared rows. The writer gives each layer the spacing of
  its densities, with a warning.
- A style and the current properties do not take the share of a layer.
- File version 2 with a share or a profile of a curved type (ADR 0281).
