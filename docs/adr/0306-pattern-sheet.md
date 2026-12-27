# ADR 0306: Pattern sheet

Date: 2026-12-27 · Status: accepted · Phase: P29 Milestone 6

## Context

A user with no cutting machine cuts the fabric by hand and needs the pieces
on paper at full size. The numbers on the paper must be the numbers of the
worksheet.

## Decision

- `emb_render::pattern_sheet` gives each piece of each appliqué a number, in
  the order of the objects, the lower layers of an object first. The number is
  always of the full design, also when objects are selected.
- The pieces lie in rows, as they lie in the hoop. A piece that fits only when
  it is turned by 90° is turned, and its text says so.
- **A piece that is larger than the paper** goes on more sheets. Each sheet
  has a frame to cut on and half diamonds with a letter where two sheets
  join. There is no overlap, as on the hoop template.
- The first sheet has the line to test the scale. The PDF has two decimals of
  a point (0.004 mm). A test reads the lines out of the PDF, joins the sheets
  and measures them: the error is less than 0.05 mm.
- **The worksheet** shows the numbers on its picture, and a list of the
  pieces, when "Pattern sheet" is on in Output Design. It is off at the start,
  so the worksheet of an old design stays the same. `emb-cli output --pattern`
  and the `export` tool for agents have it too.
- Limits: 100 sheets for a piece, 500 for a design. The program names the
  pieces that it left out.

## Consequences

- The sheet has the outline of the piece, not the placement line or the
  cutting line with their offsets.
- The outline is seen from the front. For a paper that goes on the back of
  the fabric the user prints a mirrored sheet with the print program.
