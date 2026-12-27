# ADR 0302: Garment sizes and measures on a product

Date: 2026-12-27 · Status: accepted · Phase: P29 Milestone 2

## Context

The product view (P16) shows a design on a drawing of a product. Each
drawing has one size, so an 80 mm logo looks the same on a small and on a
large shirt, and the user had to find the place by eye. A shop says: "75 mm
down from the collar".

## Decision

- `ProductView::size` is a `GarmentSize`: a name, a width and a length in mm.
  `None` is the drawing as before, so an old design has the same file and the
  same picture. The drawing stretches to the size; the design does not.
- **The letters XS to 4XL** come from the public size table of EN 13402-3
  (the chest girths of men). The width of the garment is half of the middle
  of the girth range, and the same ease as the drawing has. **The lengths are
  examples** (25 mm more for each size). The window says that these are
  examples: the user measures the garment and types its width and length.
- All products but the cap can have a size of their own. The cap has a curved
  front that its hoops go with.
- Limits: 100 to 1200 mm wide, 100 to 2000 mm long. A file with other values
  is refused.
- **Measures**: for each place on the product the window shows the distances
  from the design to the edges of the garment (the collar, the shoulder, the
  hem, the center line, the side seam and so on). A change of a number moves
  the design there. The numbers are to the box of the stitches.
- A size does not change the stitches, so the file version does not change.

## Consequences

- The measures are on a flat garment, as a person measures with a tape.
- The sizes of a maker of garments are not in the program: they are not
  public tables, and they are different for each maker.
