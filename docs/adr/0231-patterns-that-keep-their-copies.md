# ADR 0231: Sketch patterns that keep their copies in place

Date: 2026-12-15 · Status: Accepted (the owner's report of 2026-12-15).
Changes ADR 0070 (the patterns).

## Context

The owner reported that the pattern commands of sketch mode copy and
paste, but do not keep the relations: the copies of a pattern were free
curves with only the constraints between them (ADR 0070), so a change of
the source did not change them, and a drag moved one copy alone. The
settings were in the Properties panel, apart from the command. The
owner asked for a small window, as in the reference CAD program: choose
Circular Pattern, pick the curves, then change the angle and the count,
with a preview of the copies in another color.

## Decision

1. **Ties, not copies** (`emb_sketch::pattern`). Two new constraints
   tie a copied point to its point of the source: `Rotated { a, b,
   center, deg }` (b is a turned by `deg` round the point `center`, from
   the x axis toward the y axis of the sketch) and `Shifted { a, b, dx,
   dy }`. They are not dimensions. A copied circle gets an `Equal`
   constraint to its source. The constraints between the source curves
   are not copied: the ties keep the copies the same shape. The center
   point is shared, not copied.
2. **A record of each pattern** (`Sketch::patterns`, `SketchPattern`):
   its settings (`PatternSpec::Circular` with the center point, the count,
   the angle and Fitted; `PatternSpec::Rectangular` with two counts,
   spacings and directions and Fitted), its source curves and its copies.
   `add_pattern` makes one (with `keep` false: the free copies of
   ADR 0070), `edit_pattern` makes its copies again with new settings in
   one change, and `remove_pattern` removes its copies. A delete of a
   curve or a point takes it out of the records (`tidy_patterns`), and a
   pattern with no source or no copies is gone. A copy of copies (Copy,
   Mirror) does not take the ties: it is free.
3. **The window** (`emb-app/src/sketch/pattern.rs`). Rectangular Pattern
   and Circular Pattern open a docked window. Its Geometry button picks
   the curves on the canvas (a click adds or takes away a curve; the
   selection is in it at the start), and its Center button picks the
   center: a point, the center of a circle or an arc, or a place (a new
   center point). A rectangular pattern takes a direction from a line
   (the Line button). The count, the angle, Fitted, Flip, the spacings and
   Associative change a preview at once: the window makes the pattern in
   a copy of the sketch, and the canvas draws the new curves in purple.
   OK and Enter make the pattern in one undo step; Apply makes it and
   keeps the window open; Esc and Cancel change nothing. The angles of
   the window are on the screen (counterclockwise, 0° to the right); the
   y axis of the sketch goes down, so the window gives the engine the
   negative angles.
4. **Edit and delete.** The Properties panel lists the patterns (one row
   each; their ties are not in the list of constraints) with Edit and
   Delete Pattern; the right-click menu of a pattern curve has Edit
   Pattern and Delete Pattern. Edit opens the window with the settings of
   the pattern; OK changes it in place.

## Consequences

- A drag or a dimension of the source moves the copies; a copy cannot
  move alone. The drags of ADR 0230 keep a copy at the step of its
  source.
- The ties make equations: a pattern of n places with p points adds
  2·p·(n − 1) equations. The limit of a pattern is the limit of the
  copies of ADR 0070 (`MAX_COPIES`).
- A file with patterns has the new constraints and the record; an older
  version of the program does not read it. A file of an older version
  reads as before (its copies stay free).
- Tests: `tests_edit.rs` (the copies stay in place, a change of the
  count and the angle, the directions of a rectangular pattern, deletes
  and files, free copies), the patterns in the fuzz test, and the app
  tests of the window (`the_pattern_window_makes_a_circular_pattern_that_follows_its_source`,
  `edit_pattern_changes_the_count_and_delete_pattern_keeps_the_source`,
  `the_rectangular_pattern_takes_a_direction_from_a_line`).
- The window has the jobs of the pattern windows of CAD programs; the
  layout and the code are ours (rule 3).
