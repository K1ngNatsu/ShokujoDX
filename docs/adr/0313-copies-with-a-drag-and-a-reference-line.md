# ADR 0313: Copies with a drag, the last copy again, and a reference line

Status: accepted (P30 Milestone 3)

## Context

A copy of an object took Duplicate and then a drag. A row of copies took many
steps, and an exact turn by a line on the artwork was not possible with
numbers.

## Decision

- `Design::copies_of` (`emb_model::copies`) makes all copies of the program:
  Duplicate, the mirror copies, the drag, Copy Again and the arrangements. It
  takes a list of transforms. Each set of copies gets new ids, and one map of
  the ids changes the functions at a stitch, the objects that sew inside
  others, the groups, and the links (border traces and linked shapes, when
  all their objects are in the copy).
- `Design::with_inserted` adds the objects that sew inside the selected
  ones, so no copy has a stop with nothing in it.
- A drag with Ctrl or Alt that moves or turns copies. The key counts in each
  frame, so the user can push or release it during the drag. The drag is one
  undo step, and a copy that comes back to its place is no step. On a touch
  screen, **Copy with Drag** is a switch.
- Copy Again (Ctrl+Shift+D) uses the way from the copied object to the last
  copy as it is in the design now: after a Duplicate and a move, the way is
  that move. The new copy is selected, so the key can repeat.
- The Reference Line tool takes two clicks, and a window takes the length and
  the angle. The angle counts as the user sees it, counterclockwise from the
  right. The first point stays.

## Consequences

Ctrl+Shift+D ran Duplicate before, because extra modifiers were ignored. It is
now Copy Again. A copy does not get the record of "Back to Objects" of an
appliqué, as before.
