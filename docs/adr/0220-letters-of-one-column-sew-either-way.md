# ADR 0220: Letters of one column sew either way

Date: 2026-12-14 · Status: Accepted (a report of the owner, 2026-12-14).
Adds to ADR 0112 (fixed letters) and ADR 0207 (letters of shapes join).

## Context

The owner made lettering from shapes of a logo: a line of text, a rule
under it, and two lines more. The travel view showed long moves back
and forth. The first line ended at its right end. Then the needle went
52 mm to the left end of the rule, sewed the rule to the right, and went
51 mm back to the left for the next line.

The rule is a letter of one satin column. A routed letter is fixed (ADR
0112): its parts sew in the order of the route, each column from its
start to its end. The route of the rule went from left to right, as
the text reads.

A fixed letter of more parts cannot sew the other way: its travel runs
lie under the columns that sew after them, and in the other order they
would be on top. A letter of one column (or one run) has no travel run:
the other way is the same letter.

## Decision

- A fixed letter of one part with ends (a satin column or a run) whose
  settings have no direction (`flips_freely`: no lean, band, accordion,
  pattern along the column, puff, omitted last stitch, motif, border,
  ripple, cording or cut) sews the other way when that makes the way
  from the needle to its start and from its end to the next letter
  (or to the exit of the object, for the last letter) shorter by
  `FLIP_GAIN_MM` (1 mm) or more. The next letter starts at the start of
  its first part if it is fixed (at either end, if it is a letter of one
  part that can sew the other way too), else at its box.
- The sewer decides it before it sews (`flipped_letters`), letter by
  letter in the sew order, from the needle after each letter: the end
  of its last part with ends, or the middle of its box.
- The letter keeps its parts: the reversed copy only sews.

## Consequences

- In the logo, the rule sews from right to left: the needle goes 1.5 mm
  from the end of the first line to the rule and 7.2 mm from the rule to
  the next line, in place of two moves of about 51 mm. The moves after
  the trims of the logo are 169 mm in place of 269 mm (with the stitches
  of ADR 0219); the longest is the 48 mm from the end of the second line
  to the start of the third.
- A letter "I", "l", "1", "-" or "." of one column in any lettering can
  sew the other way when the needle is nearer its end.
- The corpus: 11 designs with lettering change; the jumps of the 31
  designs with lettering are 21107 mm in place of 21207 mm, and no
  design has longer jumps (`lettering-bridge` 157 to 143 mm, `sewout-cap`
  405 to 387 mm). The trims do not change, but one fewer in
  `embroidery-fonts-11`; the stitch counts change by one at most.
- The order of the lines does not change: each line sews from its left
  end. A line that sews back from the right (and the letters of more
  parts routed for it) is open work (`docs/design/open-work.md`).

## Audit of 2026-12-14

- The choice counts the trims first: a step from the needle to the
  letter, or from the letter to the next letter, that is longer than the
  **Trim over** of the lettering is a trim. The letter sews the other way
  if that gives fewer trims, or the same trims and a way
  `FLIP_GAIN_MM` shorter. A rule that saved 1.9 mm got a second trim.
- A ring (closed rails or a closed run) does not change its direction:
  its first and last needle points are at the same place. A run of stem
  stitch does not change its direction: its stitches lie to one side of
  its direction.
