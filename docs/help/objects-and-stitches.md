---
id: objects-and-stitches
title: Objects and stitches
group: design
keywords: object, stitch, running, satin, fill, tatami, appliqué, lettering, vector, stitch object, density, spacing, underlay, light, heavy, double, pull compensation, stitch length, split, short stitches, liquid, omit last stitch, effects, accordion, hand stitch, cording, corners, mitre, auto jump, auto spacing, jagged edge, trapunto, properties, position, size
---
# Objects and stitches

A design is a list of objects. The program makes the stitches of each
object from its shape and its settings. When you change the shape or a
setting, the stitches change at once.

## Kinds of objects

- **Lines**: running stitches along a line (single, triple, or a column
  of a stitch type along the line).
- **Columns**: satin stitches across a column from one side to the other.
  Good for borders and letters up to about 10 mm wide.
- **Fills**: rows of stitches that cover an area (tatami and other fill
  types).
- **Appliqué**: a placement line, a stop, a tack-down, a stop and a cover
  satin. An appliqué object with more pieces can have up to four layers
  of fabric (Object Properties > Layers): each layer sews in turn, and
  the covers come last. See [Tutorial: an appliqué](tutorial-applique).
- **Lettering**: text in a font. Each letter has satin and fill parts.
  See [Lettering and monograms](lettering).
- **Vectors**: artwork with no stitches. **Convert** makes embroidery
  from it. See [Vector artwork and shaping](artwork).
- **Stitch objects**: stitches from a machine file or a photo stitch. The
  program sews them as they are. Reshape moves, adds and deletes single
  needle points. **Recognize Objects** (Artwork > Convert) changes them
  into running objects, satin columns and fills that you can scale and
  edit; **Recognize Outlines** changes them into fills.
- **Cross Stitch** and **rhinestones**: see [Specialty
  decoration](specialty).

## Object Properties

Select an object to see its settings in the **Object Properties** panel.
Each setting has a word next to it that tells what the value means, for
example "dense" or "long". Put the pointer on the name of a setting to
see what it does.

Select more objects to change them all. **Stitch settings** shows the
settings of the first object of a kind (runs, satin columns, fills,
appliqués or lettering), and a change goes to all the selected objects of
that kind. Each text keeps its words, its baseline and its place.
Each object keeps its other settings and its places (for example the
center of a radial fill). With objects of more kinds, **Settings of**
selects the kind. **Stitch type** makes the selected objects again as
fills, satin columns or outlines.

- **Thread**: the thread of the object.
- **Stitch settings** (for lettering: **Lettering**): the stitch type and
  the settings of the kind of the object.
- **Machine Functions**: see [Changing objects](editing).
- **Position and size**: the place, the width and the height, with
  **Keep proportions**; **Rotate**, **Mirror** and **Center in Hoop**.
  This part is folded at the start: click its title to open it. The
  property bar under the ribbon has the place and the size too.

Click the title of a part to fold it or to open it. The program keeps the
open parts for each kind of object. In a narrow panel, the word of a
setting is in the tooltip of its slider.

## The settings of the stitches

- **Density** (spacing): the distance between rows or satin stitches.
  Smaller is denser. 0.4 mm is normal. Too dense makes the fabric stiff
  and can break needles.
- **Stitch length**: the length of fill and running stitches. Short
  stitches follow curves better; long stitches are faster.
- **Angle**: the direction of the rows of a fill. The **Angle** tool sets
  it with two clicks.
- **Pull compensation**: extra width, because the stitches pull the
  fabric in. Stretchy fabric needs more.
- **Split stitches over**: satin stitches longer than this get extra
  needle points, so they do not snag.
- **Short stitches at curves**: shorter stitches on the inside of tight
  curves, and on a side that the stitches meet at a small angle, so the
  thread does not get too dense there.
- **Omit last stitch**: the column ends one stitch early, on the other
  side. Use it where a column joins the next column.
- **Liquid**: the stitch angle changes evenly along the column, also
  where the stitch angle lines turn it sharply.
- **Puff (3D foam)**: see [Specialty decoration](specialty).

## Underlay

Underlay is stitches under the top stitches that hold the fabric and lift
the top stitches.

| Underlay | Use |
|---|---|
| Normal | The program selects the underlay from the size of the object. |
| Light | Less underlay, for thin or delicate fabric. |
| Heavy | More underlay, for soft, stretchy or high-pile fabric. |
| Double | Two layers that cross: two zigzags on columns, two tatami layers on fills. |
| Lace | For free-standing lace: a run along the edge two times, then a zigzag or rows across it. |
| None | No underlay. Use it for small text and thin details. |
| Own layers | You select the layers, their spacing, angle and distance from the edge. |

