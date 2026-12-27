# ADR 0291: Kerning tables of the user, letter width, slant and spaces by the number of letters

Date: 2026-12-27 · Status: Accepted (P27 Milestone 1).

## Context

The layout of a text had one letter spacing, the kerning of the font on or
off, and a kerning by hand for each letter of one object. A shop that finds
that "AV" is too wide in a font had to change each text. Narrow letters, a
slant to the left and lines of the same length were not possible.

## Decision

- **Kerning table.** `emb_letter::kerning::KerningTable` has the changes of
  pairs of characters, in percent of the capital height. It is one file for
  each font in `fonts/kerning` of the program folder of the user. The font
  file does not change. The values add to the kerning of the font, so the
  switch **Kerning** also turns them off. `LetterSource::pair_change` gives
  them to the layout; a `Font` or an `EmbFont` holds them, and no font file
  writes them. Percent of the height is the same measure in each font, so a
  copy to another font needs no conversion.
- A design keeps its laid-out letters. A design on another computer sews
  the same with no table; only a new layout there uses the table of that
  computer. A change in the Kerning window lays out the lettering of the
  open design in this font again, as one undo step.
- **Width** (`width_percent`) and **slant** (`slant_deg`) change the letter
  in its own space: first the width, then the made bold, then the slant. The
  sizes of the settings in mm (letter spacing, kerning by hand) do not
  change with the width. The slant adds to a made italic (12°).
- **Spaces by the number of letters** (`spacing_table`): the first line
  whose number of letters is not less than the letters of the text line adds
  its space. Spaces and combining marks do not count.
- **Full** (`Justify::Full`): each line gets the same extra space at each
  gap, so that it is as long as the longest line, or as the line that it
  lies on. A line of one letter is in the middle. Stacked text has no full
  justification.
- **Kept shapes** (`LetterShape::style`): a letter reshaped by hand now
  says which style it has. Before, a new layout made an italic letter
  italic again. A shape of an older file has no style and is used as before.
- A width below 100 % makes the columns narrower, so the size range of the
  font starts at a larger height, and the size warning says so.

## Consequences

All new settings are left out of the file at their start values. The layout
with the start values does the same arithmetic as before: 4600 random
letterings in all bundled fonts have the same letters and the same stitches.

ADR 0298: **Take from Lettering** moves no letter of its text.
