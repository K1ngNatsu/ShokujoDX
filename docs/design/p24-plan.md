# Plan: the reports of 2026-12-09 (phase P24)

Date: 2026-12-09 · Status: Accepted by the owner on 2026-12-09, in the
order of this plan. Milestones 1 to 5 are done in software.

## Goal

On 2026-12-09 the owner and a friend compared ShokujoDX with the
consumer reference product (the friend has it) on one logo: an SVG file
of an umbrella with ribbons and three kanji, and the DST file that the
reference product made from it. A second friend tested the program at
home. They reported five points:

1. **Heights in the 3D view.** The pictures of the reference product
   show clearly where the stitches are high, with no tilt view. (The
   tilt view needs more work too; the owner put it for later.)
2. **Stitches outside the outline in the 3D view.** After Convert, the
   3D view shows the stitches past the outline of the SVG shapes. The
   sew-out is nearer to the outline, and its stitches rise a little.
   The view must show the heights and the outlines as they sew.
3. **Convert to Satin for shapes that are not one smooth column**, as
   the ribbons at the top of the umbrella.
4. **A bug:** the question "File Changed" came after each save.
5. **Machine files:** Recognize Objects must find the areas and the
   stitch types of a DST file better. The tester's DST opened as a
   mess, but it showed what the stitches do.

The files of the testers are not in the repository: the design is the
design of a tester, and the DST file is an output of a closed-source
program (rule 3). The probe of this phase reads them from a folder (see
"Measures").

## Measures of 2026-12-09

The SVG scaled to 100 mm (the size of the DST), with the current
settings, and the DST as it is.

- **Convert to Satin.** The SVG has 51 shapes. Convert to Satin makes a
  column for 25 and nothing for 26: they stay fills. The 26 are the red
  ribbons with their bows, the parts of the canopy and most strokes of
  the kanji. Each is more than one column (a ribbon with a bow, a
  stroke with a hook), so the check of the one column fails
  (`vector::sews_well`), and `vector::rebuild` keeps the fill.
- **The outline in the 3D view.** On the columns, the ends of the
  stitches show as round beads up to about 0.4 mm outside the outline.
  Two causes: the pull compensation of satin (0.2 mm by default), and
  the end of a stitch in the view, which is round and goes half the
  width of the thread past the needle point. On the fabric, the thread
  goes down into the needle hole, and the fabric pulls the column in
  (the pull compensation is there to cancel that pull). Thus the
  sew-out is near the outline.
- **Heights.** In the 3D pictures, black thread shows as a mid gray, and
  a satin column and a fill show almost the same height. The pictures
  of the reference product show each satin stitch round, with a light
  top and dark edges, and a dark line between the stitches.
- **The DST.** 10,112 records in 250 parts: 9,332 stitches in columns,
  603 in rows, 95 in runs. The reference product shows the black canopy
  as a tatami fill, but the parts finder calls most of it columns: the
  rows of a fill in a narrow place have one stitch each, as the stitches
  of a column. Recognize Objects makes 132 satin columns, 5 fills, 95
  runs and 22 stitch objects; sewn again, they have gaps and wrong
  shapes (the point at the top of the umbrella, the parts of the
  canopy).

## Milestone 1: the question after each save (done 2026-12-09)

**Cause.** The program keeps the modification time of the file that it
opens or saves, and asks when the time on the disk is not the same. On
a network drive, in a folder that a cloud service keeps in step, or on
some USB sticks, the system gives the file a time a little after the
save. Each save of the program then looked like the save of another
program.

**Fix.** The program also keeps a hash of the contents of the file
(`file_watch::contents`). When the time changes and the contents are the
same, the new time is the known one, with no question.

**Exit test.** `a_new_time_with_the_same_contents_gets_no_question`; the
tester saves on his computer with no question.

## Milestone 2: the 3D view shows the sew-out

- The end of a stitch is at its needle point: the thread goes down into
  the hole, so it has no round end past the needle point.
- The pull of the fabric: across the stitches of a column and of the
  rows of a fill, the needle points move in by the pull of the fabric
  of the design (a value for each fabric preset). The pull compensation
  of the object cancels it, so a column with the right pull
  compensation shows on its outline. The needle points of the stitch
  file do not change; only the view and the pictures move the thread.
  View > Needle Points still shows the needle points of the file.
- A column rises at its middle and goes down at its sides, as a sewn
  column does.

**Exit test.** The probe: the tester's SVG converted at 100 mm. The area
of thread more than 0.1 mm outside the outlines goes down by most of
its value now (the number of now is the first number of the milestone).
The view bench (`tests/view_bench.rs`) gets new pictures, with a note in
the commit message. The owner compares the view with the picture of the
friend and with a sew-out.

