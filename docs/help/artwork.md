---
id: artwork
title: Vector artwork and shaping
group: design
keywords: parallel lines, border position, inside, outside, centered, vector, artwork, svg, pdf, ai, emf, wmf, eps, dxf, plt, hpgl, cgm, svgz, gradient, color gradient, straight gradient, round gradient, import, draw artwork, convert, to fill, to satin, to outline, to vector, recognize outlines, shaping, weld, intersect, exclude, combine, front minus back, back minus front, flatten, divide, remove overlaps, unlink, linked, keep originals, overlap, border trace, offsets, outlines, add border, export outlines, cutter, center line
---
# Vector artwork and shaping

Vector artwork is shapes with no stitches. It shows on the canvas, but it
sews nothing, and machine files leave it out. You use it as a guide, or
convert it to embroidery.

## Import artwork

Click **Artwork > Import > Import** and choose a file: SVG, SVGZ, PDF, AI,
EPS, PostScript, DXF, PLT (HPGL), CGM, EMF or WMF. The program asks what
you want to do with it:

- **Embroidery objects**: the paths become fills and lines with stitches at
  once.
- **Artwork without stitches**: the paths become vector artwork. Convert
  them later.
- **Lines only**: the outline of each shape and each stroke becomes a
  running-stitch line.
- For a DXF drawing, **A sketch** makes a [sketch](sketch) with
  dimensions.
- For a machine file, **Add it to this design** adds its stitches as stitch
  objects, and **Open it as a design** opens it in a tab of its own.

The program reads EPS and PostScript files itself, also AI files of the
old kind (before AI files had a PDF inside): no other program is
necessary. Text and pictures in these files are not imported: convert
text to outlines before you save the file. A CDR file has no public
description, so the program cannot read it: in the program that made the
file, save it as SVG, PDF or EPS.

A DXF file and a PLT file have lines and no areas. Lines that meet at
their ends become one shape. The size comes from the unit of the drawing;
if the file does not say its unit, a message tells you which size the
program used. Text in these files is not imported.

You can also drag an SVG or PDF file onto the window. An SVG file of
Ink/Stitch opens as a new design with its settings (see [File
formats](file-formats)).

## Draw artwork

Turn on **Artwork > Draw Artwork**. The draw tools (Fill Shape, Line,
Freehand, Rectangle, Ellipse, Star) then make vector artwork in place of
embroidery objects. Turn it off to draw embroidery again.

In Object Properties, a vector has a **Fill** and an **Outline**. The fill
can be **Solid**, **Straight** (a gradient along a line) or **Round** (a
gradient from the middle to the edge). For a gradient:

- Each color has a place from 0 % to 100 %. **Add a Color** puts one more
  in the widest gap, and × removes one. A gradient has 16 colors at most.
- **Angle** is the direction of a straight gradient. **Reverse** turns the
  colors round. **Fit to Shape** lays the gradient over the whole shape
  again.

**Vectors** shows or hides the artwork. **Dim Vectors** shows it pale, so
the stitches stand out.

## Convert

Select vectors, then:

- **To Fill**: each closed shape becomes a fill, with its holes.
- **To Satin**: each closed shape becomes a satin. A long shape gets a
  turning column along its middle, and the ring of an O gets a ring
  column. A shape of more strokes (a ribbon with a bow, a stroke with a
  hook) gets a column for each stroke, in an order with few trims. Other
  shapes get a fill with the satin stitch type. No stitch goes outside
  the shape or over another part of it. A line becomes a satin column
  along it. When it takes more than a moment, a window shows how far it
  is, with a **Stop** button that keeps the objects as they are.
- **To Outline**: all paths become one running-stitch line.

**To Fill** with a straight gradient makes a fill for each color, in one
group; from more than 6 colors, it takes the 6 that show the most. The rows of each fill get closer where its color is strong and more
open where it goes over into the next color, so the threads mix. A round
gradient becomes a fill of its middle color, and so do To Satin and To
Outline; a message tells you so.

The three commands also make a fill, a satin column or a line again from
its shape, as another kind. The new object takes the thread and the place
in the sew order of the old one, and the current settings of its kind:

- **To Satin** with fills: each fill becomes a satin column as a closed
  shape does. A ring becomes a ring column, with its stitches across the
  ring from edge to edge. A fill that no satin column sews well stays as
  it is. The satin stitch type of a fill sews all its
  stitches at one angle: in Object Properties, a fill with that type has
  a **To Satin** button too.
- **To Fill** with satin columns and lines: a fill of the shape.
- **To Outline** with fills and satin columns: a running-stitch line
  round the shape.

Other commands of the panel:

- **To Vector**: the selected embroidery objects become vector artwork
  (their outlines, no stitches).
- **To Center Line**: each satin column, and each line that sews as a
  column, becomes a running line along its middle.
- **Recognize Objects**: stitch objects from a machine file become running
  objects, satin columns and fills, with the settings that their stitches
  show (spacing, angle, stitch length, underlay). A window shows the
  stitches of the file and the objects next to each other, with the stitch
  counts. Each stitch has the color of the kind of object that it becomes
  (blue runs, orange satins, green fills, gray stitches), so you see the
  areas of the file before you accept. Red marks the places where the two
  are different. In the list, clear the box of an object to keep its
  stitches as they are. **Make Objects** makes the change; one undo takes
  it back. The right-click menu of a stitch object also has this command.
  Open **Limits** to set where a satin, a fill or a line ends: the widest
  satin (a wider one becomes a fill), the longest stitch, the spacing and
  the angle of fill rows, the shortest line and the fewest stitches of an
  object. The picture, the list and the counts follow each change.
  **Standard Values** sets them back. The program keeps your limits.
  To do it each time that you open a machine file, set **Recognize objects
  when a file opens** in Options. With **Outlines…**, open the outlines of
  the same design (a vector file that the other program saved). The
  outlines go on the stitches by their sizes; if they do not fit, click
  **Align by Two Points**, then a point of the outlines and the same point
  of the stitches, two times. Each outline takes the kind and the settings
  of the stitches inside it, so the objects have the shapes of the design.
