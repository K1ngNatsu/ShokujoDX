---
id: whats-new
title: What is new
group: start
keywords: new, changes, version, update, release, upgrade, news, latest, check for updates, new version
---
# What is new

This topic lists the changes of each version, the newest first.
**Help > What Is New** opens it. After an update, the start page has a
link to it.

## Version 0.10.1

This is a small version. Your designs sew as in version 0.10.0.

**All extra fonts in one file.** The page of the program has
`shokujodx-fonts-all.zip` now: the 50 fonts of all the font packages, for one
import with **File > My Assets > Import a package**. Each package is there on
its own too. The fonts did not change: with all packages of version 0.10.0, you
do not need the file.

**DST files with stops.** The number of colors at the start of a DST file now
also counts the stops, because a DST file writes a stop as a color change.
Version 0.10.0 does this too, but its list of changes did not say it. The
stitches are the same. If your machine shows a list of colors, a design with
a stop has one more entry for each stop.

**The help is on the web.** **On the Web** in the help window opens the same
topic in your browser.

## Version 0.10.0

This is the largest version until now: many more settings for stitches,
letters and files, and the program now also runs in a browser. Designs that
you made before sew as before.

**In your browser.** ShokujoDX works as a page on a computer, a tablet or a
phone, with no install. It makes the same stitches, and your designs stay on
your device. See [The web version](web-version).

**Control of the stitches.** You can set the underlay layers, the rows and the
ends of a fill, the corners, the lock stitches and the way that objects
connect. A run can take shorter stitches on tight curves, and a bean stitch
sews from 3 to 9 times. See [Stitch types](stitch-types).

**Change the sewing at one stitch.** **Stitches > At the Stitch Cursor** puts a
stop, a trim, a color change, empty stitches or a move with the needle out at
the place that you choose. **Branching** also joins columns and fills, and an
object can sew inside another one.

**Patterns and decoration.** Make split patterns, stamps and motifs from your
own shapes, blend up to eight colors in one shape, and fill between two lines.
**Digitize > Shape Library** has ready shapes, and **Section Line** changes the
stitch while you draw.

**Lettering.** Fit a text to a fixed length, put it round an oval, make a badge
in one step, give letters their own colors, and add flourishes. There are new
font packages: outline, two-color, foam, appliqué and monogram fonts. Greek,
Cyrillic and Hebrew are a test. See [Lettering](lettering).

**Appliqué.** Show your own fabric in the design, set each step, and print the
pieces at full size. A machine that can do it moves the frame out to you.

**Rhinestones and cross stitch.** Stones have ten shapes and two fonts of their
own. Move or delete single stones, and save the cutting template as SVG, DXF
or PDF. Cross stitch has shapes, fill, text, copy and mirror, and locked
colors.

**Artwork.** Draw with gradients. Import also opens DXF, PLT and CGM files, and
**Output > Export Outlines** writes SVG, PDF, EPS, DXF and EMF.

**Your work space.** See two designs side by side and drag objects from one to
the other. **Help > Change Shortcuts** gives each command the key that you
want. Copy with a drag, and see an arrangement before you make it. The tilted
3D view moves smoothly on the graphics card.

**For the shop.** Put your company and logo on the sheets, keep the details and
the status of an order, and find designs by them. **Output Design** keeps
profiles, and **Output > Output Now** makes the files again with one click.
The hoopings of a large design can also cut satin and lettering.

**Help that shows you.** **Show Me** opens the place of a command. **Help >
Samples** has a small design for each stitch type. **Help > Sew-out Problem**
finds the cause of a bad sew-out and can correct the design. There are six new
tutorials, and you can write your own lessons.

**Before you use these at work.** The files for HUS, SEW and a borer are a
test, because no machine has read them yet. The empty stitches, the moves with
the needle out and the frame-out need a test on your machine. Sew each new
design on scrap fabric first.

**Older versions.** A design that uses a new setting that changes the stitches
does not open in version 0.9.0. A design with no new setting does.

## Version 0.9.0

Many commands have a new place in this version, and the lessons help you
more. Your designs and settings stay as they are.

**The ribbon follows your work.** The tabs are now **Digitize**,
**Stitches**, **Lettering**, **Artwork**, **Specialty**, **Edit**,
**Arrange**, **Color**, **Hoop**, **View**, **Output** and **Help**. The
stitch types are on **Stitches**, the machine and the hoop are on **Hoop**,
and all that leaves the program is on **Output**. **Export**, **Send to
USB** and the search show at the top right in each tab.

**You do not find a command?** The search at the top right knows everyday
words, the earlier names of the commands, the machines, the hoops and the
settings. The tooltip of a gray button says what to do first. See [Questions
and problems](troubleshooting).

**New names.** Shape is **Fill Shape**, Column C is **Fixed-Width
Column**, Manual is **Single Stitches**, Complex Fill is **Fill with
Holes**, Guide Line is **Bend Rows** and Guide Lines is **Follow Lines**.
Add Border, Borders and Border Trace are one command, **Border**.
**Import** is one command for each kind of file.

**Lessons that help you.** A click near a mark counts, and a click far
from it changes nothing. When you are quicker than the lesson, it comes
along. **Do It for Me** does a step and shows where it clicks, **Put It
Right** mends a mistake, and **◀ Back** takes the design back too. The
lessons change only their own designs, your machine and your hoop come
back at the end, and the texts are in German, Spanish and Japanese. See [All
tutorials](tutorials).

**Clicks that do what you expect.** A click on a color opens one color box
with the threads of the design, a search in the thread chart and a free
color. A double-click on a shape opens its nodes. You can type X, Y, W and
H under the ribbon. **Lettering** opens its window at once: type the text,
then click where it goes, or drag a box to set the height too.

**One look for all windows.** The main button of a window is blue, and
its name says what it does. The options have pages, **Output Design** has
presets for your machine, for the shop and for the customer, the list of
fonts shows each font in its own letters, and the start page has large
cards.

**Stitches.** **Swap Sides** on a satin with bands put the underlay on
top; now the bands keep their sew order. A satin with a lean that sews
from its other end now leans as you drew it. The bands of a closed satin
close. The machine files that you made before do not change: open the
design and output it again.

