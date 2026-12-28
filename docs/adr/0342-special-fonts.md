# ADR 0342: Special fonts are made from the fonts that are here

Date: 2026-12-27 · Status: Accepted (P32 Milestone 2).

## Context

The reference product has outline, two-color, foam, appliqué and monogram
fonts. The program had none. New font files from the internet need the word of
the owner. The embroidery fonts of the program keep the outlines of their
letters as fills (ADR 0120), and their licenses (SIL Open Font License) permit
a changed font with another name.

## Decision

- `emb_letter::special::make` makes a special font from an embroidery font.
  The looks: an outline (triple run or satin), two colors with an edge or with
  a shadow, foam (wide columns), appliqué, and the monogram forms (a circle or
  a diamond of three letters). The CLI has it as `emb-cli font-special`, and
  the Fonts window as **Make a Special Font…**.
- The size range of a special font comes from its narrowest strokes: below the
  smallest size, the lines of an outline or the columns of the foam touch. A
  satin outline needs a stroke of 4.1 mm: Slab Outline starts at 28 mm and
  Varsity Outline at 39 mm.
- `special::set_up` gives a lettering the threads and the foam setting of its
  font. If the second color is near the color of the text (ΔE below 30), it
  gets navy or white: an edge in the color of the letter does not show.
- **The letters with an edge are fills.** The columns of a wide letter had
  holes where the strokes of W, X and V meet. The satin edge covers the edge
  of the fill.
- **Small fabric.** A piece narrower than 8 mm at the smallest height, or
  narrower than 12 mm with a sharp corner (an accent), sews as stitches: its
  cover would cross itself, and nobody can cut it well.
- **The trims of a shadow.** The parts of a shadow join with travel stitches
  under the columns of the letter, which sew later. "HAMBURG" at 20 mm has 15
  to 17 trims, not 25 to 40. Above the size of the fill letters the parts keep
  their trims: a thread in another color shows between the rows of a fill.
- A font for monograms has three forms of each letter. The Monogram window
  selects the form by the place of the letter.
- 15 special fonts are in three packages, not in the program: Outline (9),
  Foam and appliqué (4), Monogram (2). The packages of ADR 0343 have the
  fonts with other scripts. The script
  `tools/make-embroidery-fonts.py special` makes them. The notes of each font
  name its source and its license.
- The proof pictures of each font were looked at. Four fonts are not in the
  packages: Script Outline (the outlines of joined letters cross), Round
  Applique (spikes at the corners), Varsity Foam (the tops of A and W are not
  clean), and Slab Round Monogram (the letters at the sides are too thin).

## Consequences

- The program does not get larger, and no font file changes.
- Nobody has sewn the fonts. The foam fonts need a sew-out most.
