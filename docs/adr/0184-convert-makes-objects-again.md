# ADR 0184: Convert makes embroidery objects again from their shapes

Date: 2026-12-07 · Status: Accepted (the owner's request of 2026-12-07: a
tatami fill that is changed to satin should be "rebuildable from scratch
as a satin stitch"; the stitches of a ring changed from tatami to satin
"run parallel to each-other instead of perpendicular to the rails").

## Context

Convert (ADR 0024, 0041) made embroidery objects of vectors only. To
Satin makes a turning column of a closed shape with no hole, and a ring
column of a shape with one hole (ADR 0041). A fill whose stitch type is
changed to satin (Object Properties or Edit > Fill Type) keeps its shape
and sews satin stitches at one angle (ADR 0022: the stitch type is a
setting of the kind), so the stitches of a ring are parallel and do not
go across the ring.

## Decision

1. **Convert works on embroidery objects too**
   (`emb_model::vector::rebuild`): the area of a fill or a satin column,
   or the path of a line, converts as the path of a vector does, with the
   current properties of the new kind. The new objects take the thread
   and the place in the sew order of the old object; a linked object
   changes in place and keeps its link (one object for one).
   - To Satin: fills (a ring becomes a ring column, a long shape a
     turning column). A fill that no column sews well (`sews_well`)
     stays as it is, and a message tells about the satin stitch type: a
     vector of that shape gets a fill with the satin stitch type, but
     for a fill that is only a change of its stitch type, not a column
     (the audit of 2026-12-07).
   - To Fill: satin columns and lines.
   - To Outline: fills and satin columns.
   - A line does not convert to a satin: its outline type sews it as a
     column (ADR 0022). An object of the kind already does not change.
   - The made objects of a sketch (ADR 0076) and a selected sketch do
     not convert: Convert of a sketch makes objects from its curves, and
     a made object keeps its link to the sketch.
2. **The stitch type stays a setting.** The Satin fill type still sews a
   fill at one angle (a stripe, a band). When the user picks it (the
   ribbon) the message tells about Artwork > Convert > To Satin, and
   Object Properties shows a button "To Satin: a column that turns with
   the shape" for a fill with that type.
3. Lettering from Shapes (ADR 0182) is also in Artwork > Convert.

## Consequences

- The command is the same for vectors and embroidery: no new command,
  and the right-click Convert menu uses the names and the checks of the
  ribbon commands.
- The settings of the old object (for example its fill angle) do not go
  to the new kind; the new object has the current settings, as after a
  conversion of a vector.
- A fill whose hole crosses its outer ring (a crescent drawn as a circle
  with a hole that goes out of it) or is out of it: see the amendment.

## Amendment of 2026-12-11: a hole that goes out of its ring

The audit of 2026-12-07 found that such a fill became two satins that
overlap, as a vector of that shape did: `region::nest` makes each ring
that is not inside another ring an outer shape. A fill sews by the
even-odd rule, so it sews the parts that only one of the two rings
covers. Convert to Satin now takes these areas
(`region::even_odd_crossings`: `None` if no ring crosses another, so the
other shapes keep their points; `vector::areas_of` and the fill regions
of `satin_columns::convert`). Each area becomes a column, the columns of
its strokes or a satin fill, as other shapes do, and the areas do not
overlap.