**Files.** Some spot colors of a PDF were white; now they have their color. The
speed in a U01 file is right from the first stitch.

**Scripts and agents.** `emb-cli output`, `emb-cli script --out` and the
tools for agents do not write over the project file of another design. With
`--replace` the commands of `emb-cli` do it.

## Version 0.8.4

This version has no large new function. It has the fixes of a review of
the whole program: work that stays, stitches that are right, and files
that open.

**Your work stays.** A save writes a new file first and then puts it in
the place of the old one: a full disk or a power cut in the middle of a
save no longer leaves a cut project. A minimized window makes its
backups too, and when you close it, your changes that are not saved
stay. If the program cannot read a settings, hoop or machine file, it
keeps a copy of the file and tells you, and the parts of the settings
that are right stay.

**No design over another design.** **Output Design** no longer writes a
project file over the project file of another design with the same name:
the window tells you, and **Replace that design** permits it. The batch
output gives such a file a name with "(2)". A window that was open when
you changed to another design tab no longer changes an object of that
design.

**Stitches.** A fill with **Pull compensation** could get a trim after
each row; now its rows go on with no trim. A closed satin column sews
all its sides, a satin with **Auto jump** has all its stitches, and an
appliqué with no tack-down stops for its fabric. The machine files that
you made before do not change: open the design and output it again.

**Sheets with long lists.** The approval sheet, the quote, the hooping
sheet, the worksheet and the key of the cross stitch chart go on to more
pages. Before, a long list ran over the lines to sign or off the page.

**Files.** Damaged or very deep files (EPS, PDF, EMF, WMF, SVG, HUS, U01
and others) give a message and no longer stop the program. PDF artwork
comes in with its spot colors and with its pages turned as they say. The
colors of an XXX file after a stop are right, and so are the needles of
a TBF or U01 file made from a stitch file. The import of a DXF drawing
says which parts it does not read.

**Faster.** Large designs and long lists are faster: the travel search,
**Print Preview**, the checks, **Clean Up**, **Simplify**, a large
selection, the list of fonts, repeats and the drags in a sketch.

**The 3D view.** A new fabric shows at once in the 3D view, and the
thread kind and weight stay in the stitch player and with a filter.

**Sketch mode.** **Extend** and **Delete Constraints** keep the origin
in its place, a value that is refused keeps its expression, and a fillet
keeps the dimension of its line.

**Lettering.** Text with accents that you copy from a Mac finds its
letters. A short name after a long name in a list of names has its full
height again. The names of the monogram templates are in the language of
the program.

**Panels.** The titles of pinned panels fit in their column. Where they
do not, a panel that is not in front shows only its icon.

**Scripts and agents.** A script can no longer wait, load modules or use
`curry`, and it has limits for its threads, names and notes, so that a
script with an error does not stop the program. For agents, the tools
`save_design` and `export` do not write over a file that another program
changed, but with `overwrite`.

## Version 0.8.3

**No holes in large lettering from shapes.** Lettering from shapes and
**Convert to Satin** gave no stitches to some holes between two columns
of a large shape, and the fabric showed. A word in a script whose
letters touch is one shape, and the hole was a small part of it. Now
each part that the columns do not cover and that a circle of 1.5 mm
fits in gets its own column. To close the holes of lettering that you
made before, select it and click **Lettering > Make Letters Again**.

**No holes in letters of fonts.** Some letters of 75 embroidery fonts
had parts with no stitches between their columns, as large lettering
from shapes had: for example the foot of the "a" of Anton, the "W" of
Slab Heavy, the "M" and "N" of Shrikhand and Zilla Slab, the bowl of
the "¶" and a spoke of the "¤" of many fonts. Now these parts get
columns, in the embroidery fonts of the program and of the font
packages, and in lettering in TrueType fonts. The font packages of this
version have the new letters: import them again.

**Borders round sharp points.** A satin border of **Border Trace** round
a shape with a sharp point (less than about 30°), or round a triangle,
had its stitches along the edges, with spikes at the point. Now the
border sews across its width on all sides, and its stitches turn round
the point and round each corner, as the borders of other shapes. A
border also turns its stitches at its first corner, as at the others.

**Edit several objects at once.** With more objects selected, Object
Properties shows the stitch settings of the first object of a kind, and
a change goes to all the selected objects of that kind. Each object
keeps its other settings. **Stitch type** makes the selected objects
again as fills, satin columns or outlines.

**The mouse wheel on number fields.** Turn the wheel on a number field
or a slider to change it by one step (**Shift**: smaller steps). A scroll
of a panel goes on over the fields. **Options > Number fields** turns it
off.

**A double-click on the wheel shows the design.** A double-click on the
mouse wheel shows all of the design, as large as it fits, and no longer
the hoop. **Home** still shows the hoop and all of the design.
**View > Zoom to Design** does the same as the double-click.

**Lettering keeps its middle.** A change of the font, the height, the
letter spacing, the kerning, **Bold** or **Italic** keeps the middle of
the text in its place: the text gets larger or smaller at its two ends,
and no longer only at its right end. This is also so for a font or a
height of the **Lettering** window and for a font of **Lettering >
Fonts**. A change of the text keeps the start of the text in its place.

**The design turns with the hoop.** **Turn Hoop Left** and **Turn Hoop
Right** turn the design with the hoop, and the machine file stays the
same. To turn the hoop alone (a design on a slant), clear **Turn the
design with the hoop** in **Hoop Options**.

**The sew order.** Double-click the number of an object in the Sequence
panel and type its new place. During a drag, the list scrolls at its top
and bottom edges.

**More machines.** The machine library has 123 machines, 82 more than
before: Brother, Baby Lock, Janome, Elna, Bernina, bernette, Husqvarna
Viking, Pfaff, Singer, Tajima (the SAI and the TMEX-C1201) and Ricoma.
The values come from the pages of the makers. The fields of the
multi-needle machines are wide, as the makers give them. See [Machines and
hoops](machines-and-hoops).

