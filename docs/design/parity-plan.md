# Plan: the documented features that are open (phases P25 to P36)

Date: 2026-12-26 (states of 2026-12-28) · Status: P25 to P33 are done in
software and audited (accepted by the owner, 2026-12-26:
"Work through P25-P33": the phase begins, its milestones one by one, the
phase is complete, its audit, then the next phase; phases that do not
build on each other can go side by side). P34 and P35 are accepted
and done in software (2026-12-28). P36 is proposed.

## Goal

The mission of the project is to make each feature that the public
documentation of the reference product describes, in a clean way: from
public documents only, and in our own words and designs. The review of
2026-12-26 compared its version of 2027 with the code of v0.9.0. It has
207 features: 83 are done, 82 are partly done, 30 are missing, 5 wait
for a tester with the machine, and 7 are not planned.

On 2026-12-28, after P25 to P33: 180 are done, 13 are partly done, 2 are
missing (the 3D view on the graphics card and CSD files), 5 wait and 7
are not planned. The table at the end has the state of each one.

After P34 and P35 (2026-12-28): 187 are done, 7 are partly done, 1 is
missing (CSD files), 5 wait and 7 are not planned. The README has these
numbers for each area ("How complete is it?"); change both together.

This plan gives a place to all the open features that can be made: 82
that are partly done, 29 that are missing, and the 5 that wait for a
machine. It has 12 phases and 67 milestones. "Not in this plan" has the
rest.

Most of the open work is settings, not new features: a feature is there,
but as one switch where a professional expects a set of values.

## Rules for all the phases

- **One phase at a time** (rule 2). When a phase starts, it gets its own
  plan file (`p25-plan.md` and so on) with the details.
- **A design of today sews the same.** Each new setting has a standard
  value that gives the stitches of today. The golden tests show it:
  their snapshots do not change, but for a fault that the commit message
  names.
- **The windows stay simple.** The standard value is Auto where that is
  possible. New settings go in a closed Advanced part of the panel, so a
  new user does not see more than today.
- **Clean room** (rule 3). Read the public documents of the reference
  product for the job of a feature. Do not copy its texts, icons, values
  of tables, patterns, fonts or pictures. Our tables of values come from
  our own swatches.
- **Older versions of the program.** The project file has version 1, and
  an old program opens a design with a new setting and drops the setting
  with no message. The first milestone of P25 decides (an ADR) when a
  design needs a newer file version.
- **The end of a phase:** the help topics and translations, the pictures
  of the windows, the inventory, an audit, a push, and the browser
  version. The owner decides on a release.

## The phases

| Phase | Size | Open features | Milestones | Needs |
| --- | --- | --- | --- | --- |
| P25. Stitch control | L | 14 | 7 | — |
| P26. Machine functions and stitch editing | L | 11 | 6 | P25 (connectors) |
| P27. Lettering control | L | 14 | 7 | P25 |
| P28. Shop: reports, orders and library | M | 16 | 6 | — |
| P29. Pictures and appliqué | L | 8 | 6 | P25, P26 |
| P30. Faster daily work | L | 11 | 6 | P25 to P29 (shortcuts and options cover their tools) |
| P31. Decorative stitching | L | 14 | 7 | P25, P30 |
| P32. Fonts, monograms and names | XL | 9 | 6 | P27 |
| P33. Machine files and hoops | L | 6 | 6 | P26, testers |
| P34. Artwork, rhinestones and cross stitch | M | 7 | 4 | — |
| P35. 3D view on the graphics card | M | 1 | 2 | — |
| P36. Specialist machines | XL | 5 | 4 | P26, testers |

The sizes compare the phases with each other, as in the roadmap. They
are estimates before the detailed plans.

```text
P25 stitch control ─┬─► P26 functions ─┬─► P29 pictures, appliqué ─┐
                    │                  └─► P33 machine files       │
                    ├─► P27 lettering ───► P32 fonts, names        │
                    └──────────────────────────────────────────────┴─► P30 daily work ─► P31 decorative
P28 shop, P34 artwork and stones, P35 graphics card: free of the others
P36 specialist machines: when a tester has the machine
```

Before P25, correct the statuses in `docs/design/feature-inventory.md`:
it marks a feature as done when it exists, and many of them have only a
part of the settings.

