---
id: tutorial-stitch-control
title: "Tutorial: control the stitches"
group: tutorials
path: drawing
time: 12
level: practice
before: tutorial-sew-well
keywords: tutorial, underlay, own layers, edge run, rows, offset, brick, row ends, slanted, pull compensation, density, stitch control, professional
---
# Tutorial: control the stitches

In this tutorial you set what is under the stitches and where each needle
point goes: the layers of the underlay, the pattern of the rows and the
width of a column. The program does this by itself for most designs. Do it
by hand for a difficult fabric or a special look.

## Set the underlay

1. Click [Open the start design](sample:stitch-control). It has a fill and a
   satin column.
2. Click **Digitize > Select > Select**, then click the fill.
3. In Object Properties, set **Underlay** to **Own layers**. The list shows
   the layers that the fill sews now, in the order to sew.
4. Click **Add layer**. A layer of open rows is now at the end of the list.
   Change its **Spacing** and **Angle**, or remove it with the ×.

An edge run holds the edge of the shape. Rows across the top rows hold the
fabric and lift the thread.

## Set the rows

1. Open the part **Rows** of Object Properties.
2. Set **Offset of the rows** to **Two steps**. The needle points of each row
   are now a set part of a stitch after those of the row before. 50 % and
   50 % makes bricks.
3. Set **Row ends** to **Slanted ends**: one needle point at each turn, so
   there are fewer holes at the edge. It is good below a border.

![The fill with bricks, and the column](stitch-control-rows)

## Set the column

1. Click the red column.
2. Set **Pull compensation** to 0.4 mm. The column sews wider, because its
   stitches pull the fabric together.
3. Push **Esc**.

## Check it

1. Click **View > Show > Thread Look**, and select **Thread Look** in its
   menu. Zoom in to see the bricks.

Sew a test on the real fabric before you use the settings for an order. To
use them again, make a style of the object (**Hoop > Fabric and Styles**).

## If it does not look right

- **There is no part "Rows".** The fill has a stitch type with no straight
  rows. Set its stitch type to **Tatami**.
- **The fill does not look like bricks.** Look at the two numbers next to
  **Forward, back**. Both must be 50 %.

## Next

- [Tutorial: make a design sew well](tutorial-sew-well)
- [Objects and stitches](objects-and-stitches)
- [Stitch types](stitch-types)
