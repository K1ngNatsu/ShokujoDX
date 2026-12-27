# ADR 0286: Select by stitch type, and center lines of columns

Date: 2026-12-27 · Status: Accepted (P26 Milestone 6).

## Context

By Type selected all lines, all satin columns or all fills. A user who wants
to change all motif fills, or all zigzag columns, had to find each one. And a
satin column became a line only as its outline (To Outline), not along its
middle.

## Decision

1. `emb_model::stitch_type::StitchType` is the group and the name of the
   stitch type of an object: a line type, the column type of a line with a
   width, a column type, a fill type, or another kind of object.
   `StitchType::all` is the list, made from `ColumnPattern::ALL`,
   `FillPattern::all` and `ObjectKind::TYPE_NAMES`, so a new type is in it. A
   test makes an object of each type and looks for it in the list.
2. **By Type** has the three entries of before and a submenu for each group. A
   type that the design does not have is gray; the others have their number.
   Locked and hidden objects do not count, as in the other commands that
   select.
3. A line has one type: its cut, its ripple or its motif come before its run
   style, and Redwork and Branching before the bean stitch.
4. **To Center Line** (`emb_model::vector::center_line`) makes a running line
   along the middle of each selected column, with the current line settings,
   in the thread and at the place of the column. A ring gives a closed line. A
   line that sews as a column gives its own line. A linked object keeps its
   link (`Design::convert_linked`).

## Consequences

- The middle line has straight pieces, 0.05 mm from the true middle at most.
- The bands of a column of bands each give their own line.