**The Machine list finds the machine.** Type a part of the brand or the
name in the **Search** field at the top of the **Machine** list, for
example PE800. With no text, the list shows **Your machines** first (the
machine of the first start, the machines that you picked last and your
own machines), then a section for each brand. The tooltip of a machine
gives its file formats, its largest hoop and its needles. The first
start asks for the brand, then the model. **Copy a Library Machine…**
(**Design > My Machines**) starts your own machine from a machine of the
library.

**Smaller changes.** The warnings in the status bar open the Design info
panel at its warnings. On Linux with Wayland, the endless pan works: the
pointer stops at the edge of the canvas, and the view keeps moving with
the mouse.

**A new layout of the panels.** Sequence is a column at the left of the
canvas, and Object Properties a column at its right, each at the full
height. The other panels are icons on bars at the edges of the window: a
click opens a panel over the canvas, and its pin keeps it next to the
canvas. Object Properties shows the stitch settings first. Each part of
it folds, and Position and size is folded at the start (the property bar
has the same fields). The Sequence panel has compact rows for long lists.
See [Options](options).

## Version 0.8.2

**Sketches that stay whole.** A change that the constraints of a sketch
do not let it have changes nothing: the sketch stays as it was, and the
message names the constraints that cannot all be true with the change.
Before, such a change could leave the sketch half solved, make a line a
point or move a part far away. A new value of a dimension keeps the
shape on its side: a triangle or a fillet does not turn over, and a
value that only turns the shape over is refused. A drag stops where the
constraints do not let the points go further, and does not jump to
another shape. A part that can turn is shown free also at the end of
its turn (before, a line at that place was shown fixed).

**Drags that keep the shape.** A drag of a corner of a rectangle with
few constraints moves its two sides, and the far sides stay where they
are: the rectangle does not turn and get thin. Lines keep their
direction, and circles and arcs keep their center and radius, as far as
the drag lets them.

**Patterns that follow.** **Rectangular Pattern** and **Circular
Pattern** open a window: click the curves to copy and the center (or a
line for a direction) on the canvas, set the count, the angle or the
spacing, and see the copies in purple before you click **OK**. With
**Associative** on, the copies follow the curves that you copied: change
or drag them, and the copies follow. Trim, Extend, Split, Fillet and
Chamfer of a copied curve go into the copies too. **Edit Pattern** in
the right-click menu of a copy (or **Edit** in the Properties panel)
changes the count, the angle or the spacing later, and **Delete
Pattern** removes the copies. A pattern whose copies are on top of each
other is refused. See [Sketches](sketch).

**Keys and boxes in sketch mode.** In sketch mode, a letter chooses a
command of the Sketch tab: **L** Line, **R** Rectangle, **C** Circle,
**D** Dimension, **T** Trim and more (the tooltip of a button shows its
key). **Sketch Keys** (Constrain panel) gives each command the letter or
digit that you want. A box dragged to the left (green and dashed) also
selects the parts that it touches, as out of sketch mode. See
[Sketches](sketch).

**Border traces that follow.** **Artwork > Border Trace** takes objects
made from a sketch and linked shapes, and the border follows a change of
the dimensions of the sketch and a node edit at once. When another
object comes under the border (you move it, change its shape or put it
before the traced objects in the sew order), the trace cuts it at once.
A border that you move in the sew order stays there, and a column
border that you change to a run and back to a column gets its column
settings back. A linked shape (Flatten, Divide and Remove overlaps with
**Keep linked**) follows a change of the sew order. See [Arranging and the
sew order](arranging).

**Faster.** Sketches solve about two and a half times faster, so the
drags of large sketches are smoother. A refused change of a large sketch
takes less than half a second (up to two seconds before).

**Fixes.** When a border trace or a linked shape was made again, a
piece or a border that you deleted came back, an object all under the
cut came back on top of the design, and the pieces lost their group,
name and lock. Now they stay as you left them, and the border keeps the
thread and the lock that you gave it. **Trim** in a sketch no longer
leaves a line of almost no length where it cuts very near the end of a
line.

## Version 0.8.1

**Make the letters of a logo again.** Lettering from shapes keeps the
letters of the version that made it. **Lettering > Make Letters Again**
makes them with the engine of this version (fewer trims between letters
that are near each other, better joints), and keeps their places, their
settings and the changes of single letters. Agents can do both through
`emb-cli mcp` (the tools lettering_from_shapes and make_letters_again).
For a Japanese logo, select **Japanese text** in Object Properties: the
letters get the steps of Japanese letters, and the ends of the strokes
stay in the shapes.

**Fixes.** On a narrow screen (a phone held upright), the **File** menu
has one column: the groups, then the commands of the group that you tap,
with a row at the top that goes back to the groups. Before, the commands
went past the right edge of the screen. On a tablet held upright, the
commands take the width that is left.

Satin columns sew with their spacing where their stitch angle lines are
closer than the stitches. Before, each angle line was a needle point:
the short bars of letters (the middle bar of an E, the bar of an A) and
small lettering sewed too dense. Letters 5 mm high now have about a
fifth fewer stitches in their columns. Angle lines that turn round one
point (a fan at a corner) also sew with the spacing.

A letter of one column (a rule under the text, an I, a dash) sews from
its nearer end, if that gives no more trims. Before, a rule under a line of text sewed from its left
end: after a line that ends at the right, the needle went across the
design and back.

The lines of lettering from shapes sew back and forth: a line under a
line that ends at the right sews from right to left, if that gives no
more trims (the letters of a script font join to the right, so their
lines sew from left to right). Use **Make Letters Again** to give
lettering of an earlier version the new order.

Where one part of a letter lies on another, the underlay of the other
part goes across it with a walk. On the inside of a bend (the stem of an
E) the walk went out of its column and showed over the gaps between the
bars. Now it goes along the middle of the column, under the top
stitches, and the short way round a ring (an O).

In **Reshape**, the selected letter of lettering from shapes stays the
same letter after **Undo**, **Redo** and **Make Letters Again**. Before,
a change of the order of the letters could select another letter.
Lettering from shapes has no **Kerning** field (its letters stay at their
places), and Shift+drag moves a letter. The status bar text of
**Reshape** on lettering shows in the language of the program.

## Version 0.8.0

