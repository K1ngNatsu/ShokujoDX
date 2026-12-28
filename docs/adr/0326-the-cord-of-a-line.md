# ADR 0326: The cord of a line with cording

Date: 2026-12-27 · Status: Accepted (P31 Milestone 6).

## Context

Cording sewed a line, a stop and a zigzag 2 mm wide. The program did not know
the cord: its width, its color and how much of it the job needs.

## Decision

- `RunningParams::cord` (`emb_model::Cord`) has the width (0.4 to 8 mm), the
  color, the spacing of the zigzag and a name. The needle points of the
  zigzag are 0.4 mm beside the cord. The default cord is 1.2 mm wide with a
  spacing of 2.5 mm, so a line of before sews the same to the bit, and its
  cord shows too.
- A cord is not a thread. It is not in `Design::threads`, so it changes no
  color count, no needle and no thread use. The worksheet has a list of its
  own: each kind of cord with its color, width, length and number of pieces.
  The note of the stop has the same.
- In the 3D view a cord is a row of `strand::Strand`s with a width of their
  own (`CordPart`), put between the stitches at the stop of its object
  (`strand::CordMark`). So the stitches before the stop are under the cord
  and the zigzag goes over it, also when a cord lies on a fill. It is not
  under tension, it makes no needle holes, and its surface has a twist. The
  check of the thread height counts it as a floor.
- The product view and the turntable take the same parts
  (`strand::segments_with_cords`). The flat pictures, the canvas with the
  flat look and the sheets show the area of the cord under the stitches.

## Consequences

- The length is the length of the line. The operator cuts the cord longer for
  its ends; the program says so.
- In the flat look a cord is under all stitches, also under a fill that sews
  before it.
- Version 2 of the file only when the width or the spacing is not the default
  (ADR 0281): the color and the name do not change the stitches.
