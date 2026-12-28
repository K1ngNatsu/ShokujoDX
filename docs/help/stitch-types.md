---
id: stitch-types
title: Stitch types
group: design
keywords: stitch type, outline type, fill type, column type, satin, zigzag, e stitch, blanket, raised, tatami, square, coil, contour, string, motif, program split, flexi split, user split, offset, spiral, island coil, radial, maze, florentine, guide line, stipple, cross stitch, laydown, tartan, plaid, sett, gradient, meander, circular, guided, ripple, mesh, motifs, run types, backstitch, stem stitch, sculpture, blends, borders, buttonholes, carving, stamp, lean, bands, column bands, band overlap
---
# Stitch types

The stitch type sets the pattern of the stitches of an object. Set it in
Object Properties, or for many objects at once with **Stitches > Stitch Types**:

- **Outline Type**: the selected lines sew as a plain line, or as a
  column of a stitch type along the line (with a width).
- **Fill Type**: the stitch type of the selected fills.
- **Column Type**: the stitch type of the selected satin columns and of
  lines with a width.

Each change is one undo step. Put the pointer on a type in the list to
see what it does.

**Help > Samples** has a small design for each stitch type and each effect.
Click a picture in this topic, or a sample in that window: it opens in a new
tab, selected, with its settings in Object Properties. Change them and see
what they do. Your own design stays as it is.

## Lines

The run type (property bar and Object Properties):

| Run type | What it sews |
|---|---|
| ![Run](sample:try-run) Run | Even stitches along the line. |
| ![Backstitch](sample:try-backstitch) Backstitch | Two half steps forward, one back, like a hand backstitch. |
| ![Stem stitch](sample:try-stem) Stem stitch | A backstitch with the forward stitches a little to one side, like a hand stem stitch. |
| ![Sculpture run](sample:try-sculpture) Sculpture run | Triple and single stitches in turn, so the line looks like a string of beads. |
| Manual | The points of the line are the needle points. |

**3×** to **9×** in the list beside the run type sews each stitch that
many times (a bean stitch), for a heavier line.

**Own pattern** (for a sculpture run) sets its two kinds of stitches:
the length, how many times each stitch sews, and how many of them come
**in a row**. The stitches get a little longer or shorter, so that a
whole number of them fits between two corners.

**Shorter stitches on curves** (in **Effects**) keeps each stitch near
its line: where the line bends, the stitches get shorter, so no stitch
is farther from the line than the distance that you set. 0.1 mm is a
good start. Straight parts keep the set length. It works for lines,
ripples, redwork and branching.

The outline types of a line are also:

- **Motif run**: a motif repeated along the line. Set the **Motif
  length**, **Motif height** and **Gap**. In **Size and Curves**, **Size at
  the end** makes the motifs grow or shrink along the line, and **Fit
  corners and curves** keeps each motif off the next one: they start at the
  corners, lean with the curve and get smaller where it is tight.
- **Ripple**: copies of the line that get smaller round a point, or move
  along a guide line. Set the number of **Lines**, the **Size of the last
  line** and the **Point**. To add a guide, select the line and a guide
  line, then **Stitches > Direction > Ripple Guide**.
- A column type (see below): the line sews as a column of a set width,
  with the line as its middle.

![Motif run](sample:try-motif-run)

![Ripple](sample:try-ripple)

![Cord](sample:try-cord)

## Columns

