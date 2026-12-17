# ADR 0244: Endless pan with a locked pointer

Date: 2026-12-17 · Status: Accepted (the owner's test on Linux,
2026-12-17: "the infinite drag window was not functional"). Adds to the
endless pan of the v0.3 plan (Stage 3).

## Context

The endless pan moves the pointer to the other side of the canvas at an
edge (`ViewportCommand::CursorPosition`). On Wayland a program cannot
move the pointer: the command fails, the pointer stays at the edge and
the pan stops.

## Decision

- On Wayland (`WAYLAND_DISPLAY` is set; `canvas::on_wayland`), and
  after a jump of the pointer that did not come in 10 frames
  (`AppState::pan_no_jump`), the pan does not ask for a jump at the
  edge. It locks the pointer (`ViewportCommand::CursorGrab(Locked)`)
  and follows the raw movement of the mouse (`egui::Event::MouseMoved`)
  until the button comes up (`AppState::pan_raw`); then it unlocks the
  pointer.
- The raw movement is in the units of the window on Wayland (divided by
  the zoom of the program) and in pixels on the other systems (divided
  by the pixels per point).
- While a jump has not come, the pan does not ask for a new jump.

## Consequences

- Where the lock is not possible (X11), the pointer goes on to the edge
  of the screen, and the raw movement still pans.
- The raw movement has no acceleration of the system, so the pan can
  feel slower past the edge.
- No test machine of the project has Wayland: the owner checks it on
  Linux.
