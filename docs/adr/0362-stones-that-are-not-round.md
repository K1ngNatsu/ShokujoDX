# ADR 0362: Stones that are not round

Status: accepted (P34 Milestone 2)

## Context

A rhinestone was a circle with an SS size. Shops also set squares, drops,
navettes, hearts and other shapes. They have a direction, and a circle round
them is too large for the overlap check and wrong for the template.

## Decision

- `Stone` has a `shape` (`StoneShape`: round, square, rectangle, oval, navette,
  drop, triangle, hexagon, heart, star), a width and a length in mm. The size
  of a round stone stays its SS number. A square, a triangle, a hexagon and a
  star have one size.
- The outlines are our own simple geometry (arcs, polygons, one formula for the
  heart). They are not the outline of the product of a maker. The user sets the
  size that the bag shows, and the clearance of the holes takes small
  differences.
- `Bling::turn_deg` turns the stones. In a run and in rings, 0° points the tip
  along the line. In rows and for single stones, 0° points the tip up. A mirror
  and a turn of the object keep each stone as it looks.
- A run puts the stones by their size along the line plus the gap. Rows of a
  shape are as far apart as the shape is high plus the gap, with each other row
  half a step moved. A stone of a fill is whole inside the area.
- The overlap check uses the outlines. Two round stones use the formula of
  before, so a design with round stones is the same to the bit.
- The canvas, the sheets, the pictures, the 3D view and the template use the
  outline of `PlacedStone`. In the 3D view a shape is a new kind of piece
  (`PieceKind::CutStone`): a flat table and a slope to its outline.
- A design with such a stone has version 2 of the file (ADR 0281): version 0.9.0
  would make a template with round holes.

## Consequences

- A shape that no list has (a letter, a logo) is not possible.
- Rows of drops or triangles do not turn each other stone to save room.
