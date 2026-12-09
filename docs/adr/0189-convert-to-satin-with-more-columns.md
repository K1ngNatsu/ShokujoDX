# ADR 0189: Convert to Satin with more columns

Date: 2026-12-09 · Status: Accepted (the owner, 2026-12-09: P24, "auto
satin for odd shapes that are not exactly smooth lines and curves").

## Context

Convert to Satin makes one satin column of a closed shape when one
column sews it well (`vector::rebuild`, `sews_well`, ADR 0041): a turning
column along its middle, or a ring column round one hole. Other shapes
became a fill with the satin stitch type (from a vector), or a fill
stayed as it was. On a tester's logo (an umbrella with ribbons and three
kanji, 51 shapes), 26 shapes stayed fills: the ribbons with their bows,
the parts of the canopy and most strokes of the kanji. Each is more than
one stroke.

The program has a way to make columns of the strokes of a shape: the
steps of lettering from shapes (ADR 0182). They split an outline into
strokes (ADR 0152), find the columns (the stroke finder), put the ends
of the columns at the corners of the outline (ADR 0154) and give the
columns an order with few trims (the route, ADR 0144). These steps are
in `emb-letter`, which uses `emb-model`, so `vector::rebuild` cannot call
them.

## Decision

1. `emb_letter::satin_columns::columns_of(rings, current)` gives one area
   the steps of lettering from shapes as one letter. The stroke finder
   sees the shape at the size of a letter whose strokes have its typical
   width (two times its area over the length of its edges) as 0.15 of the
   capital height (`STROKE_PART`, the stroke of a bold letter). The
   result is the satin columns with the satin settings of the design and
   the travel runs of the route, in the order of the route. It is `None`
   if the columns do not cover enough of the shape (the limit of the
   stitch type Auto of lettering, `GlyphShapes::columns_cover`).
2. `emb_letter::satin_columns::convert(kind, to, current, width)` is
   Convert as the program does it: `vector::from_vector` for a vector,
   `vector::rebuild` for another object. For Satin, a fill with the satin
   stitch type that it makes (a shape that one column does not sew well),
   and a fill that `rebuild` leaves as it is, become the columns of
   `columns_of` where they cover the shape. A shape that one column sews
   well stays one column.
3. The Convert command of the app (`AppState::convert_vectors`) and its
   change of a linked object call `convert`.

## Consequences

- On the tester's logo all 51 shapes become satin: 25 as one column, as
  before, and 26 as more columns (from 1 to 14), which cover 97 % to
  100 % of each shape. The thread more than 0.1 mm outside the outlines
  in the 3D view is 0.45 % of the thread (ADR 0188).
- The corpus design `convert-strokes` (the letters T, F and Y as shapes,
  and a bar) and the tests `a_shape_of_more_strokes_becomes_more_columns`
  and `a_fill_of_more_strokes_converts_to_a_column_for_each_stroke` keep
  the result.
- The columns are separate objects, with the travel runs of the route as
  running objects between them. A change of the shape later does not
  make them again (Convert again does).
- A wide area (the canopy of the umbrella) becomes wide columns with
  split stitches. A fill can be better there; Convert to Satin does what
  the user asks for.
