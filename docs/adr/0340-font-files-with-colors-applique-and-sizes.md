# ADR 0340: Font files with colors, appliqué pieces and versions of a letter

Date: 2026-12-27 · Status: Accepted (P32 Milestone 1).

## Context

A font file has columns, fills and runs for each letter, and since P27 a
color number for each part (ADR 0297). A font could not say which thread a
color has, its letters could not be fabric, and a letter had one shape for all
heights but its fill letter.

## Decision

- **Colors** (`EmbFont::colors`): a name and a color for a color number. A
  lettering that gets the font gets a thread of the design for each of them
  (`special::set_up`): the thread with this color, else a new one. All places
  that give a lettering a font use this function: the Lettering window, Object
  Properties (also of more texts), the Fonts window, Copy Properties, the
  kiosk and the agents. A thread that came only with a look at a font in the
  list goes again.
- **A letter from objects** (the Alphabets window) puts its threads in the
  font: a thread with the color of a font color gets its number, the first
  other thread is the thread of the text, and each more thread is a new color.
- **Appliqué pieces** (`ObjectKind::Applique` as a part of a letter). All
  letters of a color sew their pieces as one appliqué, before their other
  parts: one stop for the fabric and one to cut it, not two for each letter.
  The steps come from the font, or from `Lettering::applique` when the user
  changes them. The fabric shows on the canvas and in the pictures, the
  cutter file has the pieces, and Break Apart and an Ink/Stitch file have one
  appliqué object. A second Break Apart gives one object for each piece.
  Knockout cuts the fabric (`AppliqueParams::cut_pieces`): the piece stops
  before the cut by the largest distance that its cover, its placement line
  and its cutting line go out of the outline, so that all of them stay out of
  the cut. A rest narrower than 2 mm does not sew. The cutter file, the
  pattern sheet and the pictures have the same pieces.
- **The steps of P29** (ADR 0303, 0304: the offsets, the cutting line, the
  covers, frame out) are in the properties of an appliqué lettering too. A
  letter has a fabric color and no fabric picture: the pieces come from the
  font, and a font file has no pictures. A letter that is made from a piece
  with a picture gets the mean color of the picture.
- **Versions of a letter** (`EmbLetter::sizes`): other parts for lettering
  from a height on. The letter keeps its width. The scale of one letter
  counts, as for the fill letters (ADR 0181).
- **Merge** (`EmbFont::merge`): a new font with the letters of two. The
  letters get the capital height of the first font, and colors of the second
  one that have another thread get numbers of their own. The notes (with the
  licenses) of both fonts stay in the file.
- **The version of the font file** is 2 only for a font with an appliqué piece
  or with versions of a letter. A program before P32 refuses such a letter, or
  leaves the versions out with no word. All other fonts keep version 1. The
  colors do not count: an older program sews the same letters with one thread.
- A design whose lettering has appliqué pieces has file version 2 (ADR 0281).

## Consequences

- No font file that is there changes, and 5,400 random letterings and designs
  sew as before (`p27_old_designs.rs`, `p32_old_designs.rs`).
- Letters of an appliqué font in two threads are two appliqués, each with its
  stops: the threads sew one after the other.
