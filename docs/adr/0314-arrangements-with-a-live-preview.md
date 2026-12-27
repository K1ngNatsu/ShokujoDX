# ADR 0314: Arrangements with a live preview

Status: accepted (P30 Milestone 4)

## Context

The Arrangements window made copies with no preview, so the user made them,
looked, and took them back.

## Decision

- One function (`arrangements::make`) makes the copies. The button runs it on
  the design. The preview runs it on a clone, and the canvas shows the
  outlines of the objects that it gives (`ghost.rs`). So the preview and the
  result cannot differ, also with a merge; a test compares them for each kind.
- The preview is made again only when the design, the selection or a value
  changes. The Reference Line window uses the same preview.
- New values: distances between edges or centers, a shift and a mirror for
  each second row (`ArrayWays`), an oval and copies that stay upright
  (`WreathWays`). The standard values give the arrangements of before.
- On an oval, the copies have the same distance along the line, and each one
  is square to the oval.
- "Merge copies that touch" joins only a source object with its own copies:
  fills whose areas overlap become one fill, and lines and columns whose ends
  meet become one line or column. The merge uses the code of Join.
- An arrangement makes at most 20 000 objects (`MAX_ARRANGED`).

## Consequences

500 copies stay fast. The time test of the arrangements holds this.
