# ADR 0393: Large designs in a page

Date: 2026-12-28 · Status: Accepted.

## Context

A page has less memory than a program: 4 GB at most for the program of a
page, and a phone or a tablet closes a page long before that, with no word.
The memory of WebAssembly does not get smaller while the page is open.

Measured with 120,000 stitches: 170 MB with the flat view, 270 to 370 MB with
the 3D look. So the 3D look is most of it, about 1.5 KB for each stitch. The
workers have their own memory.

A browser does not tell a page how much memory it can have. Only Chrome and
Edge say how much the device has, and at most 8 GB.

## Decision

1. The program looks at the size of its own memory, not at a guess from the
   number of stitches. The limits are 600 MB on a phone, 900 MB on a tablet and
   3,000 MB on a computer; with a device that says it has 4 GB or less, half.
2. When the memory passes the limit while the 3D look is on, the canvas goes to
   the flat view, and a notice says why, and how to get the memory back (save,
   load the page again). It is a notice, not a message in the status bar: the
   user must see it before the page stops.
3. Before it lays a surface, the program counts the stitches: if the 3D look
   would pass the limit, the canvas starts flat, with the same notice.
4. The user can put the 3D look on again; the program asks one time for each
   design.

## Consequences

- The numbers of the phone and the tablet are careful guesses. The owner tests
  them on real devices.
