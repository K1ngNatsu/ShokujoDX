# ADR 0203: Text at a slant

Date: 2026-12-10 · Status: Accepted (the owner's request of 2026-12-10:
the second of eight improvements of the picture tools, text that Picture
to Design does not find yet).

## Context

Picture to Design sews a line of text of a logo as lettering from shapes
(ADR 0195, 0200). It compares two letters in the frame of the picture:
their boxes overlap in height and the gap between them is small.

- **A line at a slant.** The text of a hand-drawn banner goes up at about
  25°. The boxes of two neighbor letters overlap too little in height, so
  the finder found two short lines (9 of 14 letters). The other letters
  sewed as runs of line art.
- **Hatching at a slant.** Parallel strokes at 35° (1 mm wide, 6 mm long)
  have boxes almost as wide as high, and the boxes overlap. The finder
  made them a line of 9 letters (a test with no slant passed, because
  upright strokes have narrow boxes).
- **Joined script.** A word of script is one shape. Picture to Design
  sews it with the satin columns of Convert to Satin (ADR 0194): the
  stroke finder and the route of lettering from shapes, as one letter.
- **A word of one or two letters with no line of text of its color.** Two
  hair strands of a drawing pass the same tests (ADR 0200).

## Decision

- `smart::slanted_lines` compares the letters in frames turned in steps
  of `TEXT_SLANT_STEP` (5°) up to `TEXT_SLANT` (45°), up and down, with
  the tests of a line (extents along the frame and across it). A chain of
  one frame is a line at a slant if it has `TEXT_SLANT_LETTERS` (4) or
  more letters, the letters are wide enough along the frame, and their
  centers are at most `TEXT_SLANT_FIT` (0.25) of their height from one
  straight line that is at most one step from the frame. The longer
  chains come first, then the smaller slants; a letter is in one line.
- A line at a slant takes its letters from the lines and pairs of the
  frame of the picture if it is longer than each of them.
- A chain is wide enough (`TEXT_WIDE_MIN`) when its letters are measured
  along the line of least squares through their centers
  (`smart::line_direction`), not along the X axis. Hatching at a slant is
  narrow along its line.
- Joined script stays as it is: lettering would sew it with the same
  steps.
- A word of one or two letters needs a line of text of its color, as
  before.

## Consequences

- The hand-drawn banner: one line of 11 letters as lettering (from 9 in
  two lines), 18 trims (from 20). Its K, N, W, S, B and E sew as satin
  columns where some were runs. In one logo, the two words of a line (5 mm
  apart) are one lettering object; the trims are the same. The nine other
  tester pictures do not change. The picture bench and the golden
  snapshots do not change.
- Hatching at a slant stays line art.
- Test: `smart::tests::a_line_at_a_slant_is_text` (with the finder of
  before, it found 3 letters of the line and made the hatching lettering).
