# ADR 0343: Greek, Cyrillic and Hebrew letters as a test

Date: 2026-12-27 · Status: Accepted (P32 Milestone 3).

## Context

The split of a letter into strokes was made and measured for Latin letters. The
bundled TrueType fonts have Greek (Lato, Anton, Pacifico) and Cyrillic (Lato,
Pacifico) letters. No font in the project has Hebrew letters.

## The measure

`emb-cli letter-faults --sets <script> [--source <font>]` sews each letter at
25 mm and measures it against its outline. The part of the shape with no
stitches, in percent, with no split, with the bridges of the Japanese fonts,
and with the notches of the Latin letters:

| Script and font | No split | Bridges | Notches |
| --- | --- | --- | --- |
| Greek, Lato | 0.29 | 0.31 | 0.08 |
| Greek, Anton | 0.37 | 0.35 | 0.10 |
| Greek, Pacifico | 0.31 | 0.25 | 0.11 |
| Cyrillic, Lato | 0.28 | 0.29 | 0.07 |
| Cyrillic, Pacifico | 0.40 | 0.37 | 0.21 |
| Hebrew, Arial Bold | 0.13 | 0.13 | 0.06 |
| Hebrew, Segoe UI Bold | 0.22 | 0.21 | 0.10 |

The two Hebrew fonts are fonts of the system. They were only measured; no
letter of them is in the repository.

## Decision

- The letters of the three scripts use the notches, as Latin letters do.
- The converter takes the letters of a script when the user selects it, in the
  Fonts window and with `emb-cli font --sets`.
- An embroidery font puts a line with Hebrew letters in the order from right to
  left (`shape::order_line`). A line with no such letter is as before.
- The package Greek and Cyrillic has Block Sans International and Pacifico
  Cyrillic. A merged font has no quality score, because the score is for the
  letters of one source.
- All three scripts are **a test** in the window, in the help and in the notes
  of the fonts, until people who read them agree.

## Consequences

- New lettering in a TrueType font with Greek or Cyrillic letters gets other
  (better) columns. Lettering in a design keeps its stitches.
- There is no Hebrew embroidery font. It needs a font file from the internet,
  and that needs the word of the owner.
