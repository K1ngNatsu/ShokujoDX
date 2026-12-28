# ADR 0320: One set of handles for the layout of a pattern

Date: 2026-12-27 · Status: Accepted (P31 Milestone 1).

## Context

A radial and a circular fill had a center in two number fields. Offset,
spiral and maze fills had no center: their rings are always the rings of the
shape. The other patterns that follow in P31 need a center, a size and an
angle too.

## Decision

- `emb_model::layout` knows which parts of an object have handles
  (`ObjectKind::layout_parts`), where the handles are (`handles`) and what a
  handle changes (`set_handle`). The tool, the fields and the tests use only
  these three. A new pattern adds an arm there.
- Values that exist stay where they are: the center of a radial fill, the
  place of a stamp, the target of a ripple. New values are in
  `FillParams::layout` (`PatternLayout`: center, size of the rings, turn,
  hole). A standard layout is not written, and the old code makes its
  stitches, so an old design stays the same to the bit.
- With an own center, size or turn, the outline of the shape (scaled and
  turned about its center of area) is one ring. The other rings are inside
  and outside of it, one row apart, and the shape cuts them. So a small or a
  moved ring does not change the density.
- The hole cuts a disc of 72 points out of the shape before the stitches are
  made. It is a hole for the stitches, not for the outline.
- The center of area turns, scales and mirrors with the shape. The middle of
  the box does not, but radial and circular fills keep it for old designs.
- The tool is `Tool::PatternLayout`. Each frame of a drag changes the object
  under one merge key: the preview is the design, a drag is one undo step,
  and a second finger takes it back.
- A center is a place in the design: a style, Copy Properties and a change of
  more than one object do not copy it. The hole, the size and the turn go
  with them.

## Consequences

- An island coil fill has no layout: its rings are columns of the shape.
- A fill of lettering has no center of its own in the Lettering window.
- A fill with a hole does not count as a cover for hidden travel and for the
  check of gaps.
- A design with a layout has file version 2 (ADR 0281).
