# ADR 0365: Letters made for rhinestones

Status: accepted (P34 Milestone 3)

## Context

The program could put stones on the outline or on the center line of any
lettering. The strokes of a usual font meet in places that have no relation to
the size of a stone. So stones went away at the corners, and small letters were
hard to read.

## Decision

- Two own fonts, in `emb_model::stone_font`. They are our own drawings, made for
  this program. No font file and no letter of another product was used.
  - **Line letters**: each letter is a skeleton of strokes on a grid where a
    capital is 6 units high, with marks for the places that need a stone (the
    ends, the corners and the places where strokes meet).
  - **Grid letters**: 5 × 7 dots, one stone for each dot
    (`emb_model::pixel_font`, the same letters as the text of a cross stitch,
    ADR 0366). At 14 and 21 rows a dot has 2 × 2 or 3 × 3 stones.
- The unit of a letter is the step: the size of the stone and the gap. The
  height is a number of rows of stones, so a list of rows (7, 10, 13, 16, 19 and
  25, or 7, 14 and 21) gives the listed heights for each stone and each gap.
- The stones go on the places with a mark first. Then each stroke gets as many
  stones as have room, with even spaces. Two strokes that leave a stone at a
  small angle start with the same distance. A stone never goes nearer than one
  step to another stone of its letter. So there is no overlap by construction,
  also for SS20 to SS34 and for other gaps. The step of a stone that is not
  round is the circle round it.
- The letters are a layout of a rhinestone object (`BlingLayout::Text`), so the
  text can change, and Edit Stones, the template and the sheets work with it. A
  new text, font, height, width or slant takes the changes of single stones away.
- Scaling goes to the nearest listed height. A scale in one direction changes
  the width of the letters, from 80 to 150 %. A skew does not lean the letters:
  they have a slant from 0 to 25°.
- A design with such letters has version 2 of the file (ADR 0281).

## Consequences

- The fonts have the letters of English, German, Spanish and French, the digits
  and the usual signs. Japanese and other scripts are not there; the window says
  which letters are missing. Outline to Stones works with each font.
- The text goes on straight lines only, not round an arc.
- The test `stones_of_each_size_have_their_gap_at_each_height` checks each
  letter with SS6 to SS16 at each height.
