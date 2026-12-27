# ADR 0272: The colorway sheet and the color films

Date: 2026-12-26 · Status: Accepted (P28 Milestone 3).

## Context

A customer who must choose a colorway needs all of them on one sheet, and
the approval sheet has one. A person who prepares the threads, or who
explains a design, needs to see what each thread sews.

## Decision

1. **The colorway sheet** (`emb_render::color_sheets::colorways`): for each
   colorway a picture on the color of its fabric and the list of its
   threads, two beside each other. A design with no colorways has one
   picture. The stitches are the ones of the plan of the current colorway:
   a colorway changes only the look of the threads.
2. **The color films** (`films`): one picture for each thread, in the order
   of its first use. A thread that sews two times is one film, and the text
   under it has all its places in the sew order. Its stitches are in their
   color; the other stitches, the appliqué fabric and the stones are faint.
3. **The pictures are pixels**, at most 900 on the long side: thirty
   pictures of 50,000 stitches as lines would make a PDF of some hundred MB.
4. The Print Preview has a list of the four sheets, Output Design writes
   the two new ones when the user asks (`colorway_sheet`, `films`), and so
   does `emb-cli output --colorways --films`. The presets (For the shop and
   so on) do not make them, so each user gets the files of before.
5. Paper: A4 and Letter, as for all the sheets.
