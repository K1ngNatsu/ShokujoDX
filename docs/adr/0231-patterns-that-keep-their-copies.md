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

## Audit (2026-12-15)

- A tie stays only on a point of a copy of a pattern that stays
  (`tidy_patterns`). Before, a source point that another curve shares
  (a side of a rectangle) kept its ties when the pattern went, and
  nothing showed them or let the user remove them. Test:
  `no_tie_stays_when_its_pattern_goes`.
- Trim, Extend, Split, Fillet and Chamfer keep the patterns
  (`Sketch::with_patterns`): an edit of a copy is refused (a copy follows
  its source; the text is in `edit::MESSAGES`), and after an edit of a
  source the pattern also copies the new curves of the edit that join
  its source (the second piece of a split, the arc of a fillet) and makes
  its copies again. Before, a trim of a source freed an end of each copy,
  and a split or a fillet did not go into the copies. Test:
  `edits_of_a_source_go_into_its_copies`.
- Move, Rotate and Scale turn and scale the ties of a rectangular
  pattern whose two points move, and the directions and spacings of a
  pattern whose curves all move (`transform_ties`). Before, Ctrl+A and a
  Scale or a Rotate did not move. Test:
  `a_whole_rectangular_pattern_scales_and_turns`.
- Relax removes the ties of patterns last.
- The window keeps the pattern that it edits (its record), not its place
  in the list, and finds it again by its contents. A Delete Pattern or
  an Undo while the window was open made OK change or remove another
  pattern. If the pattern is not there any more, OK makes a new one.
  Test: `edit_pattern_follows_its_pattern_when_the_list_changes`.
- The preview is kept for its sketch and window (the window and the
  canvas asked for it in each frame), the copies that Edit Pattern takes
  away are faint on the canvas, the center mark is the center of the
  window, a click on a point for the center takes that point, and a
  direction from a line of no length is refused.
- The drag levels of ADR 0230 tie only the curves of a pattern (see
  the audit of ADR 0230).
- Not changed: a pattern with copies on top of each other (an angle
  whose multiple is a whole turn with Fitted off, a spacing of 0) is not
  refused, the ties do not copy the Coincident constraints of the source
  (a fillet at a corner of a copy is refused in any case), and a large
  pattern takes long to make once (each new id looks through the
  sketch, `take_id`, which guards against a wrong `next_id` in a file).

## After the audit (2026-12-15)

A pattern whose copies are on top of the source or of each other is
refused ("The copies are on top of each other."): a turn of a whole turn,
an angle with a multiple of a whole turn and Fitted off, a spacing of 0,
or two directions that are the same (`pattern::apart`). Test:
`copies_on_top_of_each_other_are_refused`.
