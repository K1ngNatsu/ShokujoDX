# ADR 0208: A color order for hidden travel (not adopted)

Date: 2026-12-11 · Status: Not adopted (a trial; the owner's request of
2026-12-11, the next idea of the open work of Picture to Design). The code
is on the branch `trial/travel-order`.

## Context

The anime drawing of the testers (ten colors, 100 mm) makes 128 trims in
Picture to Design. 68 of them are between two areas of one color (ADR
0199). Hidden travel (ADR 0082) goes only under the objects that sew
later. The wizard sews the colors in the order of the palette: the most
common color first. The idea: another order of the colors, so that the
colors that sew later join the areas of each color, and the travel
between them is hidden.

## What was tried

1. **A search of orders.** For an order, a count of the groups of the
   areas of each color that the areas of the later colors join (the
   areas that touch, the fills and the satins that cover). Moves of one
   color to another place, from the palette order and from a greedy
   order from the back; of the orders with the fewest groups, the one
   nearest to the palette order. It takes a few milliseconds.
2. **The order only.** The drawing: 96 trims (the reverse order: 97);
   the badge with text: 55 to 32; a dark logo: 13 to 7. But the look
   changed:
   - The light pink hair sewed after the details in it. It kept their
     holes, and 30 satins became 7 satins and one large fill: the hair
     lost the look of its strands.
   - The white letters of the badge sewed before the green band. The
     counters of the O sewed on top of the letters, and the letters were
     not on top of the band.
   - On the dark logo, 10.3 mm of travel showed on the fabric. The way
     went along the edge of a fill: the grid of the cover takes a cell
     at the edge as covered, but the first row of a fill can be in from
     its edge.
3. **The order with rules that keep the look.** Letters and satin areas
   keep their holes as in the palette order, a letter stays before or
   after each color that it touches, and a point of a travel is hidden
   only if the cover goes on 0.25 mm round it. The drawing: 130 to 124
   trims (the 0.25 mm costs 2 trims in the palette order). The dark
   logo: 13 to 10. A logo with two colors: 7 to 6. The badge: 55 to 55,
   but 5 mm of travel shows on top of its stitches. On the drawing, the
   black fill sews after the pinks, and 11 mm of its own travel lies on
   its rows: the travel of a tatami fill does not go round its rows that
   are sewn, and its start moves with the order.
4. **The areas of each color along the hidden ways first.** The drawing:
   130 to 129 trims. One trim more on another logo.

## Why the order does not help more

- Of the 10 trims of the light pink, 6 have no hidden way under any
  object. The way crosses black line art, which sews last as runs, and a
  run does not cover.
- Most of the other trims are between small details that sew on top of
  an area (highlights, shades, the eyes). A trim between them goes only
  if the areas round them sew later, and then the details are not on
  top.
- The count on the areas does not see the trim distance, the ends of the
  objects or the longest hidden travel (60 mm). On the badge it chose an
  order with fewer groups and the same trims.

## Decision

The palette order stays. The program does not change.

## Consequences

- The trims of the drawing stay in the open work, with these next ideas:
  - The travel of a tatami fill goes round its rows that are sewn, as
    for curved fills (ADR 0168). Then a fill can sew later with no
    travel on top of its rows.
  - On the drawing, light pink hair strands are found as lines of text
    (two lettering objects). Look at `smart::text_lines` on hair.
  - A Finish check makes the design again in another order and gives
    the trims of the plan. The plan decides, at the cost of a second
    stitch step.
- The cover with 0.25 mm round each point (on the branch) is not in the
  program: in the palette order it shows no less travel on the tester
  pictures and costs 2 trims.

## Measured again (2026-12-11)

The first two next ideas are done: the travel of a tatami fill goes
round its sewn rows (ADR 0210), and hair is not text (ADR 0209). The
line art of the drawing sews as one network (ADR 0213), and a run of a
satin area can go along a sewn edge (ADR 0214). The drawing has 93
trims in the palette order. The trial was applied again on this code,
with the nearest area of a color next (the order of the program; the
hidden ways first gave 100 trims):

| Order | Drawing | Badge | Other tester pictures |
| --- | --- | --- | --- |
| Palette (the program) | 93 | 55 | — |
| Trial, letters and satin areas keep their holes | 81 | 55 | 13 to 7 on one (with 11.6 mm of travel on the fabric) and 7 to 6 on one, the others the same |
| Trial, each detail stays on top | 92 | 55 | 7 to 6 on one, the others the same |

- The 12 trims less of the second row come from one change: the skin
  sews last. The eyes, the mouth and the shades of the face sew before
  it, and the skin has holes for them. The details are not on top of
  the skin any more (ADR 0053), and the skin covers a part of the
  white of an eye.
- With each detail on top, the order removes one trim.

So the third idea (a Finish check that makes the design again in
another order) is not made: for one trim it costs a second stitch step,
about 5 s on the drawing. The palette order stays. The other trims of
the drawing have no hidden way in the picture.
