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
  changes. The Ref Line window uses the same preview.
- A merge of many copies can take seconds. Its preview runs on a thread, one
  at a time, and the window says "The copies are being merged…". **Make
  Copies** is off until it is ready, and then puts in the design that the
  thread made. The areas join two halves at a time: 500 copies of a shape with
  600 points took 15 seconds and take 2 now.
- Right, below and the rows are those of the screen, also in a turned design.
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
