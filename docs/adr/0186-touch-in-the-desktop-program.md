# ADR 0186: Touch in the desktop program

Date: 2026-12-07 · Status: Accepted (the owner, 2026-12-07: "Start
touch"; the plan is `docs/design/touch-plan.md`).

## Context

The browser trial (P15, `trial/browser`) works with fingers on a phone
and a tablet. The owner asked for the same touch support in the desktop
program for Windows touch screens (2026-11-22), before the release
v0.7.0. The trial code reads touches from egui, and eframe on the
desktop gives egui the same touch events as in the browser: `winit`
reads the pointer messages of Windows (fingers and pens) as touches and
does not pass the mouse messages that Windows makes from them.

## Decision

1. **The rules of the trial, one code.** The touch code of the trial
   that is not about the page comes to `main`, with its tests. The
   browser trial gets the same code back with the next merge of `main`.
2. **One touch signal.** `AppState::touch_seen` is true after egui saw a
   touch (`InputState::has_touch_screen`). Larger targets, the touch
   bars, the wider line between panels and the tools that go back to
   Select depend on it. A computer that never gets a touch does not
   change. (Corrected 2026-12-21: the program notes the touch itself,
   `canvas::Touches::note`, and a pen does not count.)
3. **Two fingers are the view.** Two fingers on the canvas pan and zoom
   about their middle; while they are down, no tool gets input.
4. **The nearest target in reach.** On a touch screen a point or a line
   takes a touch from 20 points at least (`AppState::reach`), and of the
   targets in reach the nearest wins (`canvas::nearest`).
5. **Not ported:** the parts for the page only (the touch hint, the pen
   filter, the text field of the page, the first visit of a phone, the
   ribbon of a short screen). On Windows a pen is a touch, so a long
   press of the pen opens the menu through egui.

## Consequences

- The tests send touch events to the program (`Harness::pinch`, taps),
  so touch behavior has tests on each computer of CI.
- A computer with a touch screen and a mouse gets the touch behavior
  after the first touch of a finger (larger handles, the touch bar) for
  the rest of the session. A pen does not: it moves over the screen
  before it touches it, and a finger does not (`canvas::Touches`; the
  audit of 2026-12-08).
- The tools take no input in the frame where the last finger goes up
  (its release is not a click). When the window loses the focus, the
  touches end (`EmbApp::raw_input_hook`), and a gesture ends after 2 s
  with no touch event, so a lost end of a touch does not stop the tools.
- Each orientation of the screen keeps its layout of the dock: a window
  that becomes narrow and then wide again gets the layout of the user
  back.
- The owner checks the program on a Windows touch screen (the exit of
  the plan); the computer of the development has no touch screen.

## Amendment of 2026-12-11: a second finger takes back the drag

A pinch often starts with one finger that moves a little before the
second finger touches. The drag of that first finger moved the object,
and the move stayed (the audit of 2026-12-08). When the second finger
comes, the drag is taken back now (`manipulate::cancel_drag`): the design
is as before it, and it leaves no undo or redo step
(`Document::cancel_merge`, which takes back a merged edit while it
merges).
