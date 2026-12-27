# ADR 0296: All characters of a font, and flourishes

Date: 2026-12-27 · Status: Accepted (P27 Milestone 7).

## Context

A font has characters that a keyboard does not have: accents, money signs,
arrows, hearts. And a name often gets an ornament at its ends or under it.
Fonts with ornaments of their own would need a new license and a download.

## Decision

- The **Characters** window shows all characters of the font with a letter
  (`LetterSource::characters`), each in its own shape. The search takes a
  letter ("e" finds é, è, ê), a name ("heart") or a code ("U+20AC"). Groups
  are made from the codes; the names are a small table of the program.
- A click puts the character at the cursor of the Lettering window or of the
  text field in Object Properties, over the selected text. With no text open,
  the click opens the Lettering window. The last 24 characters are in the
  settings of the program.
- A **flourish** (`Lettering::flourish`) is a setting of the text, as the
  underline: a shape, a place and a size. The columns are letters with no
  text, so the stitch settings, the order and all file formats use them as
  they are. The shapes are formulas of this program
  (`emb_letter::flourish`): a wave, one curl, two curls, and leaves. They go
  with the height and the width of the text and bend with the baseline.
- A flourish under a line is under the letters that go below the baseline.
  At a small size the second curl goes away: its roll would be a knot.

## Consequences

There is no new font and no new license. The flourishes are not in the
length of a text that fits (ADR 0292). Stacked text has none.