- **Recognize Outlines**: stitch objects (from a machine file or a photo
  stitch) become fills of the area that their stitches cover, so you can
  scale them and they keep their density.
- **Lettering from Shapes**: the selected shapes of a text become
  lettering (see [Lettering from shapes](lettering-from-shapes)).

![The logo in stitches](vector-stitches)

## Shaping

Shaping makes new shapes from two or more selected shapes (vectors,
fills, appliqué and other objects with an area). The front shape is the
one that sews last.

| Command | Result |
|---|---|
| Weld | One shape of all the selected shapes. |
| Intersect | Only the area that all selected shapes cover. |
| Exclude | The areas that the shapes do not share. |
| Combine | One object of the selected vectors, or of the selected appliqué objects. |
| Front minus back | The front shape, with the others cut out of it. |
| Back minus front | The back shape, with the others cut out of it. |
| Flatten | Each shape without the parts that the shapes in front of it hide, so nothing sews twice. |
| Divide | The shapes cut into pieces where they overlap; each overlap goes to the front shape. |
| Remove overlaps | The selected shapes cut out of the objects under them. |

The options of the panel:

- **Keep originals**: the selected objects stay; the result comes after
  them.
- **Keep linked**: Flatten, Divide and Remove overlaps cut again when
  their objects move, and when an object that cuts changes its shape (for
  example with Reshape). **Unlink** ends the links of the selection; the
  objects stay as they are.
- **Overlap**: how far a cut piece goes under the shape that cut it, so
  no fabric shows between the pieces. Remove overlaps and the knife use
  it too.

Lettering stays lettering in Flatten and Remove overlaps. Lettering in
front cuts the objects under it by its letters. Lettering under other
objects gets a knockout: its stitches leave out the area of the objects
in front, and the text, the font and the letters stay open to change.
The other shaping commands do not use lettering.

## Linked border

**Linked** in the **Artwork > Borders and Offsets > Border** window adds a
border round the selected objects, a gap round them, or both, cut out of
the objects under them. In the gap, the fabric shows.

- **Border width**, the **Stitch** (a column type, a run or a triple run)
  and the **Thread**.
- **Border position**: where the border sits on the edge of the objects.
  **Outside the line**: the border goes round the objects and covers only
  a little of their edge (a column goes 0.4 mm over it, so no fabric
  shows). **Centered on the line**: the middle of the border is on the
  edge. **Inside the line**: the border covers the edge of the objects,
  and the design does not get larger.
- **Sew Order**: **Objects, then border** or **Border, then objects**.
- **Gap width**: the space round the border (or round the objects, with
  no border) where the fabric shows.

A column border keeps its width all the way round. Its edges stay at the
same distance from the edge of the objects, also at small steps and tight
curves (the edge of a shape that was traced from a picture). The
stitches start to turn some distance before a corner and turn a little
at a time, so that the density stays almost the same round the corner.
A bay that is narrower than the border is filled, and the outer edge
comes to a point there.

The border stays linked: it is made again when its objects move or change
their shape (with Reshape, or with a change of the sketch of an object
made from a sketch). An object made from a sketch stays linked to its
sketch. When another object comes under the border (you move it, change
its shape or put it before the traced objects in the sew order), the
border cuts it at once. A border that you move in the sew order stays
there. Change the border in the window while its objects are selected.
**Remove Border** brings back the cut objects. When you delete the traced
objects, the border goes and the cut objects come back.

The objects and their border are one group, so a click selects all of
them. To change the stitches of one of them (for example the fill type),
double-click it, or click its button under **Objects of the group** in
the Properties panel. Break Apart and Join do not work on linked objects:
use **Artwork > Unlink** first.

## Offsets

**Artwork > Offsets** adds outlines at a distance round the selected
objects (**Outside**) or in them (**Inside**):

- **Distance** of the first outline, the number of **Outlines** and the
  **Spacing** between them.
- **Corners**: **Round**, **Sharp** or **Cut**.
- **Make**: a **Line**, a **Vector** or a satin **Border** of a width.
- **Border position** (for a border): **Outside the line** (away from the
  middle of the objects, so a border at distance 0 does not cover them),
  **Centered on the line**, or **Inside the line** (toward the middle of
  the objects). Outside and inside stay the same for outlines inside the
  objects.

To put a border around objects, use **Digitize > Border**: a plain border, a
decorative border or a linked border. See [Drawing objects](digitizing).

With more objects, **Objects** says how their outlines go together:
**Together** makes one outline round the objects that touch, **Separate** one
for each object in its own thread, and **Trimmed** stops the outline of an
object at the outline of an object that is over it.

**Beside lines** adds open lines beside the selected lines, on the left, on
the right or on both sides, in the direction of the line. They end where the
line ends. Where a line turns tighter than the distance, the new line cuts
the corner. The canvas shows all lines before you add them.

## Export outlines

**Output > Export Outlines** writes the shapes of the objects at real
size, for vector programs and cutters. The type of the file is your choice:
SVG, PDF, EPS, DXF or EMF. SVG, PDF and EPS keep the gradients. EMF has the
middle color of a gradient. DXF has only the lines, with a layer for each
color. For appliqué pieces, use
**Digitize > Cutter File**.