## P25. Stitch control (L)

Give the user control of runs, satin, fills, underlay and connectors.
First, because letters, appliqué covers and decorative stitches all use
these settings.

State: complete in software on 2026-12-26 (ADRs 0257 to 0263), with its
audit (the roadmap, "Audit of P25"). The sew-out of the kit is open.

1. **Runs.** Stitches get shorter on tight curves, within a distance
   from the line that the user sets. The bean stitch has a count up to
   9. The sculpture run has two lengths and two counts.
   *Done when:* a run round a 3 mm circle stays within the set distance
   from its line.
2. **Underlay.** The user selects the layers, their spacing, angle and
   margins, for the whole shape or for each section. The model already
   keeps layers of the user (Ink/Stitch files use them), but no window
   can set them.
   *Done when:* a set of layers can be made, saved in a style and used
   on another object.
3. **Fill rows.** Row offsets, line sequences, a random factor and three
   kinds of row ends. Pull compensation for each side of a fill, in mm
   or in percent.
   *Done when:* the same design gives the same stitches each time, also
   with the random factor.
4. **Satin density.** A density table that the user can edit, with a
   change for the thread weight. Each satin stitch can repeat. Short
   stitches have a distance and a length.
   *Done when:* the table with its standard values gives the stitches of
   today.
5. **Corners and turning fills.** Mitre, cap and lap have limits that
   the user sets, and column objects get them too. Fills that turn get a
   fallback angle, an overlap between sections and a travel margin.
   *Done when:* the corner picture bench has no open corner and no new
   build-up.
6. **Connectors.** Rules for tie-ins and tie-offs: always, or by
   distance, with a count and a length. The user selects a run, a jump
   or a trim between objects, and the length of travel stitches.
   *Done when:* the travel check and the trim counts of the test designs
   do not get worse.
7. **Swatches and sew-out.** Test swatches for each new setting, and one
   kit for the Topaz 20 and the Tajima.
   *Done when:* the owner agrees with the sew-out or with the 3D view.

## P26. Machine functions and stitch editing (L)

State: complete in software on 2026-12-27 (ADRs 0280 to 0286), with its
audit ("Audit of P26" in the roadmap). Open: the files of
`tools/make-sewout-kit-p26.py` on the owner's Tajima. See `p26-plan.md`.

Put a machine function at any stitch, and edit stitches directly.
Second, because the frame-out step of appliqué and the borer need
functions inside an object.

1. **Functions at a stitch.** A stop, a trim or a color change at one
   stitch of an object, with no split. The function keeps its place when
   the object changes.
   *Done when:* a reshape of the object keeps the stop at the nearest
   stitch.
2. **Empty stitches and needle out.** Empty stitches, empty jumps, and a
   path with the needle out. DST gets them first.
   *Done when:* the owner's Tajima runs the test file as planned.
3. **Edit stitches.** Select stitches with a box, move or delete them
   together, filter the Stitch List by length and edit in it. Change the
   density of raw stitches to a target count.
   *Done when:* a machine file with 20,000 stitches stays quick to edit.
4. **Insert and join.** Put an object inside the sewing of another
   object, at the stitch cursor. Closest Join can be a switch while the
   user draws.
   *Done when:* the inserted object sews with no extra trim when the
   thread is the same.
5. **Branching.** Runs, satins and fills of one color become one
   branched object, with the overlap that the user sets.
   *Done when:* the test branch of satins and fills sews with no trim
   inside it.
6. **Select and convert.** Select by each stitch type (tatami, motif,
   zigzag and the others). A satin can become a run along its center.
   *Done when:* each stitch type of the program is in the list.

## P27. Lettering control (L)

State: all seven milestones are done in software and audited (2026-12-27,
ADR 0290 to 0297, "Audit of P27" in the roadmap). See `p27-plan.md`.

Give lettering the layout, sewing and color settings that signs, caps
and towels need. After stitch control, because letters use its corners,
underlay and joins. This area has the most gaps.

1. **Spacing and shape.** Spacing by the number of letters, a kerning
   table to edit and copy, slant from -45° to 45°, letter width, and
   full justification.
   *Done when:* text with no new setting keeps its stitches.
