# A new layout of the side panels (proposal)

Status: proposed on 2026-12-17. The owner selects an option before work starts. When the owner selects one, write an ADR.

A tester said that the side panels are hard to use. The notes below come from the pictures of the windows (`target/window-pictures/screens/object-properties-*`, 1366 × 768 and 1920 × 1080).

## What is wrong now

1. **Two groups share one column.** Object Properties and Sequence are each about half of the height (`app::SIDE_GROUPS`, `FIRST_GROUP_PART` 0.6). At 1366 × 768, Object Properties shows about 13 rows, and the Sequence list shows about 3 colors.
2. **The stitch settings are low in the panel.** Position and size, Slant, Rotate, Mirror and Center in Hoop come first and take about 40 % of the panel. The property bar under the ribbon and the Arrange tab already have these commands. On a small screen, the density and the stitch length are below the visible part of the panel.
3. **No order of importance.** A section title has the same size as a field label. Only Effects can fold. The rows of a slider, its value and its meaning word are long and narrow.
4. **Too many tabs side by side.** Each group has four tabs. Clipart, Exports, Styles and Design Info are open less frequently than Object Properties, Sequence and Threads, but they take the same space.

## Options

### A. Tidy the panels (small: about 2 days)

- Object Properties: put the stitch type and the stitch settings first. Position and size goes to the bottom and is folded at the start (the property bar has the same fields).
- Each part folds: Stitches, Underlay, Effects, Machine Functions, Position and Size. The program keeps the open parts for each kind of object.
- A section title is larger and has a line above it. The meaning words (normal, dense) go to the tooltip on narrow panels.
- Sequence: a compact row (one line, no thumbnail) for long lists, set in the panel.
- The dock stays as it is now.

### B. A new dock (medium: about 1 week, includes A) — recommended

- Sequence gets its own column at the full height, on the left of the canvas. Object Properties gets the full height on the right.
- A narrow bar of icons on each edge opens the other tabs: Styles, Threads, Stitch List, Design Info, Clipart and Exports open over the edge of the canvas and close when you click on the canvas. A pin keeps one open as a docked tab, as now.
- A tall narrow window and a touch screen keep the panels under the canvas (ADR 0186). Reset the Panels gives the new layout. A saved dock of a user stays until Reset the Panels.
- The test that the tab titles fit 1366 points changes to a test that the icon bars and the two columns fit.

### C. One inspector (large: 2 to 3 weeks, includes B)

- One panel for the selection: the kind and the thread at the top, the stitch type as a row of buttons, and all fields in a grid with the labels in one column.
- A search field finds a setting by its name. Favorite settings can stay at the top.
- More risk: each window picture, help topic and tutorial step that shows Object Properties changes.

## Recommendation

Option B. The two complaints (the settings are low in the panel, and the lists are short) come from the shared column and the order of the parts. B corrects both and keeps the panels that users know. Option C can come later, part by part, after the testers use B.

## What does not change

- The commands stay on the ribbon (ADR 0010, ADR 0055).
- Simple Mode keeps its own panels.
- The browser trial gets the same layout.
