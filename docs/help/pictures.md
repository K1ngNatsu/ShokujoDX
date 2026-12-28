---
id: pictures
title: Pictures and Picture to design
group: design
keywords: picture, image, photo, png, jpeg, bmp, tiff, gif, backdrop, crop, adjust, brightness, contrast, sharpen, prepare colors, trace, click to stitch, picture to design, wizard, auto digitize, background, cut out, remove background, simplify, detail, specks, even out, colors, thread chart, stitches, auto, satin, fill, outline, line art, photo stitch, cross stitch, checks, finish
---
# Pictures and Picture to design

A picture can become embroidery in three ways:

- **Picture to Design**: a wizard makes the objects for you, step by step.
- **Trace** and **click to stitch**: the program makes vector shapes or
  objects from the color areas of a backdrop picture.
- **By hand**: you draw the objects on the backdrop picture with the
  Digitize tools.

A logo or a drawing with a few flat colors gives the best result.

## The backdrop picture

**File > Load Backdrop Picture** puts a PNG, JPEG, BMP, TIFF or GIF picture
under the design, dimmed, so you can draw on it. A photo from a phone
comes in upright, and without the place, the time and the camera that the
phone wrote in it: the design file does not give them to a customer. The
picture is locked, so a click on it does not move it.

The **Backdrop** part of Object Properties (click an empty place of the
canvas) has:

- **Show**, **Lock**, and the dimming of the picture.
- **Width** (the height follows), **Center X** and **Y**.
- **Replace…** loads another picture in place of this one.
- **Add Picture…** puts one more picture on top. A list shows all the
  pictures, the top one first: click a picture to change it, and use the
  arrows to move it up or down. Trace, crop and the other picture tools
  work on the picture that you clicked.
- **Edit in Another Program** opens the picture in the picture program
  of the computer. Save it there: the backdrop changes here.
- **Remove**.

The backdrop does not sew.

You can also copy a picture in another program (a screenshot, a picture
from the web) and push **Ctrl+V** on the canvas, or click **Artwork >
Picture > Paste Picture**. A new picture over other ones is not locked:
drag it to its place, then lock it.

![The leaf logo as a backdrop picture](logo-by-hand-start)

## Picture tools

**Artwork > Picture Tools** has:

- **Adjust picture**: **Brightness**, **Contrast** and **Sharpen**. Click
  **Apply**.
- **Prepare colors**: fewer **Colors**, **Remove specks under** (areas
  with fewer pixels take the color round them) and **Clean edges**. The
  picture is then ready to trace or to digitize by hand. **Add these
  threads** adds a design thread for each color.
- **Crop Box**, **Crop Oval** and **Crop Shape** (Artwork > Picture) cut
  the picture to a box, an oval or a shape that you click.

## Trace and click to stitch

- **Trace Picture**: each color area of the backdrop becomes a vector
  shape in its color (not the background). **Smoothing** sets how far
  the curves can go from the pixel edges; **Corners** sets which turns
  stay sharp; **Leave out areas under** skips small areas. The smoothing
  keeps the shapes: a thin area (a line, or a wall between two colors)
  keeps its width, and a long straight side stays straight. A small
  round corner between two straight sides stays round; a corner of one
  pixel stays sharp. Then use
  **Artwork > Convert** to make embroidery of the shapes. A picture with
  a clear background (a PNG logo) has no background color: all of its
  art traces, also a part that touches the edge. A badge or an icon with
  four clear corners (round corners) also has no background color: its
  frame or its plate is a part of the art. A logo has its main
  colors: the shades at the soft edges of its shapes go into the color
  next to them.
- **Click to Stitch**: click a color area of the picture. It becomes a
  **Click Fill** (with its holes), a **Fill, No Holes**, a **Click Satin**
  (satin columns along its middle), a **Center Line** (a running line
  along its middle) or a **Click Outline** (a running line round it).
  Choose with the buttons next to the tool. The tool takes the area under
  the pointer: it does not snap to the grid, the guides or the objects.
  The Center Line of an area with branches sews as one network
  (**Branching**), with no trim between the branches. The line art of
  Picture to Design sews in the same way.

## Picture to design

**Artwork > Picture to Design** (also on the start page) opens the
wizard. Each step shows its result on the right. Click **Next ›** and
**‹ Back** to go between the steps. In the preview, scroll to zoom and
drag with the right or middle button to pan.

### Picture

Choose the picture, the **Design width**, and what to **Make**:

- **Color areas** (a logo, a drawing): fills, satins and outlines.
- **Photo stitch** (a portrait, a photo): rows or scribbles whose density
  follows the light and dark of the picture.
- **Cross Stitch** (a chart of crosses): a cross in each cell of a grid.

Crop the picture first (Artwork > Picture) if you want only a part of it.

### Background

Remove the parts that must not sew:

- **Smart > Cut out subject**: drag a box round the subject, with a
  little background all round it. Then paint with **Mark keep** over
  parts of the subject that went, and with **Mark remove** over
  background that stayed. Each mark cuts again. On a picture with a
  clear background, the box keeps all of the picture in it, and **Mark
  remove** removes the colors that you mark.
- **By Color**: click a color to remove it, **Only the area I click** or
  **This color everywhere**, with a **Tolerance**. **Remove the edge
  color** removes the most common color at the edges of the picture: it
  works well on a plain background only. If the four corners are clear,
  or half of the edge or more is
  clear, it removes nothing.
