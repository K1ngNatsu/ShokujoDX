# ADR 0276: Output of a part of the design, and pictures of an area

Date: 2026-12-26 · Status: Accepted (P28 Milestone 5).

## Decision

1. **A part** is the selected objects, only the embroidery or only the
   rhinestones (the two decorations of ADR 0044 and P9). Export Machine File
   and Output Design have the choice, if the design has a part.
2. The part is a copy of the design with the other objects taken out, and
   its own stitch plan. The hoop stays, so the part sews at its place, and
   a missing name sews again on the same shirt. The checks (outside of the
   hoop and so on) are the checks of the part.
3. **No project file** is written for a part, and the design is not saved:
   a project beside the machine file would have a part of the objects and
   the name of the whole design. The names get a word: `rose part.dst`.
4. **Save Picture** (Output > Other Files) makes a PNG of the whole
   design, of the current view, or of a box that the user drags. It shows
   the design as the canvas does: a turned hoop does not turn it. The
   design picture of Output Design stays as it is (the design in the hoop).
   A side has at most 8,192 pixels.
5. The drag uses the box of the Zoom tool, and the tool of before comes
   back.
6. Two selections of one design are two parts (the independent audit,
   2026-12-27): the second one gets the name `rose part 2`, and the same
   selection again writes its own files again (ADR 0275).
7. A design in hoopings can be larger than its hoop, and each file has its
   place in the hoop. So Output Design of it, and of a part of it, has only
   the error "no stitches", as Send by Email.
