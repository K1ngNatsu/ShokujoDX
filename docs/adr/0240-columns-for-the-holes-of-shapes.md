# ADR 0240: Columns for the holes of shapes

Date: 2026-12-17 · Status: Accepted (a report of a tester, through the
owner, 2026-12-17). Adds to ADR 0182 (lettering from shapes) and ADR 0189
(Convert to Satin with more columns).

## Context

A tester traced a logo (a word in a script, white letters in a black
outline) and made lettering from shapes of it. The stitches skipped an
area of a letter, and the fabric showed. The letters of the word touch,
so the white of the word is one shape, and lettering from shapes made it
one letter (2654 mm², capital height 48.5 mm). The stroke finder gave no
column to a wedge between the top of an "o" and the stroke into it: a
part of 14.4 mm², about 3 mm wide (a circle of radius 1.55 mm fits in
it). The stitches left 10 mm² of it open.

The second pass of the stroke finder (`glyph::add_missed_strokes`) is
for the letters of a font:

- It runs only if the columns cover less than 85 % of the letter
  (`AUTO_MIN_COVERAGE`). The columns covered 98.8 % of the word.
- A part less than 3 % of the letter (`LEFT_MIN_PART`) is a notch where
  strokes meet, with no stitches. The wedge was 0.5 % of the word.

A word of a script as one shape is a few letters, so a hole that shows
is a small part of it. The letters of the bench have the same fault: the
"a" of Anton as a shape (with an "H", at a capital height of 25 mm) has
no stitches in its foot, under the slanted end of the column of its stem
(16.9 mm²). The font letter has the same hole.

The dot of the "i" of the same logo did not sew either. It was a vector
shape, not lettering: it was not in the selection when the tester made
the lettering. When the same picture is traced and all its shapes are
selected, the dot becomes a letter. That is not a fault of the program.

## Decision

- Lettering from shapes and Convert to Satin (`shape_letters::strokes_of`)
  give columns to the holes of the columns that they chose
  (`GlyphShapes::fill_holes`). Each part that the columns do not cover
  and that a circle of radius `GAP_RADIUS_MM` (0.75 mm) fits in gets its
  own columns, whatever the coverage is. They are made as the columns of
  a lost stroke of the second pass: the stroke finder on the part, made a
  little larger into the columns around it. The rungs of the new columns
  are untangled. The coverage gets the area that they add.
- The route of a letter tunes the ends of its columns again
  (`tune::round_parts`, `tune::extend_ends`), and the tuning can give a
  round part one column in place of more: then the column of a hole
  goes. So the holes of the tuned columns get columns again
  (`GlyphShapes::hole_columns`, in `shape_letters::columns_in`), with no
  tuning.
- The area of the columns for the holes is the area of the quads between
  the pairs across each column, all the same way round, as the letter
  fault bench measures it (`glyph::columns_area`). The ring between the
  rails of a column is not enough: a column that crosses itself (the ring
  of an "8") goes over its crossing two times, the other way round the
  second time, so with any fill rule the crossing is open. With that
  ring, the "8" of Anton got a column where it had no hole.
- The step comes after the choice of the split. The split and the other
  columns of a shape stay as they were, so only a shape with a hole
  changes. A first version gave columns to the holes of each split. Then
  the choice of the split changed, because the measure of the faults
  counts the open area: the "t" of the logo got another split, with a
  new small hole.
- A thinner part (a band along a column) gets no column: pull
  compensation and the tuning of the ends close it. In the logo, all the
  other open parts had a radius of 0.65 mm or less, and the stitches
  covered them. With a radius of 0.5 mm, the bench of shapes had less
  open area (Anton 12.5 mm² in place of 20.1 mm²), but many more small
  columns: bulges of 12.7 mm in place of 2.3 mm, one more crossing pair
  and 10 more column ends under other columns.
- The letters of fonts do not change: their second pass is as before
  (`add_missed_strokes` with no holes), and the bundled fonts need not be
  made again. (Changed by ADR 0245: they get the columns too.)

## Consequences

- The logo of the tester: Make Letters Again gives the word one more
  column, in the wedge. No open area of 0.5 mm² or more is left (before:
  10 mm² with no stitch within 0.3 mm). The black outline does not
  change.
- The letter fault bench of shapes (`emb-cli letter-faults --shapes`,
  the step on and off): Anton has an open area of 0.19 % in place of
  0.29 % (20.1 mm² in place of 34.1 mm² away from the corners; the "a"
  2.3 mm² in place of 16.2 mm²), 3 more rail points out at the ends (the
  ends of the column of the hole are not tuned), one more column end
  under another and one open corner less. Block Sans, Pacifico and
  Varsity do not change.
- The golden snapshots, the letter fault bench of the fonts and the
  travel check do not change.
- The exit test of P23 Milestone 1
  (`shape_letters::tests::shapes_sew_as_the_lettering_of_their_font`):
  a letter whose font letter leaves a hole that shows gets a column more
  as a shape (the "a" and the "r" of Anton at 33 mm, and the "m" of
  Pacifico at its measured capital height). Such a letter does not count
  in the letters that differ. Anton sews 1.6 % more stitches (the limit
  is 3 %); the trims do not change.
- A lettering made before keeps its letters. Make Letters Again makes
  them with the holes closed. Convert to Satin closes them on the next
  conversion.
- A smaller part stays open: the foot of the Anton "a" keeps a corner of
  2.6 mm² that a circle of 1.5 mm does not fit in.
- Tests: `glyph::tests::a_hole_that_shows_in_a_shape_gets_a_column` (a
  band that one column covers to 90 %: the second pass of a font letter
  leaves the hole; `fill_holes` gives it a column, and the column there
  stays), `glyph::tests::a_thin_band_gets_no_column` and
  `shape_letters::tests::a_hole_between_the_columns_of_a_shape_gets_a_column`
  (the Anton "Ha"; it fails with the code of before).
