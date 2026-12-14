# ADR 0217: Kana and kanji as shapes (measured)

Date: 2026-12-14 · Status: Not adopted (a measure; the owner's choice of
2026-12-14: the follow-ups of lettering from shapes). Adds to ADR 0182
(lettering from shapes). The choice "Japanese text" that it proposes is
ADR 0218 (the owner's choice of the same day).

## Context

Lettering from shapes (ADR 0182) makes each letter with the split of
Latin letters (notches, wide bridges), or with no split if that has much
fewer faults; then the tuning of the ends (`tune::round_parts`,
`tune::extend_ends`) and the route. A letter of a TrueType font gets the
split of its character (`Split::for_char`: bridges for kana and kanji)
and no tuning of the ends for kana and kanji (ADR 0154). Shapes have no
character, so the P23 plan left the split for kana and kanji on shapes
for later.

## The measure

The 243 kana and kanji of the reference set of the test font
(`crates/emb-cli/tests/data/noto-sans-jp-bold-subset.ttf`), as shapes in
one line and as lettering of the font, measured with the letter fault
bench (`letter_faults::measure`) at a capital height of 25 mm (the
kanji are about 31 mm high). A probe that is not in the repository; the
engine had switches for the trials.

| Way | Needle points out (ends / middle) | Crossing pairs | Open % | Trims | Two layers mm² |
| --- | --- | --- | --- | --- | --- |
| Lettering of the font (bridges, no tuning of the ends) | 2 / 8 | 72 | 0.42 | 340 | 1281 |
| Shapes, as now | 45 / 10 | 78 | 0.17 | 298 | 1838 |
| Shapes, bridges for each letter | 49 / 10 | 90 | 0.23 | 286 | 2006 |
| Shapes, bridges where they have fewer faults | 45 / 10 | 72 | 0.16 | 292 | 1787 |
| Shapes, bridges where they have much fewer faults (the rule of no split) | 45 / 10 | 73 | 0.16 | 298 | 1825 |
| Shapes, no tuning of the ends | 0 / 10 | 74 | 0.26 | 300 | 1612 |
| Shapes, no tuning of the ends, bridges where they have fewer faults | 0 / 10 | 71 | 0.26 | 290 | 1557 |
| Shapes, the route of the letter with no tuning where the tuned one has needle points out | 27 / 10 | 78 | 0.17 | 298 | 1838 |

- The split for kana and kanji changes little: bridges where they have
  fewer faults take away 6 crossing pairs and 6 trims of 298.
- The tuning of the ends is the difference. Before the route, no letter
  has a needle point out, with or without the tuning. The route of the
  tuned letters puts needle points out in 25 of the 441 letters (a kanji
  of separate parts is more than one letter); the route of the letters
  with no tuning puts none. The tuning also adds 12 % of two layers.
- The Latin letters of the bench need the tuning: as shapes with no
  tuning, Block Sans has 25 open corners of 233 (16 with it), Anton 32 of
  330 (17), and Pacifico 0.35 % open area (0.23 %).
- A choice for each letter with the measures of the engine does not
  find all the kana and kanji: the needle points out after the route with
  the default pull compensation, or with none (`quality::spike_points`),
  take the 45 needle points out at the ends down to 27 or 26, not 0, and
  the two layers stay. It also routes such letters two times.

## Decision

- Lettering from shapes stays as it is: the split of Latin letters (or
  none) and the tuning of the ends for each letter.
- Shapes have no character, and the measures of the engine do not find
  the letters where the tuning hurts. A next step needs the user to say
  that the text is Japanese (a choice of Lettering from Shapes and of the
  tool `lettering_from_shapes`): then the letters get no tuning of the
  ends and the bridges where they have fewer faults (0 needle points out
  at the ends, 15 % less two layers, 8 fewer trims in the measure). It
  waits for the owner's choice.

## Consequences

- Japanese text as shapes sews with up to two needle points out at the
  ends of a letter (45 in 243 letters at 25 mm) and more two layers than
  the lettering of a font. To sew such text cleanly today, use lettering
  in a Japanese font.
- The split for kana and kanji on shapes is not the cause, so it is not
  a next step by itself.
