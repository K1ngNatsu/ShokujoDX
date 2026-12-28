# Plan: 3D view on the graphics card (phase P35)

Date: 2026-12-28 · Status: Milestones 1 and 2 are done.

## Goal

The 3D view of today is made by the processor, in tiles (ADR 0124 to
0130). The question of the trial: does the graphics card make a view that
is clearly better? "Better" is a better look, a faster view, or something
that the view of today cannot do.

## Rules of the trial

- The standard view does not change by one pixel. The trial has a window
  of its own (`--card-view`). No normal user sees it.
- A computer with no graphics card works as before.
- No `unsafe` code and no new crate. The code of the graphics card is in
  `emb-app` only. The engine gives the data (`emb_render::surface::card`).
- The numbers of the look have one place (the engine), so the two views
  cannot go different ways.
- The trial can go away as a whole: one module, one argument, one
  submodule of the engine.

## Milestone 1: the trial

1. **The data.** The lay of the engine (step 1 of ADR 0124) stays on the
   processor. The card gets one record for each thread and the heights of
   its middle line.
2. **The drawing.** Each thread is a rectangle. The card finds the height
   of each pixel of it, and the highest thread wins (the depth test). Then
   the light of ADR 0125 and 0188 is made from the heights: diffuse light,
   gloss, twist, gaps, round sides and shadows. All this is at 16 pixels
   for each mm or more, and the mean gives the pixel of the screen.
3. **The tilt view.** A ray for each pixel through the heights, with the
   light of the room on the turned design.
4. **The window.** Today on the left, the card on the right, the same
   place and the same light.
5. **Pictures and measures.** The reference designs at three zooms, and
   the times of both for a small design, about 100,000 and about 800,000
   stitches.
6. **The browser.** What WebGPU and WebGL2 permit, from the code and the
   specifications. The web version is not built.

*Done when:* the owner sees both next to each other and decides.

## Milestone 2: the new view

The owner saw both views (2026-12-28) and decided: only the moving tilt view and
the turntable. ADR 0371 has the design.

1. **The picture of the card** comes from the surface of the engine, so it has
   the same stitches, fabric and edge as the picture at rest.
2. **Only while the view moves.** At rest the exact picture of the processor
   comes back, with no jump. The canvas, the exported pictures, the films and
   the product view do not change.
3. **Turn by itself** in the tilt view.
4. **The processor draws** with no card, with a software adapter, with a slow
   card, after a fault, and when the setting is off.
5. **No cost at rest**: the memory of the card is free after the last move.
6. **The trial is gone** (the window and its texts). The web version is not
   changed.

*Done when:* the moving view and the view at rest show the same design, and
each fault of the card leaves the view of before.
