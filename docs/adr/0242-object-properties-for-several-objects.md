# ADR 0242: Object Properties for several objects

Date: 2026-12-17 · Status: Accepted (the owner, 2026-12-17: "Object
properties - multi select ... change stitch type and settings etc.").

## Context

With two or more objects selected, Object Properties showed the thread,
the size and place, the machine functions and the text "Select one
object to edit its stitch settings". The panel of one object has many
sections (outline types, column settings, fill patterns, underlay,
effects). A second copy of these sections for several objects would be
much code that can go out of step with the first.

## Decision

- With several objects selected, Object Properties has a **Stitch
  settings** part. It shows the sections of the first object of a kind
  in sew order: runs, satin columns, fills or appliqués. With objects of
  more kinds, **Settings of** selects the kind. A line says which object
  shows its values and how many objects a change goes to.
- The sections are the sections of one object
  (`panels::stitch_settings`). After them, if the design changed, the
  part gives the change to the other objects of the kind
  (`multi_props::copy_changes`) with `Document::amend`, so it is a part
  of the same undo step (also during a drag of a slider).
- **Only the changed settings go.** The stitch settings of the first
  object before and after the change, as JSON (serde), give the changed
  keys at the deepest level that both have. Each other object gets these
  keys and keeps its other values. A key under a part that an object
  does not have (the width of a border on a plain run, a setting of
  another fill pattern) does not change that object.
- **Places stay.** Keys that are places in the design (`center`,
  `target`, `guide`, `guides`, `points`, `stamps`, `direction`,
  `rungs`) are not changes, and a part that goes to another object (a
  new fill pattern) goes with no places: the default (the middle of the
  shape) applies.
- A **Stitch type** row (also for one object) runs the Convert commands
  (To Fill, To Satin, To Outline) on the selection.
- Lettering, stitches from machine files, artwork, cross stitch,
  rhinestones and sketches are not edited together; the panel says so.

## Consequences

- A change that a section makes later (a background job, a window that
  the section opens) is not given to the other objects.
- The values of the other objects do not show. A field shows the value
  of the first object only.
