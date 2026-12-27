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
  smallest size, the lines of an outline or the columns of the foam touch.
- `special::set_up` gives a lettering the threads and the foam setting of its
  font.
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
