# ADR 0215: Make Letters Again

Date: 2026-12-14 · Status: Accepted (the owner's choice of 2026-12-14:
the follow-ups of lettering from shapes). Adds to ADR 0182 (lettering
from shapes).

## Context

Lettering from shapes keeps the outline, the place, the baseline and the
columns of each letter (`Lettering::shapes`, ADR 0182). A change of its
settings makes the letters again from the kept columns, with no new work
of the engine. A new version of the engine does not change the letters
of a saved design: the owner chose that a design sews the same after an
update.

The engine of the letters changed after P23: the split of shapes has
wide bridges (ADR 0189) and a cut at the end of a slot (ADR 0206), and
letters join the next letter with no trim (ADR 0207). A logo that was
made before these changes keeps its older letters. (The changes of the
stitch engine, as ADR 0211 and 0212, come to it by themselves: they work
on the kept columns.) To get
the new letters, the user had to convert the shapes again: Undo back to
the shapes, or draw them again, and lose the settings and the changes of
single letters.

## Decision

- A command **Make Letters Again** (Lettering tab, next to Lettering
  from Shapes; also in the object menu where it can be used) makes the
  columns, the joins and the route of the selected lettering from shapes
  again from its kept outlines, with the engine of this version.
- `shape_letters::found_again` gives the kept letters as a group that
  `find_letters` found: the same outlines, places and baselines at the
  same capital height. The advance of each letter (to the left of the
  next letter on its line, else its width and a gap) is made again from
  the places, as `find_letters` makes it. `make_letters` then makes the
  letters as for new lettering.
- The letters are not found again: the letters, their order, their
  places, their baselines and the capital height stay. So the settings
  and the changes of single letters (by the index of the letter) stay
  too.
- It is a background job with the progress window and Stop of Lettering
  from Shapes (the same job, `ShapesJob` with `What::Again`). The result
  is one undo step. If no letter changes, there is no undo step, and a
  message says that the letters are the letters of this version.
- The engine does not change the letters of a saved design by itself
  (ADR 0182 stays): the user chooses when.

## Consequences

- After an update, a logo gets the letters of the new engine with one
  command, and keeps its settings.
- With the same engine, the letters made again are the same letters (a
  test checks it), so the command is safe to use at any time.
- A change of `find_letters` (the groups, the baselines, the capital
  height) does not come to saved lettering through this command. To get
  it, convert the shapes again.
- A design file does not record the version of the engine that made its
  letters. The command compares the letters and says how many changed.
