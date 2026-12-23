# ADR 0252: The review of the user interface

Date: 2026-12-23 · Status: Accepted (the owner)

## Context

The owner asked for a review of the program through the eyes of a user:
faults that show, tools that are hard to find, and parts that do not look
alike. `docs/design/ui-review-2026-12-23.md` has the 43 findings. The
owner approved all of them, with one note: before the text is typed, a
click or a drag of a box with the Lettering tool sets the place and the
height of the letters.

## Decision

- The shared parts of the windows are in `emb-app/src/kit.rs`. A window
  does not draw its own buttons, choices or title.
- Help text and units have a contrast of 4.5 to 1 or more in the two
  themes. A test measures it (`kit::visuals`).
- An answer of a command shows near the lower edge of the canvas for some
  seconds (`toast.rs`). The status bar has only the numbers.
- A tooltip or a window shows no internal number (an object id, the time
  of a plan).
- ADR 0253 has the ribbon and the search. ADR 0254 has the windows.

## Consequences

- The places of many commands changed. The help, the tutorials and the
  messages in four languages have the new places; tests check them.
- A user of version 0.8 finds the earlier names through the search: they
  are search words of the commands.