**The 3D view shows the sew-out.** A stitch ends at its needle hole, and
the view shows the pull of the fabric, so a column with the usual pull
compensation shows on its outline. Each thread is round: a light band on
its top and dark sides, so the stitches and the high parts show, and
black thread stays black. See [Checking a design](checking).

**Smooth shading in the 3D view.** A stitch bends round the threads under
it, as a real thread does. The light changes smoothly across a satin, with
no line where the shade starts. A raised area is flat on top and darker
at its round sides: a wide satin with underlay shows its shape, and more
underlay gives rounder sides.

**Convert to Satin for shapes of more strokes.** A shape that one column
does not sew well (a ribbon with a bow, a stroke with a hook) becomes a
column for each of its strokes, in an order with few trims. Before, it
stayed a fill. It works in the background: when it takes more than a
moment, a window shows how far it is, with a **Stop** button. See [Drawing
objects](digitizing).

**Recognize Objects finds more fills.** In a machine file, the short rows
of a fill (one or two stitches each, as a satin has) become a fill when
their needle points are on the grid of the fill. The wide end of a thin
column stays in its satin, and a few stitches in an object go with it.
The window shows the stitches of the file in the color of the kind that
they become. A star of stitches round one place (the knot of a tassel)
stays stitches, and a short column at the end of another column is a
column of its own. The right-click menu of a stitch object has
**Recognize Objects**. See [Tutorial: a file from a
customer](tutorial-customer-file).

**Picture tools for logos.** A logo with a clear background (a PNG
file) goes through **Picture to Design**: the box of **Cut out
subject** keeps all of the art in it, and **Remove the edge color**
removes nothing when the edges are clear. Before, a black logo was all
removed, and the inner ring of a badge (the color of its outer ring) was
left out. **Trace Picture** traces all of such a logo, in its main
colors; before, it gave a few thin lines. The shades at the soft edges
of a logo make no thin areas of their own. The wizard starts with the
number of main colors of a logo, and the number of colors can be 1.
Two colors that are clearly different (an orange sky and brown hills)
get two threads of the chart, also when one thread is the nearest to
both.
**Click to Stitch** takes the area under the pointer, also when the
grid or the guides snap and when the design is turned 90°. See [Pictures and
Picture to design](pictures).

**Picture to Design sews satins as To Satin does.** A satin area of the
wizard (a letter, a band, a branch) is a column for each of its strokes,
in an order with few trims and with travel under the columns, as **To
Satin** makes them from a shape. Before, the wizard used an older way to
find the columns: more trims (the black logo of a test had 102, now 52)
and rough joints. The columns of **To Satin** also sew in the order of
their route; before, the first column could sew the other way, with a
jump and a trim in the shape.

**Small text in logos.** **Picture to Design** finds the lines of letters
of a logo and makes each line lettering from shapes, with the columns of
the lettering engine (**Text as lettering**). Before, small dark letters
became runs along their middles. For a logo, the detail follows the thin
parts of the picture (small letters and the gaps between them), so
letters that touched at the detail of before stay apart. **Lettering
from Shapes** also takes satin columns: the columns of a letter (with the
travel between them) become one letter.

**Trace on small pictures.** **Trace Picture** keeps the shapes at a high
**Smoothing**: a thin wall between two colors keeps its width, and a long
straight side stays straight. Before, on a small icon, the walls became
wavy and the sides curved. A badge or an icon with four clear corners
keeps its frame or its plate: before, **Trace Picture** and **Picture to
Design** took it as the background and left out all the art that touched
it.

**Sharp edges from Picture to Design.** The **Detail** of the wizard sets
the colors and the areas of a logo, and the edges of its shapes and
stitches now come from the picture, as in **Trace Picture**. Before, the
edges followed the pixels of the detail (0.15 to 0.4 mm), so letters got
notches and cut corners. The small holes of letters (in an R, a P or an
A) also come from the picture. Before, the detail lost them, so those
letters were not found as text, a line of text broke into parts, and an
A sewed as a solid shape.

**Fewer trims in busy pictures.** When **Picture to Design** makes many
trims and many small areas, the check on the **Finish** step offers to
remove the small areas: each one sews apart, with its trims. On a
drawing with ten colors, that is a third fewer trims. Before, the check
offered less detail, which made more small areas and more trims, and
lost the small letters of a logo.

**More text in logos.** **Picture to Design** finds more text: a word of
two letters next to a line of text of its color, and letters that touch
(as "mm" in a bold name), which before were one shape too wide to be a
letter. Such a name sewed as fans; now it sews as lettering. Letters with
strokes wider than **Auto satin up to** stay fills, as before.

**A check for thread of the fabric color.** The **Finish** step of
**Picture to Design** says when a thread is almost the color of the
fabric (**Color > Fabric Color**), or almost white when the design has
no fabric color: such a thread shows little. Its button leaves the color
out, so the fabric shows there (a white face on a white shirt). The
picture of the result shows the stitches on the fabric color.

**Round corners in Trace.** **Trace Picture** and **Picture to Design**
keep a small round corner between two straight sides round: the plate of
an icon, the corners of bold letters. Before, it became a short cut at
45°.

**Text at a slant.** **Picture to Design** finds a line of text at a
slant of up to 45° (a banner that goes up or down) and sews it as
lettering. Hatching at a slant (parallel strokes) stays line art; before,
it could become lettering.

**The fabric color in Picture to Design.** The **Finish** step of
**Picture to Design** has a **Fabric color**: the picture of the result
shows the stitches on it, the check for thread of the fabric color uses
it, and **Finish** gives it to the design. A white area for a dark shirt
no longer gets the check for white fabric.

**Round corners at each size.** **Trace Picture** and **Picture to
Design** keep round corners of 5 to 10 pixels round at each place on the
pixel grid, and a side with a step of anti-aliasing near its corner. A
corner of one pixel stays sharp, and a 45° cut of 6 pixels or more stays
straight.

**The top of an M.** Where two strokes of a shape go on to one edge with
a narrow slot between them (the stem and the diagonal of the M of a
condensed logo), **Picture to Design**, **Lettering from Shapes** and
**To Satin** cut the shape at the end of the slot: the stem goes on to
the edge, and the corner between the strokes is not open. The fonts do
not change.

