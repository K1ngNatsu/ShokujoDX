# ADR 0343: Greek, Cyrillic and Hebrew letters as a test

Date: 2026-12-27 · Status: Accepted (P32 Milestone 3).

## Context

The split of a letter into strokes was made and measured for Latin letters. The
bundled TrueType fonts have Greek (Lato, Anton, Pacifico) and Cyrillic (Lato,
Pacifico) letters. The project had no font with Hebrew letters.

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
| Hebrew, Secular One | | | 0.13 |
| Hebrew, Suez One | | | 0.16 |

Arial and Segoe UI are fonts of the system. They were only measured; no letter
of them is in the repository.

## Decision

- The letters of the three scripts use the notches, as Latin letters do.
- The converter takes the letters of a script when the user selects it, in the
  Fonts window and with `emb-cli font --sets`.
- An embroidery font puts a line with Hebrew letters in the order from right to
  left (`shape::order_line`). A line with no such letter is as before.
- The package Greek and Cyrillic has Block Sans International and Pacifico
  Cyrillic. A merged font has no quality score, because the score is for the
  letters of one source.
- The package Hebrew has **Hebrew Sans** (from Secular One) and **Hebrew Slab**
  (from Suez One). The sources are from google/fonts, commit
  `d50d12f162efc7bde4ce60f64b03949c56c9f317`, SIL Open Font License 1.1, with no
  Reserved Font Name. The owner permitted the download on 2026-12-27. The files
  of the sources name a trademark, so the fonts have new names. The proof
  pictures of all letters with the final forms, the digits, geresh, gershayim,
  maqaf and the shekel sign were looked at at 6, 8 and 25 mm. The smallest
  heights are 8 mm and 10 mm: a Hebrew letter is lower than a capital, and at
  6 mm the holes of some letters of Hebrew Slab close.
- **No vowel points** (niqqud). The converter does not take them, and at the
  usual heights the points are too small for satin. The program says which
  characters of a text do not sew.
- All three scripts are **a test** in the window, in the help and in the notes
  of the fonts, until people who read them agree.

## Consequences

- New lettering in a TrueType font with Greek or Cyrillic letters gets other
  (better) columns. Lettering in a design keeps its stitches.
- Hebrew with vowel points needs marks that move with their letter. No font
  has them now.
