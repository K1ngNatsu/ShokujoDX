# ADR 0195: Small text in logos

Date: 2026-12-10 · Status: Accepted (the owner's request of 2026-12-10,
after ADR 0194: "work on the small text in logos").

Changed by ADR 0200: a letter can be 3 times as wide as high, and two letters
can be a text.

## Context

After ADR 0194, the satins of Picture to Design come from the engine of
Convert to Satin. The small text of the two test logos of the owner was
still poor:

- **The letters touch at the default detail.** The wizard started at a
  detail of 0.4 mm. The gaps between the letters of the text of the black
  logo are about 0.5 mm, so at 0.4 mm some letters were one area (two or
  three letters 15 mm wide and 6 mm high), and the outlines of the letters
  were 13 pixels high. At 0.2 mm each letter is an area.
- **Line art took the letters.** At a fine detail, the letters of
  "DEVELOPMENT" (5 mm high, strokes of about 1 mm) are thin, long and dark:
  the line art rule (ADR 0054) made each a run along its middle (a bean
  run), so the text was a thin skeleton.
- **Lettering from Shapes did not take satins.** The owner wanted to use
  it on the satins of the wizard. It took only fills and vectors, and the
  columns of one letter are several objects that overlap at the joints.

## Decision

- **The detail follows the thin parts of flat art.** `smart::ThinParts`
  labels each pixel of the picture after the background step with its
  nearest main color (`reduce::main_colors`; a pixel 15 ΔE or more from
  each is on a soft edge and takes the label round it). The width of the
  part at a pixel is the shorter of its runs of one label in its row and
  in its column (only rows and columns: the corners of a shape are not
  thin). The pixels under a width (of a color or clear: the gaps between
  letters count) come from one sorted list, as a part of the pixels of the
  art, so a clear margin round the art does not change it.
  `ThinParts::detail` takes the coarsest of 0.4, 0.3, 0.25, 0.2 and
  0.15 mm at which the parts narrower than `THIN_PART_PX` (2.5) pixels of
  the detail are at most `THIN_SHARE` (3 %) of the art, and a speck size
  of `SPECK_PX` (12.5) pixels of it (2 mm² at 0.4 mm, as before). A picture
  with more than `NOISE_SHARE` (1 %) of its pixels one pixel wide (a
  stripe or a pixel alone: grain, a gradient, a busy picture with few
  colors) keeps 0.4 mm. The wizard does this while `Work::auto_detail` is
  set (`Wizard::follow_detail`, after each change of the background and of
  the width; the thin parts are kept for a picture, so a drag of the width
  is quick); a change of the detail or of the speck size by the user, or a
  fix of a check, ends it. A photo keeps 0.4 mm.
- **Lines of text become lettering.** `smart::text_lines` finds the lines
  of letters among the areas of each color with Auto: an area of strokes
  (2 to 60 mm high, strokes at most 0.35 of its height, at most two times
  as wide as high) is a letter; two letters of a color are neighbors if
  their heights overlap by half, their sizes are near (heights 2 times,
  strokes 1.8 times) and the gap between them is at most 0.8 of the
  height; a chain of 3 or more neighbors (not narrow on average: hatching
  is not text) is a line, and small areas over or under its letters are
  its marks. A line can curve (each pair of neighbors is checked).
  `smart::text_lettering` makes the line lettering from shapes
  (`shape_letters::find_letters`, `make_letters`, `Lettering::of_shapes`,
  `relayout_shapes`), in the place of its first letter in the sew order.
  The letters of a line are not line art. `SmartSpec::text` (the check box
  **Text as lettering**, on by default) turns it off. Finish gives the new
  lettering the fabric settings, as Lettering from Shapes does.
- **Lettering from Shapes takes satin columns.** The rings between the
  rails of the selected satin columns of a thread, all the same way round,
  go through `region::fill_nonzero`: the columns of a letter are one area,
  so one letter. The selected runs of that thread whose points are all in
  that area or within 0.3 mm of it (the travel runs of the route) are
  removed with the columns.

## Consequences

- The two test logos (not in the repository), with the steps of the
  wizard:

  | Logo | Detail | Objects | Trims | Stitch time |
  |---|---|---|---|---|
  | Black logo, before | 0.4 | 171 (114 satins, 45 runs) | 52 | 2.2 s |
  | Black logo, after | 0.2 (auto) | 31 (2 lettering objects) | 51 | 2.9 s |
  | Badge, before | 0.4 | 129 | 63 | 1.1 s |
  | Badge, after | 0.4 (auto) | 88 (2 lettering objects) | 63 | 1.1 s |

  The letters of the top line and of "DEVELOPMENT" of the black logo are
  apart and sew as columns along their strokes. The thin parts of the
  black logo are 2.6 % of its art at 0.5 mm; those of the badge are 1.9 %
  at 1.0 mm, so it keeps 0.4 mm, and its curved lines of text sew as
  lettering. The gaps between the branches of its tree are small areas,
  not thin parts: they come back with a finer detail and a smaller speck
  size that the user sets (0.15 mm and 0.2 mm²). The measure takes about
  30 ms on a picture of 1200 pixels.
- The pictures of the picture bench keep their detail (the bench sets
  it): their auto detail would be 0.4 mm, but 0.3 mm for the line art.
- Fine detail costs trims on some logos (more small areas stay); the
  Finish check of many trims still offers less detail.
- Tests: `smart::tests::the_detail_follows_the_thin_parts_of_flat_art`
  (gaps of 0.4 mm keep twenty bars apart at the chosen detail and not at
  0.4 mm; large shapes and a band of stripes one pixel wide keep 0.4 mm),
  `a_line_of_letters_sews_as_lettering`, `parallel_strokes_are_not_text`,
  `wizard::tests::the_detail_follows_small_text_and_the_design_width` and
  `shape_lettering::tests::satin_columns_and_their_travel_become_lettering`.
- Text that is one connected shape (a joined script word) or has fewer
  than three letters is not found; Lettering from Shapes can take its
  satins. A short line of small text in a large logo can be less than
  3 % of the art: the detail stays 0.4 mm, and the user sets a finer one.
