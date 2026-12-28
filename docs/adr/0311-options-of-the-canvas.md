# ADR 0311: Options of the canvas and the zero of the rulers

Status: accepted (P30 Milestone 2)

## Context

The canvas had one grid distance, a snap in both directions, a fixed zero at
the hoop center, and a wheel that zooms. Users want a choice for each.

## Decision

- `CanvasOptions` (`canvas_options.rs`) has the snap directions, the grid
  distance in Y, the crosshair, the scroll at the edge and the wheel. It is
  one field of the settings, and the settings file has it only when an option
  is not the standard. All standard values are the behavior of before.
- The snap in one direction works on the directions of the screen. The
  program finds the point in both directions, then the other place comes from
  the pointer. A construction line on a slant holds the point where the line
  crosses the free place, so the point is on the line.
- The zero of the rulers is a part of the design (`Design::ruler_zero`, view
  coordinates, as the guides), because the numbers of a design belong to it.
  `None` is the hoop center and is not in the file. The rulers, the grid, the
  guides, the X and Y fields, the backdrop and the status bar count from it.
  Machine files, the messages of the export and the sheets still count from
  the hoop center: the machine does.
- The scroll at the edge is off at the start. While no button is down, it
  waits 0.35 s, so a move of the pointer to the ribbon does not scroll.
- The wheel that scrolls takes both directions of a touchpad. Ctrl and the
  wheel zoom in each choice.

## Consequences

An older program does not read `ruler_zero` and counts from the hoop center.
The stitches do not change, so the file version stays.
