# ADR 0295: All stitch types for the letters of a text

Date: 2026-12-27 · Status: Accepted (P27 Milestone 6).

## Context

Lettering had satin columns, tatami fills and the settings density, pull
compensation, angle and underlay. For a zigzag or a motif on letters, the
user had to break the text into objects, and then it was not text any more.
The parts of a letter are ordinary satin columns and fills with the settings
of the lettering (`Lettering::satin`, `Lettering::fill`), so the engine could
sew each type already.

## Decision

- Object Properties shows the **column type** and the **fill type** of a
  lettering with their settings, the jagged edge, the repeats and the rows of
  a fill. The types are the ones of a column and of a fill (ADR 0022).
  Motifs… puts a motif on the letters too.
- A letter has no fill types with a place in the design (guides, a center,
  split lines) and none for more than one color. The type Contour of a fill
  goes from one end of a shape to the other, and letters have more ends: it
  is not in the list. The column type Contour is.
- **Under open stitches nothing is hidden.** The route of a font has travel
  runs under the columns that sew later. When a part of the letter has an
  open type (zigzag, E stitch, square, coil, contour, string, motif, the open
  fills), these runs do not sew, and no open part covers a travel stitch:
  near parts join, the others get a trim. The underlay that a font gives to
  a part does not sew there either; the underlay of the user does.
- The type is for all letters of the text. One letter with another type is a
  text of its own (a known limit).

## Consequences

Open types have more trims than satin (a word of five letters in Block Sans:
9 with zigzag, 5 with satin). Text with satin keeps its stitches to the bit.
