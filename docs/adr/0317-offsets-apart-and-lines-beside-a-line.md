# ADR 0317: Offsets that separate and trim, and lines beside a line

Status: accepted (P30 Milestone 5)

## Context

The Offsets window made one outline round all selected objects that touch.
Users want an outline for each object, outlines that do not cross, and open
lines parallel to a line.

## Decision

- `OffsetTogether` has three ways: `Joined` (as before), `Apart` (an outline
  and a thread for each object) and `Trimmed`: as `Apart`, and the outline
  stops where it goes into the outline of an object that sews later. With
  more outlines, all of them stop at the outermost outline of the upper
  object, so no two lines cross. A trimmed outline is an open line.
- `emb_geom::parallel::beside` makes the lines beside a line. It moves each
  side out, puts in the corners, and splits all pieces where they cross each
  other or the edge of the area near the line. It keeps only the pieces whose
  distance from the line is the asked distance. So the result cannot turn
  inside out: with a very large distance on the inside of a curve, nothing is
  left.
- The boolean and buffer code of the regions stays for closed outlines. It
  has no buffer for one side of an open line.
- The Offsets window shows its lines on the canvas before the button makes
  them (ADR 0314).

## Consequences

The time of `beside` grows with the number of points times the number of
pieces. The lines of a design are short enough for that.
