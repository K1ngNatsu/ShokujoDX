# ADR 0249: Lettering keeps its middle

Date: 2026-12-17 · Status: Accepted (the owner's request of 2026-12-17).

## Context

The origin of lettering space is the start of the baseline of the first
line, and the placement of a lettering object keeps that point. A change
of the letter spacing made the text longer or shorter at its right end
only (with **Align > Left**), and a new font moved the text from its
start. The owner asked that a change of the letter spacing grow the text
from its middle, and that a new font keep the middle of the text. Then
the owner asked the same for the height.

## Decision

- A change of the font (also of its face: **Bold** and **Italic**), of
  the height, of the letter spacing or of the kerning keeps the middle of
  the letters in its place. A taller text gets larger at its four sides.
  The middle is the middle of the box of the letters in lettering space
  (the box before the turn of the placement), so turned text gets longer
  along its baseline. `Lettering::middle` gives it, and
  `Lettering::keep_middle` moves the lettering after the layout.
- This applies in Object Properties, in the **Lettering** window (a font
  that the user selects or points to in the font list, and the height;
  the next change of the text starts from the new place) and in **Use for
  the selected lettering** of **Lettering > Fonts**.
- A change of the text keeps the start of the text, as before: a typed
  letter goes at the end of the text.
- An arc, a circle or a line is a baseline in its place in the design (for
  example a circle round a logo). Lettering on such a baseline does not
  move: **Align** tells where the text gets longer.
- The start and the end point of the object, if they are set, move with
  the letters. New lettering keeps its middle too when its font or its
  height changes in the window.

## Consequences

- The placement of the lettering changes with the font, the height or
  the spacing; a saved design does not change until the user changes
  these settings.
- Copy Properties and a scale with the handles on the canvas do not
  change: Copy Properties keeps the start of the text, and a handle keeps
  the **Scale from** point of Object Properties (the middle of the box
  unless the user changes it).
