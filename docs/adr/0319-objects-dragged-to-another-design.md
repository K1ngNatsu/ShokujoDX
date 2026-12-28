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
- **A drop goes only to what the user sees.** The objects go in after the frame
  of the release is drawn, if the view of that design was drawn at that place in
  this frame, with no window over it. So a view under another tab, or a place
  that a view had before, takes nothing. The line over a view is a part of the
  view.
- **All other places take the move back** when two views show: the line between
  the views, the row of the tabs, the own tab, the line over the own view, a
  panel. Without this rule the objects went as far off in their own design as
  the pointer was away from it. With one view, only the row of the tabs takes
  the move back; a drag over the edge of the canvas moves the objects as
  before, because it is the way to a place that does not show. A message says
  that the objects are where they were.
- The view of the source does not scroll at its edge for a drag that ends in
  another design.
- The buttons of a touch screen are for the design and the place of the drop.
  A zoom does not move that place, and another design in the view ends the
  question.
- The message says how many threads have the same name and color in the target
  but another brand or code. The copy sews with the thread of the target. Paste
  says it too.
- An object that sews inside a selected one comes too. If it is locked, a move
  becomes a copy, and the message says why.
- The design that gets the objects comes to the front, with them selected.

## Consequences

- The record of a monogram or a buttonhole does not come along (as with Copy
  and Paste): the copy is a group. The layers of a blend stay a blend, with a
  new number (ADR 0329).
- The link to a sketch and the original shapes of an appliqué (Back to
  Original) do not come along, as with Copy and Paste and with Duplicate.
- An object that keeps its place (a drop on a tab) is the same to the bit, so
  it sews the same.
- The drop is the only code that changes a design that is not the active one.
