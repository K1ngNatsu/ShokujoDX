---
id: canvas
title: The canvas and the selection
group: design
keywords: dock, docked, command window, corner, canvas, zoom, pan, move, view, select, selection, crossing, box, lasso, nudge, arrow, handles, scale, hide, grid, guides, ruler marker, construction line, construction point, dashed, lock guide, guide color, intersection, rulers, snap, measure, views, split view, overview, other design, compare, side by side, panels, dark mode, two designs, both designs, copy to another design, move to another design, drag to a tab
---
# The canvas and the selection

The canvas shows the hoop and the design. The top of the canvas is the
back of the machine.

## Zoom and pan

- Turn the mouse wheel to zoom at the pointer.
- Drag with the middle or the right mouse button to move the view.
  At an edge of the canvas the pointer goes to the other side, so the
  view keeps moving (**Endless pan** in Options). On Linux with Wayland
  the pointer stops at the edge, and the view keeps moving with the
  mouse.
- Double-click the mouse wheel to see all of the design, as large as it
  fits (**View > Zoom to Design**).
- Push [Home](key:ZoomExtents) to see the hoop and all of the design (**View > Zoom
  Extents**).
- **+** and **-** zoom in and out (**View > Zoom In**, **Zoom Out**).
  Options sets the zoom step.
- **View > Zoom** also has **Zoom 100 %** (the real size; calibrate the
  screen in Options), **Zoom to Hoop**, **Zoom to Selection**, the
  **Zoom** tool (drag a box), a list of zoom factors, and ½× and 2×.
- **Previous View** goes back to the view before the last zoom.

## More views

- **View > Overview** shows a small window with all of the design. Drag
  in it to move the view.
- **View > Zoom > Views** has:
  - **Split View**: a second view next to the first, with its own zoom
    and the thread look. Use it to see the real size and a detail at the
    same time.
  - **New View**: up to three more views of the design.
  - **Other Design**: another open design next to this one (see below).

## Two designs side by side

**View > Zoom > Views > Other Design** shows a second open design, and you can work
on both. The same command, or the × over a view, goes back to one view.

- The active design has a frame in color, a pencil and its name in bold. The
  panels, the windows, the keys and Undo work on this design only.
- Click in the other view to make its design the active one. This first click
  does nothing else, but a drag of an object works at once. The mouse wheel
  zooms the view under the pointer.
- Each view has its own zoom, View options and stitch player, and each design
  its own hoop and machine. The list over a view shows another open design
  there. For two views of one design, use **New View**.
- Drag objects to the other view: they are **copied** there. Hold **Shift** to
  **move** them. A mark at the pointer says which. On a touch screen, buttons
  ask after the drop. **Esc** ends the drag. A drop beside the views takes the
  move back.
- Drag objects to the tab of a design: they go there at the same place, also
  when only one design shows.
- The copies keep their size, and their thread colors come with them. As
  with Paste, the link to a sketch and the original shapes of an appliqué do
  not come along. The drag
  is one undo step in each design that changes. To take back a move, use Undo
  in both designs.
- On a tall screen one view is over the other. On a small screen each view is
  a tab. Drag the line between the views to change their size.

## Select objects

- Click an object to select it. **Ctrl+click** adds or removes an object.
  **Shift+click** selects all objects between two objects in the sew order.
- Drag a box to the **right**: it selects the objects that are fully in the
  box. Drag a box to the **left**: it selects the objects that it touches.
- [Tab](key:SelectNext) and [Shift+Tab](key:SelectPrev) select the next and the previous object in the
  sew order.
- [Ctrl+A](key:SelectAll) selects all objects.
- **Lasso**, **Poly Select** and **Line Select** (Digitize > Select)
  select with a line that you draw: the objects inside a freehand line,
  inside a polygon, or the objects that a line crosses.
- **Edit > Select** selects **By Color** or **By Type**, and **At Stitch Cursor**.
- A click on one object of a group selects all of the group.

## Move and change the selection

- Drag the selection to move it. The corner handles scale it; the round
  handle turns it. When you scale, the middle stays in its place (the small
  cross); **Object Properties > Position and size > Scale from** sets
  another point. **Alt** while you drag a handle: from the opposite side.
- Type the place (**X**, **Y**) and the size (**W**, **H**) in the bar under
  the ribbon. The lock keeps the proportions.
- Double-click a fill, a satin or a line to change its nodes (the Reshape
  tool); **Esc** goes back. Double-click lettering to change its text.
- The arrow keys move the selection a little. **Shift** and an arrow key
  move it more. Options sets the distances.
- **Object Properties > Position and size** sets the place, width and
  height as numbers. **Keep proportions** keeps the shape. **Slant**
  leans the selection: ↔ moves the top to the right, ↕ moves the right
  side down (degrees).
- [H](key:MirrorH) and [V](key:MirrorV) mirror the selection; [Ctrl+R](key:RotateCw) turns it 90°. See
  [Arranging and the sew order](arranging) for all the ways to turn,
  align and copy.
- Right-click the selection for a menu of the edit and arrange commands.

## Hide and show

- [Alt+V](key:HideSelected) hides the selected objects on the screen, to see what is under
  them. They still sew. [Alt+V](key:HideSelected) with nothing selected shows all objects
  again. In the Sequence panel, a hidden object has an eye with a line
  through it: click the eye, or select the object and press [Alt+V](key:HideSelected), to
  show it again. While objects are hidden, the object menu (right-click)
  has **Show All**.
