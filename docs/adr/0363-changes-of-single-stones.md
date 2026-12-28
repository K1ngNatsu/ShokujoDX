# ADR 0363: Changes of single stones of a run or a fill

Status: accepted (P34 Milestone 2)

## Context

To move or recolor one stone of a run, the user had to change the run to single
stones. Then the line was lost: a change of the size or the gap was no longer
possible.

## Decision

- `Bling::edits` is a list of `StoneEdit`: the place where the layout puts the
  stone, and what is different: a distance, another stone, a turn, or no stone.
- The layout runs first. Then each change goes to the nearest stone that has no
  change yet, at most half a step away. So a change stays with its stone when
  the line, the size or the gap changes a little. A change that finds no stone
  does nothing and stays in the object. It works again when its stone comes
  back.
- The number of the stone is not the key: with one more stone at the start of a
  line, all changes would go to the wrong stones.
- A changed stone never goes away because of the overlap removal. It and the
  stone under it get the red mark, because the user put it there.
- Single stones keep their places in the layout. A move changes the place; the
  other changes are in the list, too. To Single Stones keeps all changes. If
  the user put a stone over another one, "Remove overlaps" of the object goes
  off then: without that, the stone was lost (the audit of P34).
- The tool **Edit Stones** works on all shown objects that are not locked.
  Click, Shift and a box select; a drag, the arrow keys, Delete and the property
  bar change. A drag is one undo step. **Put Back** takes the changes away. When
  the last stone of an object goes, the object goes.
- A design with changes has version 2 of the file (ADR 0281).

## Consequences

- A large change of the line can bring a change to another stone near it.
