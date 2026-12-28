# ADR 0316: A shape library

Status: accepted (P30 Milestone 5)

## Context

The program had a rectangle, an ellipse, a star and a ring, each for one
stitch type.

## Decision

- `emb_model::shape_library` has 52 shapes in six groups. We drew each one for
  this program: a few lines of code give its points. No shape is a copy of a
  shape or a symbol of another program.
- A shape has an outline of one or more rings and can have holes. A test
  checks that no edge crosses another, that the holes are inside and that the
  shape fills its box.
- The shape becomes a fill, a running line, a satin column along its outline
  (a line with a width) or a vector. The current properties of the design give
  the stitch settings.
- A column along a shape is as wide as the field says, or narrower: it must not
  go over itself at a neck or fill a part of the shape, and the holes stay
  open (`shape_library::column_width`). A small hole that would make the
  column much narrower (the eye of a fish) has no column. A message says the
  width when it is narrower.
- The library is a tool with a window (`shapes_window.rs`). The window is open
  while the tool is on. A drag gives the box, and a click places the shape
  30 mm large.
- The objects are normal objects. Nothing in the file says that they come
  from the library.

## Consequences

The ids of the shapes are in the settings file, so a shape keeps its id. A
settings file with an id that the program does not know gives the standard
settings of the drawing tools.