- **View > Filter** shows only some objects: **Only These Colors**,
  **Hide Others** and **Show Colors** (a list with a box for each color).
  **Show All** shows all again.
- **View > Show** turns on and off the parts of the picture: the object
  outlines (**Artwork**), the **Stitches**, the **Thread Look**, the
  **Jumps**, the **Needle Points**, the **Trims and Colors** symbols, the
  **Appliqué Fabric**, the **Vectors** and the **Density Map**.
  These choices stay for the next start.

## Grid, rulers and guides

- **View > Grid** shows a grid. Options sets the spacing and a major line.
- **View > Rulers** shows rulers at the top and the left side. Drag from a
  ruler to make a guide. Each guide has a marker on its ruler: drag the
  marker to move the guide, and drag it off the canvas to delete the
  guide. With the Select tool, you can also drag a guide line, and drop
  it on a ruler to delete it. Right-click a ruler (on a touch screen,
  push and hold it) for its menu: **Add Guide at** that place,
  **Construction Line**, **Construction Point** and **Remove Guides**.
- The rulers, the grid and the X and Y fields count from the hoop center.
  **View > Ruler Zero at Selection** moves this zero to the selected objects, or drag
  from the corner where the rulers meet to a place on the canvas. A
  double-click on the corner puts the zero back. The design keeps its zero.
- **View > Crosshair** shows two lines through the pointer. **Snap in
  X Only**, **Snap in Y Only** and **Scroll at Edge** are beside it.
- Double-click a marker (or a guide line with the Select tool) to type the
  place of the guide, from the hoop center.
- Right-click a marker (or a guide line or a construction mark with the
  Select tool) for its menu: **Position…**, **Move to Hoop Center**,
  **Color**, **Dashed** (else solid), **Locked** (a drag does not move
  it), **Duplicate** (a copy one grid step away) and **Delete**.
- **View > Construction Line** draws a dashed help line through two
  points, at any angle (Shift: steps of 15°). **View > Construction
  Point** puts a help point. They do not sew.
- **Remove Guides** removes all guides, construction lines and
  construction points.
- **Snap to Grid**, **Snap to Guides** and **Snap to Objects** make points
  and moves go to the grid, to the guides, or to other objects. With
  **Snap to Guides**, points also go to the construction lines and
  points, and to the places where they cross the guides and each other.
  With **Snap to Objects**, points go to the nodes, the midpoints, the
  centers and the edges of other objects.
- **View > Measure** measures a distance and an angle. Drag.

## Command windows

The windows of commands (for example Border, Offsets, Lettering, Monogram
and Fabric) dock at a corner of the canvas, as in CAD programs:

- A command window opens docked at the top left corner of the canvas.
- Drag it by its title, or by an empty place in it. Release it near a
  corner of the canvas: it docks at that corner. Release it at another
  place: it stays there.
- A docked window stays at its corner when the canvas changes size, for
  example when a panel opens.
- Two windows at one corner go one under the other.

## The workspace

- **Sequence** is a column at the left of the canvas, and **Object
  Properties** a column at its right. The other panels are icons on the
  narrow bars at the left and right edges of the window. Click an icon to
  open its panel over the canvas; click the icon again, or click on the
  canvas, to close it. The pin at the top of the panel keeps it open as a
  tab of the column of its side, and the × of that tab puts it back on its
  bar. Drag the inner edge of an open panel to make it wider. A right click
  on a bar hides or shows the names under the icons.
- **View > Panels** opens and closes each panel: Object Properties,
  Styles, Design info, Clipart, Sequence, Threads, Stitch list, Exports
  and Library. **Reset the Panels** (there and in the Options) puts all
  the panels back in their places and opens the closed ones.
- Drag the tab of a panel to put it in another place, or next to another
  panel.
- **View > Dark Mode** changes between light and dark panels.
- **View > Options** has the other workspace settings. See
  [Options](options).

## The stitch player and the stitch cursor

See [Checking a design](checking): the player shows how the machine sews
the design, and the stitch cursor marks one stitch.

## Touch screens

The program works with fingers on a touch screen (a tablet, or a computer
with a touch screen). After the first touch:

- Tap to click. Touch and hold for the menu of a right click.
- Put two fingers on the canvas to move the view, and pinch to zoom.
  While two fingers are on the canvas, the tools do nothing.
- The handles of the selection are larger, and the rotate handle is
  farther above the box. A tap takes the nearest point, handle or line
  near the finger.
- A bar at the bottom of the canvas has the keys of the draw tools:
  **Next** or **Finish**, **Remove Point**, **Cancel**, and **Done**,
  which goes back to **Select**. After an object, the tool changes back
  to **Select**; the line tools stay on until you tap **Done**. In sketch
  mode the bar has **Length** and **Add Dimension** for the Dimension
  tool, and **Done** and **Cancel** while a line or a spline has points.
- The line between two panels is wider for a finger. The button at the
  right edge of the canvas (also with a mouse) hides the side panels and
  shows them again.
- In a window that is narrower than 700 points and taller than it is
  wide, the side panels are under the canvas. Swipe the row of the ribbon
  tabs to see the other tabs.
