# ADR 0255: Clicks that do what users expect

Date: 2026-12-23 · Status: Accepted (the owner). It adds to ADR 0252, and
changes ADR 0246 (the icon bars and the Sequence buttons) and ADR 0115
(how the quality of a font shows).

## Context

The review of the user interface found clicks with no answer (a color, a
double-click on a shape, the size under the ribbon), parts that move under
the pointer, and lists that say little (fonts, options, output files).

## Decision

- **One color box** (`color_pick.rs`): the threads of the design, a search
  in the thread chart, and a free color. A click on a color opens it:
  Object Properties, the Sequence panel, the + of the thread strip, the
  Threads panel, and each plain color (fabric, product, guide). A color
  for objects is one undo step and makes a thread only if the design has
  no such thread. A click on a thread of the strip still uses it at once.
- **Lettering** starts with its window: the text goes in the middle of the
  hoop. A click on the canvas moves it there. A drag of a box also sets
  the height (the owner's note). The window goes to another corner when it
  would be over the letters.
- **Double-click** on a fill, a satin, a line or a vector object opens its
  nodes; Esc goes back.
- **X, Y, W, H** in the property bar are the same fields as in Object
  Properties (`panels::box_fields`), with one lock for the proportions.
- **Nothing moves with the tool**: the help line under the canvas always
  shows, and the Snap buttons are at the right end.
- **Stitch type** is one row (Fill, Satin, Outline) with the present one
  lit. Objects that cannot change have no row.
- **The icon bars** show names; a right click hides them. A panel that
  closes says where it went.
- **Labels** of a panel have one width (`kit::field`), so the sliders and
  the values line up.
- **Options** has six pages. **Output Design** has three presets (for my
  machine, for the shop, for the customer) over the details.
- **Fonts**: each row has the name in its own letters, and the quality in
  words. The score stays in a tooltip.
- **Start page**: large cards (New Design, Open a Design, From a Picture,
  Add a Name, Start the Lesson). The welcome window asks for the basics or
  for everything.
- **Sequence**: the buttons do not change with the design. Merge colors
  and Shortest Order are in the Improve menu; a dot says that color
  changes can go.

## Consequences

- A new color field uses `color_pick::button`, and a new row with a label
  uses `kit::field`.
- The start of new lettering keeps the middle of the text, so a longer
  text grows to both sides until a click gives it a place.
