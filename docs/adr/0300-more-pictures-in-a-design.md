# ADR 0300: More pictures in a design

Date: 2026-12-27 · Status: accepted · Phase: P29 Milestone 1

## Context

A design had one backdrop picture. A user with a front and a back, or with
a logo and a photo of the garment, had to join them in another program. A
picture came from a file only; a screenshot had to be saved first.

Many tools use the backdrop: trace, click to stitch, the wizard, crop, the
picture tools and the picture program of the computer.

## Decision

- `Design::backdrop` stays, and it is the **current** picture. All the
  tools work on it, with no change. The other pictures are in
  `Design::pictures`, from the bottom to the top, and `backdrop_at` is the
  place of the current one between them. So the file of a design with one
  picture, or with none, is the same as before.
- **Load Backdrop Picture** adds a picture on top. **Replace** puts one in
  the place of the current one. The Backdrop part of Object Properties has
  a list when there are two or more: a click makes a picture the current
  one, and the arrows change the order.
- A drag on the canvas takes the top picture that is not locked, and makes
  it the current one. The first picture comes in locked, as before. One
  more picture comes in unlocked, because it lies over the others.
- **Paste**: Ctrl+V puts the picture of the clipboard under the design. The
  objects of the program have priority while they are in the clipboard. The
  window system layer of egui gives no event for a clipboard with only a
  picture: the press of Ctrl+V does not come, and its release does. The
  program finds the paste from that, also when Ctrl comes up before the V.
  **Artwork > Paste Picture** does the
  same with a click.
- The picture is read with `arboard`, the crate that egui uses for text.
  It was in `Cargo.lock` already, so there is no new crate. The browser
  version has no such command result: it says that there is no picture.
- The bytes are shared (`Arc`), so an undo step does not copy them.
- The canvas reads one new picture in each frame, so a design with many photos
  does not stop the program when it opens. The first four pictures show with up
  to 4096 pixels on a side, the next eight with 2048 and the others with 1024:
  64 photos would else take 4 GB on the graphics card. The tools use the full
  picture.
- **Limits**: 64 backdrops and 64 pictures of fabrics, and 512 MiB for all
  pictures of a design with more than one. A file over a limit does not
  open, with a message. A command that goes over it changes nothing, and its
  notice names the limits.
- A second picture does not change what sews, so the design keeps file
  version 1 (ADR 0281), and an older program opens it.
- A new picture loses the data about the user before it goes in (ADR 0307).

## Consequences

- An older program shows only the current picture, and when it saves the
  design, the others are gone. The help says so.
- Trace and the wizard use one picture at a time: the current one.
- The other program that edits a picture gets its picture back in the right
  place, also when the user chose another picture since.
