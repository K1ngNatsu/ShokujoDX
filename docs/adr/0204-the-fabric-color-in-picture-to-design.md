# ADR 0204: The fabric color in Picture to Design

Date: 2026-12-10 · Status: Accepted (the owner's request of 2026-12-10:
the fifth of eight improvements of the picture tools).

## Context

The Finish step of Picture to Design shows the stitches on the fabric
color of the design, and a check names a thread of almost that color
(ADR 0201). With no fabric color, the wizard uses white. Most designs
from a picture are new designs with no fabric color, so a white area of a
logo for a dark shirt got the check "on a white fabric it shows little",
and the picture showed it on white. The wizard had no control to change
the fabric color: the user had to close it, set **Color > Fabric Color**
and open it again.

## Decision

- The Finish step has a **Fabric color** (a color button; it shows white
  when the design has none). A change sets `Work::fabric`. **Not set**
  goes back to no fabric color.
- The fabric color is part of the key of the result picture (all three
  kinds of result) and of the key of the checks: a change paints the
  picture again and makes the checks again. The objects stay.
- Finish gives the fabric color of the wizard to the design
  (`Design::background`), in the same undo step as the objects.

## Consequences

- A white area for a dark shirt: set the fabric color, and the check for
  white goes; a thread of almost the color of the shirt gets the check.
- Test: `wizard::tests::a_thread_of_the_color_of_the_fabric_can_be_left_out`
  (a fabric color alone makes the checks again, and Finish gives it to
  the design).
