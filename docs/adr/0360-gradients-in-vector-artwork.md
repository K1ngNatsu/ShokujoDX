# ADR 0360: Gradients in vector artwork

Status: accepted (P34 Milestone 1)

## Context

A fill of vector artwork had one color. A gradient of a file became one color
with a warning, and a user could not draw one. A fill with stitches can have a
gradient of its spacing, and a tartan or blend makes fills that lie over each
other. So the program can sew a gradient of two and more threads, but nothing
connected it with the artwork.

## Decision

- `emb_model::gradient::Gradient` is a list of 1 to 16 colors with places from
  0 to 1, and a shape: a straight one from a point to a point, or a round one
  with a center and two half axes. The points are points of the design in mm.
  They move, turn, scale and mirror with the object.
- `VectorStyle` has `gradient: Option<Gradient>`. `fill` stays and holds the
  mean color. A program of before this phase does not know the gradient and
  shows the mean color. A file with no gradient is the same to the byte. No
  new version of the file is necessary: artwork does not sew.
- The limits are in `Gradient::is_sound`: at most 16 colors, places that go up,
  points in the range of a design. `project::out_of_range` refuses the others.
- **Convert to Fill** of a straight gradient makes a fill for each color (at
  most 6), each with a gradient of its spacing, in one group, each with its
  thread. This is the function of the tartan and the blends
  (`tartan::gradient_layers`), so the sum of the threads stays about even.
- **A round gradient has one color as stitches.** The gradient of a fill goes
  across its rows; there is no fill with a density that changes round a point.
  To Satin and To Outline have one color, too, and so has a linked piece,
  because a link has one object for one. A message says how many gradients
  became one color. We do not make steps of rings: they show as rings, and the
  user can make them with Offsets.
- Import as **embroidery objects** makes the same group of fills.
- The canvas draws a gradient row by row on the screen, with a color at each
  end of a piece. A row is cut where the gradient has a color of its own; a
  round gradient has 12 rings of pieces. A test compares the picture with the
  formula.
- Copy of properties lays the gradient over the box of the other shape.

## Consequences

- SVG (in and out), PDF (in and out), EPS (out) and the project have the
  gradient. EMF and DXF have the mean color or none. EPS files that come in
  still have one color for a gradient, with a warning.
- A gradient in the outline of a shape, a pattern, a mesh and a gradient that
  repeats become one color, with a warning, as before.