2. **Baselines and fit.** Oval baselines with tilt, a fixed length, and
   ways to fit the text to it. Letters can stay upright on a curve or a
   slope.
   *Done when:* a long name fits in a 90 mm width in each way of
   fitting.
3. **Badge layout.** One command makes a top arc, a middle line and a
   bottom arc that belong together.
   *Done when:* the three lines keep their places when the text changes.
4. **Sew order and joins.** Right to left, and an order for the lines.
   Letters can join along the baseline. Fonts need routes from right to
   left for this.
   *Done when:* trims do not increase for the test words.
5. **Colors in lettering.** Each letter can have its thread, and a
   letter can have parts with several threads. The special fonts of P32
   use this.
   *Done when:* sequence, worksheets and machine files show the colors
   in the right order.
6. **Stitch types on letters.** Zigzag, E stitch, motif, pattern,
   contour and jagged edges on letters, with no Break Apart.
   *Done when:* text stays editable with each stitch type.
7. **Symbols and flourishes.** A window with all the characters of a
   font. Flourishes for the ends of script words, from fonts with a
   license that permits it.
   *Done when:* each character of a font can be put in without a
   keyboard.

## P28. Shop: reports, orders and library (M)

State: Milestones 1 to 6 are done in software and audited (2026-12-26,
ADR 0270 to 0278, "Audit of P28" in the roadmap). See `p28-plan.md`.

Make the sheets, the orders and the library fit the work of a shop. It
needs no engine work, so it can move earlier if shops ask for it.

1. **Order details and status.** Names for color blocks, a contact, a
   sales person, a reference, an order date, colors and sizes in one
   table, and a status of the design.
   *Done when:* the names and the status are on the worksheet.
2. **Report settings.** Company name, logo, address and terms. The user
   selects the sections and colorways to print, and the text of the
   barcode.
   *Done when:* one setting serves all the sheets.
3. **New sheets.** A summary of all colorways, and color films (one
   picture for each thread).
   *Done when:* both sheets print on A4 and Letter.
4. **Library.** Search by customer, order, date, status and tags. Edit
   the details in the library. Look inside zip files.
   *Done when:* the library finds one order in 5,000 files in less than
   one second.
5. **Output.** File names with a prefix and a number, several saved
   output profiles, a file for the selected objects or for one
   decoration, and a picture of an area or of the view.
   *Done when:* one click writes the files of the selected profile.
6. **Threads and machines.** Make and edit thread charts in the program,
   a bobbin share for each fabric or machine, and a table that compares
   the run time of the user's machines.
   *Done when:* a chart that is exported and opened again is the same.

## P29. Pictures and appliqué (L)

State: complete in software on 2026-12-27 (ADRs 0300 to 0306), with its
audit ("Audit of P29" in the roadmap). Open: the frame-out on the owner's
Tajima, with the files of `tools/make-sewout-kit-p29.py`. See
`p29-plan.md`.

Keep pictures of fabric in the design, and complete appliqué. After the
functions of P26 (the frame-out step) and the covers of P25.

1. **Pictures in a design.** A design keeps more than one picture. Paste
   a picture from the clipboard. A fabric picture behind the design is
   saved in the file.
   *Done when:* the file of a design with no picture does not get
   larger.
2. **Fabric and products.** Fabric pictures on appliqué pieces. Products
   have garment sizes, and a measure from the collar or the seam.
   *Done when:* the 3D view and the approval sheet show the fabric.
3. **Appliqué steps.** An offset for the placement line, a separate
   cutting line, and covers in satin, zigzag, E stitch, blanket stitch
   and raised satin.
   *Done when:* old appliqué designs sew as before.
4. **Frame-out.** The hoop moves out before the stops to place and to
   trim the fabric, to a place that the user sets.
   *Done when:* the owner's Tajima moves out and comes back to the right
   place.
5. **Click to fill with fabric.** Click an enclosed area between lines
   to fill it with fabric. Merge or separate the pieces.
   *Done when:* a drawing with 20 areas becomes appliqué with one click
   for each area.
6. **Pattern sheet.** A printed sheet with the pieces at full size, each
   with a number that agrees with the worksheet.
   *Done when:* a printed piece is within 0.5 mm of its size.

