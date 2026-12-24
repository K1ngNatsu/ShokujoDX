# ADR 0254: One look for all windows

Date: 2026-12-23 · Status: Accepted (the owner). Changes ADR 0057.

## Context

Some windows had a triangle that folds them, some had no title. All
buttons looked the same, and the last button had many names (OK, Apply,
Accept, Add). A choice of two was drawn in four ways.

## Decision

- Each window is a `kit::Window`: the title at the left, the × at the
  right, a line under them, no triangle. A window that waits for an answer
  is an `egui::Modal` with `kit::modal_title`.
- A window has one main button (`kit::main_button`): blue, first, and its
  name says the action (Add Border, Use This Fabric), not OK or Apply. A
  window that ends with the action has Cancel beside it; a window that
  stays open has Close or only the ×.
- Two to four options are joined buttons (`kit::choice`). More options are
  a list. Long texts and options with fields stay round buttons.

- A question that waits for an answer is modal, also when the program asks it
  by itself: File Changed, Recover Designs and New Versions (audit of
  2026-12-23). × or Esc is "later": it never throws work away.
- A window that changes the design while it is open has Cancel, and Cancel
  takes back what it shows.
- On a screen that is too narrow for joined buttons, `kit::choice` is a list.

## Consequences

- The buttons have new names in the four languages, and the tutorials use
  them.
- The program does not use `egui::Window` directly.
