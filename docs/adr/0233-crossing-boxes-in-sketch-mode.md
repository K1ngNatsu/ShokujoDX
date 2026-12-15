# ADR 0233: Crossing boxes in sketch mode

Date: 2026-12-15 · Status: Accepted (the owner's request of 2026-12-15).
Adds to ADR 0071.

## Context

On the canvas, a selection box has two kinds: a box dragged to the right
selects the objects that are fully in it, and a box dragged to the left
(a crossing box, green and dashed) also selects the objects that it
touches. The box selection of sketch mode had only the first kind. The
owner asked for the same two kinds in sketch mode.

## Decision

1. **The same rule as on the canvas.** With Select, a box dragged to the
   left is a crossing box (`manipulate::is_crossing`: the pointer is left
   of where the drag started). Both views draw the box with
   `manipulate::draw_marquee`, so the two kinds look the same.
2. **What a crossing box takes** (`sketch::input::box_picks`):
   - a curve that has a point in the box or a segment that goes through
     it (`manipulate::segment_touches_box` on the flattened curve in
     screen points, so a turned view is the same). A curve is a line,
     not an area: a box in a closed shape that touches no curve takes
     nothing;
   - a label of a constraint that the box touches;
   - a point that is not on a curve, if it is in the box (as for a
     window box).
3. **Stretch** takes the points in its box in both directions and draws
   its box with the accent color: a point is in the box or not, so the
   direction has no meaning there.

## Consequences

- The selection works in the same way in and out of sketch mode.
- Ctrl and Shift add to the selection with both kinds of box.

## Audit (2026-12-15)

- A box takes the labels of constraints only when they show: with the
  marks hidden (F9), a crossing box took them, and Delete removed
  constraints that the user did not see. Test:
  `a_box_to_the_left_also_selects_the_curves_that_it_touches`.
