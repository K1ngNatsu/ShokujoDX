---
id: arranging
title: Arranging and the sew order
group: design
keywords: arrange, rotate, turn, mirror, flip, skew, slant, reference points, center, align, space evenly, distribute, same size, copies, arrangement, copy again, copy with drag, reference line, mirror merge, array, rows, oval, wreath, kaleidoscope, reflect, group, ungroup, lock, unlock, sew order, sequence, color changes, shortest order, cap order, closest join, click order, quicker to sew, merge threads, small details, trim distance, gaps, join while drawing
---
# Arranging and the sew order

The **Arrange** tab moves and copies objects, and sets the order in which
they sew.

## Transform

- **Rotate 90° Left**, **Rotate 90° Right** ([Ctrl+R](key:RotateCw)) and **Rotate 180°**
  turn the selection.
- **Mirror Left-Right** (H) and **Mirror Up-Down** (V) mirror it.
- **Center in Hoop** moves the selection to the hoop center.
- **Mirror Line**: click two points of a line; the selection mirrors
  about it. Hold **Ctrl** to keep the original.
- **Ref Points**: click two points on the selection, then the places
  where they go. The selection moves, turns and scales to fit.
- **Ref Line**: click the two ends of a line on the selection, then
  type the length and the angle that the line must have. The first end
  stays. With **Scale the objects to the length** off, the objects only
  turn.
- **Rotate** turns the selection by the angle in the field next to it
  (clockwise). **Skew** slants it by the X and Y angles.

To turn all of the design in the hoop, use **Hoop > Rotate Design**.

## Align, space and size

Select two or more objects. The first selected object is the one that
the others follow.

- **Align**: **Left**, **Center**, **Right**, **Top**, **Middle** and
  **Bottom** edges.
- **Space and Size**: **Across** and **Down** space three or more objects
  evenly. **Same Width**, **Same Height** and **Same Size** give the
  selection the size of the first selected object.

## Copies

- **Copy with a drag**: hold **Ctrl** or **Alt** while you drag objects, or
  their turn handle. The objects stay, and a copy goes with the pointer. On
  a touch screen, turn on **Arrange > Copy with Drag**.
- **Copy Again** ([Ctrl+Shift+D](key:CopyAgain)) makes the last copy one more
  time, at the same distance and turn. A move, a turn or a scale of the copy
  counts. For a row of ten copies, drag one copy
  and press the keys nine times.
- **Arrangements** opens a window that makes copies of the selection. The
  canvas shows the copies while you change the values, and **Make Copies**
  makes them.
  - **Mirror**: a mirror copy to the right, below, or both, with a gap.
  - **Rows and columns**: rows and columns of copies. The distance counts between the
    edges, or from center to center. Every second row can start more to the
    right (**Half** makes bricks), and can be mirrored.
  - **Wreath**: copies round a center below the selection, at a radius.
    With **Oval**, the radius across is another one. **Copies stay upright**
    keeps the copies from turning.
  - **Kaleidoscope**: a wreath with a mirror copy in each part.
  - **Merge copies that touch**: fills that overlap become one fill, and
    lines and columns whose ends meet become one.
- **Mirror Right**, **Mirror Below** and **Mirror Both** add mirror copies
  at once.
- **Reflect**: click two points of a line; a mirror copy of the selection
  is added.

![The wreath](wreath)

## Group and lock

- **Group**: a click on one object selects all of the group. A
  double-click on an object of a group selects that object alone, for
  example to change its stitch type; a click on an object outside the
  group selects groups as a whole again. When a group is selected, the
  Properties panel also has a button for each object of the group.
  **Ungroup** takes the selection out of its groups.
- **Lock**: locked objects cannot be selected or changed. **Unlock All**
  unlocks them.

## The sew order

The **Sequence** panel shows the objects in the order that they sew. An
object that sews later lies on top. Drag objects in the panel, or use the
buttons at its top. Near the top or the bottom edge of the panel, the
list scrolls during a drag.

- Double-click the number of an object, type its new place in the sew
  order (for example 1 to sew it first) and push **Enter**. **Esc** keeps
  the old place.
- **Compact rows** (a button of the row at the top of the panel) shows one
  line for each object, with a small picture. It helps in a long list.

- **To Start**, **Back One**, **Forward One** and **To End** move the
  selection in the order.
- **Back One Color** and **Forward One Color** move it past the objects
  of one color.
- **By Click Order**: Ctrl+click objects in the order you want, then
  click this.

![The dots in the shortest order](sew-order-after)

## Fewer color changes and trims

Each color change stops the machine (or changes the needle), and each
trim takes time.

- **Fewer Color Changes** merges blocks of one color where no overlapping
  object is in the way. What is on top stays on top. The Sequence panel has
  the same command in its **Improve** menu (the magic wand), with the number
  of color changes that it removes.
- **Group by Color**: the fewest color changes. It can put an object
  below one that covered it, so check the design after.
- **Shortest Order** sews the objects of each color nearest first, so the
  needle does not go to and fro: less travel and fewer trims. The colors
  and what is on top do not change. A message at the canvas tells how many
  trims and how much travel it saved.
- **Closest Join**: each object ends at the point nearest to the next
  one, which starts there. Short gaps then get travel stitches, not trims.
  With **Join While Drawing** on, each object that you draw joins the object
  before it like this, if both have the same thread.
- **Quicker to Sew** does four things in one window, each on or off: **Merge
  similar threads** (threads whose colors differ by the value or less become
  the thread that sews more), **Remove small details** (fills, satin columns
  and lines smaller than the size, not in groups), **Sew across gaps up to**
  (a gap to the next part of the same color up to this length gets a travel
  stitch, not a trim; the design keeps this value, and with it off the
  machine decides) and **Fewer color changes**. A table shows the threads,
  color changes, trims, stitches, sew time and the travel that shows, before
  and after, and the canvas marks the travel that shows. **Standard** sets
  the values of the first open. **Remove small details** also leaves locked
  objects, and the objects of border traces, linked shapes, buttonholes,
  appliqué and sketches. **Use This Order** keeps the result as one step
  that you can undo; **Cancel** goes back.

## Caps

A cap moves on its frame when the stitches pull it. **Cap Order** sews
the objects of each color from the center out and from the bottom up,
and lettering from the middle letter out, so the cap fabric does not
move. With a cap frame as the hoop, Design info warns when the order is
not so.

## The start and end points

The stitches of a fill or a satin depend on where the needle is when the
object starts, so a change of the sew order can change them a little.
Reshape shows the start (green) and the end (red) of the selected
object; drag them to change where it starts and ends. **Hoop > Hoop Options > Auto start and
end** sets where the needle goes before the first stitch and after the
last one.