**Fewer trims between small letters.** In **Picture to Design** and
**Lettering from Shapes**, a letter that is near the next letter ends on
the side of the next letter, and the next letter starts there. Where the
gap is shorter than **Trim gaps longer than**, the needle goes on with no
trim. At some joints, the end of a column is on top of another column.

**Hair is not text.** **Picture to Design** took large areas of hair side
by side as a line of text, and sewed them as lettering with long travel
between them. Now the strokes of a line of text are wide for the height
of its letters, and a strand of hair is thin for its length: the hair
sews as satins of its areas. A drawing with much hair has fewer trims.

**Travel in fills stays under the rows.** In a fill with holes or
notches, the travel from one part of the fill to the next went straight
across rows sewn before it, where it showed on top. Now it goes round
them, under rows that are not sewn yet or along the edge. A fill of a
picture had 8 mm of such travel; now it has none.

**Thin letter strokes are not travel.** In small lettering, a stroke
narrower than 0.8 mm sews as a run. **Design info** and **View > Travel
That Shows** took such strokes for travel that shows, and gave a warning
for a line of text with no fault. Now they show only the travel.

**Thin letter strokes sew from their start.** A thin stroke that starts
where the part before it ends sewed its first stitch one time, and the
travel next to it showed. Now the first stitch is a part of the stroke,
and a bean stroke sews it three times, as its other stitches.

**Line art with branches sews in one.** A center line of an area with
branches (Click to Stitch, and the line art of **Picture to Design**)
sewed the middle line of each stroke apart, with a trim between them. Now
the lines meet at the joints and corners and sew as one network
(**Branching**), with the fewest lines sewn two times. A busy drawing has
17 fewer trims. A **Branching** line sews a ring one time round, and a
**Branching** or **Redwork** line with a bean stitch now sews the bean
stitch.

**Fewer trims in large satin areas.** **Convert to Satin** (and the
satin areas of **Picture to Design**) sews the columns of a shape with the
travel under the columns that sew later. Where no such column is on the
way, the needle now goes along the edge of a column sewn before it, 0.3 mm
in from the edge, where its stitches turn. Before, it made a trim. A busy
drawing has 8 fewer trims, and a logo with large areas 9 fewer.

**Fabric on the View tab.** **View > Fabric** has the **Fabric** command
and the **Background** color, next to the other controls of the view. They
stay on the Design and Color tabs too.

**Fixes.** On a network drive or in a folder that a cloud service keeps
in step, each save asked if another program saved the file. The
program now compares the contents of the file. **Merge colors** in the
Sequence panel did nothing in a design of many shapes, as it compared the
boxes of the objects. It now compares their areas, and its number is the
number of color changes that it removes. It keeps an object under the
border of a line, the cover of appliqué and a cut line. **Convert to
Satin** keeps the holes of a shape, converts each separate part of a
shape, and a linked piece in the selection does not stop it. A wide part
on a thin line (the tip of an umbrella on its arc) becomes a column on a
column, also in **Lettering from Shapes**; before, its stitches went in a
fan and the line broke under it. A thin wavy line becomes one column from
end to end; before, its ends had no stitches and the stitches crossed at
a sharp bend. **Save As** does not write over the file
of another tab. The split view of **Compare 3D** closes with the × of
its tab or a second click of **Compare 3D**, and the canvas gets its look
back. In the 3D view, the glints of metallic thread are along the twist
of the thread. Before, at a large zoom they were small white squares. A
column border of **Border Trace** keeps its width all the way round and
follows the edge of the objects, also the small steps of a shape traced
from a picture; before, its edges were rough and its stitches crossed.
The same is true for a border of **Offsets** and for a closed line with
a column outline. Its stitches turn a little at a time before each
corner, and its **Corner turn** setting sets where the turn starts.
The **Size** of the **Lettering Kiosk** keeps a size that you type in
inches: before, 1 in became 25 mm. The other sliders of lengths also keep
a typed inch. The closed **Machine** box shows the brand of the machine,
as its list does. On a touch screen, a pinch that starts with a small move
of one finger does not move an object: the second finger takes the move
back. **To Satin** of a fill whose hole goes out of it (a moon drawn as a
circle with a hole) sews the areas that the fill sews; before, it made
two satins, one over the other. In **Lettering from Shapes**, the
baseline of a word where most letters have tails ("egg") is the line
that the letters sit on, and a comma with a long tail is a letter of its
line. Before, the line of the tails was the baseline, so the height was
too large, and the comma was a line of its own, with one more trim.
The center line of line art where three strokes end at one place (a Y)
sews with no trim. In **Picture to Design**, a brush stroke of the
**Background** step changes the number of colors when the stroke ends,
and **Finish** keeps a fabric color that you set on the ribbon while the
wizard is open. A closed line with a column outline and a narrow tab or
slot sews as a column along the line, with no long stitches across the
tab. **Convert to Satin** on one design tab does not stop it on another
tab. A pinch that takes back the move of one finger keeps the steps of
**Redo**.

## Version 0.7.1

**Lengths in your units.** When the units are inches (Options, or the
View tab), the whole program follows: Object Properties, the windows,
the messages, the warnings of Design Info, the printed sheets and the
line of the screen calibration. Thread lengths show in m or yards. A
length field takes a value with its own unit: type `3in` in a field in
mm, or `20 mm` in a field in inches. A printed sheet gives the size of a
design in both units.

**Fixes.** A font of the program that you imported before from a font
package of an earlier version: the program uses its own, newer version
of it. A pen on a Windows touch screen does not change the program to
the touch layout: only a finger does. When two fingers leave the
canvas, they do not click. A window that becomes narrow and then wide
again keeps your layout of the panels.

## Version 0.7.0

**Forty more fonts.** The program has 108 embroidery fonts. Forty fonts
of the font packages are in the program now: each has a quality score of
85 or more, and their test sheets look clean in the 3D view. The font
packages have 30 more embroidery fonts. There is no package of hand fonts
now: all its fonts are in the program. A font package that you imported
before stays in your fonts: its fonts are the same fonts. See [Tutorial:
choose a font and a size](tutorial-fonts).