## P30. Faster daily work (L)

Remove steps from the work that users do most. After the new tools of
P25 to P29 exist, so that shortcuts and options include them.

1. **Keyboard shortcuts.** The user can change each shortcut, save sets
   of shortcuts, and see clashes.
   *Done when:* each command of the ribbon can get a shortcut.
2. **Options and snapping.** Snap in X or Y only, a ruler zero that
   moves, separate grid distances, a crosshair cursor, scroll at the
   edge while drawing, and a switch for each warning.
   *Done when:* each option has its text in four languages.
3. **Copy and transform.** Copy with a drag, do the last copy again, and
   type the length and the angle of a reference line.
   *Done when:* a row of ten copies takes one drag and nine key presses.
4. **Arrangements.** A live preview, distance by centers or edges, moved
   or mirrored alternate rows, oval wreaths, and copies that merge and
   join.
   *Done when:* the preview and the result are the same.
5. **Columns and shapes.** Fixed-width columns to one side of the line,
   with a width circle at the cursor. Sections with different stitch
   types in one drawing. A shape library. Separate and trimmed offsets,
   and open parallel lines.
   *Done when:* each shape of the library can become a line, a column, a
   fill or artwork.
6. **Two designs side by side.** Edit two designs at the same time. We
   did not plan this before; the owner chose it on 2026-12-27.
   *Done when:* a drag from one design to the other copies the object.

State: done in software (2026-12-27, ADRs 0310 to 0319). All
milestones have their audit and an independent review.

## P31. Decorative stitching (L)

Make patterns, motifs, curves and blends adjustable on the canvas, and
let users keep their own. After P25 (rows and runs) and P30 (drag and
preview).

1. **Layout on the canvas.** One tool to drag the center, the size and
   the angle of a pattern. It starts with spiral, radial and offset
   fills, with a center hole for radial.
   *Done when:* the same handles work for each later milestone of this
   phase.
2. **Pattern fills.** Satin and fill in one pattern, distance and offset
   between tiles, and split patterns made from artwork.
   *Done when:* a pattern of the user is in My Assets and can be shared.
3. **Carving stamps.** Make a stamp from an object or a drawing, and
   keep it.
   *Done when:* a stamp of the user works on fills and on satin splits.
4. **Motifs.** A second motif for return rows, scale to fit, motifs that
   grow or shrink along a line and on tight curves, a click to place one
   motif, and globe and perspective effects.
   *Done when:* no motif overlaps the next one on the test curves.
5. **Curved fills.** A contour fill with even density. One guide line
   can shape several fills. A fill that flows between two curves.
   *Done when:* the density map shows even density in the test shapes.
6. **Hand, edge and cord effects.** Separate settings for the
   hand-stitch look, a jagged edge for each side, and a cord with a
   size, a color and a length on the worksheet.
   *Done when:* the 3D view shows the cord.
7. **Color blends.** Ready-made blends in our own designs, blends of the
   user, and density profiles on more fill types.
   *Done when:* at least 24 blends are in the program.

State: Milestones 1 to 7 are done in software and audited (2026-12-27,
ADRs 0320 to 0329). Not tested on fabric.

## P32. Fonts, monograms and names (XL)

Add special fonts, more alphabets, and full monogram and name tools.
After the colors in lettering of P27. Most of this work is content.

1. **Font files.** Letters with several colors, appliqué parts and
   versions for different heights in one font file. Merge two fonts.
   More settings for the conversion of fonts.
   *Done when:* font files of today open with no change.
2. **Special fonts.** Outline, two-color, foam, appliqué and monogram
   fonts, made from open fonts. They are packages, so the program does
   not get larger.
   *Done when:* each font passes the font checks and the proof pictures.
3. **Greek, Cyrillic and Hebrew.** Each script gets its measure first,
   then the fonts. Hebrew needs text from right to left.
   *Done when:* people who read the script agree with the letters.
4. **Monograms.** Up to 8 ornaments, up to 4 borders, and any stitch
   type.
   *Done when:* monograms of today open with no change.
5. **Teams and name sheets.** A library of teams, fields that go only in
   the file name, and name sheets that use the height of the hoop and
   start a next hooping.
   *Done when:* a team of 40 names fills as many hoopings as it needs.
