# ADR 0294: Letters that sew from right to left, and joins along the baseline

Date: 2026-12-27 · Status: Accepted (P27 Milestone 4).

## Context

A letter of a font has one route: the order of its columns with the travel
under them, from its left side to its right side (from right to left in
Arabic and Hebrew). When a line sews against it, the needle ends each letter
on the wrong side. Two routes in each font file would make the package much
larger, and the fonts of the user would not have them.

## Decision

- `LetterOrder::RightToLeft` sews each line from its last letter. `LineOrder`
  gives the order of the lines: from the top, from the bottom, or back and
  forth (each second line from its other end). The order for caps (center
  out) does not change. A line in a script from right to left keeps the order
  of its text in both orders.
- **The other route is made at run time** (`emb_letter::turned`). The travel
  runs of the font go away, and the columns get a new route on their mirror
  image, with the same code that made the font. The fonts do not change. A
  route takes about 9 ms, and the program keeps it (at most 4096).
- **A choice for each line.** A letter has some routes: the one of the font,
  the one from the other side, and routes that end at the next letter and
  start at the end of the letter before. The layout takes the ones with the
  fewest trims in the letters and between them (`best_ways`), with the same
  rule for a trim as the stitch engine.
- `LetterConnection::Baseline` joins the letters of a word with a run of
  2 mm stitches on the baseline. The letters get routes that start and end
  near it. A letter that cannot (its last column ends more than 15 % of the
  height from the baseline) keeps its trim, and so do two words: a run across
  a space would show.
- A letter with settings of its own for its parts (a correction), a letter
  that the user reshaped, and a ligature keep the route that they have.

## Consequences

Six test words in the 108 bundled embroidery fonts (`p27_probe trims_of_the_orders`):
5002 trims in the order of the text, 4899 from right to left, 3161 with joins
along the baseline. No word has more trims with the joins. 43 of the 648
words have more trims from right to left (27 of them one more): most are in
script fonts, whose joining strokes lie under the next letter on one side
only. The total number of trims does not go up.