**Lettering from shapes.** The text of a logo is often shapes with no
font. **Lettering > Lettering from Shapes** (also in **Artwork >
Convert**) makes lettering from the selected shapes: the lettering engine
sews each shape as a letter of a font, with satin columns along its
strokes and few trims. See [Lettering from shapes](lettering-from-shapes).
See [Lettering and monograms](lettering).

**Convert makes objects again.** **To Satin**, **To Fill** and **To
Outline** (**Artwork > Convert**) also make a fill, a satin column or a
line again as another kind. A fill becomes a satin column, and the ring of
an O becomes a ring column. The new object keeps the thread and the place
in the sew order.

**Touch screens.** The program works with fingers on a Windows touch
screen. Two fingers on the canvas move the view and zoom, the handles
and the targets are larger for a finger, the touch bar ends each tool
with no keyboard, and the sketch has a touch bar for dimensions. A
button at the edge of the canvas hides the side panels, and a tall
narrow window has them under the canvas. See [Touch screens](canvas).

**The File menu in groups.** The File button opens a menu with its groups
at the left: New, Open, Save, Import, Export, Send, Print, Manage and
Close. Put the pointer on a group to see its commands, each with a line
that tells what it does. On a touch screen, tap a group.

**Other changes.** Alt+V shows hidden objects again: select them in the
**Sequence** panel and press Alt+V, or click the eye of a hidden object.
The **Machine** list (**Design > Machine and Hoop**) shows the machines in
the order of their brands and names, with the brand.

## Version 0.6.1

**A smaller program.** The bundled fonts were two times in each program
file. Now they are in it one time, and the program does the same work as
before: the program is 22 MB smaller, the command-line tool `emb-cli` is
20 MB smaller, and the browser version downloads about 20 MB less on its
first visit. The packages of the release are smaller too.

**The files of a release.** On the release page, the files of the program
come first, and the font packages, which are optional, come after them.
The Linux package has a new name: `ShokujoDX-0.6.1-linux-amd64.deb`.

## Version 0.6.0

**Tutorials and lessons.** The help has 31 tutorials in seven paths, from
the first design to production (**Help > All Tutorials**). Each tutorial
has pictures and a start design that a link opens. **Start the Lesson**
on the card of a tutorial makes it a lesson in the program: the
**Lesson** window shows one step at a time, marks the button or the place
on the canvas to click, and checks the design before it goes on. The
window has **◀ Back**, **Skip ▶** and **Stop the Lesson**, and a lesson
that stops keeps its place.

**Checks before you sew.** **View > Check > Travel That Shows** marks the
travel stitches that no later stitch covers, and Design Info says how
much travel shows. **Arrange > Sew Order > Quicker to Sew** merges
threads that look the same, removes objects that are too small to sew,
puts the color changes in a better order and sets the trim distance of
the design, in one undo step. See [Checking a design](checking).

**Test swatches.** **Design > Output > Test Swatches** makes copies of the
selected objects with one setting in steps (for example the density),
each with a label of its value. Sew the sheet on your fabric, then use
the setting of the best copy. See [Files and output](files-and-output).

**Satin lean and bands.** **Lean** in Object Properties leans the top
stitches of a satin column. **Edit > Stitch Types > Bands** sews a column
as bands of threads side by side, each in its color.

**Machine files.** **Edit > Machine Functions > Fix Stitches…** checks the
stitches of a machine file that you opened and fixes the faults that it
can, for example color changes to the same thread and stitches shorter
than the shortest stitch of the machine.

**Your open designs come back.** When you quit, the program keeps the
open designs with their changes that are not saved, and opens them
again at the next start (**Open tabs** in the Options, on at the start).
A file that you open while the program runs opens in a tab of that
program; `--new-window` starts a second program.

**Your own AI agent.** `emb-cli mcp` lets your own AI agent make, check,
export and show designs (help topic **Agents (MCP)**). When another
program saves a file that is open in a tab, the program asks: **Open
Again** or **Keep This Version**. The program has no AI in it and no
network code. See [Agents (MCP)](agents).

**Better stitches.** Less thread where the parts of a letter meet: the
underlay of a column stops where another part of the letter covers it.
Monograms at large sizes build up less thread, because each letter
chooses columns or fills by its size in the design. Columns whose
stitches run along their sides sew at their spacing. Travel in a tatami
fill goes along its rows, and travel in a letter goes along the edges of
its parts, so less travel shows.

**Panels and fields.** The side panels are two groups, one over the
other, so all their titles show on a small screen; only the open tab of
a group has its ×. A number field takes a decimal comma (`2,5`); in
English and Japanese, `5,000` is five thousand. A field also reads
full-width digits. **Edit Nodes** is in the menu of an object and in
Object Properties.

**Names in your language.** The names of the built-in motifs, split
patterns, stamps, borders, clipart items and families show in the
language of the program, and the searches find both names. **Edit >
Stitch Types > Families** opens the Families window.

**Faster and smaller.** The sew orders of the letters of a font of your
computer stay on the disk, so the font is quick again at the next start.
**Recognize Objects** is much faster with large files. The program is
about 7 MB smaller: the pictures of the help have the same pixels in
smaller files.

## Version 0.5.0

**Letters that keep the shape of the font.** The program makes better
letters from TrueType and OpenType fonts, and the embroidery fonts are
made again with it. The stitches of a column stay in the outline of the
letter, the ends of the columns go to the corners of the strokes, and
the stitches across a column do not cross. Where two strokes meet at a
corner, one goes on to the outer corner and the other ends square on its
side. A column that ends in another column sews before it. The font
packages of this version have the new letters too: import them again.

**Three fonts are back.** The program has 68 embroidery fonts. Slab
Heavy, Fat Face Serif and Shrikhand are back in the program: with the
better letters, their quality score is 87, 91 and 95. Great Vibes stays
in the font package **Fonts of earlier versions**. Fat Face Serif has
very thin strokes, so its smallest size is 42.5 mm. A design that has
one of the three fonts finds it in the program again.

