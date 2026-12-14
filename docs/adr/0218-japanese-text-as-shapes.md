# ADR 0218: Japanese text as shapes

Date: 2026-12-14 · Status: Accepted (the owner's choice of 2026-12-14,
after the measure of ADR 0217). Adds to ADR 0182 (lettering from shapes)
and ADR 0216 (the MCP tools).

## Context

Kana and kanji as shapes get the steps of Latin letters: the tuning of
the ends, then the route, which puts needle points out of the outline
at the ends of strokes (45 in the 243 letters of the measure; the
lettering of a font has 2). Shapes have no character, and the measures
of the engine do not find these letters (ADR 0217). The user knows that
the text is Japanese.

## Decision

- Lettering from shapes has a choice: the text is Japanese
  (`ShapeLetters::japanese`, kept in the design; `FoundGroup::japanese`
  for the engine). With it, the engine makes each letter as the measure
  of ADR 0217 found best:
  - no tuning of the ends (`columns_in` with `tune` false), as for the
    kana and kanji of a font (ADR 0154);
  - the split with bridges (the split of kana and kanji,
    `Split::for_char`) in place of the chosen split if it has fewer
    faults (`strokes_of`).
- The user sets it in Object Properties of lettering from shapes: the
  check box **Japanese text**. A change makes the letters again (the job
  of Make Letters Again with the choice, `What::Again { japanese }`), one
  undo step named "Japanese Text". Make Letters Again keeps the choice of
  each lettering.
- Lettering from Shapes makes Latin letters, as before: most logos have
  Latin text, and the user sees the letters before choosing.
- `emb-cli mcp`: `lettering_from_shapes` and `make_letters_again` take a
  flag `japanese` (for `make_letters_again`, not given: each lettering
  keeps its choice).
- Convert to Satin does not have the choice.

## Consequences

- Japanese text as shapes has no needle points out at the ends of its
  strokes, and less two layers (the measure of ADR 0217: 0 at the ends,
  15 % less two layers, 8 fewer trims in 298). A test checks the ends
  with the test font (`japanese_text_as_shapes_keeps_the_ends_in_the_shapes`).
- The open area is a little larger with no tuning of the ends (0.26 % in
  place of 0.17 %), as in the lettering of a font.
- A design file of an earlier version has no choice: its lettering is
  not Japanese text.
