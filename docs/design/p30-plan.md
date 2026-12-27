# Plan: faster daily work (phase P30)

Date: 2026-12-27 · Status: approved with the parity plan
(`parity-plan.md`). Milestone 6 waits for a word of the owner.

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

*Proposal:* build the small step, look how often the owner uses it, and
decide on the rest then.

## State

The phase started on 2026-12-27. Milestones 1 to 5 are done in software, and
the phase has its audit ("Audit of P30" in the roadmap).

Open: the word of the owner about Milestone 6.