6. **Keyboard designs and kiosk.** More alphabets made of designs, with
   a baseline and a distance for each key. The kiosk gets a password, a
   letter limit, a banner, two lines and monograms.
   *Done when:* a visitor cannot leave the kiosk without the password.

State: all six milestones are done in software and audited (2026-12-27,
ADRs 0340 to 0347, `docs/design/p32-plan.md`). Open: the check of
Greek, Cyrillic and Hebrew by people who read them, and the sew-outs of the
special fonts.

## P33. Machine files and hoops (L)

Write the machine details that shops need, and cut large designs better.
After P26, because the borer and end codes use its functions. Tests need
the machines of testers.

State: complete in software on 2026-12-27: Milestones 1 (ADR 0333),
2 (ADR 0334), 3 (ADR 0330), 4 (ADR 0331), 5 (ADR 0332) and 6 (ADR 0335),
with the two audits in `roadmap.md`. The borer and the HUS and SEW files are
a test until a tester sews them. The plan of the phase is `p33-plan.md`.

1. **Machine settings.** Start and end sequences, end codes, needle or
   stop, speeds, trims off, and the shortest stitch.
   *Done when:* the standard settings give the files of today, byte for
   byte.
2. **Borer.** Borer in and out for DST and similar files, from the
   public description. It is marked as a test until a borer sews it.
   *Done when:* a tester with a borer cuts clean holes in the right
   places.
3. **Recognition limits.** The user can set the limits for satin, fills
   and runs, and see the result before OK.
   *Done when:* the recognition bench does not get worse with the
   standard limits.
4. **Hoops with several positions.** Hoops that turn between two
   positions, and built-in hoops with several positions from public
   data.
   *Done when:* each position gets its marks and its file.
5. **Cut large designs.** Cut satin, lettering, cross stitch and
   imported stitches between hoopings, with an overlap.
   *Done when:* the parts agree within 0.3 mm at the cut.
6. **More files to write.** HUS and SEW first, then the other files that
   we read. Each one starts when a tester has a machine that needs it.
   *Done when:* a machine of a tester sews the file.

## P34. Artwork, rhinestones and cross stitch (M)

Complete the smaller work areas. Independent of the other phases. It can
fill a gap when a phase waits for a tester.

State: complete in software on 2026-12-28: Milestones 1 (ADR 0360, 0361),
2 (ADR 0362 to 0364), 3 (ADR 0365) and 4 (ADR 0366), with its audit in
`roadmap.md` ("Audit of P34"). Open: a cut on a real cutter with real stones,
and files of other programs. The plan of the phase is `p34-plan.md`.

1. **Artwork files.** Gradients in artwork. Open DXF as artwork, and
   SVGZ, PLT and CGM. Save PDF, EPS and DXF.
   *Done when:* the file opens in two other programs with the right
   size.
2. **Rhinestones.** More stone shapes, edit one stone of a run or fill,
   a work area, and a cutting file for each color.
   *Done when:* a test cut fits the stones.
3. **Rhinestone fonts.** Letters made for stones, in stone sizes from
   SS6 to SS16.
   *Done when:* no stones overlap at the listed heights.
4. **Cross stitch tools.** Circle, outline and flood fill, copy and
   mirror of a block, a color lock, and lettering on the grid.
   *Done when:* the chart shows each new stitch right.

## P35. 3D view on the graphics card (M)

Find out if the graphics card makes the 3D view better. Late, because
the view of today works on each computer and in the browser.

State: done (2026-12-28). After the trial (ADR 0370, `p35-trial-report.md`)
the owner decided: only the moving tilt view and its turntable. The graphics
card draws the tilt view while it moves, and the processor makes the picture at
rest and all pictures for files (ADR 0371). Open: the web version.

1. **Trial.** Draw the thread look of one large design on the graphics
   card, and compare the speed and the look.
   *Done when:* the owner sees both next to each other and decides.
2. **New view.** Only if the trial is clearly better: move the 3D view
   to the graphics card. The view of today stays for computers with no
   graphics card.
   *Done when:* both views show the same design.

## P36. Specialist machines (XL)