**Own layers** starts with the layers that the object sews now, so its
stitches stay the same until you change a layer. In lettering, all letters
get one list: that of most of the letters. Where narrow and wide letters
have different layers, the other letters change. The list
shows the layers in the order to sew: change the kind of a layer, move it,
remove it, or add one. A column has center runs, edge runs and zigzags; a
fill has edge runs and rows. A negative distance from the edge puts the
layer past the edge, for example to hold a high pile round the object.
Make a style of the object to use its layers on other objects.

**Underlay for each section** (fills with straight rows): each part of the
fill sews its underlay and then its rows. Use it when a large fill with
holes or arms moves the fabric before its rows sew.

The fabric of the design (Hoop > Fabric) changes the underlay of the
objects that have automatic underlay.

## Effects of columns

![Auto spacing](sample:try-auto-spacing)

![Jagged edge](sample:try-jagged)

![Fade out](sample:try-fade)

The **Effects** part of Object Properties changes how a satin column
sews:

- **Accordion spacing**: the spacing changes from start to end, for
  shading. **Custom**: set the spacing at points along the object. Fills of
  rows, rings and motifs have it too.
- **Hand stitch**: needle points move a little at random, so the
  stitches look sewn by hand. **Hand look** has a value for each kind of
  movement: along the stitches (long and short stitches), across the
  stitches (other angles) and thicker stitches (some sew three times).
  **Variant** gives another random look.
- **Cording**: a line, a stop to lay a cord on it, then an open zigzag
  that holds the cord down. Set the width, the color and the name of the
  cord: the zigzag fits the width, the 3D view shows the cord, and the
  worksheet shows its length. A cord is not a thread, so the colors of the
  design stay.
- **Corners**: **Mitre** (the outer edge comes to a point), **Cap** (the
  outer edge is cut off straight) or **Lap** (the column stops and a new
  one starts over the corner).
- **Corner turn** (mitre corners of a closed line, such as a border
  trace): where the stitches start to turn before a corner. With 0 they
  turn at the corner; a larger value starts the turn sooner and keeps the
  density more even. The default is 1.5.
- **Auto jump**: no extra needle points in long stitches; stitches longer
  than the machine allows go as jumps.
- **Spacing measured at**: where across the column the spacing is
  measured on curves (0 at rail A, 0.5 in the middle, 1 at rail B).
- **Auto spacing**: narrow parts of the column get more open spacing,
  wide parts denser spacing.
- **Jagged edge**: the edge stitches end at random distances, for fur or
  grass. **Other jagged edge for side B** gives the two sides different
  amounts, for example one clean side.
- **Pull compensation** in percent, and **Rail B pull**: more pull for
  wider columns, and a pull of its own for side B.
- **Trapunto**: travel goes along the edge, not across the inside, so the
  inside can be padded.

## Corners of a line with a width

![Corners](sample:try-corners)

Below **Corners** there are more settings for the kind of corner:

- **Longest point** (**Mitre**): how far a sharp point goes out, in half
  widths of the column. A longer point is cut off flat. With 1 the corners
  are flat; with 5 also a very sharp corner keeps its point.
- **Corners from** (**Cap** and **Lap**): the line has a corner where it
  turns more than this angle. At a smaller turn the column goes round.
- **Overlap** (**Lap**): how far each part goes past the corner. 50 % fills
  a square corner.

## Density and repeats of columns

The part **Density and repeats** of Object Properties has more settings for
satin columns and for lines with a width:

- **Repeat each stitch**: each top stitch sews 3 or 5 times on the same
  needle points, for thick lines (also for E stitch and the other types).
  Use a larger spacing with it.
- **Spacing for the thread**: the spacing in percent. **From the thread**
  takes it from the weight of the thread: about 82 % for a 60 weight
  thread, 183 % for a 12 weight thread.
- **Own table for auto spacing** (with **Auto spacing** on): the spacing at
  each width of the column. The first table gives the stitches of **Auto
  spacing** without a table.
- **Short stitches below** and **Shorter by** (with **Short stitches at
  curves** on): how near the needle points of a side are where the short
  stitches start, and how much shorter they are. The normal values are
  0.25 mm and 15 %.

A style keeps these settings for other objects, and **Make Current** gives
them to the next objects that you draw.

## The current properties

New objects get the **current properties**: the settings of the
property bar and of the Styles panel. **Hoop > Make Current** takes the
settings of the selected objects; **Apply Current** gives the current
properties to the selected objects. See [Fabrics, styles and
templates](fabrics-and-styles).

## Stitch types

Each kind of object has stitch types: lines can be motif runs or
columns, columns can be zigzag, E stitch and more, fills can be contour,
spiral, motif fills and more. See [Stitch types](stitch-types).
