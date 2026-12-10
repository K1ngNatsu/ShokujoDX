# ADR 0198: Picture to Design keeps the counters of small letters

Date: 2026-12-10 · Status: Accepted (the owner's request of 2026-12-10:
fix the condensed letters of a test logo, the first of five fixes of the
picture tools).

## Context

After ADR 0197, the letters of the logo had the edges of the picture, but
the lettering was still poor: the two lines of small text (6 to 7 mm high)
were four lettering objects, five letters (two R, a T, an S and a P) sewed
as separate satins, each A sewed as a solid shape with its crossbar sewn
twice, and the bowls of P and R were fans from one point.

The cause was the counters: the small holes in R, P and A (0.7 to 1.2
mm², 0.3 to 0.5 mm wide). At the detail of the logo (0.3 mm a pixel) the
Simplify step blurs them and removes them as specks (under 1.1 mm²). ADR
0197 takes the edges from the picture but keeps the areas of the
simplified picture, so the counters did not come back. With no counter,
the stroke of an R measures wider than a letter can be (ADR 0195), so it
was not a letter, and the line broke at it. An A with no counter has no
legs.

To keep all small holes would bring back the specks that the Simplify
step removes for good reasons: the highlights in the eyes of a drawing,
the noise in flat art. They make small objects and trims, and stitches do
not show them.

## Decision

- **Holes come back on the fine grid** (`smart::with_edges`,
  `lost_holes`). A hole is a connected part of the pixels that are clear
  or whose color is far from the color of their label (more than 16 in a
  channel and ΔE 20), if one label is all round it and it does not touch
  the edge. Its pixels are those past the middle of its soft edge (more
  than half as far as its farthest pixel). It is at least
  `COUNTER_MIN_MM2` (0.04 mm²) and `COUNTER_MIN_WIDTH_MM` (0.08 mm, two
  times its area over its edge).
- **A hole has a label of its own.** The fine palette is the palette, the
  palette a second time (a hole whose nearest palette color is another
  color), and one more color (a hole of no palette color: clear, or a
  color that the Simplify step left out). `SmartSpec::counters_from` is
  the first of these labels. No color choice and no sew order has them,
  so they do not sew.
- **The stitch step decides** (`smart::counters_to_fill`). A hole stays
  in an area that is a letter of a line of text, or artwork, unless its
  color goes into the color of that area. All other holes take the color
  round them, and the stitch step traces the picture again (only when
  such a hole is there). So fills, satins and line art are as before.

## Consequences

- The logo of the report: 31 letters in three lettering objects (before:
  26 letters in five objects, and five letters as satins), 2 letters with
  faults that the eye sees (before: 6), 214 mm² sewn two times (before:
  340), no trim in a letter (before: 2). The A has two legs and a bar; R
  and P sew their bowls as one curved column round the counter.
- Six of the eleven test pictures (no text) make the same objects,
  stitches and trims; the drawing with ten colors has one trim more. The
  text of the two other logos goes into fewer objects.
- The M of the logo still has an open corner where its stem and its
  diagonal end together at the top. That is in the stroke finder, which
  the bundled fonts share: a change there makes all fonts again, so it is
  open work, not a part of this change.
- Tests: `smart::tests::the_counters_of_small_letters_come_back_in_letters_only`
  (four letters with counters of 0.84 mm² and a block with a hole of the
  same size at 0.3 mm a pixel: the letters have their counters, the block
  has no hole, the grid of the detail has none, and a clear speck of
  0.01 mm² does not come back).
