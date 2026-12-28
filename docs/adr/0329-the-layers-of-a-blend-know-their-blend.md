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
- A new blend for a shape stays in the group of the shape.
- **Designs of before**: when a file opens, a group with a blend record gets
  the numbers. The layers are the objects of the group with a density
  profile and with the shape of the first one, or the two objects that are
  alone in the group. `BlendRecord` stays in the file for the older programs.
- The number alone does not change the version of the file: a new blend has
  shares, which are version 2 (ADR 0281).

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
- A part of a curved fill for a hooping sews the rows of the whole fill that
  are in it (`FillParams::whole`, not in the file).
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

- With **Reshape** on one layer, the layers stay a blend, but their rows do
  not fit together (`open-work.md`).
- A layer of a blend goes round its sewn rows, or starts again, where its
  travel would show. Some millimeters stay where no way under later rows
  exists.
