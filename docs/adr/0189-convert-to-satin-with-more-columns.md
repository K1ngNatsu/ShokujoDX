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

## The audit of P24 (2026-12-09)

A probe with hard shapes (`crates/emb-cli/tests/p24_probe.rs`) and a
review found these faults. All are fixed:

1. **Time and memory.** A box with 196 holes took 2.4 s on the screen
   thread, and the route made a map for each part before it counted the
   parts. `columns_of` refuses an area with more than `MAX_RINGS` (12)
   rings, an area longer than `MAX_CAPS` (8) capital heights (line art:
   a long thin stroke) and a result with more than `MAX_COLUMNS` (24)
   satins; it checks the coverage and the count before the tuning and
   the route (`shape_letters::convert_columns`). The route counts its
   parts before it makes its maps (`route::MOST_PARTS`). A refused area
   stays as `rebuild` makes it (a fill).
2. **Holes.** A shape whose hole goes the same way as its outline lost
   the hole: the stroke finder reads outlines with the nonzero rule.
   `shape_letters::nonzero` turns such rings first (also for lettering
   from shapes, ADR 0182).
3. **Separate parts.** All the regions of a fill were one letter, so two
   separate strokes far apart were one route with long travel. `convert`
   makes the columns of each region apart; a region that does not give
   good columns stays a fill.
4. **Coverage.** The limit is `MIN_COVER` (95 %), not the limit of the
   stitch type Auto of lettering (85 %): the user asked for satin, and a
   shape with 10 % of it open is not what the user asked for.
5. **The last stroke.** The advance of the letter left no room after the
   right edge (`shape_letters::LAST_GAP`).
6. **Linked objects.** A linked piece (ADR 0025, 0026) in the selection
   stopped the whole command ("unlink it first"): a linked piece converts
   one object for one (`from_vector` or `rebuild`), and the others get
   their columns (`a_linked_piece_converts_one_for_one_with_the_others`).

**Left as it is.** A narrow stroke becomes a narrow satin, not a run, as
the user asked for satin (lettering makes runs of columns under 0.8 mm,
ADR 0145). The travel runs of the route are plain running objects with
the trim settings of the design. The command runs on the screen thread;
the limits keep it short (the probe: no case over 1 s). A background job
is open work.