| Column type | What it sews |
|---|---|
| ![Satin](sample:try-satin) Satin | Smooth stitches from side to side. For borders and lettering. |
| ![Zigzag](sample:try-zigzag) Zigzag | Open satin: stitches from side to side with space between them. |
| ![E stitch](sample:try-e-stitch) E stitch | Blanket stitch: a line on one side, with stitches across like the teeth of a comb. |
| ![Raised satin](sample:try-raised) Raised satin | Satin over more satin layers, so the column stands up. Best up to 7 mm wide. |
| ![Tatami](sample:try-column-tatami) Tatami | Rows of short stitches across the column, for wide borders. |
| ![Square](sample:try-square-column) Square | Square teeth from side to side, an open border. |
| ![Coil](sample:try-coil) Coil | Loops across the column, like a spring seen from above. Avoid sharp corners. |
| ![Contour](sample:try-column-contour) Contour | Lines along the column that follow its shape. |
| ![String](sample:try-column-string) String | Slanted stitches that overlap like twisted string. |
| ![Motif column](sample:try-motif-column) Motif column | A motif repeated along the column, as high as the column is wide. |
| ![Program split](sample:try-column-split) Program split | Satin rows with the needle points in a pattern that bends with the column. |

**Lean** (in Object Properties, for satin, raised satin and zigzag
columns) is the angle of the top stitches from square across the column,
from −45° to 45°. On a knit, stitches that lean a little do not sink
between the rows of the knit; a larger angle is a look. The underlay does
not lean. Near an end of the column the stitches fan from the corner, so
no needle point goes out of the column.

## Fills

| Fill type | What it sews |
|---|---|
| ![Tatami](sample:try-tatami) Tatami | Straight rows at the angle, in a pattern that does not show lines. |
| ![Satin](sample:try-satin-fill) Satin (and other column types) | The column type across the shape at the angle. The shape sews in parts, so no stitch goes outside it. |
| ![Square](sample:try-square) Square | Straight rows with the needle points in line: a grid of even stitches. |
| ![Double square](sample:try-double-square) Double square | Two layers of square stitching that cross, like a woven grid. |
| ![Contour](sample:try-contour) Contour | Lines that follow the shape from one end to the other. |
| ![Offset](sample:try-offset) Offset | Rings inside the edge, from the edge to the middle. |
| ![Spiral](sample:try-spiral) Spiral | One line that turns from the edge to the middle. |
| ![Island coil](sample:try-island-coil) Island coil | Rings of loops from the edge to the middle, like hand chenille work. |
| ![Radial](sample:try-radial) Radial | Lines from a center point out to the edge, like the rays of a sun. |
| ![Maze](sample:try-maze) Maze | An open line that goes round to the middle and back out between its rows. |
| ![Florentine](sample:try-florentine) Florentine | Rows that bend like a guide line. |
| ![String](sample:try-string) String | Straight lines from edge to edge that overlap in curves, like string art. |
| ![Cross stitch](sample:try-cross-fill) Cross stitch | Crosses on a grid, as in hand cross stitch. |
| ![Stipple](sample:try-stipple) Stipple | A meandering line that fills the shape and never crosses itself. |
| ![Motif fill](sample:try-motif-fill) Motif fill | Rows of a motif. A gradient changes the size from row to row; the ball bends the rows. |
| ![Program split](sample:try-program-split) Program split | Tatami rows with the needle points in a pattern that makes a picture. |
| ![Flexi split](sample:try-flexi-split) Flexi split | A program-split pattern that bends with the sides of the shape. |
| ![User split](sample:try-user-split) User split | Rows split where they cross lines that you draw. |
| ![Laydown](sample:try-laydown) Laydown | A light fill under the design that holds down the pile of towels and fur. |
| ![Tartan](sample:try-tartan) Tartan | Stripes of color in two directions, as on woven tartan cloth. |
| ![Gradient](sample:try-gradient) Gradient | Rows that change from one color to the next across the shape. |
| ![Meander](sample:try-meander) Meander | One line along a pattern of tiles (squares, triangles or hexagons). |
| ![Circular](sample:try-circular) Circular | Rings round a center point, sewn as a spiral. |
| ![Guided](sample:try-guided) Guided | Rows that follow one or more guide lines and change from one to the next. |
| ![Lace mesh](sample:try-mesh) Lace mesh | The net of free-standing lace: open rows in two directions, each sewn there and back. |