Sequins, beads, chenille and Schiffli. It has no fixed place. Each
milestone starts when a tester has the machine.

1. **Sequins.** Sequin runs, fills, patterns, flip sequins and shapes of
   the user, with DST sequin commands.
   *Done when:* the machine of the tester places the sequins right.
2. **Beads and mixed designs.** Beads with the tools of sequins, and
   both in one object.
   *Done when:* the machine of the tester sews the test design.
3. **Chenille.** Chain and moss stitch, needle height and stop codes for
   DST, from the public description.
   *Done when:* the machine of the tester changes the stitch type at the
   right places.
4. **Schiffli.** The stitch types and a repeat plan. The file format
   needs a public description, or a format that the machine also reads.
   *Done when:* the machine of the tester runs the file.

## Tests that need people and machines

- **The Topaz 20 and the Tajima TMEX-C1201 of the owner:** P25
  (swatches), P26 (empty stitches, needle out) and P29 (frame-out).
- **A tester with the equipment:** the borer (P33 M2), HUS and SEW files
  (P33 M6), a cutter for rhinestone templates (P34 M2), and all of P36.
- **People who read the script:** Greek, Cyrillic and Hebrew letters
  (P32 M3).
- **A shop:** the sheets and the order fields (P28).

## Decisions of the owner

1. The order of the phases. P28 can come first, because it needs no
   engine work.
2. Two designs side by side (P30 M6): the owner chose it on 2026-12-27.
3. The 3D view on the graphics card (P35): the owner chose the moving tilt
   view and its turntable only (2026-12-28).
4. Which special fonts come first (P32 M2). Each font is content that a
   person must look at.

## Not in this plan

| Feature | Why |
| --- | --- |
| CSD, VIP and the other closed machine files | No public description. `open-work.md` (section 6) has the list. |
| DHE files | No public description. |
| CDR and DWG artwork | Their makers publish no description. Save as SVG, PDF or DXF. |
| Stone-setting machines | No public file format. |
| A direct link to machines (cable, network) | No maker in our list publishes a protocol. For the Brother Skitch, see `open-work.md`. |
| A cloud library | It needs accounts and a paid server. |
| Scanner support | The operating system scans. |
| A graphics suite in the package | It is a paid product of another company; we make drawing tools. |
| Old embroidery disks | Obsolete. |

## Where each open feature is

The check of this table: each open feature of the review has a
milestone, but CSD files.

