# ADR 0285: Branched objects of lines, columns and fills

Date: 2026-12-27 · Status: Accepted (P26 Milestone 5).

## Context

Branching joined lines to one network that sews with no trim (ADR 0213). A
design of satin columns and fills of one color still had a trim at each place
where the end of one object was far from the start of the next one.

## Decision

1. **The objects stay objects.** `Design::branch_objects`
   (`emb_model::branch`) makes a tree of the selected lines, columns and fills
   of one thread: each one but the first sews inside the object that it joins
   (ADR 0284), and starts and ends at the place where the two are nearest.
   They become a group. So each one keeps its settings, Reshape works, and
   there is no new kind of object in the file.
2. **Lines** with the same settings that touch become one line first. A line
   inside another object goes out and comes back (redwork, or backtrack for
   the kinds of line that have no network); the network can start in the
   middle of a line, as the line is cut there.
3. **A column that joins with its middle** becomes two columns that meet at
   that place, as a column can only end at an end. The tree has its first
   object where the fewest columns are cut.
4. **The walk.** An object that ends where it started must first go away from
   there. The plan puts a walk to the first stitch in front of a column (along
   its middle) or of a fill (in its area), under its stitches
   (`plan::add_walk`, kept in `StitchCache::walk`). It is only for an object
   inside another one, with the same thread and the trim mode Auto: no older
   design has it.
5. **The order.** An object that lies under another one (30 % of it) sews
   inside it, so it stays under it. In the list of the
   objects each one comes right before the one that it sews in, so the
   commands that go by the list, and an older program, keep what lies on top.
   Where this is not possible, the program
   says so.
   **Objects that are not selected** stay over and under the same objects
   (`Design::together`): a selected object that would go under or over one of
   them does not join, and the message gives the number. When fewer than two
   are left, nothing changes and the program says why. Lines alone (item 9)
   and Redwork have the same rule.
6. **The overlap** (0 to 5 mm, 1 mm at first,
   `EditSettings::branch_overlap_mm`): the end of the column goes that far
   into the object that it joins, and a gap of up to 2 mm closes. With no
   column end there, a fill gets a strip under the other object. What overlaps
   enough does not change, so the command can run again.
7. **Objects more than 8 mm apart** do not join: they sew one after the other
   with a trim. The message gives the number of trims that stay, from the
   real plan.
8. An object that is linked to a shape (a border trace, a linked fill)
   joins, but its shape does not change: no overlap and no cut.
9. Lines alone become one network at once, as before. With a column or a fill
   the command opens a window for the overlap.

## Checks

The corpus design `branched-objects` (13 objects) has no trim inside it. In
2000 random trees of 2 to 11 objects that touch, 98.8 % have only the trims
that the distances need; the others have one or two more, where an object
ends more than 12 mm from the place that it joins (a wide column, or a fill
that lies in the middle of another one).

Speed (release): 50 fills with outlines of 400 points that touch take 0.2 s;
150 fills with 1500 points each take 8 s, and their stitches 11 s.

## Consequences

- Fills whose rows are curves (contour, circular and others) do not end at a
  given place, so a trim can stay after them.
- A later change of a shape does not move the places where the objects join.
  Branching again puts them right.
