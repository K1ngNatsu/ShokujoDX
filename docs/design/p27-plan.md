# Plan: Lettering control (phase P27)

Date: 2026-12-27 · Status: Accepted (owner, 2026-12-26: "Work through
P25-P33 in the order of: Phase begin, Milestone (go one by one), Phase
complete, Phase Audit, next phase"). The phase is in
`docs/design/parity-plan.md`.

State: all seven milestones are done in software and audited (2026-12-27,
ADR 0290 to 0297, "Audit of P27" in the roadmap).

## Goal

The user controls the layout, the sewing and the color of lettering for
signs, caps, badges and towels, and the text stays text.

## Rules of the phase

- Lettering with no new setting has the letters, the file and the stitches
  of v0.9.0 to the bit, in all fonts. The check is
  `crates/emb-cli/tests/p27_old_designs.rs`: 4,600 random lettering objects
  in the 115 fonts of the program, compared with the commit before the phase.
- Each new setting has a serde default that is not written.
- Values from a file go through `project::out_of_range` or a limit in the
  layout.
- No font file changes: what a font does not have is made when the text is
  laid out.
- New settings are in closed parts of the panel.

## Milestones

### 1. Spacing and shape

- `Lettering::slant_deg` (-45 to 45), `width_percent` (25 to 400) and
  `spacing_table` (extra space by the number of letters of a line).
- `Justify::Full`: the lines are as wide as the widest line.
- Kerning of the user: a file for each font (`emb_letter::kerning`) with
  changes of letter pairs in percent of the capital height, so that a table
  can go from one font to another. The window **Kerning** edits and copies.
- *Done when:* text with no new setting keeps its stitches.

### 2. Baselines and fit

- `Baseline::Oval` with two radii and a tilt.
- `Lettering::fit`: a length and a way (the spacing, the width, the size).
  Each way has limits, and what is left goes to the next way, so the text
  fits always.
- `Lettering::upright`: letters do not turn with the baseline.
- *Done when:* a long name fits in 90 mm in each way.

### 3. Badge

- `Baseline::Badge`: the first line on a top arc, the last line on a bottom
  arc that reads the right way up, the lines between them straight in the
  middle. One lettering object, so one text. A command makes it.
- *Done when:* the three lines keep their places when the text changes.

### 4. Sew order and joins

- `LetterOrder::RightToLeft` and `Lettering::line_order`.
- `LetterConnection::Baseline`: a run along the baseline between letters.
- The routes for the other direction are made from the letters of the font
  when the text is laid out, not in the font files.
- *Done when:* trims do not increase for the test words.

### 5. Colors in lettering (after P26 Milestone 1)

- A thread for each letter, and parts of a letter with several threads.
- *Done when:* sequence, worksheets and machine files show the colors in
  the right order.

### 6. Stitch types on letters

- The column types, the fill types and the jagged edge of P25 for lettering.
- *Done when:* text stays editable with each stitch type.

### 7. Symbols and flourishes

- A window with all the characters of a font: search, recent, insert at the
  cursor.
- Flourishes at the start and the end of a line, from shapes that the
  program makes.
- *Done when:* each character of a font can be put in without a keyboard.

## Then

The audit of the phase, in the roadmap.
