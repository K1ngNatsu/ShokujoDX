# ADR 0303: Steps and covers of appliqué

Date: 2026-12-27 · Status: accepted · Phase: P29 Milestone 3

## Context

An appliqué had a placement line on the outline, a tack-down and a satin
cover. Shops also cut the fabric on the machine along a line of its own, see
the placement line round the piece, and use open covers.

## Decision

- `placement_outside_mm`: how far the placement line is outside the outline.
- **A line with no room**: the lines with an offset are the boundary of the
  moved area (`AppliquePiece::moved`), so a line never turns inside out. A
  hole that is smaller than the offset, or a piece that is narrower, has no
  line there, and Object Properties says so. When no piece of a layer has a
  cutting line, the stop to cut is after the tack-down, as without one. The
  Ink/Stitch writer uses the same lines. With no offset the line is the
  outline to the bit.
- `cut_line`: a line on the fabric before the tack-down. The machine stops
  after it (`StopReason::CutFabric`), and not after the tack-down: the fabric
  is cut already. With `trim_stop` off there is no stop.
- **The covers** satin, zigzag and raised satin are patterns of the column
  that the engine had (`cover_satin.pattern`, P25).
- **E stitch and blanket stitch** (`cover_edge`) have their own generator
  (`emb_stitch::edge_stitch`): a line along the edge and a prong into the
  fabric at each step, at a right angle to the edge. The columns with an E
  stitch have their line in the middle of the column and turn badly at small
  corners. Each prong stays in its own part of the piece, so prongs do not
  cross at a point or in a narrow part; a prong that would be shorter than
  0.6 mm goes. There is a prong at each corner. The blanket stitch sews the
  line three times and the prong two times. On a curve the line has more
  needle points between the prongs, if it would be more than 0.1 mm away from
  the edge without them (not nearer than 0.8 mm to each other).
- `cover_corners`: the stitches of a column cover turn into the corners of
  the outline (as `SatinGeometry::from_closed_centerline`). The old satin
  leans along the sides of a sharp corner. The setting is on for a new zigzag
  and raised cover and off for satin, so an old design sews the same. The
  user can turn it on for satin too.
- All these settings are left out of the file at their usual values. A design
  where one changes what sews has file version 2 (ADR 0281), because an older program would
  leave them out with no message.
- **Ink/Stitch files**: the steps go out as before, with the new line and the
  offsets. An edge stitch goes out as a column with E stitches; the blanket
  stitch gives a note.

## Consequences

- A cover with edges left open (partial appliqué) sews each part as an open
  column, with no turn at its ends.
