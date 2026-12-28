# Plan: faster daily work (phase P30)

Date: 2026-12-27 · Status: approved with the parity plan
(`parity-plan.md`). The owner
chose all of Milestone 6 on 2026-12-27.

## Goal

The work that users do most takes fewer steps: a key for each command, a
row of copies with one drag, a preview before the copies are made, and
shapes that are ready to use.

## Rules of the phase

- A design with none of the new settings gives the same stitches, the same
  machine files and the same project file, to the bit. A probe compares
  random designs with the program before the phase.
- The standard keys do not change, and a settings file of today keeps its
  contents.
- A copy keeps all of its object: the functions at a stitch, the objects
  that sew inside it, the links and the threads. One function maps the ids.
- A key never runs a command while the user types.
- A warning that the user switches off is quiet, not lost, if it is about a
  danger for the machine: Design Info, the checks and the sheets keep it.

## Milestones

1. **Keyboard shortcuts** (ADR 0310). The Change Shortcuts window: a key for
   each command, clashes before they are saved, sets with a name, and a file
   for a set. Tooltips, menus, help and lessons show the keys of now. Exit:
   each command of the ribbon can get a shortcut.
2. **Options and snapping** (ADR 0311, 0312). Snap in X or Y only, a zero of
   the rulers that moves, grid distances for X and Y, a crosshair cursor,
   scroll at the edge while drawing, the mouse wheel on the canvas, and a
   switch for each warning. Exit: each option has its text in four languages.
3. **Copy and transform** (ADR 0313). Ctrl+drag makes a copy, one key makes
   the last copy again, and a reference line takes a typed length and angle.
   Exit: a row of ten copies takes one drag and nine key presses.
4. **Arrangements** (ADR 0314). A live preview, distances by centers or
   edges, moved or mirrored rows, oval wreaths, copies that merge and join.
   Exit: the preview and the result are the same.
5. **Columns and shapes** (ADR 0315 to 0317). Columns to one side of the
   line, sections with other stitch types in one drawing, a shape library,
   offsets that separate and trim, and open parallel lines. Exit: each shape
   of the library can become a line, a column, a fill or artwork.
6. **Two designs side by side.** Not built: the owner decides (below).

Then the audit of the phase.

## Milestone 6: what it needs

Today **View > Zoom > Other Design** shows a second open design next to the
active one, with its own zoom, but only the active design takes edits. Two
designs that both take edits need this:

- **The state of a design.** `AppState` has about 140 fields. A tab that is
  not active keeps 15 of them (`tabs::DocSlot`: the document, the view, the
  selection, the stitch plan, the pictures). The tool, the drag, the points
  that the user draws, the nodes of Reshape, the hovered object and the open
  windows are of the program, not of a design, and `end_design_windows`
  closes them at each change of the tab. The safe way keeps one active
  design, as now, and makes the change of the active design cheap and
  silent: a click in the other canvas makes it active first, then the click
  goes on. A real second state (each command gets the design that it works
  on) touches about 2,800 places and is not worth it.
- **Focus.** The canvas that had the last click is active: a clear frame,
  the name of the design in its title, and the keyboard, the ribbon, the
  panels and the status bar follow it. A drag or a window that shows its
  changes must end, or refuse the change of the focus.
- **Undo.** Each design has its own history already. Undo works on the
  active design; a drag from one design to the other is one step in the
  target (and one in the source, if it moves).
- **The canvas.** `canvas::show` draws and takes input for the active
  design. The other view (`views.rs`) draws only. It needs its own rulers,
  hoop, guides and thread look; the tiles are by design already. Two large
  designs draw at the same time, so the time of a frame can double.
- **The panels.** Sequence, Object Properties, Threads and Design Info show
  the active design. They jump at a change of the focus, so each must keep
  its scroll place for each design.
- **Drag between them.** A drag that leaves one canvas shows its objects
  over the other one, and the drop goes through the paste of objects between
  designs (`paste_objects_with`), which takes the threads, the functions,
  the objects inside others, the motifs and the pictures. Copy is the
  standard; Shift moves.
- **The rest.** Lessons, the kiosk, the backups, the file watch and the
  pictures of the windows expect one active design.

*Risk:* middle to high. Almost all errors would be of one kind: something
that belongs to design A changes design B. A number of an object is the same
in two designs, so such an error is silent. Each window that keeps a number
needs a check.

*Size:* L, about as much as Milestones 1 to 3 of this phase together. A
smaller step (size S) covers most of the use: a drag from the canvas to the
tab of another design, or to the Other Design view, copies the objects
there, and a click in that view makes its design active.

**The decision of the owner (2026-12-27):** both parts: the drag of objects
from one design to the other, and the full work in two designs side by side.

### How Milestone 6 is built

- **One active design, two real editors.** Each view keeps its own state
  (`DocSlot`): the document, the selection, the zoom, the view options, the
  player and the look. `AppState` holds the active one, as now. A press in the
  other view changes the two slots before the input goes on.
- **It is always clear which one is active**: a frame in the accent color and
  the name of the design over each view; the panels, Sequence, the status bar
  and the names of Undo and Redo are those of the active design.
- **The first click** in the other view makes it active and does nothing else.
  So no click with a drawing tool puts a point in a design that the user did
  not look at. A drag that starts there on an object works at once.
- **No change goes to the wrong design.** Each window, preview, thread, toast
  with a button and script keeps the id of its design (`doc_id`) and ends, or
  goes to that design, when another one is active. A test opens each window
  with two designs that have the same object numbers, changes the active one
  and pushes its button.
- **The drag** goes from a canvas to the other view or to a tab. A mark at the
  pointer says Copy, or Move with Shift. It uses `paste_objects_with`, so the
  threads, fabric pictures, functions, objects inside others and links go
  along. It is one undo step in the target, and for a move one in the source.
- **Hoops, machines, units.** Each view shows its own hoop and machine. The
  drop keeps the size in mm and the place on the screen, turned for the
  rotation of each design; a warning says if it is out of the hoop.
- **The same design in both views** is not two editors: View > New View does
  that already. The list of the second view leaves the active design out.
- **Close, save, recovery.** Closing one of the two leaves the other one.
  Save works on the active design. The backups already go through all tabs;
  the pair of views is in the session file, so a restart opens it again.
- **Small screens and touch**: side by side on a wide canvas, one over the
  other on a high one, and one view at a time below 600 points. After a
  drop with a finger, buttons ask: copy or move.
- **The kiosk and the lessons** have one view: they close the second one.
- **Speed**: the stitches of the other view stay from frame to frame. A probe measures the
  frame with two designs of 100,000 stitches; the aim is less than 16 ms.

The order: the state and the focus (ADR 0318), the checks of each window, the
drag between designs (ADR 0319), then the session, touch and help.

## State

The phase started on 2026-12-27. Milestones 1 to 5 are done in software, and
the phase has its audit ("Audit of P30" in the roadmap).

Milestone 6 is done in software (ADR 0318, 0319). Open: its independent
review.