**Faster sew orders.** Lettering in a TrueType or OpenType font of your
computer gets the sew order of its letters about four times faster: the
letters and digits of a serif font such as Georgia in 8 s, 33 s before.
The sew orders are the same as before.

**Panels and the ribbon.** The side panels start as one group at the
right, and a closed panel opens again in that group. **Reset the
Panels** (in the Options, and in **View > Panels**) puts the panels back
where they start. In a narrow window, the lists of a folded ribbon panel
(for example the machine and the hoop on the Design tab) open again.

**Guides from the rulers.** Right-click a ruler (on a touch screen, hold
it) for its menu: **Add Guide at** that place, the **Construction Line**
and **Construction Point** tools, and **Remove Guides**.

**Touch screens.** A bar under the canvas has the keys of the draw tools:
**Next** or **Finish**, **Remove Point**, **Cancel**, and **Done**, which
goes back to Select. So you can use each tool with no keyboard. See [The
canvas and the selection](canvas).

**Other changes.** **File > Check for Updates…** is there too. New
lettering goes back to the Select tool. **Recognize Objects** finds a
dense satin column with short stitches as a column, not as a run.

## Version 0.4.0

**The product view.** **Design > Product** shows the design on a product
that looks like cloth.

- The products have light, folds and the texture of their fabric, and the
  embroidery has a soft shadow.
- New products: a six-panel cap, a long-sleeve T-shirt, a hoodie, an
  apron, a beanie and a messenger bag.
- A garment has a front and a back. You can put more designs on one
  product, each at its own place.
- Two-tone products: a second color for the collar, the cuffs and other
  trim parts, and a list of garment colors.
- Your own product photos: mark the cloth of the photo, and the photo
  shows the product in each color. Mark the places for a design, and
  keep the photo in **My Products**.
- **Design > Turntable** turns the product in steps. You can save the
  turn as an animated picture or as four views.
- The approval sheet can show the design on the product.

**Lettering.** **Lettering > Font Test Sheet** makes a design with the
letters of a font at some sizes, to sew and to look at. In **Lettering >
Alphabets** you can correct a letter of an embroidery font: its sew order,
its shape and its settings. See [Lettering](lettering).

**Letters with few trims.** The letters of all the embroidery fonts of
the program are made again. The program finds the strokes of a letter as
a pen writes them: a stroke goes on through a junction, and it stops at a
sharp corner. The letters sew with few trims (the needle goes from one
stroke to the next one under the stitches), and their corners and dots
have stitches to the edge. Ten fonts are **tuned**, and each letter of
them was checked: Block Sans, Friendly Serif, Pacifico, Atkinson
Hyperlegible, Varsity, Bebas Neue, Soft Round, Geo Slab, Brush Hand and
Vintage Script. The font lists show them first. Lettering that is in a
design changes when you change its text or its font.

**More writing systems.** With a TrueType or OpenType font, lettering
now shapes its text: ligatures, the joined letters of script fonts, Arabic
(from right to left) and Devanagari. The fonts Tajawal (Arabic) and
Poppins (Devanagari) come with the program. See [Lettering](lettering).

**Stitches that follow the strokes.** With a TrueType or OpenType font
and the stitch type **Automatic**, the strokes of the letters are
columns: satin, with split stitches in strokes wider than 7 mm, or rows of
tatami if the strokes of the text are wider than 12 mm. All the letters
of a text get the same stitch. Before, a letter with one wide stroke was
all fill: in a bold font, most kanji and kana at 50 mm were fill. Where
two strokes cross, one goes through and the other stops at its sides, and
where a stroke ends on another, it stops a little inside it: no lumps of
thread there. Fonts with strokes that overlap (many fonts from the web)
now give letters with no holes and with no stitches outside the letter.
The letters of these fonts also get a sew order with few trims, as the
embroidery fonts of the program have: 刺繍東京 at 20 mm has 23 trims,
not 48. The height of Japanese, Chinese or Korean text is now the height
of its characters (it was the height of a Latin capital, so the characters
were about a quarter larger); lettering in designs that you saved before
keeps its size. Strokes thinner than 0.8 mm sew as runs, and the Lettering
window shows the smallest height at which the text sews well. See
[Lettering](lettering).

**Japanese embroidery fonts.** A new font package has two Japanese
embroidery fonts, Noto Sans JP (a gothic) and Zen Maru Gothic (a rounded
gothic): Latin letters, the kana, the 2,136 jōyō kanji and Japanese
punctuation, each letter with the sew order of the fonts of the program.
Above the largest size of their satin columns, the strokes sew as tatami
columns, not as fills.

**More fonts, with a quality score.** The program has 65 embroidery fonts
(30 before), and the font packages on the page of the program have 70
more. Each embroidery font has a quality score from 0 to 100:
**Lettering > Fonts** shows it and can sort by it. The size ranges of some
fonts are smaller now, so that their thin strokes are not too narrow at
the smallest size. Four fonts with a low score (Slab Heavy, Fat Face
Serif, Shrikhand and Great Vibes) are now in the font package **Fonts of
earlier versions**. A design that has one of them stays as it is.

**Fill fonts.** Ten of the embroidery fonts have letters that sew as
fills: Block Sans Fill, Varsity Fill, Anton Fill, Archivo Black Fill,
Slab Heavy Fill, Poster Heavy Fill, Giant Round Fill, Funky Slab Fill,
Rubik Mono One Fill and Shrikhand Fill. They are for large text, from
15 mm to 300 mm, and for heavy letters whose shapes have no clear
columns. In **Lettering > Fonts**, **For large text** shows them.
See [Lettering](lettering).

**A stricter quality score.** The quality score of an embroidery font
now also counts the stitches outside the shapes of the letters and the
places with two layers of stitches. Some fonts have a score that is a few
points lower. No letter of the fonts of the program changed. When you
convert a font with the stitch type **Automatic**, a letter whose columns
leave a part of its shape open becomes a fill, if the font is for large
letters (from 15 mm).
See [Lettering](lettering).

**Large lettering in each font.** Each embroidery font with satin
letters now also has its letters as fills. Above the largest size of its
satin columns, a font sews fill letters, so it goes up to 300 mm.
**Stitch type** in the Lettering window selects satin or fill for the
whole text.
See [Lettering](lettering).

