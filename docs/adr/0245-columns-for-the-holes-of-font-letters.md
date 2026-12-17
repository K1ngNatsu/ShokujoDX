# ADR 0245: Columns for the holes of font letters

Date: 2026-12-17 · Status: Accepted (the owner's request of 2026-12-17,
after ADR 0240). Adds to ADR 0100 (the second pass of the stroke finder),
ADR 0154 (the steps of the ends) and ADR 0240 (columns for the holes of
shapes).

## Context

ADR 0240 gave columns to the holes of shapes (lettering from shapes,
Convert to Satin). The letters of fonts kept the second pass of ADR 0100:
it runs only on a letter that the columns cover less than 85 %, and a part
less than 3 % of the letter is a notch. So some letters of fonts also had
parts with no stitches. A survey of the four embroidery fonts whose source
font is in the program (all their letters, at a capital height of 25 mm):

- The "a" of Anton, and the accented letters made from it: the foot under
  the slanted end of the stem (16.9 mm²), in the font file and in
  lettering in the TrueType font.
- The "@" of Varsity: the crossbar of its "A".
- The "<" of Pacifico: its round point.
- The "¶" of Block Sans: its bowl.
- The "¤" of Block Sans and of Varsity: one of the four spokes had no
  column (11.1 mm² and 13.8 mm²). The stroke finder covers such a short
  wide part only to 16 % to 23 %, so the second pass did not keep its
  columns.

## Decision

- The letters of TrueType fonts (lettering in a TrueType font, and the
  converter of embroidery fonts) get the step of ADR 0240: after the
  choice of the split, each part that the columns do not cover and that
  a circle of radius `glyph::HOLE_RADIUS_CAP` × the capital height fits in
  gets its own columns (`GlyphShapes::fill_holes` in `Font::shapes`). The
  radius is 0.03 of the capital height (0.75 mm at 25 mm, as for shapes),
  because a letter of a font sews at all sizes.
- The steps of the ends are one function, `tune::tune_ends`: round parts,
  ends on to the corners of the outline, then the columns of the holes
  again (the round parts can take the column of a hole away). The route of
  a TrueType letter (`Font::make_route`), the converter
  (`EmbFont::extend_ends`), lettering from shapes (`shape_letters`) and the
  letter fault bench use it.
- Not for kana and kanji, as the steps of the ends (ADR 0146, 0154).
- A hole whose own columns cover less than half of it (a short wide part
  with almost no middle line) gets one straight column with free ends,
  as a dot (`stroke::along`), in the one of 8 directions that covers it
  best, if that column covers 90 % of it or more
  (`glyph::HOLE_ALONG_COVER`). With no such limit, a long curved band in
  the "M" of Pacifico as a shape got a straight column that covered 64 %
  of it: one more pair of crossing stitches, a bulge of 0.6 mm more and 3
  more ends under a column.
- The embroidery fonts of the program were made with the code of
  2026-11-24. A new conversion also changes 12 to 41 other letters of each
  font, from other changes of the engine since then. So the font files get
  only the letters that this step changes: a conversion with the step and
  one without it, and the letters that differ go into the font file as
  they are. The other letters stay as they are. An Auto letter can change
  from fill to columns: the "×" of Block Sans and of Varsity sewed as a
  fill, because its columns covered too little, and it now sews as
  columns, as the "X" of the font.

## Consequences

- Block Sans, Anton, Pacifico and Varsity (their source fonts are in the
  program): 16 letters changed (Anton "aàáâãäåùú", Block Sans "¤¶×",
  Pacifico "<", Varsity "@¤×"). The trims of the routes do not change
  (94, 94, 94 and 141), and the scores do not change (96, 91, 92 and 98).
  The "a" of Anton covers 98.8 % of its outline in place of 92.0 % (its
  letter score 57 in place of 49: the column of the foot is narrow at the
  smallest size).
- The letter fault bench of the fonts (`emb-cli letter-faults`), Anton:
  the font file has an open area of 23.0 mm² in place of 36.9 mm², and
  lettering in the TrueType font 20.3 mm² in place of 34.3 mm². There are
  2 more rail points out at the ends, one more end under a column and one
  open corner less. Block Sans, Pacifico and Varsity do not change on the
  bench (its letters are A-Z, a-z and 0-9).
- The bench of shapes and the tester's logo of ADR 0240 do not change.
- The other embroidery fonts of the program and the fonts of the packages
  keep their letters until they are converted again with the source
  fonts (the open work).
- Tests: `font::tests::a_hole_between_the_columns_of_a_letter_gets_a_column`
  (the Anton "a", the Graduate "@" and the Lato Bold "¤", in the columns
  and in the route) and
  `font::tests::the_embroidery_fonts_have_no_hole_that_shows` (all the
  letters of the four fonts; it fails with the font files of before).
