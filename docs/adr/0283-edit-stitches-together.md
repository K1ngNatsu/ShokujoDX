# ADR 0283: Edit stitches together

Date: 2026-12-27 · Status: Accepted (P26 Milestone 3).

## Context

Reshape moved and deleted one needle point of a machine file at a time, and
the Stitch List only showed the stitches. A file with too many or too few
stitches could change only through Recognize Objects.

## Decision

1. **Reshape selects many nodes.** A box from a free place, or Shift or Ctrl
   and a click. A drag of one, the arrow keys and Delete work on all of them,
   each as one undo step. It is for all objects with nodes, not only for
   stitch objects: a needle point is a node.
2. `emb_model::stitch_points::delete_points` removes needle points of a stitch
   object. A part with no needle point goes, and its trim is then before the
   next part. The last needle point does not go in Reshape. In the Stitch List
   an object with no needle point left goes.
3. **The Stitch List edits the stitches of stitch objects only**
   (`stitch_edit::places`: the needle point of each record of the plan). The
   other objects make their stitches again after each change, so a change of
   one of their stitches would not stay.
4. The list has a filter by length, a selection over all stitch objects, and
   the place and the length of one stitch. A change by another command ends
   the selection, as the numbers of the needle points change.
5. **Stitch Count** (`emb_art::stitch_count`) keeps the stitches and changes
   the distance of the rows of fills and of the stitches across columns. It
   does not make objects: what the program does not know stays to the bit.
   Runs, underlay, lock stitches and open stitches (more than 1.2 mm apart)
   stay. The rows of a tatami fill stay on their grid, with the offsets of the
   rows in their order. The density goes from 40 % to 250 %, and rows do not
   get nearer than 0.15 mm.

6. **The numbers of the nodes are for one state of the object.** Reverse,
   Undo, Stitch Count or another command that changes the object ends the
   selection of nodes, so Delete does not remove other nodes. The nudges of
   the same nodes are one undo step; those of other nodes are another one.

## Numbers

A stitch object of 20,000 stitches, release build (`probe_edit_speed`):

| Work | Time |
| --- | --- |
| A frame with the Reshape tool | 3.3 ms |
| A frame with 10,000 needle points selected | 4.4 ms |
| Move 10,000 needle points and a frame | 7.8 ms |
| Delete 10,000 needle points and a frame | 4.0 ms |
| A frame of the Stitch List | 1.2 ms |
| Find the parts for Stitch Count | 33 ms (once for each state) |
| A new target | 11 ms |

The stitch plan is made in a thread, as before. More than 1500 nodes in the
view show as small squares in one mesh.

## Consequences

- A target is met to a few stitches, not always to the stitch: a block of rows
  changes by two rows at a time, so that its end stays.
- A fill whose rows have no common stitch length copies the needle points of
  the old row nearest to each new row.
