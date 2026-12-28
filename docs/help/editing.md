---
id: editing
title: Changing objects
group: design
keywords: edit, copy, cut, paste, paste special, paste after, duplicate, delete, clipart, select, by color, by type, split, join, break apart, knife, split at needle, hole, remove holes, fill holes, corner radius, hole from outline, frame, simplify, nodes, smart fill, trim segment, envelope, slant, skew, copy properties, repeat, break at node, smart drawing, close gaps, gaps, overshoot, clean up, zig-zag, loops, spikes, svg, continue line, redwork, branching, close shape, reverse, swap sides, machine functions, stop, trim, tie-in, tie-off, lock stitch, stop at a stitch, stop in the middle, color change inside an object, note for the operator, object inside an object, insert an object, sew here, overlap, no trims, stitch type
---
# Changing objects

The **Edit** tab changes the objects that you have. Most commands work on
the selection; a command that cannot run now is dimmed.

## Clipboard

- **Copy** (Ctrl+C), **Cut** (Ctrl+X) and **Paste** (Ctrl+V). Options >
  Editing sets where Paste puts the copies.
- **Duplicate** ([Ctrl+D](key:Duplicate)) makes a copy a little to the side. Options sets
  the distance.
- **Paste After Selected** puts the copies just after the selected
  objects in the sew order, not at the end.
- **Paste Special** asks where the copies go: **At the same place**,
  **Moved by a distance**, **Centered on the hoop**, **Centered on the
  stitch cursor**, or **First stitch at the stitch cursor**.
- **Delete** ([Del](key:Delete)) deletes the selection.

## Clipart

Clipart items are pieces of designs that you use again, for example a
frame or a logo.

- **Clipart** shows the Clipart tab. Double-click an item, or drag it
  onto the design.
- **Save as Clipart** keeps the selected objects as an item, with a name
  and keywords for the search.

See [The design library and clipart](library).

## Select

- **Select All** ([Ctrl+A](key:SelectAll)), **Next** ([Tab](key:SelectNext)) and **Previous** ([Shift+Tab](key:SelectPrev)).
- **At Stitch Cursor** selects the object that the stitch cursor is in.
- **By Color** selects all objects of one thread. **By Type** selects all
  running lines, all satin columns or all fills, or the objects of one
  stitch type: each type of line, column and fill has its entry, with the
  number of objects in the design.

## Split and join

- **Knife**: cut the selected objects along a line. Click two points.
- **Break Apart**: one object for each separate part of an object.
- **Join**: one object from the selected objects of one kind and color:
  lines and columns whose ends touch, fills that touch. Two columns that
  meet at a corner (one stops and the other starts over it) become one
  column that turns at a mitre corner. It puts back together what Break
  apart or the knife separated.
- **Split at Needle**: cut the object under the stitch cursor in two,
  where the cursor is.
- **Close Gaps…**: join the ends of the selected lines where they are near,
  so lines that you drew one at a time (Freehand, Line) become one line or a
  closed shape. Set the **Gap**: ends nearer than this join, the nearest
  ends first, at the point halfway between them. The window starts with a
  gap that joins each end that has another end within 10 mm. With **Cut
  overshoots**, two lines that go across each other near their ends are cut
  where they cross. A line closes when its two ends are near. Lines join
  only with lines of the same color. The canvas shows the result while you
  change the gap; **Close Gaps** keeps it. To sew a closed shape as a fill,
  use **Convert**.
- **Trim Segment**: click a part of a line between two crossings, or an
  end past the last crossing: that part goes. The crossings are with
  other lines, the outlines of other objects and the line itself. Use it
  for the overshoots of lines drawn by hand.

## Shape

- **Angle** and **Direction Line** set the direction of the stitches. See
  [Drawing objects](digitizing).
- **Add Hole** draws a hole in the selected fill. **Remove Holes** fills
  the holes of the fill (the holes sew over). **Fill Holes** makes a new
  fill object in each hole.
- **Corner Radius**: rounds the corners of a fill or an appliqué with
  straight sides. Set one radius for **All corners**, or a radius for
  each corner (numbered from the first point of the outline).
- **Hole from Outline**: adds a hole with the shape of the outline, at a
  distance inside it. Use it for a frame or a border.
- **Quick Simplify**: fewer nodes, with the standard settings. The shape
  stays within 0.2 mm.
- **Simplify…**: fewer nodes with your settings: the **Tolerance** (how
  far the new outline can be from the old one), **Corners** (a turn
  sharper than this stays a corner), and **Curves** or **Straight lines**
  between the corners. The window shows the number of nodes before and
  after. Simplify never adds nodes.
- **Clean Up…**: removes small faults from the selected lines, fills and
  vector objects, as from an SVG file or a trace. Set the **Detail size**:
  **Remove small loops and spikes** (where a line crosses itself, or goes
  out and comes back), **Smooth zig-zags** (corners stay sharp) and **Remove
  tiny parts**. The parts of a fill outline that go over each other become
  one area. The canvas shows the result; **Clean Up** keeps it. Satin
  columns, appliqué and lettering do not change.
- **Envelope…**: bends the selected lines, fills, satin columns, appliqué
  and vector objects into a shape (arch, bulge, pennant, perspective and
  more), with an **Amount**. The canvas shows the result; **Bend the
  Shapes** keeps it. Lettering has its own envelope (Lettering art).
