# Open work

Date: 2026-12-28 (made current by the audit of the joined work and for the release v0.10.0) · Status:
Reference. One list of the work that is not finished: from the roadmap,
the plans of the phases, the audits and the inventory
(`docs/design/feature-inventory.md`). Work that is done is not in this
list: the roadmap has it (the table "Where we are", the releases and the
audits). The owner selects the work. Each audit makes this list current.

## Where the project is

The program is done in software for phases P1 to P14, P16, P17 (not
Milestone 3), P18 and P20 to P24, for Part 2 of P19 (the tutorials and
lessons) and for touch in the desktop program (ADR 0186). All of it is
in the release v0.9.0 (2026-12-24): P24 (the reports of 2026-12-09) and
the work after it (Border Trace, picture tools on logos, travel; ADR 0192
to 0214), each with its audit, were in v0.8.0 (2026-12-11), the work
after v0.8.0 (Make Letters Again, lettering from shapes for agents and
for Japanese text, the File menu on a narrow screen, the spacing of
satin columns at close rungs and the sew order of letters; ADR 0183
amendment, 0215 to 0222) with its audit was in v0.8.1 (2026-12-14), and
the work after v0.8.1 was in v0.8.2 (2026-12-15): the robustness pass
of the sketch engine (ADR 0224 to 0229,
`docs/design/sketch-robustness-plan.md`), drags that keep the far parts,
patterns that keep their copies, the keys of sketch mode and crossing
boxes (ADR 0230 to 0233), border traces and linked shapes that follow
each edit (ADR 0234) and the faster solver (ADR 0235), with its audit.
The work after v0.8.2 was in v0.8.3 (2026-12-17): the machine library and the Machine
list (ADR 0236, 0239), columns for holes (ADR 0240, 0245), the requests
of the testers (ADR 0241 to 0244), side panels in columns and icon bars
(ADR 0246), borders round sharp points (ADR 0247), the double-click on
the wheel (ADR 0248) and lettering that keeps its middle (ADR 0249), with
its audit (2026-12-17).
The work after v0.8.3 is the review of the whole project of 2026-12-21
(ADR 0250, 0251; "The work after v0.8.3" in the roadmap). It was in
v0.8.4 (2026-12-22). The work after v0.8.4 is the review of the windows (ADR 0253 to
0255), the lessons that help the user (ADR 0256) and their audit; it is
in v0.9.0. The work after v0.9.0 is P25 to P35, Part 1 of P19 and the web
version (P15, step 2), each with its audit; it is ready for v0.10.0 ("The
work after v0.9.0" in the roadmap).

What is open is mostly proof: the checks of the owner, tests with users,
and tests on other machines and systems. The owner checks the stitches
in the 3D view, which matches the sew-outs (the owner, 2026-12-07). Thus
a sew-out is extra proof: it does not stop other work.

## 1. Checks of the owner

| What | What to do | Where |
| --- | --- | --- |
| Touch in the desktop program | Released in v0.7.0; the check on a real screen is open. On a Windows touch screen, with fingers only: lettering, a drawn shape, pan and zoom, handles, a side panel, the machine file. Also the keyboard of the screen, a pen (since the audit of 2026-12-08, a pen does not change the program to the touch layout) and the pinch of a touchpad | `docs/design/touch-plan.md`, ADR 0186 |
| Agents through MCP | A test of `emb-cli mcp` with an agent of the owner (the four agent tests of P22 Milestone 9 are done) | ADR 0176, `docs/design/p22-plan.md` |
| P16: the product view | The eight exit tests: the cloth look, several placements, front and back, the approval PDF printed on A4 and Letter, each product, two-tone products, a photo of a shirt as a template, the turntable with the software renderer | "Audit of P16" in the roadmap |
| P18 part 2: the 3D view | Milestones 4 and 6: compare the view with photos. Milestone 8: check a design with the low light, the tilt view and a check view | "Audit of P18"; `docs/design/p18-view-m*-report.md` |
| P17 Milestone 1 | The update notice with a real release (a computer with an earlier version) | "Audit of P17" |
| Icon | The license of the logo (its maker and the owner) | ADR 0140 |
| Code signing | The SignPath Foundation did not accept the first application (2026-12-07): it accepts projects with more attention (stars and recognition). Apply again when the project has more. The README says that code signing is in progress and does not name the Foundation (the owner, 2026-12-24): put its sentence back before the application. The Microsoft Store signs its own package (ADR 0238): Milestone 1 of `docs/design/store-plan.md` is the Partner Center account of the owner | ADR 0062, 0238, `docs/design/code-signing-steps.md` |

## 2. Sew-outs (extra proof)

Each kit is made by its tool in the folder `out` (not in the repository).
Make a kit again before a sew-out if its fonts or the stitch engine
changed. All kits were made again on 2026-12-16, with
`tools/make-sewout-kit-p22.py` for the swatches of P22.

The owner asked which sew-outs are still needed (2026-12-16). The 3D
view shows the faults that a sew-out shows (the owner, 2026-12-07), so a
sew-out is needed only for what thread and fabric do and the view does
not show: thin strokes at small sizes (thread breaks, holes, letters
that are hard to read), long satin stitches, the pull and the puckers of
a large fill, stitches that sink in a knit, and the choices that the
owner makes by eye on fabric. The needed designs are in one folder,
numbered in the order to sew them:
`out/topaz20-sewout-2026-12-16` (VP3 for the Topaz 20, DST for the
Tajima, a worksheet and a picture of each).

The owner has the Tajima TMEX-C1201 for tests (2026-12-28). One kit has all
that a machine or fabric must show after P25 to P33, in the order to sew it:
`tools/make-sewout-kit-tajima.py` (it uses the tools of P25, P26 and P29 and
adds the decorative stitches of P31 and the special fonts of P32).

### Needed

| What to sew | What only thread shows | Kit |
| --- | --- | --- |
| The ten tuned fonts at their smallest size (P17 Milestone 5, P21) | Thin strokes: thread breaks, holes in the fabric, letters that are hard to read. The size ranges come from pictures | `out/p21-sewout/tuned` (the sheets `small`) |
| Satin letters at the largest size of their columns and 15 % above it, as fills (ADR 0120) | Long split satin stitches: are they loose? Is the change to fill letters at the right size? | `out/p17-sewout/large` |
| The ten fill fonts at their smallest size, and Slab Heavy Fill at 100 mm (ADR 0117) | The rough edge of a small fill letter; the puckers of a large fill | `out/p17-sewout/fill` (`embroidery-fonts-8`, `slab-heavy-fill large`) |
| The satin lean and the overlap of bands, on a knit and on a woven fabric (P22 Milestones 3 and 4) | Square stitches that sink in a knit; a gap or a ridge between bands. The values of the program come from pictures | `out/p22-sewout` |
| The seven small DST files of machine functions (P26 Milestone 2) | Does the Tajima sew empty stitches, take empty jumps and move with the needle out with no trim? | `tools/make-sewout-kit-p26.py` makes them with a checklist |
| The six small DST files of appliqué (P29 Milestones 3 and 4) | Does the Tajima move the frame out before each stop, and come back to the exact place? Do the covers hold the cut edge of the fabric? | `tools/make-sewout-kit-p29.py` makes them with a checklist |

### When the owner wants it (a choice by eye)

| What to sew | The choice | Kit |
| --- | --- | --- |
| Kanji crossings at 25 mm, and the two Japanese fonts at 20 mm (P20 Milestones 3 and 6) | Which stroke goes through at a crossing; which Japanese font looks better. Only if Japanese lettering is important to users | `out/p20-sewout` |
| The content families (P17 Milestone 8) | Do the pattern fills and stamps show at arm's length? | `out/p17-sewout/content` |
| The logo of lettering from shapes (P23) | The owner already looked at lettering from shapes in the program (2026-12-07) | `out/p23-sewout/logo` |
| Thin lettering on a towel with no topping (P18 part 2 Milestone 6) | Is the lettering lost in the pile as the 3D view shows it? | A design of the owner |

### Covered by the 3D view (no sew-out)

- The tuned fonts at their middle and largest sizes (the largest size is
  also on the sheets of `large`), the joints, the elbows, balls and
  counters, the kanji and the shaped text of P21; the tuned, routed and
  shaped sheets of P17 (the same sheets as P21, or the same checks); the
  sheets of P23 that compare the two ways: spikes, bulges, open corners,
  lumps and column ends show in the view.
- P18 part 1 Milestone 4 (the density at 150 % is measured: 0.89 to 1.14
  of the first size) and Milestones 6 and 7 (the round trips passed; the
  test in Ink/Stitch is in section 3).
- P18 part 2 Milestones 1 and 7: the owner compared the view with the
  sew-outs (2026-12-07): no large difference.
- P22 Milestone 3: the sheets of Milestone 4 are sheets of test swatches.

## 3. Tests that need other people, machines or systems

Friends of the owner use the program (2026-12-07): no fault that needed
a change, and F1 and the help search found the commands that they
looked for. The program starts on their PC, where v0.2.1 did not start
(the start test of v0.3 Stage 1 passed, owner, 2026-12-08). The set
tests below are still open.

| Kind | Test | Phase |
| --- | --- | --- |
| Users | A new user digitizes a two-color patch from a picture in less than 15 minutes, on Windows, macOS and Linux | P2, P10 |
| Users | Five test users do three set tasks with no help | P3 |
| Users | A new user finds three commands with F1 and the help search; a name on a towel in the kiosk in 5 minutes | P10 |
| Users | New users do the lessons of the program (P19 Part 2) | P19 |
| Users | Three new users complete the first tutorial and the patch lesson with no other help | P19 Part 1 Milestone 3 |
| Users | A new user finds five commands from the help with Show Me | P19 Part 1 Milestone 2 |
| Users | A professional tester finds ten tools by the names that the tester knows | P19 Part 1 Milestone 6 |
| Users | Twenty questions of testers each give a useful first answer (the questions of the test are ours) | P19 Part 1 Milestone 9 |
| Users | Three real sew-out problems: Help > Sew-out Problem finds the cause, and the corrected design sews better | P19 Part 1 Milestone 4 |
| Users | A screen reader; a review of the German, Spanish and Japanese texts by native speakers | P10 |
| Users | Five test users tell a photo of a sew-out from a picture of the 3D view | P18 part 2 |
| Testers' files | Three Ink/Stitch files of testers open with their objects, kinds and colors, and one sews | P18 Milestone 5 |
| Testers' files | EPS and AI files of other programs | P18 Milestone 8 |
| Machines | The cap design on the cap frame of the owner's Tajima, and the reports of professional testers. The files: the owner's Tajima TMEX-C1201 (12 needles) reads the files of the program as it should (the owner, 2026-12-16) | P17 Milestone 3 |
| Machines | Cap order on a cap frame (the Tajima above can do it); cutwork files on a cutwork machine | P11 |
| Machines | Sequins and beads; chenille and Schiffli (see section 4) | P9 Milestones 6 and 7 |
| Systems | The thumbnails of the file manager after an install on macOS and on Linux | P11 |
| Systems | The budgets of the 3D view on a small computer; the program on a computer with no graphics driver (software renderer) | P18 part 2 |
| Tools | A phone app reads the barcode of a printed worksheet; a cutter program opens a cutter file at its real size | P8 Milestone 7, P13 |
| Shop | The thread use against weighed spools | P11 |
| Shop | Quotes and run times of real orders, a printed sheet with its barcode, the spools to buy, with a shop tester | P13 |

## 4. Features that are not made

### Planned or proposed (the owner decides)

| Feature | State | Where |
| --- | --- | --- |
| The documented features that are open: 116 features in twelve phases, from settings of the stitches to specialist machines | P25 to P35 done in software (2026-12-28), P36 proposed | P25 to P36, `docs/design/parity-plan.md` |
| Windows: the program in the Microsoft Store (an MSIX package that the Store signs; the packages on GitHub stay as they are) | Accepted (2026-12-16): five milestones; Milestone 1 (the Partner Center account and the name) is the owner's | ADR 0238, `docs/design/store-plan.md` |
| The reports of 2026-12-09: the 3D view shows the sew-out (the outline and the heights), Convert to Satin with more than one column, Recognize Objects for machine files | Accepted (2026-12-09): Milestones 1 to 5 are done in software (the question after each save; the outline and the heights in the 3D view, ADR 0188; Convert to Satin with more columns, ADR 0189; Recognize Objects for machine files, ADR 0190); the reports of the first test are done (smooth shading, fans kept as stitches, Recognize Objects in the object menu, Merge Colors by areas, ADR 0191); the audit is done ("Audit of P24"); the testers compare the same files again | P24, `docs/design/p24-plan.md` |
| The help on the web: the website and the manuals (PDF) are made by one command and by a CI job that starts by hand, but they are not published | Made, not published: `web.yml` puts the folder in `target/web/help` before its upload (the owner decides), then `help::WEB_HELP` gets the address | P19, ADR 0387 |
| Videos with a voice of the lessons | The owner records them | P19, ADR 0388 |
| Lettering from shapes: make the letters again from the kept outlines after a change of the engine; the split for kana and kanji on shapes; a tool of the MCP server | Started (the owner's choice of 2026-12-14): Make Letters Again is done (Lettering tab and object menu, ADR 0215); the MCP server has the tools `lettering_from_shapes` and `make_letters_again` (the steps are in `emb_letter::shape_objects`, ADR 0216). Kana and kanji as shapes are measured (ADR 0217): the split changes little; the tuning of the ends makes 45 needle points out in 243 letters, and shapes have no character to leave it out; so the user says it: the check box **Japanese text** in Object Properties (and the flag `japanese` of the MCP tools) makes the letters with no tuning of the ends and the split with bridges where it has fewer faults (ADR 0218). Done in software | P23, `docs/design/p23-plan.md` |
| Letter shapes: the split of the outline into strokes (ADR 0152) for the scripts that it does not take yet (punctuation, Hangul, Arabic, Devanagari, Greek, Cyrillic) | Not made: each script needs a measure with the split first | P21, `docs/design/p21-plan.md` |
| Letter shapes in fonts: two strokes that go on to one edge with a narrow slot between them (the top of the M of a condensed font) leave an open corner. Shapes get a butt cut at the end of the slot (ADR 0206); the split of fonts does not | Not made: no font needs it. No font of the letter fault bench has such a slot (its M letters are clean to the eye). A survey on 2026-12-11 of 327 fonts with Latin letters (the fonts of a Windows computer and the source fonts of the program: 20,265 letters and digits, with Impact, and Bahnschrift also at its condensed widths) found 5 such slots, all in the digits of one font of math symbols (at most 1.1 % more covered with the cut). A change of the split of fonts makes all fonts again | ADR 0198, 0206 |
| Lettering: a trim between letters of small text whose gap is wider than **Trim gaps longer than** (1 mm; most gaps of the tester logos are 0.9 to 1.9 mm). Letters of shapes within 0.85 mm join the next letter with no trim (ADR 0207: 345 trims on the tester pictures, before 366) | Not made: a longer **Trim gaps longer than** for small text gives connectors that show (not the owner's choice on 2026-12-10) | ADR 0153, 0207 |
| Lettering of more than one line in a font: each line sews from its left end, so after a line the needle goes back across the design. A letter of one column sews the nearer way (ADR 0220), and the lines of lettering from shapes go back and forth (ADR 0221); a line of a font from the right needs the letters routed for that way (the font files have the routes from left to right) | Done for lettering from shapes; not made for fonts | ADR 0220, 0221 |
| Picture to Design: a word of one or two letters with no line of text of its color is not lettering (a monogram alone) | Not made: two hair strands of a drawing pass the same tests; the word sews as satins or a fill. Joined script is not lettering either, but it sews as routed columns of Convert to Satin, the same steps (ADR 0194) | ADR 0203 |
| Picture to Design: trims between the pieces of one color in a busy drawing (anime drawing of the testers: 77 of 93 trims, now that its line art sews as one network, ADR 0213, and a run of the route of a satin area can go along the edge of a sewn column, ADR 0214). Of the 67 trims between two areas of one color, only 3 have another area that could start within the trim distance of where the needle stops: an order of the areas does not help (a nearest-neighbor order of the areas gave 119 trims). Inside the routes of the satin areas, 11 of the 25 links that were trims have no way under the columns that sew later or along the edges of the sewn columns either (a wider beam search of the order gave at most 3 fewer in an area). A color order for hidden travel gave 124 of 130 trims with the look kept; fewer only where details or letters are not on top any more. Measured again with the tatami travel of ADR 0210: the order of the trial gives 81 of 93 trims only because the skin sews last and the eyes, the mouth and the shades of the face are holes in it; with each detail kept on top, 92 of 93 (on the other tester pictures, at most one trim fewer) | Not adopted (a trial on the branch `trial/travel-order`). A Finish check that compares the plan of another order is not made: one trim fewer is not worth a second stitch step (about 5 s on the drawing). No next idea: the other trims have no hidden way in the picture; fewer small areas or less detail (the Finish check of many trims) give fewer trims. Measured on 2026-12-11 | ADR 0082, 0199, 0208, 0209, 0213, 0214 |
| A smaller download: a help package, (the web version loads its embroidery fonts when it needs them, ADR 0392); help pictures with a palette of their colors (0.7 MB less) | Not made. Measured on 2026-11-27: link-time optimization is not worth its build time (5 % smaller with fat LTO, builds three times slower) | ADR 0162 |
| A bundled Ink/Stitch font | Needs a font with a license that permits it (the owner chose a test only) | P18 Milestone 6 |
| Send to the Brother Skitch PP1 over Bluetooth (see "Ideas from zigzag" below) | Only when a tester has a Skitch | — |
| A machine step that helps users find their machine in the longer Machine list (123 profiles): the brand first, a search field, a short list of the user's machines, a new machine of the user from a library machine | Done in software (2026-12-16): the Machine list has a search field, Your machines and a section for each brand; the first start asks for the brand, then the model; My Machines has Copy a Library Machine (ADR 0239). No wizard with many pages | ADR 0095, 0099, 0236, 0239 |

### Benched or shelved (the owner)

| Feature | State | Where |
| --- | --- | --- |
| The assistant | Benched | P10 Milestone 9 |
| Sequins and beads: sequin objects and lettering, sequin shapes and fixings, flip sequins, the sequin mode of DST | Waits for a tester with such a machine | P9 Milestone 6 |
| Chenille and Schiffli | Waits for a tester with such a machine and a public description of the format | P9 Milestone 7 |
| Embroidery fonts for Arabic and Devanagari (converted, routed, with a score) | Shelved (2026-11-19) | Lane 7 of the review of P17 |
| Clipart sets with more detail, by theme, as asset packages | Shelved (2026-11-19) | Lane 8 of the review of P17 |

### Ideas from zigzag

zigzag (`github.com/simpsoka/zigzag`, Apache-2.0) is an open-source
embroidery program. The comparison of 2026-11-25 became phase P22. One
idea is not in the phase:

- **Send to the Brother Skitch PP1 over Bluetooth.** Its protocol is in
  open-source code (Respira, Apache-2.0), so for this machine a protocol
  is public (see section 6, Connections). Only when a tester has a
  Skitch; Bluetooth on Linux also needs a C library (D-Bus).

## 5. Known limits

The audits found these and left them. The details are in the audits of
the roadmap.

### The web version (P15, 2026-12-28)

- The 3D surface and its tiles are made on the page, in steps. On a large
  design (120,000 stitches) some frames take 100 to 250 ms while the picture
  gets sharp. The first frames after the page starts are the longest: the
  browser compiles the program again to make it quick. Measured again in the
  review: 350 to 550 ms one time when a large design opens, 260 to 420 ms after
  a move in it, 390 ms for Recognize Objects in a large stitch file.
- All files that the browser keeps are in the memory of the page (ADR 0390).
  Some very large font files of the user take that memory at each start.
- A file that two tabs change in the same second: the last change stays.
- Firefox and Safari cannot write in a file of the user: each save is one more
  download.
- A browser keeps some keys for itself (Ctrl+N, Ctrl+T, Ctrl+W); a page cannot
  take them, but an app on the Home Screen or in its own window can.
- Chinese and Korean characters that JIS X 0208 does not have show as boxes in
  the windows of a page (ADR 0394).
- A print goes out as a PDF file, which the user prints.
- If the browser has no room, the design is only the file that Save gives; the
  backups stop until there is room.
- If no worker can start (an old browser, a strict extension), the page does the
  long work itself and does not answer while it goes on.
- The library shows the designs of the browser, not the folders of the
  computer.
- The test "copy and paste of objects" can fail in the WebKit of Playwright on
  Windows: its paste reads the clipboard of the computer, and it fails while a
  picture is there. The program gives the text to the browser in the copy event,
  as Safari wants it; copy and paste on a Mac is in the list of the owner.
- Playwright has no Safari. WebKit on Windows has no WebGPU, and its text input
  and touch are not those of an iPhone.
- 43 commands are off with all the designs of `tools/web-commands.mjs` (they
  need a stitch cursor, a picture, a tool in work or the clipboard). They are
  the same code as in the desktop program, but no test runs them in a page.
- Export Outlines and Cutter File ask for the type of the file in each save: a
  page does not remember the last one.

### Help and tutorials (P19 Part 1, 2026-12-28)

- Sew-out Problem knows the settings, not the fabric in the hoop: a cause
  that it shows can be right by its values and still not be the one of this
  sew-out. It says so, and it has the causes outside the design.
- The list of the changes (What Is New), the options, the glossary and the
  file formats have no picture: a picture there says no more than the text.
- The Japanese text of the manual (PDF) uses a font of the reader's
  computer; bold Japanese text shows in blue, because that font has one
  weight. The manual has the numbers of pages, not links to click.
- A lesson of a user has no pictures of its own and no Do It for Me.
- The website of the help is not published. Its search is checked with
  Node.js, and its pages in three browser engines, but not with a screen
  reader.
- The search corrects a typing error only in words with letters: a Japanese
  word needs its right characters. In a short word (three letters) it corrects
  nothing.
- The start design of the club crest has 5.6 layers of thread in one place
  (the limit is 5.0): it is of before P19, and three tutorials use
  it.

### Lettering control (P27)

- The column type and the fill type are for all the letters of a text, not
  for one letter (ADR 0295).
- Right to left has fewer trims than the text order over all the test words
  (4,899 and 5,002), but 43 of the 648 words have more, 27 of them by one:
  most are in script fonts (ADR 0294).
- Column types that are not a full satin have more trims, because no travel
  hides under them (ADR 0295).
- The length of a fit is for the letters: a flourish is outside of it (ADR
  0292, 0296).
- An object inside a text (or a color change) at the last stitch of a color:
  only the stitch plan knows that no stitch of that color comes after it, so
  the number of blocks of `Design::threads_in_a_row` can be one too high. The
  number of changes that a command takes away is right.
- The Sequence panel lists an object under its own thread, also when its
  first letters have another one (dots show its other threads).
- On the sharp end of an oval, the letters of a badge line get one space for
  all of them (ADR 0298).
- After a scale, a new layout can move letters by a small distance: the
  limits of a made bold, of a flourish and of a line near the center of an
  arc are in mm. A turn and a mirror change nothing.

### Faster daily work (P30)

- A copy of a monogram is letters and shapes in a group. The Monogram window
  does not know it as a monogram, as before with Duplicate.
- A column to one side has no object when the line turns tighter than half the
  width at its start or its end, or for longer than the column can go round
  (ADR 0315).
- A column along a shape of the library is narrower where the shape has no
  room. Sharp inner corners still get more layers of thread than a side, as for
  each satin column.
- Two designs side by side (ADR 0318, 0319): a job of the design in the other
  view (a new plan is not one) gives its result when that design is the active
  one. A drag that moves many objects of a design of 100,000 stitches takes
  about 40 ms for each frame, as with one design. A move between designs is
  one undo step in each design, not one for both. The link to a sketch and the
  original shapes of an appliqué do not go to another design, as with Paste.
- A merge of copies that has started runs to its end on its thread, also when
  the values change (ADR 0314).

### Fonts, monograms and names (P32)

- Greek, Cyrillic and Hebrew letters are a test until people who read them
  agree. The Hebrew fonts have no vowel points (ADR 0343).
- The letters of an appliqué font in two threads are two appliqués, each with
  its stops (ADR 0340).
- All in one design has one part, as before, with a hoop that has more than
  one position and with no hoop (ADR 0345).
- A monogram font has the forms of the letters A to Z. With another letter
  (Ä, a digit), the initials have the plain letters.
- The shadow fonts have about 25 trims in "HAMBURG" above the size of the fill
  letters (Poster Shadow and Retro Shadow at 40 mm): travel under a fill shows
  (ADR 0342).
- The letters of an appliqué font have a fabric color, and no fabric picture
  (ADR 0340).
- The lock of the kiosk does not close the system: the task manager and the
  files of the computer stay open to a person who can get to them (ADR 0347).

### Machine files (P33, second part)

- **Borer** (ADR 0334, a test): a tester with a borer must check the place of
  the holes with both ways of the offset, the change to the needle bar, and
  that the machine does not start its trimmer at the long jumps of a DST file.
  The program checks the moved cuts against the field of the hoop, not against
  the field of the frame of the machine.
- **Shortest stitch of the user** (ADR 0333): narrow satin and cut lines keep
  shorter stitches. The check names them; the fix does not remove them.
- The settings of a machine that the user deletes in version 0.9.0 stay in the
  settings file. They do nothing.
- **HUS and SEW** (ADR 0335, a test): no machine and no program of a maker has
  read a file. Not known: 12 values in the header of SEW (0 here), the jump
  from which a SEW machine trims, and if a machine wants back-references in the
  streams of HUS.
- `emb-cli` and the server for agents have no way to set the file settings of a
  machine: they use the standard ones of the library.
- A PES, PEC, JEF or SEW machine trims at the jumps: "No trims" is not possible
  there (ADR 0333).

### The moving tilt view on the graphics card (P35, ADR 0371)

- The moving picture is smoother than the one at rest (four rays for each pixel):
  small rough points come back when the view stops.
- A drag of the light (L) in the tilt view has the picture of the processor.
- For the first part of a second of a first move, the card is not ready: the
  view has half of the pixels, as before. The same after a large zoom.
- The web version has the picture of the processor. ADR 0371 says what it needs.
- On a small graphics card, a high design from near with large heights has a
  quarter of the pixels on each side while it moves.
- The Turntable of the product view is not a part of P35: it shows 24 ready
  pictures in steps of 15°.
- **The heights of a very dense design** (not from P35): with rows nearer than
  about 0.12 mm over a large area (`emb_render::stress::make(60_000)`) the heights
  grow with each row up to a limit of about 8 mm (`surface::PILE_MM`), but the
  real thread is about 1 to 5 mm high there. The cause is the lift of
  `surface::bend`: it can be higher than the highest point under the stitch, and
  the next row gets it too. A better lift changes the pictures of usual designs
  (up to a third of the height at a crossing), so it needs new snapshots and a
  look at them.

### Hoopings (P33, first part)

- The join overlap of a cut satin column has two layers of the column and
  of its underlay over its length (1 mm as standard): about 6 layers of
  thread, as a satin on a fill (ADR 0332).
- The part of a stitch object of a file in the later hooping starts its
  underlay at the cut, so a stitch or a tie of about 1 mm can lie on the
  satin of the earlier hooping.
- Cross stitch in the middle of three hoopings has a cut on two sides: on
  one of them the turn of each row goes along a cell side and shows.
- A puff column that is cut has its foam caps at the cut too.
- Export (one file with the name of the user) writes the plain design of a
  layout, with a warning that names Output Hoopings (ADR 0331).
- `emb-cli` knows only the built-in hoops: a layout with a hoop of the user
  is an error there.
- The centers of the fields of the built-in hoops with several positions
  come from the sizes and from symmetry (ADR 0331): a sew-out must prove
  them.

### Pictures and appliqué (P29)

- Two pieces of an appliqué that share a line have a cover each, so there are
  two covers on the line. Merge Fabric Pieces makes one piece of them; open
  edges (Partial appliqué) take one cover away (ADR 0305).
- The place where the frame goes out to is right only with the hoop of the
  design on the machine. The program and the help say so (ADR 0304).
- PES, PEC and VP3 files cannot have the move of the frame before a stop
  (ADR 0304). HUS and SEW files have jumps, but they do not have the move until a
  machine shows how it puts a design in the hoop.
- `emb-cli` knows only the built-in hoops: with a hoop of the user, the frame
  stays in the box of the design there.
- The letters of the garment sizes come from a standard for bodies, and the
  lengths are examples (ADR 0302).
- The pattern sheet shows the pieces from the front. There is no mirrored
  sheet to draw on the back of the fabric (ADR 0306).
- An older program opens a design with more pictures and leaves the new ones
  out; when it saves the design, they are gone (ADR 0281, 0300).
- A design file of before ADR 0307 keeps the place and the time of its
  backdrop photo until the user replaces the picture.
- A backup and a save write all pictures again. With hundreds of megabytes of
  pictures that takes some seconds (`p29_probe.rs` measures it).
- The Ink/Stitch writer gives an E stitch cover as a satin column with the E
  stitch method. Its stitches there were not compared with ours (ADR 0303).

### Letter shapes (after P21)

- The foot of a stem past a junction (Anton "a"): the middle line prunes
  it as a side branch; a second pass for lost strokes in all letters
  added more faults than it removed (ADR 0158).
- The serifs at the top of the stems of Geo Slab "M" (ADR 0160): the cut
  beside each stem meets the top edge at a small slant, and its moved end
  stays.
- Elbows that the cut of ADR 0159 does not find: an outer corner cut by a
  short edge that is not a side of a stroke (Fat Face Serif "7"), and an
  elbow that turns less than 80 degrees (the flag of Candy Sans "F").
- A dot with the shape of a "D" (the colon of Jazz Hand): the middle line
  goes to a corner, and the column skips a corner of the dot. The colon
  has a correction (ADR 0157).
- The size range of a converted font and the narrow measure of the score
  do not agree: the range allows 10 % of the length of the columns too
  narrow at its smallest size, and the score takes points for each part
  (ADR 0159).
- The parts of a stitch file: the width of a dense column with short
  stitches is often not found well (93.5 % of the measured columns of
  the corpus; the limit is 90 %). The rails could follow the needle
  points that are not short.
- The next remake of the fonts brings the stitch changes of ADR 0163 and
  ADR 0180. They were measured on 2026-11-26 and are not better or worse
  as a whole, so the fonts stay as they are until a change of the stroke
  finder, the tuning or the route makes them again.

### Japanese lettering (after P20)

- The kanji for names that are not jōyō kanji (the jinmeiyō kanji, about
  860) are not in the Japanese fonts.
- The あ of Zen Maru Gothic: a gap in its inner stroke (92.6 % covered).
  A letter correction (ADR 0112) or a change of the stroke finder.
- Two layers on more than 3 % of 9 characters of the reference set at
  10 mm and of 6 at the larger sizes: junctions of three or four strokes
  at a slant.
- Not in the phase: vertical text with the vertical forms of punctuation
  (the OpenType feature `vert`; stacked text exists), furigana, the
  stroke order of calligraphy, and tests with Chinese and Korean text.
- The jōyō kanji 籠 is in the set of the converter since 2026-12-21, but not
  yet in the two Japanese fonts of the package: put it in when they are made
  again for another reason (28 MB).

### Monograms

- At large sizes (the probe `probe_monogram_warnings` in
  `crates/emb-app/src/monogram.rs`, 64 cases, ADR 0180 and 0181), one
  case has build-up: the joint of the arm and the stem of "K" (JMK,
  Classic at 60 mm, towel: 6.0 layers on 4 mm², two satin columns on
  each other). The travel of 4 mm on the sewn rows of the fill letter "M"
  (JMK, Oval at 60 mm, cotton) is gone since ADR 0210 (run again on
  2026-12-21).

### Lettering from shapes and Convert (the audit of 2026-12-07)

- A word of only capitals and letters with descenders ("Egg") keeps the
  line of the descenders as its baseline: the boxes of its letters do not
  show which line is right (ADR 0182, amendment of 2026-12-11).

### The holes of shapes (2026-12-17)

- The column that closes a hole of a shape (ADR 0240) is not tuned: its
  ends can put rail points out of the outline (3 more in Anton on the
  bench of shapes), and a corner that a circle of 1.5 mm does not fit in
  stays open (2.6 mm² at the foot of the Anton "a").
- 12 letters of the embroidery fonts keep a hole after ADR 0245 (a
  circle of 1.5 mm fits in, at 25 mm). Smaller than before: the "W" of
  Slab Heavy (6.3 mm²), the "F" of Candy Sans, the "<" of Poppins, the
  "Ì" of Shrikhand, the "£" of Black Ops One, the "µ" of Bungee, the "¤"
  of Fira Sans, Saira Stencil One and Bookish Slab. Not changed: the "¤"
  of Round Sans (8.9 mm²) and the "µ" of Sansita (16.9 mm²), which the
  step does not close, and the "m" of Fat Face Serif (15.5 mm²), whose
  columns for the hole cost 4 trims (a fill with no hole is the other
  choice).
- The Japanese fonts keep the letters of before ADR 0245: only 5
  full-width signs of Noto Sans JP (【】Ｗｂｑ) change, and the package is
  28 MB. Take them at the next conversion of the package.
- Lettering from shapes and Convert to Satin make the columns for holes
  before the tuning of the ends (ADR 0240); the letters of fonts make them
  in it (ADR 0245), because the step before the tuning gave narrow
  columns to holes that the tuning closes (29 more trims in the fonts). A
  shape can still get such a column, and its larger cover can make a
  letter that was a fill into columns. Measure the shapes with the step
  only in the tuning (the audit of 2026-12-17).
- Lettering from shapes tunes each letter again in each join pass (the
  columns for holes made it slower); the tuned parts do not change with
  the joins, so they can be kept (the audit of 2026-12-17).

### Lessons and the Clipart search (the audit of 2026-11-26)

- The Japanese lesson asks for the font Noto Sans JP (the font of its
  test); a user with another Japanese font clicks **Skip** at that step.
- The search of the Clipart panel finds a translated name only as one
  part of the search text (words in English: each word).

### Units, touch and the Machine list (the audit of 2026-12-08)

- The sewn labels of the font test sheet follow the units, as the
  printed sheets do (`emb-cli font-sheet` gives mm).

### The reports of 2026-12-09 (the audit of P24)

- Convert to Satin makes a narrow stroke a narrow satin, not a run (the
  user asked for satin), and its travel runs are plain running objects.
- The 3D view: a satin of few stitches shows its steps; the quick
  pictures have a little more highlight than the tiles; the pictures of
  the file manager have no pull of the fabric.
- Recognize Objects can read the satins of a split pattern as rows.
- A file on a FAT32 stick has times in steps of 2 s: the contents decide
  if it changed.

### The work after P24 (the audit of 2026-12-11)

- Line art: a star of seven or more strokes whose middle is wider than
  the strokes can keep one trim in its center line (one stroke ends
  farther than a width from the other lines).
- Picture to Design: the search for lines of text compares each pair of
  letters (a page of 4,000 small letters: 0.6 s), and Stop waits for the
  end of a line of text (0.46 s for 120 letters).
- Shapes: a wide bridge that a shape gets through its rounded corners is
  not compared with the split without it; a letter of more than 8 parts
  does not count a join in the choice of its route (the join is left
  out later).
- A branching line keeps arrays for all the nodes of the object while it
  pairs its odd nodes (388 MB for 20,000 short lines with a star of 400
  arms).
- The progress window of Convert to Satin has no scene in the pictures
  of the windows (Lettering from Shapes and Make Letters Again have one
  since the audit of 2026-12-14). A Stop of Convert to Satin keeps the
  objects that the selected sketches made before the job.

### The work after v0.8.0 (the audit of 2026-12-14)

- The lines of lettering from shapes: a group with a line from right to
  left is compared with the whole group in reading order, not line by
  line, so one line with more trims keeps all its lines from left to
  right. Such a group is made two times (Make Letters Again takes up to
  twice the time).
- The walk of an underlay across a joint can still go over the part that
  is left out where the middle line of its column goes over it (two
  columns that cross): it is under the top stitches of its own column
  there (ADR 0222).

### The sketch robustness pass (2026-12-14)

- A point at the foot of a perpendicular, where the constraints allow
  one place only (case d of `docs/design/sketch-robustness-plan.md`),
  is a single solution at a turning point: the analysis gives 1 free
  motion and calls the distance repeated (ADR 0228).
- The conflict set of a large conflict takes one solve for each of its
  parts: about 130 ms for a chain of 32 lengths (ADR 0226). A group
  with more than 64 candidates gets the constraints that are not true,
  not the smallest set.
- The "Ported code" part of `data/licenses/THIRD-PARTY.txt` names
  SolidCraft only; the ports from pyembroidery and Ink/Stitch name their
  sources in their headers.
- A refused change is the slowest: the solves, the sub-steps of a value
  (ADR 0227) and the search for the conflict set (ADR 0226) all fail
  first. In the probe of 2026-12-15 after ADR 0235 (sketches of up to
  about 40 curves, a computer with 32 processors), a refusal took up to
  0.4 s (2.0 s before); with one processor the search takes about two
  times longer. A solve far from its solution takes 250 to 430 Newton
  steps (the line search cuts its long steps); a change of the steps
  needs its own measure (ADR 0235).
- The analysis can show a point fixed that a drag of less than 1 mm
  moves, in a sketch that is almost singular: the rank test (10⁻⁷ of
  the length of a row) counts a very small singular value as rank, and
  a second exact solution is near (435 in 1,000 seeds of the probe; ADR
  0228, audit). A looser test changes the colors of all sketches: it
  needs its own measure.
- A drag that takes a line through almost no length (its ends pass each
  other) keeps the line as the same line turned round (ADR 0229). The
  halfway check of a drag is not made where a line has no length
  halfway.
- Patterns (ADR 0231, audit): the ties do not copy the Coincident
  constraints of the source; a large pattern (400 places of 20 curves)
  takes long to make once, as each new id looks through the sketch
  (`take_id`).

### Links that follow each edit (2026-12-15)

- A border trace does not cut linked objects under its traced objects
  (objects made from a sketch, pieces of linked shapes): it skips them,
  so its border or gap lies over them (ADR 0234). To cut them, the trace
  must write into the record of the other link.
- The outlines of Offsets are plain objects: they do not follow a change
  of their objects.
- A traced object with no area leaves its trace with no border until
  the area comes back (ADR 0234).
- A change of the shape of a piece by hand does not stay: the next make
  of its record makes the piece again from its original (ADR 0026). The
  probe of random edits finds only this (and an undo to such a design).

### Stitch control (P25, 2026-12-26)

- The travel of a fill of columns crosses parts that are sewn where there is
  no better way with no more trims, and in very large fills (the limit of
  the work, ADR 0261). A fill with an overlap, a
  travel margin or an own angle of its parts gets the trim (ADR 0261).
- The travel of a fill along its edge, 0.3 mm inside, lies on top of the
  turns of rows that are sewn. The measure of design info does not count it,
  but a thin line can be seen in the 3D view (ADR 0167, ADR 0210).
- Lettering that is turned or mirrored: a later change of its settings
  applies the turn to the angle of its fills again (seen in the code in the
  audit of P25, not tested; it is older than P25).
- A turning fill is one column: it has no parts, no overlap and no travel
  (ADR 0261). A shape that needs two columns is two objects.
- A satin column keeps no middle line, so its corners do not change later;
  a line with a width does that (ADR 0261).
- Ink/Stitch files have no place for the offset list, the random rows, the
  underlay for each section, the repeats of satin, the corner limits and the
  number and length of lock stitches. The writer names what it leaves out.
- The lock stitches that Fix Stitches adds to machine files are the standard
  ones (ADR 0262).

### Machine functions and stitch editing (P26, 2026-12-27)

- A machine that trims at a number of jumps can trim on a path with the
  needle out, and PES and PEC machines always do. VP3 files have the path as
  one straight move. The export says so (ADR 0282).
- A JEF file cannot have a trim at one stitch (ADR 0282).
- Empty jumps do not come back from a machine file, and the empty stitches of
  a file go when it opens: a stitch object has no second needle point in the
  same hole (ADR 0282).
- Ink/Stitch files have no functions at a stitch and no objects in objects:
  the writer names them, and such an object sews at its place in the list.
- The way to an object inside another one, and back, can show where neither
  of the two covers it, up to 12 mm (ADR 0284).
- Branching: fills whose rows are curves (contour, circular and others) do
  not end at a given place, so a trim can stay after them. In about 1 of 100
  random trees one or two trims stay. The message tells how many (ADR 0285).
- Branching does not follow a later change of the shapes: use it again (ADR
  0285).
- A column of bands is a group of columns: Branching joins them as single
  columns.
- Branching and Redwork leave an object out when another object that is not
  selected lies between it and the others (ADR 0285).
- Merge Colors and Quicker to Sew (`emb_model::sequence`) look at the thread of
  each object only, not at its color changes or at the objects inside it.
- A PES or PEC file has a needle point at the end of a path with the needle
  out when a stop or a color change comes right after it (ADR 0282).

### The machine library (2026-12-16)

- Melco (16 needles) and ZSK (18 needles) have no profile: a profile has
  at most 15 needles (the codes of U01, ADR 0063). Their pages give the
  needles, the field, the speed and the files (Melco: EXP and DST; ZSK:
  DST, DSB, EXP and others).
- SWF has no profile: no page of the maker could be read.
- The profiles of the multi-needle brands have the full field 360 x 500
  mm upright, but Tajima gives "D 360 × W 500" and Ricoma "19.7" x 14.2""
  (wide). The owner's Tajima can show the side. A change of that hoop
  changes the designs saved on it, so it waits for the check.
- The cap frames of the Brother PR machines are not in the library (the
  pages give no field).
- Values marked UNVERIFIED in `data/machines.toml`: most speeds of the
  machines with no speed on the maker page, some formats (Janome Memory
  Craft 9850, Skyline S9 and 14000, the Elna machines, the DESIGNER EPIC 2
  and SAPPHIRE 85), the mm of the Brother 7 x 12 and 8 x 14 in fields (a
  dealer).

### Shop, orders and the library (the audit of P28)

- An older version of the program drops the new order fields, the status,
  the tags and the names of the color blocks when it saves a file. The
  version number of the file did not change.
- The details of a machine file are in the library, by the path of the
  file: a file that moves or gets a new name loses them (ADR 0273).
- The designs in a zip file can be read, not changed. Archives with a
  password and zip64 archives are not read (ADR 0274).
- `emb-cli` has no company, no logo and no choice of sections, and uses
  the standard part of the bobbin thread.
- Compare Machines counts the stitches of the design as it is. It makes
  no new plan with the trims of each machine (ADR 0278).
- The Thread Charts window has no undo. A chart with no threads is not
  saved: the threads of its file come back at the next start (the window
  says it). A GIMP palette keeps the names and the colors, not the kind
  and the weight (ADR 0277).
- Send to USB replaces a file with the same name and says it after that
  (ADR 0036). `emb-cli output` writes over machine files; only the project
  of another design stays (ADR 0250).
- A picture of an area has at most 8,192 pixels on a side.
- A count of more than six digits in the table of colors and sizes stands
  close to the next one.

- The key that a system or a text field needs (Ctrl+C in a field, Alt+F4)
  cannot run another command (ADR 0310).
- Snap in one direction works on the directions of the screen. The marks of
  the snap to objects do not say that only one direction holds (ADR 0311).
- Machine files, sheets and messages count from the hoop center, also with a
  moved ruler zero (ADR 0311).
- A copy of an appliqué does not keep the record of Back to Original (ADR
  0313).
- Copies that merge: only fills, lines and columns of one object with its own
  copies join. A fill that turns, and other kinds, stay copies (ADR 0314).
- A column to one side does not follow a turn that is tighter than its width:
  it cuts the corner (ADR 0315).
- The sections of a line are objects of a group. When the user reshapes one,
  the next one does not follow (ADR 0315).
- Lines beside a satin column go beside its middle line (ADR 0317).

### Decorative stitching (the audit of P31)

- The handles of Pattern Layout are for one object, or for all layers of one
  blend (ADR 0320, ADR 0329).
- The density of a blend starts again in each piece of a linked cut
  (ADR 0329).
- The pieces of a fill in a linked Divide get the settings of the first piece
  when the link makes them again (from before P31; the pieces of a column keep
  their own, ADR 0329).
- With another angle, spacing or shape for one layer of a blend, the rows of the
  layers do not fit together any more (ADR 0327).
- A blend of a contour fill comes together in points: the thread is thick
  there, as in a contour fill of one color (ADR 0327).
- In a blend of guided, Florentine, column or flexi split fills, up to about
  10 mm of travel can show in a shape with a hole or with points: a layer has
  open rows, and no way under later rows is there (ADR 0329).
- The rows of a motif fill are some millimeters apart, and their grid does not
  turn with the shape. So a blend of motifs can move by one or two rows in a
  turn (ADR 0329).
- The guided fills without even density can have several layers of thread
  between lines that come together or that are long arcs. They sew as before;
  the even density is the way out (ADR 0324, ADR 0329).
- A cord wider than about 8 mm with its zigzag is not possible: a stitch over
  it would be longer than the longest stitch of the machine. With a wide
  cord and a wide spacing of the zigzag, a stitch can be cut on the cord
  (ADR 0326).
- Ink/Stitch has no shared rows, stamps, cords, hand looks and pattern
  layouts. The writer says for each object what does not fit.
- Sew-outs of the pattern fills, the stamps, the cord and the blends are not
  made yet.

### Artwork, rhinestones and cross stitch (the audit of P34)

- A gradient of an EPS file comes in as one color. DXF and EMF files have no
  gradients. A round gradient has one color as stitches (ADR 0360).
- The size of a DXF file was checked in one other program. A second one shows
  the right shapes, but fits them to its page. The look of an EPS file was not
  checked in another program (ADR 0361).
- PLT and CGM files were tested with files that we made ourselves (ADR 0361).
- Drops and triangles all stand the same way. They do not turn in each second
  row to save room (ADR 0362).
- A template larger than the work area of the cutter gives a warning. The
  program does not cut the template into parts (ADR 0364).
- The letters for stones are Latin letters, numbers and signs. A line of them
  can turn, but it does not follow an arc (ADR 0365).
- The text on the cross-stitch grid has one font of 5 × 7 dots (ADR 0366).
- A stone that the user puts over another one makes "Remove overlaps" go off
  when To Single Stones changes its object. Else the stone was lost.
- A template that needs more than 500 sheets of paper has only its key page in
  the PDF.
- A template was not cut on a real cutter, and the letters were not made in
  real stones.
- With 20,000 stones that are not round, or with all of 20,000 stones selected, a
  frame takes 0.02 to 0.08 s. On a chart of 200 × 200 cells, a stroke of the
  brush over 30 cells takes 0.4 s (a release build).
- A PLT file with a scale and no paper size gets a message, but the program
  cannot know its size. Only the first page of a PLT file comes in.
- A fill of stones with no changes lays its rows from a fixed place on the
  canvas, and its rings from a corner of the outline (as in version 0.9.0). So a
  moved or turned copy can have some other stones, or one more.
- A script that sets a name that the settings do not have gets no error: the
  name does nothing (as before P34, for each kind of object).

## 6. Not planned

These have no public description, or the owner decided against them.
The inventory has a note for each.

- **Formats:** VIP and CSD (home); CND, PCH, ART, JAN, GNC and INP
  (condensed formats); EBD, VEP, DSN, PMU, PUM, SAS, MST and ARX
  (industrial); YNG and the other formats of stone-setting machines; DHE
  and the other multi-decoration formats; CDR artwork (a message says to
  save as SVG, PDF or EPS); the native format of the reference product.
  More formats to write only when a tester has a machine that needs one.
- **Machine functions:** nothing. Empty stitches and empty jumps are done
  (P26). The borer is done as a test for DST, TBF and U01 (ADR 0334): no
  public description has a code for it, so it is a color block on the needle
  bar of the borer. Other formats wait for a public description.
- **Connections:** sending to machines over a network (no maker publishes
  a protocol; for the Brother Skitch, see "Ideas from zigzag"), the
  scanner (the operating system scans), the runtime setup of a machine.
- **Workspace:** more than two designs side by side (two are done, ADR
  0318) and toolbars (the split view, the views, the ribbon and the quick access buttons do the
  job); WMF export (EMF and SVG do the job).
