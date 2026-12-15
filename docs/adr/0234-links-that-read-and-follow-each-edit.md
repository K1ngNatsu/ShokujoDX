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
   compares a key of their areas (`Design::sources_key`: the bits of the
   points of the area of each object, with no union) with the key from
   when it was made last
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

## Audit (2026-12-15)

The audit and a probe of random edits (`zz_links_probe`, not in the
repository: each record, made again, must give the same objects) found
these faults. Most were older than this ADR; it made them come more
often.

- A cut whose object was all under the cut (no piece) came back at the
  end of the sew order, on top. It goes back before the object that
  sews after it, else before the first traced object or the first
  object that cuts (`restore_cuts` with an anchor, `first_of`).
- A piece that the user deleted came back when its record was made
  again. A cut whose pieces were all deleted stays deleted.
- A new object could take the id of a piece, a border, a traced object
  or an object that cuts in a record (`kept_ids` had only the originals),
  and the next make of the record removed it.
- The pieces lost their group, name and lock when their record was
  made again.
- A border that the user deleted came back. Now the trace keeps its gap
  with no border, or ends if it has no gap.
- The linked shapes are made before the traces: a trace of an object
  that cuts and of its piece was made from the piece of before.
- A sketch that makes other objects in the place of traced objects
  gives them to the first trace only, and a trace with no object left
  ends (two borders were on top of each other).
- A border made again keeps the thread and the lock that the user gave
  it; a new stitch of the trace takes away a motif, a ripple or a cut
  line of the border, which sewed in place of the new stitch.
- A linked shape whose objects that cut cover all its objects keeps its
  originals; they come back when the objects that cut get smaller
  (before, the link ended and the objects were lost).
- The key of a record hashes the area of each read object, with no
  union of the areas (a union of many objects in each frame of a
  slider).
- Tests: `a_piece_keeps_its_group_name_and_lock`,
  `a_new_object_does_not_take_the_id_of_a_deleted_piece`,
  `an_object_all_under_the_cut_stays_under`, `a_deleted_piece_stays_deleted`,
  `a_deleted_border_leaves_the_gap_or_ends_the_trace`,
  `a_link_that_cuts_all_stays_and_gives_the_objects_back`,
  `a_trace_of_a_linked_shape_follows_its_new_piece`,
  `new_objects_of_a_sketch_go_to_one_trace`, and more checks in
  `the_border_keeps_its_settings_when_it_is_made_again`.
- Still so: objects that come under a trace after it is made (a move,
  a change of shape or of the sew order, or freed by another record)
  are not cut until the trace is made again; a column border that
  became a run and then a column again takes the column settings of the
  program; a failed make (a traced object with no area) leaves the trace
  with no border until the area comes back.