| Area | Feature | State | Milestone |
| --- | --- | --- | --- |
| Workspace and viewing | Two designs side by side | Done | P30 M6 |
| Workspace and viewing | Custom keyboard shortcuts | Done | P30 M1 |
| Workspace and viewing | Snapping | Done | P30 M2 |
| Workspace and viewing | 3D view drawn by the graphics card | Partly: the tilt view while it moves; the canvas stays with the processor (P35, ADR 0371) | — |
| Workspace and viewing | Program options | Done | P30 M2 |
| Threads, colors and previews | Your own thread charts | Done | P28 M6 |
| Threads, colors and previews | Names for color blocks | Done | P28 M1 |
| Threads, colors and previews | Design background | Done | P29 M1 |
| Threads, colors and previews | Design on a product | Done | P29 M2 |
| Threads, colors and previews | Thread use estimate | Done | P28 M6 |
| Threads, colors and previews | Run time on your machines | Done | P28 M6 |
| Drawing embroidery shapes | Library of basic shapes | Done | P30 M5 |
| Drawing embroidery shapes | Fixed-width columns | Partly (no rounded corners; ADR 0315) | P30 M5 |
| Drawing embroidery shapes | Join column sections with different stitch types while drawing | Done | P30 M5 |
| Drawing embroidery shapes | Fills with turning stitches | Partly (one column, so no parts; ADR 0261) | P25 M5 |
| Drawing embroidery shapes | Offsets and outlines | Done | P30 M5 |
| Stitch types and stitch control | Run stitch that shortens itself on tight curves | Done (2026-12-26) | P25 M1 |
| Stitch types and stitch control | Bean stitch | Done (2026-12-26) | P25 M1 |
| Stitch types and stitch control | Sculpture run | Done (2026-12-26) | P25 M1 |
| Stitch types and stitch control | Automatic satin density | Done (2026-12-26) | P25 M4 |
| Stitch types and stitch control | Repeat each satin stitch | Done (2026-12-26) | P25 M4 |
| Stitch types and stitch control | Short stitches inside curves | Done (2026-12-26) | P25 M4 |
| Stitch types and stitch control | Corner styles: mitre, cap and lap | Done (2026-12-26) | P25 M5 |
| Stitch types and stitch control | Fill row patterns | Done (2026-12-26) | P25 M3 |
| Stitch types and stitch control | Underlay | Done (2026-12-26) | P25 M2 |
| Stitch types and stitch control | Underlay by whole shape or by section | Done (2026-12-26) | P25 M2 |
| Stitch types and stitch control | Pull compensation | Done (2026-12-26) | P25 M3 |
| Decorative stitching | Pattern fills (program split) | Done (2026-12-27) | P31 M2 |
| Decorative stitching | Make your own split pattern from artwork | Done (2026-12-27) | P31 M2 |
| Decorative stitching | Carving stamps | Done (2026-12-27) | P31 M3 |
| Decorative stitching | Motif fills | Done (2026-12-27) | P31 M4 |
| Decorative stitching | Motif runs | Done (2026-12-27) | P31 M4 |
| Decorative stitching | Place a single motif with a click | Done (2026-12-27) | P31 M4 |
| Decorative stitching | 3D warp | Partly (no inward effect; ADR 0323) | P31 M4 |
| Decorative stitching | Contour fills | Done (2026-12-27) | P31 M5 |
| Decorative stitching | Offset, spiral, radial and maze fills | Done (2026-12-27) | P31 M1 |
| Decorative stitching | Curved fills (Florentine and liquid) | Done (2026-12-27) | P31 M5 |
| Decorative stitching | Hand-stitch effect | Done (2026-12-27) | P31 M6 |
| Decorative stitching | Jagged edges | Done (2026-12-27) | P31 M6 |
| Decorative stitching | Multi-color blends | Done (2026-12-27) | P31 M7 |
| Decorative stitching | Cording | Done (2026-12-27) | P31 M6 |
| Connectors and stitch editing | Tie-ins and tie-offs | Done (2026-12-26) | P25 M6 |
| Connectors and stitch editing | How objects connect | Done (2026-12-26) | P25 M6 |
| Connectors and stitch editing | Automatic branching | Done (2026-12-27) | P26 M5 |
| Connectors and stitch editing | Closest join | Done (2026-12-27) | P26 M4 |
| Connectors and stitch editing | Stops, trims and other machine functions | Done (2026-12-27) | P26 M1 |
| Connectors and stitch editing | Empty stitches and empty jumps | Done (2026-12-27) | P26 M2 |
| Connectors and stitch editing | Draw a path with the needle out (jumps only) | Done (2026-12-27) | P26 M2 |
| Connectors and stitch editing | Edit single stitches | Done (2026-12-27) | P26 M3 |
| Connectors and stitch editing | Stitch list | Done (2026-12-27) | P26 M3 |
| Connectors and stitch editing | Change density or size of raw stitches | Done (2026-12-27) | P26 M3 |
| Connectors and stitch editing | Place an object inside another object's sewing | Done (2026-12-27) | P26 M4 |
| Selecting, arranging and reshaping | Select by stitch type | Done (2026-12-27) | P26 M6 |
| Selecting, arranging and reshaping | Transform by a reference line | Done | P30 M3 |
| Selecting, arranging and reshaping | Duplicate and clone | Done | P30 M3 |
| Selecting, arranging and reshaping | Mirror, array, wreath and kaleidoscope | Done | P30 M4 |
| Selecting, arranging and reshaping | Change one object type into another | Done (2026-12-27) | P26 M6 |
| Artwork and automatic digitizing | Pictures as a backdrop | Done | P29 M1 |
| Artwork and automatic digitizing | Draw artwork | Done (2026-12-28) | P34 M1 |
| Artwork and automatic digitizing | Open artwork files | Done (2026-12-28) | P34 M1 |
| Artwork and automatic digitizing | Save artwork files | Done (2026-12-28) | P34 M1 |
| Lettering | Picker for symbols and special characters | Done | P27 M7 |
| Lettering | Flourishes at the ends of script words | Done | P27 M7 |
| Lettering | Letter spacing by number of letters | Done | P27 M1 |
| Lettering | Kerning | Done | P27 M1 |
| Lettering | Sew order of letters | Done | P27 M4 |
| Lettering | How letters join | Done | P27 M4 |
| Lettering | Slant, width and full justification | Done | P27 M1 |
| Lettering | Baselines | Done | P27 M2 |
| Lettering | Fit text to a fixed length | Done | P27 M2 |
| Lettering | Badge layout in one step | Done | P27 M3 |
| Lettering | Letters that stay upright on a curve or slope | Done | P27 M2 |
| Lettering | Edit single letters | Done | P27 M5 |
| Lettering | Letters with several colors | Done | P27 M5 |
| Lettering | Stitch types on lettering | Done | P27 M6 |
| Lettering | Embroidery fonts | Partly (Greek, Cyrillic and Hebrew are a test; ADR 0343) | P32 M2, P32 M3 |
| Lettering | Settings for converting fonts | Done (2026-12-27) | P32 M1 |
| Lettering | Correct a letter of a font | Done (2026-12-27) | P32 M1 |
| Lettering | Merge two fonts | Done (2026-12-27) | P32 M1 |
| Lettering | Monograms | Done (2026-12-27) | P32 M4 |
| Lettering | Team names | Done (2026-12-27) | P32 M5 |
| Lettering | Sheet of all names | Done (2026-12-27) | P32 M5 |
| Lettering | Alphabets made of designs (keyboard designs) | Done (2026-12-27) | P32 M6 |
| Lettering | Lettering kiosk | Done (2026-12-27) | P32 M6 |
| Appliqué | Settings of each appliqué step | Done | P29 M3 |
| Appliqué | Advanced appliqué | Done | P29 M5 |
| Appliqué | Move the hoop out to place fabric (frame-out) | Done (the test on a machine is open) | P29 M4 |
| Appliqué | Fabric in the preview | Done | P29 M2 |
| Appliqué | Print numbered pattern pieces at full size | Done | P29 M6 |
| Hoops | Hoops with several positions | Done | P33 M4 |
| Hoops | Split a large design over several hoopings | Done | P33 M5 |
| Machines and output | Machine file settings | Done | P33 M1 |
| Machines and output | Machine file types | Partly (HUS and SEW are a test, ADR 0335; four types are read only) | P33 M6 |
| Machines and output | File names for machines | Done | P28 M5 |
| Machines and output | Turn machine files back into objects | Done | P33 M3 |
| Machines and output | Write all files in one step | Done | P28 M5 |
| Machines and output | Save pictures of the design | Done | P28 M5 |
| Machines and output | Separate files for each decoration | Done | P28 M5 |
| Reports, orders and library | Report options | Done | P28 M2 |
| Reports, orders and library | Summary of all colorways | Done | P28 M3 |
| Reports, orders and library | Color films (one picture for each color) | Done | P28 M3 |
| Reports, orders and library | Barcodes | Done | P28 M2 |
| Reports, orders and library | Order details | Done | P28 M1 |
| Reports, orders and library | Design status | Done | P28 M1 |
| Reports, orders and library | Find designs by customer, order, due date or status | Done | P28 M4 |
| Reports, orders and library | Design details in the library | Done | P28 M4 |
| Rhinestones | Stone shapes and editing | Done (2026-12-28) | P34 M2 |
| Rhinestones | Rhinestone lettering | Done (2026-12-28) | P34 M3 |
| Rhinestones | Cutting templates | Done (2026-12-28) | P34 M2 |
| Cross stitch | Cross stitch drawing tools | Done (2026-12-28) | P34 M4 |
| Specialist machines | Cutting holes with a borer | Partly (a test) | P33 M2 |
| Specialist machines | Sequins | Waits for a machine | P36 M1 |
| Specialist machines | Beads | Waits for a machine | P36 M2 |
| Specialist machines | Mixed sequins and beads | Waits for a machine | P36 M2 |
| Specialist machines | Chenille | Waits for a machine | P36 M3 |
| Specialist machines | Schiffli | Waits for a machine | P36 M4 |
