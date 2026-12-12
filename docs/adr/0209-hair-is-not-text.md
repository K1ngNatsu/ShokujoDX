# ADR 0209: Hair is not text

Date: 2026-12-11 · Status: Accepted (the owner's choice of 2026-12-11:
the next idea of ADR 0208).

## Context

Picture to Design sews the lines of letters of a picture as lettering
from shapes (ADR 0195, 0200, 0203). On the anime drawing of the testers,
it found four lines of text, but the drawing has no text in those
colors: they were areas of hair. Two lines were three large areas of
hair each (23 to 52 mm high, with strokes of 1.9 to 4.5 mm), and a line
of three small areas took 19 more areas of hair as its marks. The
lettering of the hair had 30 trims in it, jumps of up to 49 mm between
its letters, and 16 mm of travel that showed on the fabric.

Each pair of the large areas passed the checks of two letters on a line:
their heights overlap, their heights and strokes are near, the gap
between them is small, and their boxes are as wide as letters. A chain
of such pairs is a line.

The strokes are different. In the 14 lines and words of text of the
tester pictures, the mean stroke of the letters of a line is 0.17 to
0.28 of their height (the stroke of an area is its mean width; the
height is the height of its box). In the two lines of hair, it is 0.077
and 0.086: a strand of hair is long for its width.

A rule that a letter is not in the box of another letter (from left to
right) was looked at and left out: the handwritten "BEST" of a tester
picture has a T whose bar is over the S and the E.

## Decision

- A line of text (`smart::text_lines`) has letters whose strokes are on
  average at least `TEXT_STROKE_MIN` (0.1) of their height. The check is
  on the lines before the lines at a slant take their letters, and on
  the lines at a slant.
- A pair of letters keeps its check of each letter with the same
  constant (it was `TEXT_PAIR_STROKE_MIN`, also 0.1).

## Consequences

- On the anime drawing: one lettering object (three small areas of hair
  and a mark) in place of four, 116 trims in place of 128, 0.2 mm of
  travel on the fabric in place of 16.2 mm, and 188 more stitches. The
  hair sews as satins of its areas, and it looks as it did.
- The other twelve tester pictures do not change: all their text is
  found as before.
- Text in a very thin font (strokes under a tenth of the height of the
  letters) sews as areas, not as lettering.
- Test: `smart::tests::long_strands_of_hair_are_not_text` (three strands
  25 mm high with strokes of 2 mm at a slant; they were a line of text).
