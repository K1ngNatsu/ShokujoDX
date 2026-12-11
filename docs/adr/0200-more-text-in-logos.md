# ADR 0200: More text in logos

Date: 2026-12-10 · Status: Accepted (the owner's request of 2026-12-10:
the third of five fixes of the picture tools, text that Picture to Design
does not find).

## Context

Picture to Design sews the lines of text of a logo as lettering from
shapes (ADR 0195). Two logos of the testers have a bold name (17 mm high,
strokes of 3 to 4 mm), a two-letter monogram in a box, and a small line
of text. It found the small line only (24 of 32 letters):

- **Letters that touch.** In the name, the two m's touch in the picture
  (not only at the detail). The area of "mm" is 2.7 times as wide as
  high, and a letter was at most 2 times. With no letter between them,
  the other letters of the name had no neighbors, so the name sewed as
  satins with fans.
- **Short words.** The monogram has two letters, and a line had at least
  three. In the eleven tester pictures, four other pairs of areas pass
  the tests of two neighbor letters: hair strands and the outlines of a
  face in a drawing with ten colors, and two parts of a headphone in a
  picture with no text. In each of them, the bottoms of the two areas are
  apart by 0.11 to 0.46 of their height, or their strokes are 0.02 to 0.03
  of their height. In the two monograms, the bottoms are apart by less
  than 0.02 of the height, the strokes are 0.24 to 0.27 of the height, and
  the logo has a line of text of the same color.
- **Large letters.** With the two changes above, the monogram of one logo
  (29 mm high, strokes of 6 to 8 mm) became lettering: split satins and a
  fan at a corner of its Z, where the tatami fill of before was clean.

## Decision

- A letter is at most `TEXT_WIDE_MAX` = 3 times as wide as high: two
  wide letters that touch are one letter of a line.
- A pair of neighbor letters is a word (`TEXT_PAIR`) if the picture has
  a line of text (three letters or more) of its color, its bottoms are
  apart by at most `TEXT_PAIR_BASELINE` (0.1) of the higher letter, and
  the strokes of both are at least `TEXT_PAIR_STROKE_MIN` (0.1) of their
  height.
- A letter has strokes no wider than `SmartSpec::satin_max_mm` (**Auto
  satin up to**, 5 mm): lettering sews columns, and Auto makes a fill of
  a wider area.

Tried and left out: the gaps between letters that the detail joins come
back as the holes do (ADR 0198). On these logos the letters touch in the
picture, and on the drawing it gave three trims more.

## Consequences

- The two logos: 31 and 33 letters as lettering (from 24). The large
  monogram stays a fill. The hand-drawn banner: 9 letters (from 7), a
  trim less. The eight other pictures do not change. The picture bench
  and the golden snapshots do not change.
- Not found yet (`docs/design/open-work.md`): a line at a slant (the hand-
  drawn banner: its letters overlap too little in height), joined script,
  and a short word with no line of text of its color.
- Test: `smart::tests::short_words_and_wide_letters_are_text` (it fails
  with the limit of before).
