# ADR 0245: Columns for the holes of font letters

Date: 2026-12-17 · Status: Accepted (the owner's request of 2026-12-17,
after ADR 0240). Adds to ADR 0100 (the second pass of the stroke finder),
ADR 0154 (the steps of the ends) and ADR 0240 (columns for the holes of
shapes).

## Context

ADR 0240 gave columns to the holes of shapes (lettering from shapes,
Convert to Satin). The letters of fonts kept the second pass of ADR 0100:
it runs only on a letter that the columns cover less than 85 %, and a part
less than 3 % of the letter is a notch. So letters of fonts also had parts
with no stitches. In the 127 embroidery fonts with columns of the program
and of the packages, 209 letters had a hole that shows (a part that a
circle of radius 0.75 mm fits in, at a capital height of 25 mm), 2,497 mm²
in all. Examples: the foot of the Anton "a" under the slanted end of its
stem (16.9 mm²), the bowl of the "¶" of 22 fonts (up to 67 mm²), one spoke
of the "¤" of 17 fonts (up to 30 mm²), the "W" of Slab Heavy (35 mm²) and
the "Æ" of Fat Face Serif (23 mm²). The stroke finder covers the spoke of a
"¤", a short wide part, only to 16 % to 23 %, so the second pass did not
keep its columns.

## Decision

- The steps of the ends of the columns are one function,
  `tune::tune_ends`: round parts, ends on to the corners of the outline,
  then columns for the holes that the columns leave
  (`GlyphShapes::hole_columns`). A hole gets columns if a circle of
  radius `glyph::HOLE_RADIUS_CAP` (0.03) × the capital height fits in it:
  0.75 mm at 25 mm, as for shapes; a letter of a font sews at all sizes.
  The route of a TrueType letter (`Font::make_route`), the converter
  (`EmbFont::extend_ends`), lettering from shapes (`shape_letters`) and
  the letter fault bench use it. Not for kana and kanji, as the steps of
  the ends (ADR 0146, 0154).
- The step is not in the columns of the stroke finder (`Font::shapes`).
  A first version also had it there, as for shapes. Then the step found
  holes that the steps of the ends close, and gave them narrow columns:
  273 letters changed in place of 152, 29 trims more in place of 4 (at
  the smallest size), and the smallest size of 6 fonts went up 0.5 mm.
- A hole whose own columns cover less than half of it (a short wide part
  with almost no middle line) gets one straight column with free ends,
  as a dot (`stroke::along`), in the one of 8 directions that covers it
  best, if that column covers 90 % of it or more
  (`glyph::HOLE_ALONG_COVER`). With no such limit, a long curved band in
  the "M" of Pacifico as a shape got a straight column that covered 64 %
  of it: one more pair of crossing stitches, a bulge of 0.6 mm more and 3
  more ends under a column.
- The embroidery fonts were made with the code of 2026-11-24 (the fonts
  of the program) and 2026-12-07 (the forty fonts of the packages). A new
  conversion also changes other letters, from other changes of the engine
  since then. So the font files take only the letters that had a hole:
  - All the fonts are converted two times, with and without the step.
  - A letter that had a hole in the font file takes its letter of the
    conversion with the step. If that letter has a hole too that is not
    smaller, the font keeps its letter (the "¤" of Round Sans and the
    "µ" of Sansita).
  - If the conversion without the step makes a letter as a fill and the
    conversion with the step makes it as columns, the font keeps its
    letter: there the columns for the holes win against the fill in the
    choice of the converter, with more trims (the "m" of Fat Face Serif:
    30 parts and 4 more trims).
  - The program reads and writes each font file (`EmbFont::load`,
    `EmbFont::save`), so its format stays; the fonts with a changed letter
    get their score again. The packages are written again by
    `tools/make-embroidery-fonts.py` (`write_package`), which gives the
    same bytes for the same fonts.
  - The Japanese fonts are not changed: only 5 full-width signs of Noto
    Sans JP would change, and the package is 28 MB.
- The work folders of the packages (`target/font-packages/<package>`)
  have old copies of the 43 fonts that came from the packages into the
  program. Take the fonts of a conversion from the folder of their row in
  `FONTS`, not from all the work folders.

## Consequences

- 206 letters in 75 fonts (55 of the program, 20 of five packages) have
  columns for their holes. Letters with a hole that shows: 12 in place of
  209, 84.5 mm² in place of 2,497 mm². The "¤" of Round Sans (8.9 mm²),
  the "µ" of Sansita (16.9 mm²) and the "m" of Fat Face Serif (15.5 mm²)
  do not change; the holes of the other 9 are smaller (the largest, the
  "W" of Slab Heavy, 6.3 mm² in place of 35.1 mm²). Most are signs:
  "¶" (22 fonts), "¤" (17), "µ" (7). The letters A-Z, a-z and 0-9 that
  change: Anton a; Black Ops One o; Candy Sans F; Citrus Round o; Diner
  Script f; Display Heavy G e q; Fat Face Serif 7 K M R g; Funky Slab
  D w; Geo Slab M x; Humanist Serif E F T Z; Poster Bold g; Racer Sans r;
  Round Heavy n; Round Sans r; Shrikhand M N; Slab Heavy W; Slab Round z;
  Speed Sans g; Stencil Serif 7; Zilla Slab M N.
- The trims of the 75 fonts (`emb-cli font-audit --chars all`): 6,269 in
  place of 6,256 at the smallest size, and 8,107 in place of 8,090 at the
  largest: one to three more in 12 fonts (three in Fat Face Serif, two in
  Black Ops One, Funky Slab, Humanist Serif and Suez One), none fewer.
  No font covers less of its outline. The scores of 9 fonts are one less
  (Black Ops One, Citrus Round, Display Heavy, Humanist Serif, Poster
  Bold, Round Heavy, Round Sans, Shrikhand, Slab Heavy); Fat Face Serif
  has one more. The size ranges do not change.
- The letter fault bench (`emb-cli letter-faults`), Anton: the font file
  has an open area of 23.0 mm² in place of 36.9 mm², and lettering in the
  TrueType font 20.3 mm² in place of 34.3 mm²; one more end under a
  column and one open corner less in each. Block Sans, Pacifico and
  Varsity do not change on the bench (its letters are A-Z, a-z and 0-9).
  The bench of shapes and the tester's logo of ADR 0240 do not change.
- The four fonts whose source fonts are in the repository: Anton
  "aàáâãäåùú", Block Sans "¤¶", Varsity "@¤"; Pacifico does not change.
- Lettering in a TrueType font closes the same holes when it routes a
  letter. A font that Lettering > Fonts > Convert makes with no Few trims
  (no steps of the ends) does not.
- Tests: `font::tests::a_hole_between_the_columns_of_a_letter_gets_a_column`
  (the Anton "a", the Graduate "@" and the Lato Bold "¤": the stroke
  finder leaves the hole, the route closes it) and
  `font::tests::the_embroidery_fonts_have_no_hole_that_shows` (all the
  letters of the four fonts with a source in the repository).