**Kinds and weights of thread.** A thread has a kind (polyester, rayon,
cotton, metallic, wool or acrylic, glow in the dark) and a weight (40 is
the usual). Set them for the current thread in the Threads panel. The
thread look shows a thread of another weight thinner or thicker, and a
matte thread with no shine. A chart thread gives its kind when the name
of the chart tells it. In the design pictures, the colors at the edges of
the threads now mix as light does. See [Colors and threads](colors-and-threads).

**A new 3D thread look.** The 3D thread look of the canvas shows the
surface of the stitches: thread on thread is higher, an area is lighter or
darker by the direction of its stitches to the light, threads shine by
their kind, and high parts put shadows on the fabric. It also shows large
designs faster when you move and zoom the view. **View > Thread Look >
Quality > Fast** turns it off on a slow computer. See [Checking a
design](checking).

**The fabric in the 3D look.** The fabric under the stitches has a
surface at its real size: the threads of a plain weave or a twill, the
loops of a knit, the cells of piqué, the loops of a towel, the hair of
fleece, felt, and the grain of leather, in the light of the thread look.
Each needle hole is a small dent, larger on leather. On a towel or fleece
with no topping, thin stitches sink into the pile: the **Topping** check
box of the Styles panel sets it. A fabric can have a **Second color**
(the light threads of a denim, the second fiber of a heather). The
product view shows the same fabric. See [Fabrics, styles and
templates](fabrics-and-styles).

**What is not thread in the 3D look.** Appliqué fabric has the surface of
its weave (**Fabric surface** in the appliqué window) and a cut edge,
rhinestones have facets that take the light, the holes of cutwork show
what is behind the fabric, lace has no fabric, a trapunto fill is higher
over its padding, and on the new fabric **Quilt** the batting puffs up
between the lines of stitches. Cross stitch has the new fabric **Aida
cloth**. Puff columns are round over their foam. Metallic thread has
small glints at a large zoom, and **View > Thread Look > Lights off**
shows only glow-in-the-dark thread. See [Checking a design](checking).

**Objects from machine files.** **Artwork > Convert > Recognize
Objects** changes the stitches of a machine file into running objects,
satin columns and fills, with the settings that the stitches show. A
window shows the file and the objects next to each other, with the
places that differ; you can keep single objects as stitches. Options can
do it each time that a machine file opens. With the outlines of the same
design (a vector file), each outline becomes an object with the kind and
the settings of the stitches inside it. See [Vector artwork and
shaping](artwork).

**Ink/Stitch files.** **File > Open** opens the SVG files of Ink/Stitch
as designs: fills, satin columns and lines with their settings, the
commands for trims, stops and start points, and the thread colors. A
setting that the program does not read shows in a note. **Design > Export
for Ink/Stitch** writes a design as such a file, and **Lettering > Fonts >
Ink/Stitch Font…** converts the lettering fonts of Ink/Stitch. See [File
formats](file-formats).

**EPS files.** **Artwork > Import** reads EPS and PostScript files, and AI
files of the old kind, with no other program. Text and pictures in such a
file are not imported. A CDR file gives a message: save it as SVG, PDF or
EPS in the program that made it. See [Vector artwork and
shaping](artwork).

**Stitch parts.** **View > Stitch Parts** colors the stitches of a
design by the kind of their part: runs, columns and the rows of fills,
with the underlay of each part. The program finds them in the stitches
of a machine file of another program: the first step to make objects
with stitch types of such a file. Lines show the running objects, the
satin columns and the fills (with their underlay settings) that the runs,
the columns and the rows become. See [Checking a design](checking).

**All pictures in the 3D look.** The design picture, the approval sheet
and the quote, the library, the thumbnails of the file manager, the
kiosk, the stitch pictures of Picture to Design and the preview of the
Fonts window show the stitches as the 3D view does. **Output Design** can
write the picture at up to 600 dots for each inch with **No background**
(for a web shop), and a **Sew-out animation (GIF)**. The **Quality** in
the Thread Look menu (**Fast**, **Good**, **Best**) is chosen at the
first start from a short measure of the computer. See [The 3D
view](3d-view).

**Check the look.** The **Check** panel of the View tab has new tools:
light presets and a light that you move (hold **L** and drag), a **Tilt
View** that shows the embroidery from an angle with its heights (on the
canvas or in a window), a **Magnifier** at 20 times, **Compare 3D** and
**Before and After**, and two checks of the surface: **Fabric Shows
Through** and **High Thread**. The product and the turntable show the
stitches with their heights and their sheen, in the light of the
product. See [Checking a design](checking).

**Designs with very many stitches.** The program could stop when the
canvas showed about 350,000 stitches or more at one time in the thread
look. Now the canvas shows them in a simpler look at that zoom, and in
the full look when you zoom in.

**More motifs, patterns, stamps, borders and clipart.** The program has
71 motifs (15 before), 48 program-split patterns (10), 39 carving stamps
(8), 50 decorative borders (12) and 45 clipart items (8). Most of them
come from **families**: a family makes an item from some numbers, for
example the number and the height of the waves. **Families…** in the
Motifs window, in Object Properties and in the Clipart panel makes an
item of your own. A border can have another shape (also a diamond, a
hexagon and an octagon) and another size of its stitches. See
[Stitch types](stitch-types).

**New versions.** The program can tell you when a new version is
available. See [Options](options).

**The stitch player in the 3D look.** With the 3D thread look, the stitch
player shows the new stitches in the 3D look close behind the needle,
with no flash of the flat look, and the view stays quick after a drag of
the slider of the player.

**A new icon.** The icon of the program is a purple star in a hoop, with
a needle and a thread.

## Version 0.3.0

- The first start asks for your machine and your hoop. The machine
  library has about thirty machines, and **Design > My Machines** keeps
  your own.
- The View options stay for the next start.
- Endless pan: a pan with the mouse does not stop at the edge of the
  canvas.
- Lettering has bold, italic, underline and stacked text.
- Sketch mode has a fixed origin, and a sketch and its objects move
  together.
- The Windows installer removes the older version first.
