# Plan: Lettering from shapes (phase P23)

Date: 2026-12-07 · Status: Accepted (owner, 2026-12-07: "Yes, plan and
build"). Done in software: the four milestones and the audit ("Audit of
P23" in the roadmap); the owner's sew-out of the kit is open. Released
in v0.7.0 (2026-12-07).

## Goal

The owner imports logos. Often the text of a logo is outlines (shapes)
with no font. The owner wants the lettering engine to sew these shapes:
satin columns that follow the strokes of each letter, with the joints,
the route and the settings of lettering.

Today, Convert to Satin (ADR 0041) makes one column along the middle of
each shape. A letter such as "A" or "R" is not one column, so the check
of the column fails and the shape becomes a fill with the satin stitch
type.

The lettering engine does not need a font. It takes the outline of each
letter from the font, and all its steps work on that outline: the split
into strokes (ADR 0152), the stroke finder, the ends of the columns
(ADR 0154), the route with the fewest trims (ADR 0144), and the choice
of satin, tatami or a run by the width of the columns (ADR 0142). The
outline of a letter of a logo is the same kind of data.

## The way (ADR 0182)

Select the shapes of the text (fills or vector objects) and use
**Lettering > Lettering from Shapes**. The program makes lettering
objects whose letters are the shapes, not the letters of a font:

- Each separate shape is a letter. A small shape over or under a letter
  (the dot of an "i", an accent) is a part of that letter.
- Letters with strokes of about the same width are a group (one
  lettering object). Text of a different size (a second line of small
  text) has wider or narrower strokes, so it becomes a second lettering
  object.
- The engine measures a letter against its capital height. For shapes,
  it is the middle height of the tall letters of a group over their
  baseline (the capitals and the letters with ascenders).
- For each letter, the engine makes the columns with the split for
  Latin letters. It uses no split only if that has much fewer faults
  (the measure of ADR 0155).
- The lettering object keeps the outlines and the columns that the
  engine made (`Lettering::shapes`). The letters stay where they are in
  the logo. A change of the settings (stitch type, underlay, pull
  compensation, height, made bold and italic, mitre corners, an
  envelope, the edits of single letters) makes the letters again from
  them, with no new work of the engine.
- The letters sew as lettering: no underlay where the parts of a letter
  overlap (ADR 0163), knockout (ADR 0093), the order of the letters and
  the trims between them.
- Such lettering has no text, font, spacing or baseline.

Not chosen:

- A better Convert to Satin: a letter must be split into strokes first,
  and that is the work of the lettering engine.
- A font made from the logo (a character for each shape, an
  `.embfont`): useful only to type new words in that lettering. For one
  logo it is more work, and the layout changes the places of the
  letters. It can come later.

## Milestones

### Milestone 1: the engine

`emb_letter::shape_letters`: from the rings of the selected shapes (mm,
design coordinates) to groups of letters.

- The regions of each shape (outer rings with their holes), the marks
  of letters, the letters in reading order (lines from top to bottom,
  letters from left to right).
- The groups by the width of the strokes, the baseline of each line and
  the capital height of each group.
- For each letter: `GlyphShapes::with_split` with `Split::Notches`, or
  with `Split::Off` if that has less than half the faults and at least
  one fault less, in the units of a font (the capital height 1000, the
  baseline at 0, the advance to the next letter), the tuning of the ends
  (`tune::round_parts`, `tune::extend_ends`), the route
  (`route::route_with_splits_dir` with the outline), all at the capital
  height of the embroidery fonts (`DESIGN_CAP_MM`), as a TrueType letter
  (`Font::make_route`).
- The letters are made on threads (`route::threads`), with a stop flag
  and a count of the letters that are done.

Exit test: the outlines of the letters of a bundled TrueType font, as
shapes (moved and at another size), give letters that sew as the
lettering of that font. At the capital height of the font: the same
satin columns in each letter (one letter can differ), the trims one more
or less, and the stitch count within 3 %. At the measured capital
height (within 15 % of the font's): two letters can differ, the same
limits for the trims and the stitches.

Result (2026-12-07, `shape_letters::tests::shapes_sew_as_the_lettering_of_their_font`,
"Hamburgefonsik" at 33 mm):

| Font | Measured height | Stitches (font, shapes at the font's height, at the measured height) | Trims |
|---|---|---|---|
| Lato Bold | 34.26 mm | 7495, 7494, 7460 | 14, 14, 14 |
| Anton | 33.30 mm | 9583, 9610, 9641 | 14, 14, 14 |
| Pacifico | 37.12 mm | 8751, 8853, 8825 | 8, 8, 7 |

### Milestone 2: the lettering object keeps the shapes

- `emb_model::ShapeLetters` in `Lettering::shapes`: the capital height,
  the typical column width, and for each letter its place, its outline,
  its columns and route, and whether the columns cover it.
- `emb_letter::layout` makes the letters of such lettering from the
  shapes (`ShapesSource`, a `LetterSource`): the place of each letter,
  the height, the stitch type, the edits of single letters, made bold
  and italic, mitre corners, the envelope, the Auto stitch of the
  columns, the size range. `emb_letter::relayout` does this for any
  source; the app does not look for a font.
- The project file: `project::out_of_range` checks the shapes.
- Sewing: the lettering sewer, as for all lettering.

Exit test: a design with shapes lettering saves, opens and sews the
same; a change of the height, the stitch type, an edit of a letter and
an envelope give the letters that a new conversion at that setting
gives.

Result (2026-12-07): done. `shape_letters::tests::shapes_lettering_saves_and_opens_the_same`
(the same object after a save and an open, the same letters made again
with no font), `shapes_lettering_takes_the_settings_of_lettering` (the
lettering of a font and the lettering from its outlines, with the same
change: height, Satin, Fill, Bold, Italic, an envelope, a moved, scaled
and turned letter; the same trims, the stitch counts within 0.1 %, the
same size; with Bold the letters of the shapes keep their places and
only their strokes get wider), and `project::tests::the_shapes_of_lettering_are_in_range`.
The envelope needed the baseline of each letter in the kept shapes
(`ShapeLetter::baseline`): it bends the box from the capital height to
the baseline, as for a font.

### Milestone 3: the command

- **Lettering > Lettering from Shapes** (`Cmd::LetteringFromShapes`),
  also in the object menu of fills and vector objects. It runs as a
  background job with a progress and a Stop button. The new lettering
  objects take the place of the shapes in the sew order, with their
  thread. One undo step.
- The Lettering window and the panels show no text, font, spacing or
  baseline for such lettering; the object list names it "Lettering from
  shapes".
- The help topic `docs/help/lettering-from-shapes.md` and its
  translations (de, es, ja); the new texts in the translations; a
  picture of the window.

Exit test: the command on the shapes of a logo makes lettering objects
in one undo step; Undo gives the shapes back; Stop leaves the design as
it was.

Result (2026-12-07): done. `shape_lettering::tests::shapes_become_lettering_in_one_undo_step`
(three fills and a red vector: two lettering objects, the red one with a
red thread, in the place of the shapes; Undo gives the same objects;
Stop gives no change and no undo step). The command is also in Convert
of the object menu. The help topic is `lettering-from-shapes` (with de,
es and ja); the window has a help row.

### Milestone 4: the check

- A corpus design `lettering-from-shapes` (a logo with text as shapes:
  two sizes, a dot, an accent) and its golden snapshot.
- The letter fault bench (`letter_faults`) on the letters from shapes
  and on the letters of the font, side by side.
- A sew-out kit for the owner (`tools/make-sewout-kit-p23.py`).
- The audit of the phase in the roadmap; the feature inventory, the
  open work and the README.

The letter fault bench (2026-12-07, `emb-cli letter-faults --shapes`):
the letters A-Z, a-z, 0-9 of the four fonts of the bench, as lettering
in the source font and as shapes of the same outlines in one line, at
25 mm. All 62 characters of each font become their letters. The first
run showed two faults of the way the letters are found, not of the
stroke finder: the dot of the Pacifico "i" went to the "j" (its loop goes
under the "i"; a mark now goes to the letter whose outline is nearest),
and the bar in the Varsity "0" was a letter of its own (a shape in a hole
of a letter is now a part of it). After these fixes:

| Font | Way | Bare | Crossing | Bulges mm | Open % | Corners open | Ends on top / under | Trims |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Block Sans | truetype | 0 | 1 | 0.4 | 0.09 | 16 of 233 | 8 / 80 | 2 |
| Block Sans | shapes | 0 | 1 | 0.4 | 0.10 | 16 of 233 | 8 / 82 | 2 |
| Anton | truetype | 4 | 10 | 2.3 | 0.30 | 17 of 330 | 5 / 63 | 2 |
| Anton | shapes | 4 | 10 | 2.3 | 0.29 | 17 of 330 | 4 / 66 | 2 |
| Pacifico | truetype | 0 | 0 | 14.8 | 0.22 | 0 of 0 | 7 / 91 | 2 |
| Pacifico | shapes | 3 | 1 | 12.6 | 0.23 | 0 of 0 | 8 / 80 | 4 |
| Varsity | truetype | 0 | 0 | 0.1 | 0.03 | 1 of 531 | 56 / 143 | 15 |
| Varsity | shapes | 0 | 0 | 0.6 | 0.03 | 0 of 531 | 58 / 139 | 15 |

No font has spikes in either way. The small differences come from the
capital height that the shapes give (Pacifico: 25.4 mm in place of
25 mm, so the stroke finder works at another size): six Pacifico letters
differ a little (the "x" has two more trims, the "q" one crossing pair).

Result (2026-12-07): done.

- The corpus design `lettering-from-shapes`: "Café Lumière" (the
  outlines of Poppins Bold, 14 mm) and "est. 2026" (Lato Bold, 6 mm), two
  lettering objects of 11 and 8 letters with the dots and the accents;
  3,236 stitches, 20 trims. Its golden snapshot is new
  (`golden::lettering_from_shapes` also checks the letters), and the
  snapshot of the travel that shows has its row (78 mm of travel, 1.4 mm
  shows on the fabric).
- `emb-cli shapes-sheet <family> <out.embproj>` (`emb_cli::shapes_sheet`):
  a text in a bundled TrueType font, and under it the same outlines as
  lettering from shapes; `--outlines` writes the outlines as an SVG file
  (a black path for each letter), which File > Import Artwork reads, to
  try the command in the program. The corpus design uses its
  `text_shapes`.
- The sew-out kit `tools/make-sewout-kit-p23.py` (`out/p23-sewout`): the
  logo, the four fonts of the bench side by side at 25 mm (the first text
  of "Hamburgefonstiv 2026" and shorter ones that fits the hoop), the SVG
  files of their outlines, and a checklist.

## Out of scope

- A font made from shapes (a later choice of the owner).
- The split for kana, kanji and other scripts on shapes (the engine
  tries the Latin split and no split only).
- Text in an SVG file as text (`<text>` elements): the import leaves it
  out with a warning ("Convert text to paths first"); the help topic says
  to convert the text to outlines in the drawing program first.
