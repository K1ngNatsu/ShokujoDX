# ADR 0221: Lines of lettering from shapes sew back and forth

Date: 2026-12-14 · Status: Accepted (the owner's choice, 2026-12-14).
Adds to ADR 0182 (lettering from shapes), ADR 0207 (letters of shapes
join) and ADR 0220 (letters of one column sew either way).

## Context

After ADR 0220, the logo of the owner's report still had one long move:
each line of lettering sews from its left end, so after a line that
ends at the right, the needle went 48 mm back to the left end of the
next line. The owner chose to make the lines go back and forth.

The letters of lettering from shapes are routed by the program (ADR
0182): their routes can go either way. The letters of a font have the
routes of the font file, from left to right.

## Decision

- `ShapeLetters::sew_order` keeps the order in which the letters sew
  (indexes into `letters`; empty: the order of `letters`). The layout
  gives the letters in this order (`layout::shapes_layout`), and each
  letter keeps its index, so the edits of single letters stay. A sew
  order that does not have each letter one time is not used
  (`ShapeLetters::sewing_order`).
- `shape_letters::sewing` finds the lines of a group (a letter is on the
  line of the letter before it if their baselines are at most
  `SAME_LINE` of the capital height apart and the middle of its area is
  not to the left) and sews them in reading order: the first line from
  left to right, and each next line from its end that is nearer the end
  of the line before (the right end by `BACK_GAIN_MM`, 1 mm, at least).
- A letter of a line from right to left is routed as its mirror image
  about the middle of its box (`columns_in` with `back`, as a letter of a
  script from right to left, `route::route_with_splits_dir`), with the
  advance mirrored: from its right edge to the right edge of the letter
  on its left.
- The joins of ADR 0207 go from each letter to the next one in the sew
  order on its line (`line_joins` with the `Sewing`).
- Make Letters Again (ADR 0215) finds the lines again, so lettering of
  an earlier version gets the new order.

## Consequences

- The logo of the report: the needle moves 122 mm between the parts in
  place of 169 mm, the longest move is 11 mm in place of 48 mm, and the
  trims are the same (28).
- The letters of the letter fault bench (A-Z, a-z, 0-9 of its four
  fonts) on a second line from right to left: 24 trims in place of 23,
  the same 11 letters with a fault to the eye, and 115 columns on top
  of a column sewn before in place of 84. A letter with its stem at the
  left (E, F, L, b, d) that sews from the right must end at its stem to
  join the next letter, so the stem sews over the ends of its bars.
- The corpus does not change: no corpus design has a second line of
  lettering from shapes that sews from the right.
- The lettering of fonts keeps one direction: its letters have the
  routes of the font file. That is open work.

## Audit of 2026-12-14

- A letter is on the line of the letter before it if their baselines are
  at most `SAME_LINE` of the capital height apart, as in `found_again`.
  The middles of the letters are not compared: the two dots of a colon
  have the same middle, and a rounding put the lower dot to the left, so
  "10:30" under a line sewed as two lines (155 mm of moves in place of
  131 mm). That middle also took the marks of a letter as holes.
- A group with a line from right to left is made in reading order too,
  and keeps the order with fewer trims (`trims`: in a letter, a part that
  ends farther from the next part than the default **Trim over**; between
  letters, no join). The letters of a script font join to the right: two
  lines of "minimum" in Pacifico got 14 trims from right to left and 11
  in reading order. `letters_to_make` gives the number of letters that
  are made, for the progress.
- Make Letters Again says when only the order of the lines changed (the
  app message, `order_changed` of the MCP tool `make_letters_again`).
  Reshape keeps its letter by its index in the text
  (`AppState::reshape_letter_key`), so Undo, Redo and Make Letters Again
  keep the same letter at its new place.
