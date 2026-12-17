# ADR 0248: A double-click on the wheel shows the design

Date: 2026-12-17 · Status: Accepted (the owner's request of 2026-12-17).
Changes spec UX rule 8 (CAD navigation).

## Context

A double-click on the middle mouse button (the wheel) did the same as
**Home** and **View > Zoom Extents**: it showed the hoop field and all of
the design. A small design in a large hoop was small on the screen. The
owner asked that the double-click fill the view with the design that
they work on, not with the hoop.

## Decision

- A double-click on the wheel shows all of the design, as large as it
  fits (the box of the objects with the design rotation, and the margin
  of `View::fit`). With no objects, it shows the hoop, as before.
- **Home** and **View > Zoom Extents** do not change: they show the hoop
  and all of the design. Thus the user has one quick way to each view.
- A new command **View > Zoom to Design** (`Cmd::ZoomDesign`) does the
  same as the double-click. It is on the Zoom panel of the View tab and
  of the simple View tab. Its tooltip and the right-click menus of the
  canvas give the double-click.
- The **Zoom to design** button of a split view and of a new view now
  shows the design only, as its name says. It showed the hoop too.

## Consequences

- `AppState::design_box` is the box of the design; `fit_box` is the
  union of the hoop, `design_box` and the product.
- Spec UX rule 8, `docs/design/toolsets.md` and the help topic of the
  canvas give the new behavior.
