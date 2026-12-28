# ADR 0319: Objects dragged to another design

Status: accepted (P30 Milestone 6)

## Context

Objects went from one design to another with Copy, a change of the tab and
Paste. With two designs side by side (ADR 0318), a drag from one to the other
is the direct way. The numbers of the objects, the threads and the pictures
of fabrics are other ones in each design.

## Decision

- A drag of the Select tool that leaves its canvas for the other view, or for
  the tab of a design, takes its move back. Its design is as before the drag,
  with no undo step, and the outlines of the objects hang on the pointer over
  the other view. The way back to its own canvas is a normal move again. Esc
  ends the drag.
- The drop **copies**; with Shift it **moves**. A mark at the pointer says
  which, with the name of the target. A copy is the standard, because it
  cannot take something out of a design that the user does not look at. A
  finger has no Shift, so after a drop on a touch screen three buttons ask:
  Copy Here, Move Here, Cancel.
- `Design::copies_from` makes the copies. It uses the paste for the threads
  (by name and color, not by number) and the pictures of fabrics, `push_copies`
  for the functions and the objects inside, and `copy_links` (the function of
  the copies in one design) for border traces and linked shapes, with the
  threads of the objects of before their cuts.
- The objects keep their size in mm and their direction on the screen, also
  when the two designs have other rotations. In a view they go to the pointer,
  on a tab they keep their place. The message says so when they are out of the
  hoop of the target, and how many thread colors are new there.
- It is one undo step in each design that changes. The two histories stay
  apart: a step that changes two designs would make an undo in one design
  change the other one, which ADR 0318 excludes. When a move is undone in the
  target only (or done again in the source only), the objects are in none of
  the two: the message says so, and names the design where one more Undo or
  Redo brings them back.
- An object that sews inside a selected one comes too. If it is locked, a move
  becomes a copy, and the message says why.
- The design that gets the objects comes to the front, with them selected.

## Consequences

- The record of a monogram, a blend or a buttonhole does not come along (as
  with Copy and Paste): the copy is a group.
- The drop is the only code that changes a design that is not the active one.
