# ADR 0329: The layers of a blend know their blend

Date: 2026-12-27 · Status: Accepted (review of P31).

## Context

A blend was a group with two or more objects that have a share of the rows.
The program took each object of the group as a layer. So a plain fill in a
group with a blend was a layer too: another blend deleted it, and **Make
100 %** made it thin. Two blends in one group were one blend.

Also, the density of a blend or of a profile did not go with the shape in all
cases: a mirror or a turn put it on the wrong side of a guided or Florentine
fill, a fill of columns started again in each of its sections, and a curved
fill started again in each hooping.

## Decision

**The identity.** Each layer has the number of its blend
(`DesignObject::blend`). The layers of a blend are the objects with the same
number, and nothing else says it.

- A group, an ungroup, a nested or a merged group does not change the number.
- A copy, a pasted object and a design that is added get new numbers, as
  groups do. The layers that come together stay one blend.
- When an object is cut, the number of each piece comes from the old number
  and from the shape of the piece. The layers have one shape, so where one
  cut divides all of them, the pieces of each side are a blend. A layer that
  is cut alone is in no blend.
- **Knife** and **Split at Needle** cut all layers, also when one is
  selected (a locked layer: no cut, and a message). Each piece gets its own
  group, if the group had only the layers.
- A new blend for a shape stays in the group of the shape. The layers that
  are there stay, with their functions at stitches and with the objects that
  sew in them. The layers that are too many go into the last one. A color
  change at a stitch cannot go along, and the message says so.
- **Designs of before**: when a file opens, a group with a blend record gets
  the numbers. The layers are the objects of the group with a density
  profile and with the shape of the first one, or the two objects that are
  alone in the group. `BlendRecord` stays in the file for the older programs.
- The number alone does not change the version of the file: a new blend has
  shares, which are version 2 (ADR 0281).

**A type that cannot share rows.** A blend sews the thread of one object at
all times. There is one rule for all ways to a new type (the type lists, the
Convert commands, scripts and agents):

- The new type can share rows: the layers keep their rows (also the columns of
  Convert to Satin, and the fill that a cut makes of a column).
- It cannot, for all layers: the blend becomes one object, the first layer
  with all rows, in the same undo step, and a message says so
  (`Design::join_blends`, `settle_blend_types` after each change).
- A new type for **one** layer is for the whole blend, with the same two rules.
  The other layers take the type and its settings. Each layer keeps its
  shape, its rows, its stamps and its underlay. Before, this layer sewed all
  rows on top of the others with no message. A layer that is alone with its
  type has no good result: the rows of the others stay open under it.
- If a layer that must change or go is locked, the program does not make the
  change and says why. An agent gets the reason as an error.
- A layer that the user moved to another place is a shape of its own: it does
  not change with the others.
- Each object with the number of a blend is a layer of it, also in a file with
  a layer of another type: a new blend, a cut, a lock and **Remove** take all of
  them. Such a file opens as it is. The next change of the stitches of a layer
  gives all layers one type.
- Weld, Flatten, Divide and the other shape commands cut objects with each
  other. The layers of a blend have one shape, so the blend is one object
  first. A layer never cuts its other layers in Remove Overlaps.
- Join of two layers of one color gives one layer with the rows of both.

**The places in the settings.** Stamps, the center of a pattern, a direction
line, the target of a ripple and the rows of a blend belong to the object.
Copy Properties and styles do not copy them (`for_another`). What the user
sets on a piece of a linked cut goes back to the original, so it stays when
the object that cuts it moves (`link::keep_places`).
A column that is cut becomes fills, and each fill keeps its own settings by
its place.

**The place of the density.**

- Rows that follow a guide line turn with it. So only a mirror turns their
  density round. A density along a direction line never turns round.
- A share that is turned round (`RowShare::from_the_end`, now also in the
  file) has the same rows as before, counted from the other end. A density
  profile takes the rows in the middles of equal parts of its sum, so it has
  the same rows from both ends.
- In a fill of columns (also a flexi split), a blend and a new profile go one
  time over the whole shape. Each section has its part. A profile of before
  starts again in each section, as it did: `curve_profile` says which.
- A part of a curved fill (for a hooping, or cut with the knife) sews the
  rows of the whole fill that are in it (`FillParams::whole`, in the file for
  a piece of the knife). A part that goes out of the whole, after a reshape,
  sews rows of its own. A new blend for a piece goes over the piece.
- A part of a fill of rows and of a column has its part of the densities
  (`blend::share_of_part`).
- `curve_profile` is set only for the types that need it. So a tatami fill
  with a profile stays version 1.

**Fill Between Lines.** Each place has the rows of one area only: between
the lines, between the straight ways on past their ends, or outside. In a
ring that is nearly closed, the ways on went across the ring again (three
layers). Lines that cross give two areas that meet in a point. The order of
the rows is the one with the least travel of several orders, and a step of a
few rows along the edge is a stitch: the way round the sewn rows could go
across the whole shape for it.

## Consequences

- A linked cut (Remove Overlaps, Flatten or Divide with **Keep linked**, a
  border trace) keeps the density of the whole layer in each piece, because
  the settings of a piece go back to its original.
- An accordion spacing starts again in each piece of the knife, as before.
- The pieces of a **fill** in a linked Divide get the settings of the first piece
  when the link makes them again, as before P31 (`open-work.md`).

- With **Reshape** on one layer, the layers stay a blend, but their rows do
  not fit together (`open-work.md`).
- A layer of a blend goes round its sewn rows, or starts again, where its
  travel would show. Some millimeters stay where no way under later rows
  exists.
