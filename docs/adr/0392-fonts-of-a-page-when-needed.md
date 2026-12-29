# ADR 0392: The embroidery fonts of a page come when they are needed

Date: 2026-12-28 · Status: Accepted.

## Context

The first visit of the web version downloaded 60 MB. 32 MB of it are the 108
embroidery fonts, and most users use a few. The program in a worker has the
same bytes a second time in memory.

## Decision

1. The program for wasm32 has three embroidery fonts in it: the default font,
   the label font of the test sheets and the font of a sample. For the others,
   `build.rs` of `emb-letter` puts the name of a file in place of the bytes
   (`bundled::file_of`). `tools/build-web.py` writes the files to `fonts/`.
2. A font comes when a list shows its name, when the open design uses it or
   when the user chooses it. `web/parts.js` keeps it in the cache of the
   browser. The address has a mark of the bytes, so a new version of the
   program does not download a font again that did not change.
3. While a font is on its way, the program says so and goes on when it is here.
   With no internet, it says that the font needs it one time.
   A file that is not a font (the page of a network that asks for a login) is
   not used and not kept. An order of the kiosk waits for its font.
4. File > Data in This Browser > Download for Offline Use gets all fonts.
5. The desktop program has all fonts in it, as before.

## Consequences

- A user who goes offline after the first visit has the fonts that were on
  the screen, not all.
- Added on 2026-12-28, after the new help (P19): the pictures of the help come
  the same way, when a topic shows them. The program has the address and the
  size of each picture, so the text keeps its place. Download for Offline Use
  gets those of the language of the program, and keeps those of another
  language that are here. The first download went from
  30 MB to 20 MB.
