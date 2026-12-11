# ADR 0201: A check for thread of the fabric color

Date: 2026-12-10 · Status: Accepted (the owner's request of 2026-12-10:
the fourth of five fixes of the picture tools).

## Context

A tester picture (a figure with headphones) has a white face. Picture to
Design sews it with white thread. On a white shirt that thread shows
little: the stitches only add thread and time, and a digitizer leaves
such an area out so the fabric shows there. The wizard said nothing
about it, and the picture of the result was on white for each design, so
a white area did not show in it either.

The design keeps its fabric color in `Design::background` (**Color >
Fabric Color**); most designs have none.

## Decision

- The wizard keeps the fabric color of the design when it opens
  (`Work::fabric`).
- A Finish check names each kept thread nearer than `NEAR_DE` (ΔE 8, the
  limit of two colors that are almost the same) to the fabric color, or
  to white if the design has no fabric color (`WHITE`: most garments,
  and the picture of the result). Its text says which of the two it is,
  and its button (`Fix::LeaveOut`, **Leave it out**) leaves the color
  out. A design of one color gets no such check.
- The picture of the result is on the fabric color (white with none).

## Consequences

- In the eleven tester pictures, the check speaks on four: the white
  face (ΔE 2.1 from white) and the white plates of three icons. Each has
  a real near-white area. The others have no color near white.
- A white area of a design for dark fabric gets the check when the
  design has no fabric color; its text says "on a white fabric", and the
  user can set the fabric color.
- No snapshot changes.
- Test: `wizard::tests::a_thread_of_the_color_of_the_fabric_can_be_left_out`
  (no fabric color: the white thread; the fix leaves it out; on a navy
  fabric: the navy thread, not the white).
