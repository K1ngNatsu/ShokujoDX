# ADR 0305: Fill with Fabric and the pieces of an appliqué

Date: 2026-12-27 · Status: accepted · Phase: P29 Milestone 5

## Context

A drawing for a quilt or a window in the style of stained glass has many
areas between lines. The user made each piece by hand.

## Decision

- The tool **Fill with Fabric** uses the region finder of Smart Fill
  (`emb_geom::linework::enclosed_area`, ADR 0092): the lines are bands, so
  crossings, T joints and small gaps need no special work.
- **The gap**: bands of 0.8 mm first, then 0.3 mm. With the narrow bands
  first, a click in an area with a larger gap gives that area together with
  the next one, which is not what the user sees. A click between two lines
  that are nearer than 0.8 mm needs the narrow bands.
- A line that ends inside an area does not divide it; a closed shape in it is
  a hole.
- **Time**: the search takes the lines near the click first, in a window that
  grows until the area is in it. It runs on a thread. The click waits 0.1 s
  for it; after that the program goes on, and the piece comes when the area is
  found. If the design changed since, the program asks for the click again.
- A new appliqué has the settings of Current Properties, as from the other
  commands.
- **One object**: each click adds a piece to the selected appliqué, so 20
  areas have two stops and not 40. Shift+click starts a new object. The piece
  gets the fabric of the object, if all its pieces have the same. A locked or
  hidden object gets no piece. The tool does not add the same area two times.
- **The sew order**: the fabric sews before the first object with stitches on
  the edge of the area or in it (lines, text, all kinds), so they stay on the
  fabric. If the selected appliqué sews later than that, it comes to a place
  before it (`Design::add_applique_piece`). If an object would go over or
  under its other pieces with that (`Design::together`, ADR 0285), the piece
  is a new appliqué with the same steps, and the program says so.
- **Merge Fabric Pieces** makes one piece of the pieces of a layer that touch
  (up to 0.3 mm apart), with the fabric of the largest one. More than one
  selected appliqué becomes one object. Each other piece keeps the color of
  its own object, and the program says when a piece sews in another thread
  now. Combine Appliqué does the same. An edge with no cover keeps none. An
  appliqué that would go over or under another object with that does not
  merge, and the program says so.
- To separate the pieces is **Break Apart**, which makes one appliqué of each
  piece, as before.

## Consequences

- Two pieces side by side each have their cover, so the covers lie over each
  other on the shared line. The user turns the cover of one edge off (Edges
  with cover).