Some fill types have more settings in Object Properties: the **Pattern**
and **Pattern size** of the split types, the **Tiles** of a meander, **3D warp** of a motif
fill, and **Carving stamps** (shapes pressed into a tatami: the rows get
needle points along their lines).

## The layout of a pattern

Offset, spiral, maze, radial and circular fills have a layout: where the
center of the pattern is, and more. Select the fill and use **Stitches >
Direction > Pattern Layout** (or **Drag on Canvas** in Object Properties):

- The **cross** is the center. Drag it to where the lines meet.
- The **square** is the size. Offset, spiral and maze: the size of the ring
  that has the form of the shape. Radial and circular: the hole in the
  middle.
- The **round handle** turns the ring (Shift: steps of 15°).

The stitches change while you drag, and a drag is one undo step. The same
handles move, size and turn carving stamps, the tiles of a split pattern and
the rows of a motif fill, and the center of a ripple. Esc
goes back to Select.

In Object Properties, **Center**, **Ring size**, **Turn** and **Center
hole** are the same values as numbers. A hole keeps the needle away from the
point where many lines meet. **Reset Layout** puts the pattern back in the
middle.

## The rows of a fill

![Brick rows](sample:try-rows)

The part **Rows** in Object Properties has more settings for fills with
straight rows (tatami, gradient, program split and user split):

- **Offset of the rows**: where the needle points of each row are against
  the row before, in percent of the stitch length. **Two steps** has one
  number after a forward row and one after a back row; **List** has one
  number for each row. 50 % and 50 % makes a brick pattern; small equal
  steps make slanted lines.
- **Random** moves the needle points in the rows a little, so a large fill
  shows no lines. The same object always gets the same stitches.
- **Row ends**: **Square ends** have two needle points at each turn.
  **Slanted ends** have one: less thread and fewer holes at the edge, good
  below a border. With **Staggered ends** each second row ends a little
  before the edge.
- **Pull in percent** makes long rows longer than short rows (at most 2 mm
  at each end). **Other pull at the far end** gives the end that the angle
  points to a pull compensation of its own.

## Split patterns of your own

![Pattern with satin](sample:try-pattern-satin)

A **program split** has its needle points in a pattern of tiles. In the
patterns whose names start with **Satin**, parts of the tile sew as satin
with a plain fill round them.

- **Distance of the tiles** in Object Properties puts space between the
  tiles, along the rows and across them. A plain fill sews in the space.
  **Shift of each row of tiles** moves each row of tiles against the row
  before (50 %: like bricks).
- **Stitches > Patterns and Colors > My Patterns** (or **Mine…** next to the
  list of the patterns) makes a pattern from artwork. Draw one tile with
  lines, fills or vector shapes, or import it. Select it, type a name and
  use **Make from Selection**. Lines become lines of needle points. With
  **Areas** at **Satin**, the areas sew as satin; with **Outline**, the rows
  get needle points on their outlines.
- **Use for the Selection** gives the pattern to fills and satin columns.
- Your patterns are files. **File > My Assets** exports and imports them, to
  share them. A design keeps a copy of each pattern that it uses, so it
  sews the same on another computer.
- **Pattern Layout** moves, sizes and turns the tiles of a program split
  (not of a flexi split, which bends with the shape).

A stitch over satin is at most 7 mm long: wider satin gets needle points.

## Carving stamps

![Carving stamp](sample:try-stamp)

A carving stamp presses a drawing into the stitches: they get needle points
along its lines. It works on tatami and program-split fills, and on satin:
satin fills, flexi splits, satin columns and lines with a width.

- **Add a stamp…** in Object Properties puts a stamp in the middle of the
  object. Size it, turn it and move it there, or with **Pattern Layout** on
  the canvas.
- To make a stamp, draw it with lines, fills or vector shapes, or select an
  object. Open **Stitches > Patterns and Colors > My Patterns**, choose
  **Carving stamps**, type a name and use **Make from Selection**.
