# ADR 0206: A butt cut at the end of a slot in shapes

Date: 2026-12-10 · Status: Accepted (the owner's request of 2026-12-10:
the fourth of eight improvements of the picture tools, the top of the M).

## Context

In the text of a tester logo (a condensed sans serif), the M has an open
corner at its top left (ADR 0198). The stem and the diagonal both go on
to the top edge of the letter. Between them is a narrow slot that ends
under the top edge. The end of the slot is a short edge (0.14 of the
typical width) with a concave corner of 90° at each end.

The split of the outline (ADR 0152) did not cut there: each corner alone
turns 90°, which is not a notch (110°), and the elbow cut (ADR 0159)
needs a convex corner across from it. So the stroke finder made the stem
with a slanted top and the diagonal as a wedge, and their columns left
the top corner open: 96.1 % of the letter was covered.

## Decision

In shapes (lettering from shapes, Convert to Satin and the satins of
Picture to Design: the split with `wide`), two concave corners at most
`SLOT_MAX` (0.25) of the typical width apart along the outline, where the
side that comes to the first and the side that goes from the second turn
150° (`SLOT_TURN_DEG`) or more, are the end of a slot. Together they are
a notch: `split::slot_cut` makes a butt cut there, as at an elbow. One of
the two strokes goes on to the outline across, and the other ends square
to its side: from the first corner along the side that comes to it, or
from the second back along the side that goes from it, the shorter cut
(`split::butt_cut`, which the elbow cut uses too).

The cut is an elbow link, so it is optional (`stroke::Optional`):
`GlyphShapes::with_split_wide` keeps it only if `glyph::split_faults` is
no worse.

Fonts do not get it: the split of fonts has `wide` off. So the embroidery
fonts and the lettering in TrueType fonts do not change, and the fonts are
not made again.

## Results

- The M of the tester logo: the stem goes on to the top edge, and the
  diagonal starts at the cut. 99.9 % of the letter is covered (before:
  96.1 %), and the corner is closed in the 3D view.
- Picture to Design on the eleven tester pictures and the two logos: the
  same objects, stitches and trims on eight pictures and both logos.
  - The logo with the M: 3 more stitches; the route of the M has a travel
    run of 8 mm under its right diagonal (0 mm shows).
  - Another logo: the joint at the top of a small S is closed (before: a
    thin gap in the 3D view). 8 more stitches.
  - The banner: its satins (Convert to Satin of a dark band round the
    text) have 2 fewer trims (16, before 18). The lettering does not
    change, but more of its travel lies on the stitches of the band:
    12.5 mm shows on stitches (before: 9.6 mm; it is over the limit of
    Design info in both).
- The letter fault bench of shapes (`emb-cli letter-faults --shapes`, the
  248 letters of the four fonts as lettering from shapes): no change. No
  letter of the bench has such a slot.
- Test: `split::tests::the_end_of_a_slot_gets_a_butt_cut_in_shapes` (the
  M of the logo in font units: a cut from the end of the slot to the top
  edge in shapes, none in fonts; 99 % or more covered, and 2 % more than
  with no cut). It fails with the code of before.

## Fonts measured (2026-12-11)

Do fonts need the cut? A survey of the split of fonts with the slot cut
added (a temporary probe, not in the program):

- 327 fonts with Latin letters (the fonts of a Windows computer and the
  source fonts of the program): 20,265 letters and digits. 5 of them
  have such a slot: the digits 2, 3, 5, 6 and 9 of one font of math
  symbols. The cut makes 3 of them at most 1.1 % more covered, and 2 do
  not change.
- Impact (a condensed font): no slot.
- Bahnschrift (a variable font) at the condensed width (75) with the
  weights 300, 400 and 700, and at the width 87.5 with the weight 700:
  no slot.

So fonts keep the split with no slot cut. The fonts are not made again.