- **Copy Properties**: select the objects, click Copy Properties, then
  click the object to copy from. The selected objects get its color, and
  its stitch settings where they are of the same kind (fill to fill, line
  to line, and so on). One undo step.
- **Repeat**: does the last ribbon command again (also **Space**, and the
  right-click menu).

## Lines and columns

- **Continue Line**: add points to the end of the selected line, or to
  its start (click near the start first).
- **Redwork**: join the lines into one object. Each line sews two times,
  and the object ends where it starts. Good for outlines with no trims.
- **Branching**: join the lines into one object, sewn with the fewest
  lines sewn two times. With satin columns or fills in the selection, a
  window asks for the **Overlap**, and all of them sew as one with no trims:
  each one starts and ends where it joins another one. They become a group,
  and you can still change each one. A column that joins with its middle
  becomes two columns that meet there. Objects more than 8 mm apart keep
  their trim. An object does not join when an object that is not selected
  would then go under it or on top, and the program tells you. After a change of the shapes, use Branching again.
- **Close Shape** closes open lines, vectors and stone runs with a
  straight line. **Close with Curve** closes them with a curve that
  continues the ends.
- **Reverse Direction**: the lines, columns, vectors and stone runs go the
  other way. The start and end change places.
- **Swap Sides**: the two sides of the selected satin columns change
  places, with the settings of each side.

![The four columns with the thread look](columns-stitches)

## Stitch types

The **Stitches** tab has the stitch types. Its panel **Stitch Types** sets
the **Outline Type** of lines, the **Fill Type** of fills and the **Column
Type** of columns. The panels **Direction** and **Patterns and Colors**
have guide lines, split lines, ripples, motifs, tartans and gradients. See
[Stitch types](stitch-types).

## Machine functions

Machine functions tell the machine what to do after an object. Select the
objects, then click in the panel **Stitches > Machine Functions**:

- **Stop After**: the machine stops after the selected objects, for
  example to put on appliqué fabric.
- **Always Trim**: always trim after the selected objects.
- **Never Trim**: do not trim after the selected objects. A long gap
  becomes a jump.
- **Tie-In**: lock stitches where the selected objects start after a trim.
- **Tie-Off**: lock stitches where the selected objects end before a trim.

Object Properties > **Machine Functions** shows the same settings for one
object, with **Trim after: Automatic** (trim when the next object is far,
else a travel stitch), **Hidden travel** (as Automatic, but a far object
of the same color gets travel stitches where objects that sew later cover
all of the way) and **Sew slowly** (only U01 files keep it). The
stitch list shows each function; see [Checking a design](checking).

**Trim after** has two more choices for ways that you know are good:
**Travel stitches** (straight to the next object of the same color, at any
distance) and **Jump** (the thread lies loose, for you to cut by hand).
Neither writes a trim. But a long jump in a DST file is a row of jumps, and
many machines trim there. A VP3 file has no jumps: there the way is one long
move to the next stitch.

The part **Connectors** says how the thread holds and travels:

- **Lock stitches at**: **Trims** (the normal setting), **Trims and long
  ways** (also where the way to the next object is longer than the length
  that you give) or **Each object** (at each start and end of the object).
- **Number and length**: normally 4 stitches of 0.5 mm.
- **Travel stitches of the design**: the length of the travel stitches
  between objects, for the full design.

### In the middle of an object

A stop, a trim or a color change can also be at one stitch of an object,
with no split. Turn on **View > Stitch Cursor**, move the cursor to the
stitch, then click in the panel **Stitches > At the Stitch Cursor**:

- **Stop Here**: the machine stops, and the object goes on after it. Type a
  note for the operator in Object Properties: the worksheet and the stitch
  list show it.
- **Trim Here**: lock stitches and a trim. The object goes on at the same
  place.
- **Change Color Here**: the object goes on with another thread, up to its
  end or to its next color change. The next object has its own thread again.
- **Empty Stitches**: the needle goes more times in the same hole, for
  example to hold the thread. Object Properties has the number.
- **Empty Jumps**: jumps with no move. They are a command for some industrial
  machines; many machines trim at a row of them, often at 3.
- **Needle Out** and **Needle In**: between them the frame moves along the
  object with no stitches. With **Needle Out** on the first stitch and no
  **Needle In**, the full object is a path for the frame, and the machine
  trims before it. In the middle of an object the thread gets lock stitches
  where the needle goes out and in, but no trim: add **Trim Here** for that.
- **Sew Objects Here**: the selected objects sew inside the object at the
  stitch cursor, and then that object goes on. Set the cursor first, then
  select the objects.
- **Remove Functions Here** takes them away.

Object Properties > **Machine Functions** lists the functions of the
object in sew order. Click one to move the cursor to it. A function belongs
to its object and to its place on the fabric: when you move, turn or
reshape the object, or change its stitches, the function stays at the
stitch that is nearest to that place. When you cut an object in parts, each
part keeps its own functions. When you join objects, the color changes in
them go, and the program tells you.

A design with a stop, a color change, **Needle Out** or another object at a
stitch does not open in a version of the program that does not know them, as
it would sew without the stop, in the wrong color, on the path of the frame,
or in another order.

**An object inside another object.** With the same thread, travel stitches
go to the object and back up to 12 mm, so there is no extra trim. When the
way is longer, the machine trims there and back; **Trim after: Travel
stitches** sews such a way too. The object comes right after the other one in
the Sequence, which shows inside which object it sews. **On Its Own** in
Object Properties takes it out again.
