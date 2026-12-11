# ADR 0207: Letters of shapes join the next letter with no trim

Date: 2026-12-10 · Status: Accepted (the owner's request of 2026-12-10:
the first of eight improvements of the picture tools; the owner chose
letters that end near the next letter, with a column end on top at some
joints, and not a longer **Trim gaps longer than**).

## Context

Small text of lettering from shapes (and of Picture to Design) had a trim
between most letters. The default **Trim gaps longer than** is 1 mm, and
the gaps between the letters of the tester logos are 0.7 to 1.9 mm. But
the route of a letter (ADR 0144) ends where its parts let it end with the
fewest trims and the fewest column ends on top of other columns (ADR
0153). In n, m, r, p, R and P the stem sews last, so the letter ends on
its left, and the jump to the next letter was 3 to 20 mm. The script
logo had 61 trims, most of them between letters.

## Decision

1. **Joins.** Two letters of a line (the next letter to the right, with
   baselines at most `SAME_LINE`, 0.25 of the capital height, apart)
   whose outlines are at most the default **Trim gaps longer than** less
   `JOIN_MARGIN_MM` (0.15 mm) apart get a join (`shape_letters::line_joins`).
   The margin is for the needle point at the end of a satin stitch, which
   pull compensation makes longer than the column.
2. **The route** (`route::route_in_joined`, `route::LetterJoins`). The
   letter before has a target: the outline of the next letter and the
   reach. A route whose end edge does not come within the reach counts
   one trim more. The routes are compared by their trims and joins not
   made, then by the trims of the letter, then by the column ends on top.
   So a join can cost column ends on top, but not a trim in the letter.
   The next letter has a lead: the place of its outline nearest the end
   of the letter before (`shape_letters::lead_after`). Its route starts
   there, with a run under its parts to its first part
   (`Router::nearest_covered_if`: a cell in the outline). A letter with a
   join has no script tail: the join does what the tail does. A column
   narrower than 0.8 mm in its middle (`glyph::middle_width`) ends at the
   middle of its end edge (`LetterJoins::thin`): the layout makes it a run
   along its middle line (the stitch type Auto). The cuts of the route
   (ADR 0152) are compared by `Routed::breaks` (trims and joins not made).
3. **The letters** (`shape_letters::make_letters`). The first pass routes
   each letter with its target. Then, at most `JOIN_PASSES` (3) times, the
   leads are set from the ends of the letters before, and the letters
   with a new lead are routed again. The strokes of a letter are kept
   (`Made`), so only the route is done again. Then the joins that are not
   made go, and those letters are routed again with no join, until all
   the joins that stay are made. Two letters are joined if the gap
   between the end edge of the one and the start edge of the next
   (`letter_jump`) is at most the default **Trim gaps longer than** less
   `JOIN_SLACK_MM` (0.05 mm). The cuts of each letter are routed on
   threads (`route::threads`), as the letters are: a letter of many parts
   can be the last one, alone.
4. **The stitch engine** (`emb_stitch::object::lettering_runs`). A fixed
   letter joins the letter before it as it joins its own parts (ADR
   0178): the needle goes along the end edge of the last column of the
   letter before and the start edge of the first part of the letter, on
   the end stitches, to their nearest points. It sews a travel stitch
   between them if it is at most **Trim gaps longer than**, else a trim
   (unless the parts that sew from now on cover the way). This is for
   all fixed letters, also the letters of fonts.

The routes of the fonts do not change: `route_in` and
`route_with_splits_on` have no joins, so the embroidery fonts are not
made again.

## Results

- Picture to Design on the eleven tester pictures and the two logos:
  345 trims (before: 366). The script logo 49 (61), the logo with badges
  55 (58), and four of the pictures 32 (35), 32 (33), 15 (16) and 128
  (129). Seven pictures do not change.
  - Travel that shows on the fabric: the script logo 21.8 mm (before:
    19.9 mm; the hops across the gaps between letters). The others do not
    change.
  - Time: the script logo 2.8 s (before: 3.0 s), the largest picture
    4.8 s (4.8 s). With one thread for the cuts of each letter, the passes made
    the script logo 4.7 s. The peak memory does not change (122 MB and
    91 MB).
  - Most gaps between the letters of the tester pictures are wider than
    the reach: in one picture, 0 of 28 pairs are within 0.8 mm.
- The letter fault bench of shapes (`emb-cli letter-faults --shapes`):
  column ends on top 11 (before: 8) in Block Sans and 10 (8) in Pacifico,
  where joins are made; bulges in Pacifico 10.7 mm (12.6 mm); a run
  0.1 mm out of the x of Block Sans (the run from its lead). The trims of
  the letters do not change.
- The corpus (golden snapshots): one trim less in `embroidery-fonts-2`
  (28, before 29) and `team-names` (46, 47), from the joins of the stitch
  engine between fixed letters; one trim less in `lettering-from-shapes`
  (19, 20).
- Tests: `route::tests::a_letter_with_joins_ends_and_starts_near_its_neighbours`
  (an E with a target ends at an arm, with one column end on top; with a
  lead it starts there), `shape_letters::tests::near_letters_join_with_no_trim`
  (Lato Bold "nnnn" 0.4 mm apart sews with no trim, 3 trims with the code
  of before; at 4 mm the stems are runs and no join is made) and
  `object::tests::a_fixed_letter_joins_the_letter_before_along_their_edges`
  (it fails with the code of before).

## Not done

Where the join of a script letter is not made, the letter gets its tail
again (in the text of `shapes_sew_as_the_lettering_of_their_font` in
Pacifico, no join is made, and the tails give the fewest trims). A
longer **Trim gaps longer than** for small text (connectors that show)
was not chosen.
