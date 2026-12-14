# ADR 0219: Rungs closer than the stitches

Date: 2026-12-14 · Status: Accepted (a report of the owner, 2026-12-14).
Changes a part of ADR 0163 (the top stitches had a needle point at each
rung).

## Context

The owner made lettering from shapes of a logo. The middle bar of each
small E (4.9 mm high) sewed much denser than the other parts of the
letters; on another logo, the bars of an A did the same. The bar was a
column 1.32 mm long with 42 rungs. The top stitches of a satin column
have a needle point at each rung (`Column::pairs`, ADR 0163), so the bar
had a stitch each 0.03 mm, with a spacing of 0.4 mm set.

The rungs come from the stroke finder. A column that
`stroke::trim_column_ends` cuts back (an end in another column: the bar
of an E in its stem) gets its rails again from 80 pairs, with a rung at
every second pair: 40 rungs at each length. A short stroke gets 12
points (`stroke::rails`, so that the round sides of a dot are round),
and the rungs of a letter become closer as the letter becomes smaller.
The rungs follow the size of the letter, but the spacing of the stitches
does not.

A measure of the 97 bundled embroidery fonts with columns (the letters
A–Z, a–z, 0–9): 798 letters have a column with rungs closer than 0.3 mm
at a capital height of 25 mm. With the pairs of the top stitches
(0.2 mm, the half of the spacing), the satin parts whose pairs are
closer than 0.7 of the step:

| Height | Satin parts | Before | After |
| --- | --- | --- | --- |
| 25 mm | 16160 | 407 | 66 |
| 8 mm | 16160 | 2547 | 169 |
| 5 mm | 16160 | 5880 | 265 |

At 5 mm, the letters had 23 % more pairs than their spacing gives
(492102 pairs; now 380223).

## Decision

- The top stitches use `Column::sewn_pairs` (`effects::spaced_pairs`
  with no spacing effect, and the E stitch, square and string column
  patterns). A rung keeps its needle point only at the ends of an
  interval between rungs of `SEWN_MERGE_STEPS` steps or more (two
  steps: one stitch spacing) or of a pivot (one side goes on less than
  `PIVOT_PART`, 0.1, of the other: the untangled rungs of a turn, ADR
  0158, which keep the pairs from crossing). The other intervals in a
  row are one part, with pairs at even steps of its middle length on
  the lines between its rungs, so the pairing of the rails stays.
- A column whose rungs are all farther apart than one stitch spacing
  sews as before.
- `Column::pairs` stays as it is: it is also a measure (the choice of a
  split, the score of a font, the letter fault bench), and the letters
  of the fonts do not change.
- The stroke finder does not change: the fonts need not be made again.

## Consequences

- All lettering sews with the spacing that it has: most at small
  sizes. Letters of 5 mm have about a fifth fewer stitches in their
  satin columns. Lettering from shapes that a design keeps sews
  correctly with no Make Letters Again.
- The test of ADR 0163 that the top stitches keep 40 close rungs now
  checks that they do not. A part of one interval gets the pairs of
  `Column::pairs` to the bit, so a column with no close rungs sews as
  before (the eight satin angles of the 3D view keep their light).
- The corpus: 32 designs with lettering, borders or columns from shapes
  have fewer stitches (up to 542 fewer in `embroidery-fonts-6`), and no
  design has more. The trims do not change, but one more in
  `embroidery-fonts-3`: a column with fewer pairs ends on its other rail,
  3.6 mm from the next part (before: 3.0 mm, hidden travel). The travel
  that shows on the fabric is 4.1 mm in all the corpus before and after.
- The tuning of the ends, the choice of a split and the score of a font
  sew the columns to count the needle points out of the outline
  (`quality::spike_points`, `needle_faults`), so TrueType lettering can
  change a little (the letter fault bench: open corners of Block Sans 10
  to 9 of 103, rail points out at the ends 26 to 28, and of Pacifico 1
  to 4; the lettering bench: the trims of its words are the same in
  sum). The embroidery fonts of the program are not made again (as after
  ADR 0163): their letters are good, and now they sew with their
  spacing.
- The rails of a column cut back still have 80 points; a stroke finder
  that gives it fewer is possible later, with the fonts made again.

## Audit of 2026-12-14

- Pivots in a row on the same side (a fan of untangled rungs at a turn)
  are one part too: a rung keeps a needle point only where pivots start
  or end, and the pairs of the fan are one step apart on its middle line,
  as in the rest of the column. A fan of 40 rungs had a pair at each rung
  (the needle points of the outside 0.06 mm apart, and all in one hole on
  the inside). Pairs one step apart on the side that moves were tried:
  they put two times the needle points in the hole of the pivot, the
  letter fault bench did not change, and 0.4 mm of travel of a letter of
  `embroidery-fonts-4` showed on its stitches.
- A part whose pairs cross sews the pairs of each of its intervals (the
  pairs of `Column::pairs`). So the sewn pairs cross no more than the
  pairs that the score, the choice of a split and the letter fault bench
  measure (before: 18 of 274 random untangled columns had a crossing that
  the measures did not see; the test
  `sewn_pairs_cross_no_more_than_the_pairs`).