- **Carve into the Fill** presses a drawing in where it is: select the fill
  or the satin column and the drawing on it. The objects of the drawing go
  away; Undo brings them back.
- Your stamps are files, which **File > My Assets** exports and imports. A
  design keeps a copy of each stamp that it uses.

A line of a stamp shows best where the stitches cross it. On a satin of less
than about 2 mm there is no room for needle points.

## The parts of a satin fill

A satin fill of a shape with a hole or a bay sews in parts. The part
**Sections and travel** in Object Properties has their settings:

- **Overlap of the parts**: how much more one part goes under the next. Use
  it when fabric shows between two parts.
- **Own angle away from the line** (with a direction line): the stitch
  angle of the parts that the line does not reach.
- **Travel from the edge**: how far from the edge the stitches from one part
  to the next go. This setting is there for the other fills too.

## Even density in curved fills

Contour, radial, guided and Florentine fills have **Even density** in Object
Properties. With it, the rows are one distance apart in all of the shape:

- **Contour**: the rows are parallel to the middle line of the shape. In a
  narrow part there are fewer rows.
- **Radial**: each line starts where the circle has room for it, so the
  center has no needle pile.
- **Bend Rows** and **Follow Lines**: the rows keep their distance where the
  line is steep, and rows end where two lines come together.

**View > Density Map** shows the layers of thread.

## Fills with lines: guide lines and split lines

- **Bend Rows** (Florentine): select a fill and a line, then **Stitches >
  Direction > Bend Rows**. The rows bend like the line. The line is used up.
- **Follow Lines** (Guided): select a fill and one or more lines, then
  **Follow Lines**. The rows follow the lines and change from one to the
  next.
- With **Bend Rows** and **Follow Lines** you can select several fills: the
  same lines shape all of them, so the rows go on from one fill to the next.
- **Fill Between Lines**: select two open lines. They become a fill between
  them, and its rows flow from the one line to the other.
- **Split Lines** (User split): select a fill and one or more lines, then
  **Split Lines**. The rows are split where they cross the lines, so the
  lines show in the fill.

Object Properties shows the number of guide or split lines, with a
button to remove them.

## Tartan

1. Select a fill, then **Stitches > Patterns and Colors > Tartan**.
2. Type the **Sett**: a color code and a thread count for each stripe,
   for example `K4 R24 K24 Y4` (K black, R red, Y yellow). **Setts…** has
   some setts to start from. The window lists all the color codes.
3. **Mirrored**: the stripes go out to the last stripe and back, as in
   most tartans.
4. **Width of one count** sets the size of the stripes.
5. Click **Make Tartan**.

The program makes one fill for each color, in one group. A tartan has a
trim between the stripes of one color, so no thread goes over the other
colors.

## Gradient

1. Select a fill, then **Stitches > Patterns and Colors > Gradient**.
2. Add the colors, each with a thread and a place from 0 % (one side of
   the shape) to 100 % (the other side).
3. Click **Make Gradient**.

The fill angle sets the direction of the rows. Each row has one color, so
the density stays the same. A gradient of one color alone fades to the
fabric.

## Bands

![Bands](sample:try-bands)

1. Select a satin column, then **Stitches > Patterns and Colors > Bands**.
2. Choose a thread for each band, from the first side of the column.
   **Add band** adds a band (at most six).
3. **Overlap** sets how far each band goes into the band next to it. A
   small overlap keeps the fabric from showing between the bands.
4. Click **Make Bands**.

The program makes one satin column for each band, in one group, with the
rails of the selected column. The bands have equal widths. The first band
sews the underlay of the whole column, and pull compensation goes only
out at the two sides of the column. The lean of a band changes the lean
of all the bands of the column. **Remove bands** makes the column one
thread again.

## Motifs

**Stitches > Patterns and Colors > Motifs** opens the motif library:

