---
id: tutorial-applique
title: "Tutorial: an appliqué"
group: tutorials
path: decoration
time: 15
level: practice
before: tutorial-first-design
keywords: tutorial, appliqué, applique, fabric piece, placement, tack-down, cover, satin, stop, cut, cutter file, layers, combine, partial, from selection, back to original, border as cover, fill with fabric, quilt, stained glass, merge, pattern sheet, blanket stitch, E stitch, zigzag, raised, frame out, cutting line, fabric picture
---
# Tutorial: an appliqué

In this tutorial you make an appliqué heart: a piece of fabric that the
machine sews onto the garment. An appliqué covers a large area with few
stitches.

You need a piece of cotton fabric for the heart, the garment fabric, a
backing, and sharp small scissors.

## Make the appliqué

1. Click [Open the start design](sample:applique-heart). It has a red
   heart: a fill.
2. Click **Digitize > Select > Select**, then click the heart.
3. Click **Digitize > Appliqué > To Appliqué**. The fill becomes an
   appliqué object with the same outline.
4. Push **Esc**.

You can also draw an appliqué: click **Digitize > Appliqué > Appliqué**,
click round the shape (right clicks make the curves), and push **Enter**
two times (the shape has no holes).

## Set the steps

Select the heart. Object Properties shows the **Steps** of the appliqué:

1. **Placement line, then stop**: a line that shows where to put the
   fabric. The machine stops after it.
2. **Tack-down**: stitches that hold the fabric. Use a **Zigzag** for
   fabric that frays; set the **Zigzag width** and the distance **Inside
   the outline**. **Stop to cut the fabric** makes the machine stop after
   the tack-down.
3. **Cover**: stitches over the cut edge, usually **Satin**. Set the
   **Cover width** (3 to 4 mm is usual) and the distance **Outside the
   outline**.

Set the **Fabric Color**, so the canvas and the pictures show the fabric
of the heart. **Fabric surface** sets its weave in the 3D look (twill if
you do not set it).

## Check it

1. **View > Show > Appliqué Fabric** is on: the fabric shows under the
   stitches.
2. Click **View > Show > Thread Look**, and select **Thread Look** in its
   menu.
3. Click **View > Stitch Cursor > Stitch Player** and play the sew-out.
   Look at the two stops.
4. The worksheet (**Output > Print > Print Preview**) lists each stop.

![The appliqué heart with its fabric](applique-heart)

## Sew it

1. Hoop the garment with the backing, and sew the placement line. The
   machine stops.
2. Put the fabric piece over the line, a little larger than the line.
3. Sew the tack-down. The machine stops.
4. Take the hoop off the machine (do not unhoop the fabric). Cut the
   fabric close to the tack-down, outside it.
5. Put the hoop back, and sew the cover.

## Other covers and steps

- **3. Cover** has five kinds. **Satin** covers the edge fully. **Zigzag**
  is open and soft. **E stitch** and **Blanket stitch** are a line next to
  the edge with stitches into the fabric, for fabric that does not fray.
  **Raised satin** stands up.
- **Turn at the corners** makes the stitches of a column turn into each
  corner. It is on for a new zigzag or raised cover.
- **Placement line outside**: 1 or 2 mm, and you see the line round the
  fabric piece that you put on.
- **Cutting line, then stop**: a line on the fabric before the tack-down.
  Cut along it when the machine stops. There is no stop after the tack-down
  then. A hole or a narrow piece with no room for the line has none, and
  Object Properties says so.
- **Frame out at the stops**: before each stop, the machine cuts the thread
  and moves the frame out to you, and then it goes back to the exact place.
  **Needle place** sets how far: **Auto** is the back of the hoop. **The
  hoop on the machine must be the hoop of the design**: in a smaller one
  the needle would hit the frame. PES, PEC, VP3, HUS and SEW files do not
  have this move. Switch it off if your machine has its own frame-out function.

## Show your fabric

Take a photo of the fabric from straight above. Click **Digitize >
Appliqué > Fabric Pictures**, then **Add Picture…**, and set the real
width of the fabric in the photo. **On the Selection** puts it on the
selected appliqué; **Fabric picture** in Object Properties does too, and
each piece can have its own under **Layers**. The canvas, the 3D look and
the approval sheet show it.

## Fabric from a drawing

For a drawing of many areas (a quilt, a window of colored glass):

1. Draw or import the lines.
2. Click **Digitize > Appliqué > Fill with Fabric**.
3. Click each area between the lines. Each click adds a piece to the same
   appliqué, so all the pieces sew with the same stops. Gaps up to 0.8 mm
   close. Shift+click starts a new appliqué, for example for other fabric.

**Merge Fabric Pieces** makes one piece of the pieces that touch. **Edit >
Break Apart** makes an appliqué of each piece.

## Print the pieces

**Digitize > Appliqué > Pattern Sheet** makes a PDF with each piece at full
size and with a number. The line is the cutting line with its distance if
the appliqué has one, or the outline. Print it at 100 % and measure the test line. A
piece that is larger than the paper goes on more sheets: cut them on the
gray frame and join them at the marks with the same letter. Turn on
**Pattern sheet of the appliqué (PDF)** in **Output Design**, and the
worksheet shows the same numbers and a list of the pieces.

## Cut the piece with a cutter

If you have a fabric cutting machine, click **Digitize > Appliqué >
Cutter File**. It writes the cut lines of the appliqué pieces at real
size, as SVG or DXF: the same lines as on the pattern sheet. Cut the piece before you sew; then the tack-down
needs no cut.

## More appliqué

- **Combine Appliqué** joins the selected appliqué objects: all
  placement lines first, then all tack-downs, then all covers, with one
  stop for each step.
- **Appliqué from Selection** makes one appliqué object of the selected
  fills and shapes: overlapping shapes become one piece. A selected satin
  border on an edge is the cover of that edge and sews after the
  appliqué, so a fill with a border becomes fabric with the same border.
  A closed satin border alone becomes fabric inside it.
- **Back to Original** puts back the objects that the selected appliqué
  replaced (also after you move it), and removes the appliqué.
- An appliqué object can have more pieces, on up to four **Layers**: a
  piece on layer 2 goes on the fabric of layer 1.
- **Edges with cover**: clear an edge where another object covers the
  fabric edge (a partial appliqué).

## If it does not look right

- **The fabric frays out under the cover.** Make the **Cover width**
  larger, or use a zigzag tack-down.
- **The cover does not reach the fabric edge.** Cut the fabric nearer to
  the tack-down, or set **Outside the outline** larger.
- **To Appliqué is gray.** Select a fill first.

## Next

- [Tutorial: a lace ornament](tutorial-lace)
- [Tutorial: a monogram on a towel](tutorial-towel)
- [Objects and stitches](objects-and-stitches)
