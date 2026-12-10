# ADR 0196: Trace keeps walls and straight sides

Date: 2026-12-10 · Status: Accepted (the owner's report of 2026-12-10:
eleven test pictures; "If the smoothing is too high the pictures convert
to oddly curved zones and walls").

## Context

The owner traced test pictures with Backdrop Picture and Trace Picture,
and then made satins and tatami of the shapes. Three item icons, 254
pixels wide (a symbol in a white frame on a colored plate with round
corners), gave poor shapes until the owner set a lower **Smoothing**:

- **The walls became wavy.** The white frame of an icon is a wall 6 to 8
  pixels wide between two areas. The smoothing (the tolerance of the curve
  fit, up to 3 pixels) moved each of its two sides by up to the full
  tolerance, so the width of the wall changed along it.
- **Straight sides curved.** An outline with round corners has no sharp
  corner, so it was one loop of a few long curves, which bowed from its
  straight sides by up to the tolerance.

On a picture of 2,000 pixels, the same tolerance is small and no fault
showed. Also, a picture whose art goes to the edge with round corners (a
badge in a black frame, the icons) had the color of its frame or plate as
the background: Trace Picture left it out, and with it all the art of one
color (on the badge: everything), and the wizard removed it.

## Decision

- **The tolerance of each chain** is the tolerance of the settings, but
  at most 0.15 of the width of the narrower area beside it (and not less
  than 0.2 pixels). The width at a pixel is the shorter of its runs of one
  color in its row and in its column; the width of a side of the chain is
  the median of the widths of its pixels next to the chain. So the two
  sides of a wall move by at most 15 % of its width each. Each chain is
  smoothed once, so two areas that touch still share it.
- **Straight sides.** A run of 8 or more pixel sides in one direction that
  is two times as long as the runs in the same direction next to it
  (across a step of 1 or 2 sides) is a straight side: it stays a line, and
  the curves next to it start and end in its direction
  (`emb_geom::simplify::fit_points_with`). The steps of a slanted edge are
  runs of about the same length, so a slanted edge has no straight side
  and is smoothed as before. A loop with no sharp corner but a straight
  side starts at the start of its longest run.
- **Round corners.** If the four corner pixels of the picture are clear,
  it has no background color: in Trace Picture (`autotrace::background`)
  and in the wizard (`background::edge_color`, so **Remove the edge
  color** and the start of the wizard). A wall at the edge with one clear
  corner (a background that the user erased in part) is still a
  background.

## Consequences

- At a smoothing of 3 pixels, the pixels of the three icons that the
  traced shapes give another color are 0.37 %, 0.04 % and 0.01 % (before:
  3.1 %, 2.5 % and 2.0 %). On the pictures of 2,000 pixels the numbers are
  the same or better: no thin area of the anime picture with ten colors
  loses more than 30 % of its pixels (before, six areas did at 0.8 pixels
  and eight at 3 pixels, two to no area). The trace takes the same time.
- The badge in a black frame traces its 12 areas (before: none), and the
  wizard keeps all of its art (before, it removed the frame and all of
  the art joined to it). The icons keep their plates.
- A very small round corner (a turn larger than **Corners** in a few
  pixels) is still a sharp corner, and a short round corner that stays
  within the tolerance of a line is a line, as before.
- Tests: `autotrace::tests::high_smoothing_keeps_straight_sides_and_walls`
  (it fails with the smoothing of before: the side of the plate bowed by
  1.4 pixels) and `background::tests::the_art_of_a_picture_with_clear_edges_stays`.