- **Use for the Selection**: lines become motif runs, satin columns motif
  columns, fills motif fills.
- **Create from selection**: the stitches of the selected objects become
  a motif. The left and right middle of their box are its reference
  points.
- **Rename** and **Delete** change your own motifs. Designs keep their
  copy of a motif.
- **Place with a Click** (also **Place Motif** on the ribbon) puts one motif
  on the design: click where its middle goes, or drag from its start to its
  end. The property bar has the motif, its length and its turn.

A motif fill has more settings in Object Properties:

- **Return rows**: another motif for each second row.
- **Fit the shape** makes the motifs and the rows a little larger or
  smaller, so that whole ones go from side to side. **Whole motifs only**
  leaves out each motif that the edge would cut.
- **3D warp**: **Globe** bends the rows as on a ball. **Perspective** makes
  the motifs smaller to the far side, as on a floor; **Other side** changes
  the far side.
- **Pattern Layout** moves the rows (or the middle of a warp), sizes the
  motifs and turns the rows on the canvas.

## Families

A family makes an item from some numbers: the family **Waves** makes a
motif from the number of the waves and their height. Most of the motifs,
the program-split patterns, the carving stamps and the clipart items of
the program come from families, and you can make an item of your own.

- **Stitches > Patterns and Colors > Families** opens the Families window. A
  **Families…** button is also in the Motifs window, next to the lists of
  the patterns and of the stamps in Object Properties, and in the Clipart
  panel.
- Choose the kind and the **Family**. **Built-in items** are the items of
  the family that are in the lists of the program. Change the numbers: the
  picture shows the item.
- **Use for the Selection** uses a motif or a pattern for the selected
  objects. **Add to the selected fills** puts a stamp in the middle of
  each selected fill. **Insert** puts a clipart item at the center of the
  view.
- **Keep in the library** adds a motif to your motifs, a clipart item to
  your clipart, or a pattern or a stamp to **My Patterns**, with the **Name** that you type.
- The **Description** is the name of the family and its numbers, for
  example `Waves: 2, 0.3`. The same description gives the same item.

A decorative border is a family too: in **Digitize > Border**, **Shape**
gives a border another shape, and **Size of the stitches** makes its
stitches smaller or larger.

## Blends

![Color blend](sample:try-blend)

**Digitize > Blends** blends two or more colors in one satin column, or in
one fill whose stitches are rows or rings. The layers share the rows, so
each row has one color and the blend is not thicker than one color.

- Select the object, click one of the ready-made blends, then click **Make
  Color Blend**. **Nearest threads of the design** uses the threads that
  you have; without it, the colors of the blend are new threads.
- **Blend Two Colors** goes from the color of the object to the **Second
  color**.
- The window shows the stitches and the trims in one color and as a blend,
  before you make it.
- For a blend that is made, each layer has its color and its **Density** at
  five places, from the start to the end. **Make 100 %** changes the
  densities so that no row stays open and no row has two colors.
- The layers stay one blend in a group with other objects, in a copy, and
  when one cut divides all of them.
- **Knife** and **Split at Needle** cut all layers. Each piece is a blend of
  its own, and the colors go on over the cut.
- A stitch type or a command that cannot share rows (**Maze**, **To Outline**
  or **Weld**, for example) makes one object of the blend, in the
  color of its first layer. A message says so.
- A new stitch type for one layer is for all layers of the blend.
- **Save as My Blend** keeps the blend for other designs. **File > My
  Assets** exports your blends, to share them.

## Borders

**Digitize > Border** adds a border round shapes. **Decorative** adds a
border (satin, runs, blanket, rope or motifs) round the selection, or
round the whole design if nothing is selected. Set the **Space round the
objects**, then click **Add Border**.

## Buttonholes

**Digitize > Buttonholes** makes buttonholes and eyelets in seven shapes
and in standard sizes: one, or a string along the selected line. See
[Buttonholes and eyelets](buttonholes).
