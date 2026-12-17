# ADR 0241: The mouse wheel on number fields

Date: 2026-12-17 · Status: Accepted (the owner, 2026-12-17: "When
hovering over a value box the ability to scroll the mouse wheel to move
the number up and down like you can with click and drag").

## Context

A number field (an egui drag value) changes with a drag or with typed
text. A slider changes with a drag of its handle. The owner asked that
the mouse wheel on a field changes its value too. A field is often in a
panel that scrolls (Object Properties), so the wheel must not stop a
scroll of the panel when a field comes under the pointer.

## Decision

- All number fields and sliders of the program come from
  `workspace::drag` and `workspace::slider` (a test checks it). These
  give a `number_field::DragField` and a `number_field::SliderField`:
  the egui widget and the wheel. The wheel changes the value after the
  widget, through a second get-and-set function of the same value.
- One notch is one step: the drag speed of a number field (also the
  step of its arrow keys), the step of a slider, or a round step (1, 2
  or 5 times a power of ten) near 1/100 of the range of a slider. A
  whole number changes by 1 or more. Shift gives steps ten times
  smaller. The range of the field holds.
- A touchpad (and a browser) gives the wheel in points: 50 points
  (100 in a browser) are one step. Ctrl and Command with the wheel are
  for the zoom, not for the fields. A field that the user types in does
  not take the wheel.
- **A scroll of a panel goes on.** A field takes the wheel only when no
  wheel turn scrolled a panel in the last 0.5 s. When a field takes the
  wheel, it clears the smooth scroll of egui, so the panel does not move.
- **One burst is one undo step.** `number_field::dragging` is true for a
  change of the wheel, so the fields that end the merge of their undo
  step after a change that is not a drag keep it open. At the start of a
  frame, 0.6 s after the last turn and with no button down, the app ends
  the merge (`number_field::burst_over`).
- Options > Number fields > **Mouse wheel changes the value** turns it
  off (`Settings::wheel_fields`, on by default).

## Consequences

- No call site changed but the 13 that ended the merge with
  `!resp.dragged()`; they use `number_field::dragging`.
- A field that is under the pointer when a scroll of the panel starts
  changes. The 0.5 s rule only stops the change when a scroll that is
  already in progress comes to a field.