**Result (2026-12-09, ADR 0188).** The round end of a thread stops at
its needle point. `strand::pull_points` moves the needle points in along
each line of stitches: a line of one stitch by the pull of satin (the
pull compensation of the base settings, 0.2 mm, and `pull_mm` of the
fabric), a longer line by the pull of a fill (`FILL_PULL_MM`, 0.1 mm; in
a satin column the pull of satin). A curve is more lines (each stitch
within 30° of the first of its line). The probe, thread more than 0.1 mm
outside the outlines (the area of thread):

| Objects | Before | Now |
| --- | --- | --- |
| The 25 shapes that Convert makes satin | 15.8 % | 0.8 % |
| All 51 shapes as fills | 4.2 % | 1.1 % |

A fill in a narrow place shows a little inside its outline (its rows are
one stitch, and a fill has no pull compensation by default), as it sews.
The column rose at its middle before (the underlay under it); Milestone 3
makes it show. New tests:
`a_column_with_the_base_settings_shows_on_its_outline`,
`the_fabric_pulls_the_stitches_in`, `a_curve_is_more_lines`,
`a_thread_ends_at_its_needle_points`.

## Milestone 3: heights that show

- A thread is round: its top is light and its sides are dark, at each
  zoom, so a satin column shows each stitch.
- The lines between the stitches and the edges of a raised area get
  more shade (the light that the threads next to them stop).
- Dark threads keep their color: black shows black, with light only on
  the top of each thread.
- A satin column on top of a fill shows higher than the fill.

**Exit test.** Numbers of the view bench: the difference of brightness
between the top and the side of a satin stitch, the brightness of a
black thread, the shade at the edge of a column on a fill. The owner
compares the tester's design with the pictures of the friend.

**Result (2026-12-09, ADR 0188, part 2).** The light of the room on a
thread is less (0.45 in place of 0.62), and a slope gets less of it (a
vertical side half), so the sides of each thread are dark. The highlight
of the fibers is a band on the top of each thread (`sheen::gloss_in`,
sharpness 8, 1.5 times the highlight of the kind), not on all of it. The
fabric, appliqué fabric and stones keep the light of P18. The
light and the band are made with the gaps and the shadow at the detail,
so each zoom level keeps the mean light. The probe (the tester's design,
the converted shapes, mean luminance of the thread, linear light):

| Thread | Before | Now |
| --- | --- | --- |
| Black, 4 px/mm | 0.066 (sRGB 72) | 0.028 (sRGB 47) |
| Red, 4 px/mm | 0.245 (pinker: the highlight was white on all of it) | 0.188 |
| White, spread at 16 px/mm | 0.155 | 0.222 |

The test `round_threads_show_and_a_dark_thread_stays_dark`: a black
satin in the direction that shines most, 0.164 before and 0.096 now; the
light band on it stays (0.28); the spread of a white satin 0.195 before
and 0.294 now. The edge of a column on a fill: the lower light of the
room on the sides and the gaps give it (the reference design
`view-fill-border`); no new term. The test of the eight satin angles
keeps its order and its margins.

## Milestone 4: Convert to Satin with more than one column

Convert to Satin cuts a shape that is not one column into strokes with
the stroke finder of lettering (the split of ADR 0152, the stroke
finder, the ends of ADR 0154), as Lettering from Shapes does (ADR 0182).
Each stroke becomes a satin column (or a run where it is narrow, or a
satin fill where it is too wide for a column), and the route of
ADR 0144 gives the columns an order with few trims. A shape that one
column sews well stays one column.

**Exit test.** The probe: of the 51 shapes of the tester's SVG, each
shape becomes satin (now 25), the columns cover at least 95 % of each
shape, and no stitch is more than the pull compensation outside it.
The corpus gets a design with such shapes (a ribbon with a bow, a
stroke with a hook) made in the program.

**Result (2026-12-09, ADR 0189).** `emb_letter::satin_columns` gives a
shape that one column does not sew well the steps of lettering from
shapes as one letter; the Convert command calls its `convert`. The
probe on the tester's SVG at 100 mm:

| | Before | Now |
| --- | --- | --- |
| Shapes with one column | 25 | 25 |
| Shapes with more columns (1 to 14 each) | 0 | 26 |
| Shapes that stay fills | 26 | 0 |
| Cover of the 26 shapes by their columns | — | 97.3 % to 100 % |
| Thread more than 0.1 mm outside the outlines (3D view) | — | 0.45 % |

The 25 shapes with one column cover 93.8 % or more of their shapes (the
check of `sews_well`, not changed). The corpus design `convert-strokes`
has the letters T, F and Y as shapes (a column for each stroke) and a bar
(one column); its golden snapshot is new. The travel snapshot has its
line (2 mm of travel, none shows).

## Milestone 5: Recognize Objects for machine files

- Rows and columns: a part with one stitch for each row is rows (a
  fill) when the rows go on in the same direction into the rows of a
  wider place, or when the needle points make the steps of a tatami
  (the ends of the stitches of rows next to each other are offset).
  Else it is a column.
- The areas of a fill: the rows of one area are one fill, with its
  holes, also when the fill goes round a column.
