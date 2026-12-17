# ADR 0243: The design turns with the hoop

Date: 2026-12-17 · Status: Accepted (the owner, 2026-12-17: "when you
rotate the hoop the design should rotate with it"). Changes ADR 0032
(the hoop angle turns the hoop, not the objects) for Turn Hoop.

## Context

Turn Hoop Left and Right and the hoop angle of Hoop Options turned the
hoop only (ADR 0032): the design stayed on the canvas and the machine
file turned the stitches back, to sew a design on a slant. The owner
expected the design to turn with the hoop, as a hooped fabric turns
with its hoop.

## Decision

- `Design::turn_hoop(angle, with_design)` sets the hoop angle. With
  `with_design`, the objects (with their stitch angles) and the start
  and end points in design coordinates turn about the hoop center by
  the change of the angle, in the same edit. The design keeps its place
  in the hoop, so the machine file does not change (only where the
  fill rows start can move).
- **On by default.** Hoop Options > Hoop angle > **Turn the design with
  the hoop** (`Settings::hoop_turns_design`) sets it for Turn Hoop Left
  and Right, the angle field and Straight. Off gives the behavior of
  ADR 0032: the hoop turns alone, to fit a design on a slant.
- Auto hoop, the turned hoopings (ADR 0034) and the hoop positions set
  the hoop angle directly: they turn the hoop alone, as before, to fit a
  design across the hoop.

## Consequences

- The picture behind the design (the backdrop) and the guides do not
  turn; Hoop Options says so. The construction lines and the product
  view do not turn either (the audit of 2026-12-17).
- With auto centering (`HoopPlacement::auto_center`), the hoop goes to the
  middle of the box of the turned design after the turn. The box of a
  design that is not symmetric turns into a box with another middle, so
  the stitches of the machine file can move a little: the design stays in
  the middle of the hoop.
- A turn of a large design makes all of its stitches again.
- To fit a design on a slant, the user turns the design (Rotate) or
  sets the option off.
