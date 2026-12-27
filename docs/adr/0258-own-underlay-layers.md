# ADR 0258: Underlay layers of the user, and underlay for each section

Date: 2026-12-26 · Status: Accepted (P25 Milestone 2).

## Context

The model could keep layers one by one (`Underlay::Custom`; Ink/Stitch files
use them), but no window could set them. The underlay of a fill sewed first
for the whole shape. In a large fill with holes or arms, the fabric moves
between the underlay and the rows of the last part.

## Decision

1. The list of underlays has **Own layers**. It starts with the layers that
   the setting of now sews on the object (`emb_stitch::object::
   main_underlay_layers`), so the stitches do not change until the user
   changes a layer; with no underlay the list is empty. Letters of different
   widths can sew different layers. One list cannot keep all of them, so
   lettering starts with the layers of most of its letters, and the tooltip
   and the help say so. The fields are in `stitch_control::layers_fields`; Object
   Properties and the Lettering panel use them. The property bar has no
   place for them, and it does not offer **Own layers**.
2. A walk and a layer of rows have a stitch length (`stitch_mm`, 0: the
   standard length, 2 mm for columns and 3 mm for fills). Zigzags have none:
   their stitches go from side to side.
3. **A negative inset** puts a layer past the edge. In a column the pairs
   move out. In a fill the area grows, and the travel of that layer goes in
   the larger area (`Sewer::enter`); the travel of the rows stays in the
   shape. When the needle is outside the shape after the layer, the travel
   goes on from the nearest point of the edge, as for a row end with pull
   compensation. The layer stays 0.01 mm inside the area of its travel, so
   that rounding puts no point outside it.
4. **`FillParams::underlay_by_section`**: the sections of the rows
   (`fill::sections`) are the parts that sew with no travel between their
   rows. The ends of the rows of a section, with half a row more at its first
   and last row, are its shape (`fill::section_shape`). Each section sews its
   layers in this shape and then its rows, which start at the corner nearest
   to the needle. The last section keeps the corner that ends at the exit.
   The travel goes round the rows that are sewn, as before. The setting is
   for the fills with straight rows in sections (`FillPattern::has_rows`:
   tatami, program split, user split and gradient).
5. Limits for wrong files: at most 12 layers sew, a layer goes at most 10 mm
   past the edge, and the spacing and the stitch length have the smallest
   values of the engine.
6. The angle of a layer of rows is relative to the rows of the fill. A turn
   of the object turned it a second time (a fault of before, seen only on
   fills from Ink/Stitch files and from recognized stitches); now it stays,
   and a mirror turns it the other way.
7. Past the edge, the layer of a section grows only outside the fill, not
   over the rows of the section next to it.
8. Ink/Stitch files keep the stitch lengths of the walks and of the rows.
   They have no underlay for each section; the writer says so.

## Consequences

- The underlay of a section is a little smaller than the part of the
  underlay of the whole shape, because an edge run is on each side of a
  border between two sections: there are a few more stitches (less than a
  quarter in the test).
- Styles and templates keep the layers, because they are part of the satin
  and fill settings.