- **By hand**: the **Erase brush** and the **Restore brush**, or a
  **Box** or **Lasso** with **Erase inside**, **Keep only inside** and
  **Restore inside**.
- **Clean up**: **Shrink the edge by** clears a band at the edge of the
  cut-out (the mixed colors of the old background); **Remove bits under**
  removes small bits that stay and fills small holes.

**Undo** and **Start again** go back.

### Simplify

- **Detail** (the size of a pixel): smaller gives more detail; larger gives
  simpler shapes and fewer small areas. For a logo (flat colors), the
  wizard chooses the detail that its thin parts need (small letters and
  the gaps between them), from 0.15 to 0.4 mm, and **Remove specks
  under** with it. When you set one of them, both stay as you set them.
  For a logo, the detail sets the colors and the areas; the edges of the
  shapes and of the stitches come from the picture, so the straight sides
  and the corners of letters stay as in the picture.
- **Remove specks under**: areas smaller than this take the color round
  them.
- **Smooth noise** removes grain. **Even out** makes flat areas even
  (JPEG blocks, the grain of a scan) and keeps the edges sharp.
- **Clean edges**.
- **Colors from the thread chart**: the colors are threads of the chart
  of the Threads panel. If you select another chart or change the thread
  stock, the wizard uses the new colors.

### Colors

Set the number of colors (1 or more). At the start, a logo has the
number of its main colors, and the number changes when the background
changes, until you set it. Clear a color to leave it out (no stitches),
or use **Merge into** to join it with another color. Each color shows
its thread of the chart of the Threads panel. Two colors that are
clearly different get two threads, also when one thread is the nearest
to both.

### Stitches

For each color, in sew order (the first sews first, under the others),
select the stitch: **Auto (satin if narrow)**, **Fill**, **Satin**,
**Outline**, or **Artwork only (no stitches)**. **Sew earlier** and
**Sew later** change the order. The settings:

- **Overlap**: fills grow by half of this, so colors that touch overlap
  and no fabric shows between them.
- **Auto satin up to**: Auto makes a satin of a long area narrower than
  this. A satin area sews as **To Satin** (**Artwork > Convert**) sews a
  shape: one column
  if one column sews it well, else a column for each stroke, in an order
  with few trims and with travel under the columns. If the columns do not
  cover the area, it is a fill.
- **Details on top up to**: a small detail inside an area sews on top of
  it, and the area has no hole there.
- **Small areas under**: Auto makes a smaller area a satin, or a run if
  it is very narrow.
- **Fill along each area**: each fill sews along the long side of its
  area, and fills that touch get angles 30° or more apart.
- **Text as lettering**: with **Auto**, a line of three or more letters of
  one color becomes lettering from shapes (see
  [Lettering from shapes](lettering-from-shapes)): satin columns along the
  strokes of each letter, with few trims. You can then change it as
  lettering. The small holes of the letters (in an R, a P or an A) come
  from the picture, also when they are smaller than the detail. A word of
  two letters on one baseline is lettering too, if the picture has a line
  of text of its color. Two letters that touch (as "mm") are one letter.
  Letters with strokes wider than **Auto satin up to** sew as fills. A
  line of text at a slant of up to 45° is lettering too. Long areas with
  thin strokes for their height (the strands of hair in a drawing) are
  not letters.

With **Auto**, thin, long, dark areas (the outlines of a drawing) sew
last, as runs or narrow satins. The letters of a line of text are not
outlines.

### Photo stitch

Choose the **Style** (**Rows**, **Color rows** or **Scribble**), the
**Row spacing** or **Point spacing**, the **Row angle**, the **Contrast**
and **Brightness**, and the **Thread colors**.

### Cross stitch

Choose the **Cell size** and the number of thread colors.
**Three-quarter crosses at the edges** makes slanted edges smoother.
Print the chart with **Specialty > Cross Stitch > Chart**.

### Finish

The step shows the numbers of the result and the **Checks**: many trims,
very small objects, long stitches, thread that builds up, two colors
that are almost the same, and a thread of almost the color of the
fabric (**Color > Fabric Color**; with no fabric color, almost white).
Such a thread shows little; its button leaves the color out, so the
fabric shows there. The picture of the result shows the stitches on the
fabric color. Set **Fabric color** here for the garment of the design (a
dark shirt): the picture and the checks use it, and **Finish** gives it
to the design. **Not set** goes back to no fabric color. A check can
have a button that changes the
settings to fix it. For many trims, the button removes the small areas
(smaller than **Small areas under**) if there are many: each small area
sews apart, with its trims. For a picture with text, the wizard does not
offer less detail, because the small letters need the detail. Then
click **Finish**: the objects go into the
design. **Group the objects** and **Hide the backdrop picture** are
options. Undo takes all the objects back.

While the wizard makes a preview, the preview shows **Working…** and the
last picture. You can change more settings: the wizard stops the old
preview and makes one with the newest settings. If a preview takes too
long, click **Stop**. Change a setting to make the preview again.

**Cut out subject**, the marks and **Remove the edge color** also work in
the background. The picture shows **Working…** until the change is done,
and the other tools of the Background step wait.

![The Background step of the wizard](patch-background)

## Tips

- A photo has many small areas, and each needs a trim, if no later color
  covers the way to the next area (hidden travel). Use **Cut out
  subject**, less detail and larger specks, or **Photo stitch**. See
  [Questions and problems](troubleshooting).
- Picture to design makes a start. Check the sew order and the objects
  after, and change them as you need.
