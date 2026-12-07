# ADR 0182: Lettering from shapes

Date: 2026-12-07 · Status: Accepted (the owner, 2026-12-07: "Yes, plan
and build"). Phase P23, `docs/design/p23-plan.md`. Done in software
(Milestones 1 to 4 and the audit of P23).

## Context

The text of an imported logo is often outlines with no font. The owner
wants these shapes to sew as the lettering engine sews letters. Convert
to Satin (ADR 0041) makes one column along the middle of a shape, so a
letter of more strokes ("A", "R") becomes a fill with the satin stitch
type.

The lettering engine takes only the outline of a letter from a TrueType
font. The split into strokes, the stroke finder, the ends, the route and
the Auto stitch all work on the outline.

## Decision

1. **The engine** (`emb_letter::shape_letters`) makes letters from the
   rings of shapes:
   - each region (an outer ring with its holes) is a letter. A small
     region over or under a letter (a dot, an accent), with strokes at
     least 0.4 times as wide as the strokes of the letter, is a part of
     the letter whose outline is nearest to it (the loop of a script "j"
     goes under the "i" before it). A region in a hole of a letter (the
     dot in a zero) with an area of at least 5 % of the hole is a part of
     it (text in the hole of a badge ring is not);
   - the groups are by the mean width of the strokes of a letter (two
     times its area divided by the length of its edge), not by its
     height: the capitals and the small letters of a text have strokes of
     about the same width. In the order of their widths, letters less
     than 1.6 times apart are in one group. A small letter (a full stop, a
     comma) goes in the group of the nearest letter. Each group becomes
     one lettering object;
   - the letters are in reading order: lines from top to bottom, and the
     letters of a line by the middle of their area (the tail of a script
     letter moves the middle of its box). The baseline of a line is the
     middle of the bottoms of its letters;
   - the capital height of a group is the middle height over the
     baseline of its tall letters (more than 1.1 times the middle height
     of the letters), or of all its letters if no letter is tall (text of
     capitals). A descender does not count. Shapes have no capital height
     of a font; the measure is within 15 % of it for the bundled fonts of
     the exit test (the ascenders of a script font are taller than its
     capitals);
   - each letter is made as a TrueType letter (`Font::make_route`): in
     the units of a font (the capital height 1000, the baseline at 0, the
     advance to the start of the next letter on its line, so the route
     finds the tail of a script letter), the stroke finder with the split
     of Latin letters (with no split only if that has less than half the
     faults and at least one fault less, `glyph::split_faults`), then at
     the capital height of the embroidery fonts the tuning of the ends and
     the route with the outline.
2. **The lettering object keeps the result** (`Lettering::shapes`,
   `emb_model::ShapeLetters`): the outline, the place, the baseline, the
   columns and the route of each letter. The design file has all of it, so a design
   opens with no work of the engine and sews the same on each computer,
   as the letters of an embroidery font do.
3. **The layout** of such lettering (`layout::shapes_layout`) takes the
   letters from the shapes through a `LetterSource` (`ShapesSource`): no
   text, no font, no line. Each letter stays at its place; the height
   scales all of it. Made bold makes the strokes wider, and the letters
   stay at their places (the letters of a font also get wider advances).
   The envelope bends the box from the capital height over the first
   baseline to the last baseline, as for a font. The settings of lettering apply as for a font: the
   stitch type (Auto: columns where they cover the letter), the edits of
   single letters, made bold and italic, mitre corners, the envelope,
   the Auto stitch of the columns, the size range from the typical
   column width. `emb_letter::relayout` makes the letters from the
   shapes for each source that it gets, so the code that lays lettering
   out does not change.
4. **The text** of such lettering is one U+FFFC (object replacement
   character) for each letter, so the edits of single letters keep their
   indexes. The program shows "Lettering from shapes" in place of the
   font and the text.
5. **The command** is Lettering > Lettering from Shapes (also in Artwork
   > Convert, ADR 0184, and in Convert of the object menu), as a background job: a small window shows the
   progress and a Stop button. The selected fills and vectors are in
   parts by thread (fills) or by color (vectors, with the nearest thread
   of the design, as Convert does); the groups of each part become
   lettering objects of that thread, in the place of the first shape of
   the part in the sew order. It is one undo step. If the shapes changed
   while the job ran, nothing changes. A selected shape with no area (a
   line, a speck under 0.01 mm², a ring that crosses itself so that its
   parts cancel; `shape_letters::usable`) is not a letter and stays as it
   is (the audit of P23: before, the command removed it with the other
   shapes of its thread).
6. **The app** shows no text, font, spacing, alignment, direction,
   baseline or kerning for such lettering, does not open the Lettering
   window for it, and does not change its font (Change font, the kiosk).
   `emb_letter::relayout_shapes` lays it out with no font.

## Consequences

- A logo with text as shapes gets the columns, joints and route of the
  lettering engine, and the settings of lettering.
- The design file is larger: each letter keeps its outline and its
  columns.
- A new version of the engine does not change the letters of a saved
  design. To get the letters of the new engine, convert the shapes again
  (a later command can do it from the kept outlines).
- A new place that lays out lettering needs no change. A new place that
  shows the text or the font of lettering uses `Lettering::from_shapes`.
- A new part of `ShapeLetters` with coordinates needs its check in
  `project::out_of_range`.
