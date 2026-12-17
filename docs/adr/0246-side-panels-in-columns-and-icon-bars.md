# ADR 0246: Side panels in columns and icon bars

Date: 2026-12-17 · Status: Accepted (the owner selected option B of
`docs/design/side-panels-proposal.md` on 2026-12-17). Replaces the two
groups of side panels at the right of 2026-11-26.

## Context

A tester said that the side panels are hard to use. Object Properties and
Sequence each had about half of the height of one column at the right. At
1366 × 768, Object Properties showed about 13 rows, with Position and
size first, and the stitch settings below the visible part. The Sequence
list showed about 3 colors. Each group had four tabs, and the panels that
users open less frequently took the same place as the others.

## Decision

- **Two columns at the full height.** Sequence is a column at the left of
  the canvas, and Object Properties a column at its right
  (`app::default_dock_for`, `CANVAS_PART` 0.73 and `LEFT_CANVAS_PART`
  0.75). The canvas keeps more than half of a screen of 1366 points.
- **Icon bars.** The other side panels are icons on a narrow bar at the
  edge of the window, on the side of their column (`app::SIDE_GROUPS`,
  `side_bars.rs`): Styles, Threads and Stitch List at the right, Design
  Info, Clipart and Exports at the left. A click on an icon opens the
  panel over the dock, next to its bar. A press on the canvas, the ribbon
  or a panel closes it; a press on a window or a menu over it does not.
  The user drags its inner edge to make it wider.
- **Pins.** The pin of an open panel puts it in the dock as a tab of the
  column of its side, and the × of that tab puts it back on its bar
  (`Settings::rail_panels`, `AppState::pin_panel`). View > Panels still
  closes and opens each panel, and Reset the Panels gives this layout
  again.
- **Commands.** A command that shows a panel (the warnings of the status
  bar, Threads, Styles) opens the panel of a bar over the canvas
  (`app::show_tab`).
- **No bars where they do not fit.** A tall narrow screen keeps all the
  side panels in one group under the canvas (ADR 0186), and the button
  that hides the side panels hides the bars too.
- **Object Properties.** The stitch settings come first, then Machine
  Functions, then Position and size. Each part folds
  (`panels::part`); Position and size is folded at the start, because
  the property bar has the same fields. The open parts stay for each kind
  of object, with ids that do not come from the place of the panel.
- **Narrow panels.** Where a row has no room for the word after a slider
  ("normal", "dense"), the tooltip of the slider has it
  (`words::after_slider`).
- **Compact rows.** A button of the Sequence panel shows one line for
  each object, with a small picture (`Settings::sequence_compact`).

## Consequences

- The settings of an object show without a scroll on a small screen, and
  the Sequence list has the full height.
- The panels on the bars need one click more than a tab. A user who wants
  one of them always open pins it.
- The settings file has two new fields. An old settings file gets the
  default bars, so each user sees the new layout once.
- A tutorial step that types the size in Object Properties opens Position
  and size first (`tutorial-customer-file`).
- egui_dock 0.21 gives the fraction of a split to the left or above to
  the new node, not to the old node as its documentation says.