- Fewer stitch objects: a part that is not a run, a column or rows
  becomes stitches only when no object sews it near enough.
- The Recognize Objects window shows each area in the color of its kind
  before Accept.

**Exit test.** The test `tests/parts.rs` keeps its numbers. The tester's
DST: the canopy is a fill, the ribbons, the handle and the kanji are
columns, and the recognized objects, sewn again, cover the area of the
file with less than 5 % difference.

**Result (2026-12-09, ADR 0190).** Short rows on the grid of a fill are
rows (`parts::on_grid`); the line of a short row is the middle of its
ends, and the stitch length is the most common inner stitch; the widest
stitches of a column count the legs near them; stitches in an object go
with it; the window colors the file by the kind that each stitch
becomes. The probe on the tester's DST (10,112 stitches):

| | Before | Now |
| --- | --- | --- |
| Stitches in parts of rows | 603 | 2,678 |
| Fills (objects, stitches) | 5, 979 | 8, 2,692 |
| Satin columns | 132, 6,329 | 115, 5,445 |
| Runs | 95, 1,952 | 76, 1,569 |
| Stitch objects | 22, 770 | 8, 324 |
| Area sewn again (file: 2,971 mm²) | 2,845 mm² | 2,902 mm² |
| Cells (0.25 mm) that differ | 8.0 % | 6.3 % |
| Cells that differ by more than one cell | 1.2 % | 0.5 % |

The canopy is fills (the scalloped bands too), the ribbons, the handle,
the rim and the kanji are columns, and the spear tip is one satin again
(its widest stitches were lost). The area sewn again is 2.3 % less than
the area of the file; cell by cell, 6.3 % of the cells differ, nearly
all in a fringe of one cell at the edges (0.5 % with a tolerance of one
cell). `tests/parts.rs` keeps its numbers: 97.5 % of the stitches in
parts of their kind (97.4 %), 99.3 % of the stitches of fills in a fill
(98.9 %), the type and stitch length of 96.5 % of the fills (95.2 %);
the underlay setting of 75.0 % of the fills (76.3 %), because the fills
of the corpus group a little differently. The leaf of the tutorial "A
file from a customer" now becomes the three objects of its source (a
fill, a satin and a run; before: six, one of them stitches), so the
topic, its translations, its steps and its pictures changed.

## Reports after the first test (2026-12-09, ADR 0191)

The owner tested the build of Milestone 5 with the tester's files:

- **A line where the shade starts** on a satin in the 3D view. The taut
  line of a stitch (the upper hull of the heights under it) had folds.
  Now a thread bends (`surface::bend`: two means of `BEND_MM`, and a
  smooth lift where it would go into the threads under it by more than
  `SINK` of its thickness). The largest fold over a run is 0.04 mm (0.15
  mm before).
- **The top of the umbrella lost a corner.** The star of stitches under
  the finial was a satin or the underlay of the next column. A fan (one
  side of its needle points near one place, `part_objects::is_fan`) now
  stays stitches at its place; a lighter pass out of the next column is a
  column of its own; more than 8 stitches on top of an object stay.
- **Recognize Objects in the right-click menu** of stitch objects.
- **Merge Colors did nothing:** it compared boxes, and the boxes of the
  shapes of a logo all meet. It now compares areas, and its number is the
  number of color changes that it removes.

| The tester's DST | Milestone 5 | Now |
| --- | --- | --- |
| Stitch objects | 8, 324 | 11, 402 |
| Satin columns | 115, 5,445 | 142, 5,367 |
| Area sewn again (file: 2,971 mm²) | 2,902 mm² | 2,937 mm² |
| Cells (0.25 mm) that differ | 6.3 % | 5.5 % |
| Cells that differ by more than one cell | 0.5 % | 0.3 % |

`tests/parts.rs`: 96.4 % of the stitches of columns are in a satin
(96.2 %). The design from the tester's SVG: Merge Colors goes from 6 to 4
color blocks (6 before).

## The audit

"Audit of P24" in the roadmap: the probe `crates/emb-cli/tests/p24_probe.rs`
and four reviews of the code. The fixes are in ADR 0176, 0188, 0189, 0190
and 0191 (each has a section "The audit of P24").

| The tester's DST | Reports | After the audit |
| --- | --- | --- |
| Stitch objects | 11, 402 | 10, 378 |
| Satin columns | 142, 5,367 | 135, 5,399 |
| Area sewn again (file: 2,971 mm²) | 2,937 mm² | 2,935 mm² |
| Cells (0.25 mm) that differ | 5.5 % | 5.5 % |
| Cells that differ by more than one cell | 0.3 % | 0.2 % |

`tests/parts.rs`: 96.7 % of the stitches of columns are in a satin.

## Later

The tilt view (the owner: later).

## The order

Milestone 1 is done. Then Milestone 2 and Milestone 3 (the same part of
the program: the surface and its light), so the friend can compare the
same files again; then Milestone 4; then Milestone 5. Each milestone
ends with the pictures of the probe for the owner.
