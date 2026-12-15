# ADR 0234: Links that read other links, and follow each edit

Date: 2026-12-15 · Status: Accepted (the owner's request of 2026-12-15).
Changes ADR 0025, 0026 and 0076.

## Context

The owner reported (2026-12-15) that a border trace round an object made
from a sketch needs Unlink first, and that after Unlink a change of the
shape of the object needs a new trace. Two rules made this:

- **One record for each object** (ADR 0026, taken by ADR 0076). A border
  trace refused all linked objects, also objects made from a sketch.
- **Records followed moves only** (ADR 0026). A node edit of a traced
  object, or of an object that cuts in a linked shape, did not make the
  cut again until the next move. After Unlink, a change of the sketch
  did not get to the object, so the border stayed at the old shape.

A record either writes objects or reads them. A sketch link writes its
made objects. A border trace reads its traced objects, and writes its
border and the pieces of the objects under them. A linked shape reads
the objects that cut (Remove Overlaps, the lettering of Flatten), and
writes its pieces. Two writers of one object conflict. A writer and a
reader do not: the reader must be made again after the writer.

## Decision

1. **A border trace takes linked objects.** The traced objects can be
   made from a sketch or be in a linked shape; they keep these links
   (`Design::add_border_trace`). An object is still in one border trace
   at most (traced, its border or a cut piece), so the Border Trace
   window shows the trace of a selected object.
2. **The records follow each edit.** `Design::settle_links` runs after
   each edit (`Document` calls it before `settle_knockouts`, with the
   design of before). A record whose read objects have new revisions
   compares a key of their area (`link::area_key`: the bits of the points
   of the area) with the key from when it was made last
   (`Design::links_seen`, not saved). If the area changed, the record is
   made again: the trace with `update_border_trace`, the linked shape
   with `refresh_link`. The new cut is part of the same undo step.
   - A change that does not change the area (a stitch setting, a thread)
     makes nothing again.
   - A move made the record again already, so the key is the same, and
     nothing more is done.
   - A record made again can change the objects that another record
     reads (a trace of a piece of a linked shape). The settle goes
     through the records again, at most `SETTLE_PASSES` times, and makes
     each record at most one time.
   - A design from a file has no keys. The key of the design of before
     is the key then.
3. **A delete.** A trace whose traced objects are all deleted ends: the
   border goes and the cut objects come back. A deleted object that cuts
   no longer cuts.
4. **A sketch that makes another number of objects** gives its new
   objects to the traces of the old ones
   (`Design::traced_objects_replaced`).
5. **The border keeps its settings.** When a trace is made again, the
   border keeps its stitch settings (except the column type and the width
   of the trace settings), its name and its functions. Before, it took
   the current settings each time.
6. **Other commands do not change.** Shaping, Join, the knife and the
   other commands that replace objects still refuse linked objects.
   Break Apart frees an object made from a sketch, but refuses it if it
   is also in a border trace or a linked shape.

## Consequences

- A border trace round a sketch fill follows the dimensions of the
  sketch. A node edit of a traced object moves its border at once.
- An edit of a design with records compares the revisions of the read
  objects (fast). It computes an area only for a record whose read
  objects changed.
- Objects made from a sketch under a traced object are still not cut by
  the trace (they are linked, so the trace skips them). The outlines of
  Offsets are still plain objects that do not follow.
- A change of the shape of a piece by hand still does not stay (ADR
  0026).
