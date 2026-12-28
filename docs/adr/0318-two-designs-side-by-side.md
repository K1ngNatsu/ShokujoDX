# ADR 0318: Two designs side by side

Status: accepted (P30 Milestone 6)

## Context

View > Zoom > Views > Other Design showed a second open design next to the
active one, and only the active one took changes. The owner wants full work in both.
Two designs often have the same object numbers (a copy with another name, or
two new designs), so a change that goes to the wrong design makes no error:
it is silent. About 2,800 places in `emb-app` use the active design.

## Decision

**One active design, two real editors.** `AppState` holds the active design,
as before. The design of the other view waits in its tab (`tabs::DocSlot`),
and what its view has of its own waits in `beside::ViewState`: the View
options, the stitch player, the tilt view and the pictures made for its canvas.

**One door.** Another design becomes the active one only through
`AppState::switch_tab` (and the open and the close of a tab). It ends the
windows, the drags, the previews and the typed numbers of the design before
(`end_design_windows`, `reset_transient`). A press in the other view uses the
same door as a click on a tab.

**The other view is drawn with the two designs in changed places**
(`AppState::with_other`). For that time, `AppState` holds the other design,
its view state, and no tool, drag or window. So each part of the canvas is
drawn by the same code, and nothing of the active design is within reach. The
canvas takes no input for the tools then: only the zoom and the
pan.

**The first press** in the other view makes it active. A click does nothing
else, so no drawing tool puts a point in a design that the user did not look
at. With the Select tool, a drag from an object or a handle works at once, and
a right click opens the menu.

**A field writes its text first.** egui tells a field for two frames that it
lost the keyboard, and some fields write only then. So the change of the
active design waits these frames when a field has the keyboard
(`beside_tick`), also for a click on a tab.

**One design does not show in both views.** The list over a view refuses it
and names New View, which shows one design more than one time. A click on the
tab of a design that shows in the other view makes that view active. When a
design closes, its view gets another open design; with no other one, one view
stays.

**It is clear which one is active**: a frame in the accent color, a pencil and
the name in bold over the view; the name over the panels, in the status bar
and in the messages of Undo and Redo.

**The layout** follows the room: side by side, one over the other in a tall
region, and below 600 points in both directions one view at a time, each a
tab. The line between the two moves with a drag. The kiosk and the lessons
have one view: they close the second one.

**What shows where comes from the frame, not from memory.** The review of
Milestone 6 found that places of a frame before were used after the dock
changed (the side panels came back, a tab covered a view). Now:

- `Pair::shown` has the design and the place of each view as the last frame
  drew them, and nothing for a view that it did not draw. All code that asks
  what is under the pointer reads it.
- `beside::placed` reads the layout from the dock itself. A new layout comes
  only when the room asks for another one than before, so a view that the user
  pulled to another place stays there.
- When the two views are in one group of tabs, `sync` puts the active one in
  front before the dock is drawn. If the other one is in front after it, the
  user pressed its tab, and only then it becomes the active one.
- `AppState::check_views` runs in each frame of all tests: a view shows the
  design that it says, the views do not lie over each other, the other design
  does not hide the active one, and the active one does not change without
  input.

**A question of the program** (save the changes?) is about the active design:
a change of the design that waits for a field ends then.

**Files from the system** go to the view under the pointer. The system gives no
place with them, so the program waits for the first move of the pointer after
the drop, at most 0.3 s.

**The session.** A quit writes the pair in the session file (which tab, which
side is active, the share of the room, the View options), and the next start
opens it again. An older file has no pair and opens as before. The automatic
backup goes through all open designs, so it has both. After a crash, the
designs come back one by one from Recover Designs, with no pair.

**Speed.** The stitches of the other view stay from frame to frame while
nothing of them changes (`beside::plan_mesh`). The stitches of all views go in
one buffer of the graphics card, so all views, Before and After and the
stitches over the 3D look share its limit (ADR 0122). Two designs of 100,000
stitches, all in view, in the release build on the computer of the project,
without the time of the graphics card: 11 ms for a frame against 7.5 ms with
one design; in the 3D look, less than 1 ms in both cases. A drag that moves all
28 objects of such a design takes 45 ms against 42 ms.

## How no use of the active design was missed

- `beside::tests::each_field_has_its_place` takes `AppState` apart with no
  `..`: each of its 250 fields is in one of nine lists (of the design, of the
  view, work that ends at the change, values for the next command, kept with
  the id of its design, made in each frame, a question, the tabs, of the
  program). A new field does not compile until somebody puts it in a list.
  `exchange_slot` and `exchange_views` take their structs apart in the same
  way. The lists showed these faults, also with one view and two tabs: Before
  and After drew the design of one tab over another; the threads of the
  windows Borders, Blends, Bands and Color Fills, a typed row number of the
  Sequence, the mask of the product photo, the area of Save Picture and Send
  to USB stayed for the next design.
- Each thread was read: the plan and the Convert job are in the slot of their
  design; Lettering from Shapes, the picture of another program, the slow
  preview and the parts have the id of their design; the jobs of Exports have
  a copy of it; the checks, the density and the parts of the stitches are in
  `ViewState`; Fill with Fabric keeps the state of its design. State ids are
  unique in the process, so a cache by state cannot mix two designs.
- A script runs to its end while the program waits, on the design that was
  active at the click. An agent (MCP) has a document of its own.
- A test runs each command of the ribbon with two designs that have the same
  numbers, changes the active design with the window open, and compares the
  other design to the bit.
- A random test has three designs with the same numbers. It makes presses,
  drags, keys and commands, hides the side panels, changes the size of the
  window and the places in the dock, covers views, and changes the tabs and the
  designs of the views. After each one, all designs that had no input are the
  same to the bit, with their selection, undo steps and view. `EMB_SEEDS=1..300`
  runs other seeds than the six of each test run.

## Consequences

- The caches of two views need more memory. The tiles of the 3D look have one
  budget for all designs, as before.
- The result of a job for the design in the other view comes when that design
  is the active one.
- The last View options in the settings are those of the active view.
- The Fabric window ends at a change of the design now. A lesson that came
  back from another tab looked for the fabric in the list of the machines, so
  Put It Right goes back to the step that opens the window.
