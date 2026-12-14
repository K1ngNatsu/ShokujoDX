# ADR 0216: Lettering from shapes in the engine and for agents

Date: 2026-12-14 · Status: Accepted (the owner's choice of 2026-12-14:
the follow-ups of lettering from shapes). Adds to ADR 0182 (lettering
from shapes), ADR 0215 (Make Letters Again) and ADR 0176 (agents through
MCP).

## Context

The steps of Lettering from Shapes from the objects of a design were in
the app (`shape_lettering.rs`): which selected objects are shapes, the
parts by thread (vectors by color), the satin columns of a thread as one
area and the runs in it (ADR 0195), the lettering objects with the
settings of the fabric, and their place in the sew order. Two helpers
that it used were in the app too: the replacement of an object by
objects in its place (`actions::replace_with`) and the thread of a
vector color (`vectors::nearest_thread`).

`emb-cli mcp` (ADR 0176) gives agents the functions of the program, but
it had no tool for lettering from shapes: an agent that imported a logo
could not make its text into lettering. The P23 plan listed such a tool
as later work.

## Decision

- The steps are in the engine module `emb_letter::shape_objects`:
  `parts` (the shapes of the selected objects in parts by thread, with
  the runs that go with the columns), `make` (the letters, with the
  counts and the stop flag of a job), `lettering` (the lettering objects
  with a fabric change), `same` (the objects did not change while the
  letters were made) and `place` (one edit). Make Letters Again has
  `kept_shapes`, `found_again`, `again` (the letters that change) and
  `set_again`.
- The two helpers are methods of the design: `Design::replace_with` and
  `Design::nearest_thread` (ΔE 12 or less, else a thread of the color).
  The app functions call them.
- The app keeps its background job, its window and its messages; it calls
  the engine for each step. Nothing changes for the user.
- `emb-cli mcp` has two new tools (28 in all):
  - `lettering_from_shapes` (`ids`): the given shapes become lettering
    objects, as the command of the app does, in one undo step. The
    other given objects stay. It is marked as destructive: the shapes go
    (Undo gives them back).
  - `make_letters_again` (`ids`, only lettering from shapes): the
    letters made again with the engine of this version; it gives the
    number of letters that changed, and makes no undo step if none
    changed.
  The tools run in the call (no stop flag): the letters of a logo take
  some seconds at most.

## Consequences

- An agent can make the text of an imported logo into lettering, and
  make the letters of an older design again.
- A change of the steps of Lettering from Shapes is made one time, in
  the engine, for the app and the agents.
- A new tool that replaces objects in their place uses
  `Design::replace_with`.
