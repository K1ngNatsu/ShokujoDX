# ADR 0370: A trial of the 3D view on the graphics card

Date: 2026-12-28 · Status: Ended. The owner decided for the moving
tilt view only (`docs/design/p35-trial-report.md`); ADR 0371 replaces this
one, and the code of the trial is gone.

## Context

The processor makes the 3D view in tiles (ADR 0124 to 0130). The parity
plan asks if the graphics card makes it better. The answer needs a view
that has the same look, or the compare is not fair.

There were two ways:

- **Threads as solid bodies** (tubes with their own normals). The card is
  good at this. But the look of today comes from the heights of all
  threads together: gaps, round sides, shadows, the pile. The bodies do
  not have these, so the look would be another one.
- **The surface of the engine, made on the card.** The lay (step 1 of ADR
  0124) stays on the processor. The card does step 2 and the light.

## Decision

1. The second way. The engine gives the data in
   `emb_render::surface::card`: the laid threads, the pieces, the loft,
   and the numbers of the light. It has no graphics library.
2. `emb-app/src/card_view/draw.rs` draws with safe `wgpu` (the library
   of eframe). Each thread is a rectangle (an instance). The fragment
   program finds the height of the pixel on the thread, and the depth test
   keeps the highest thread. For equal heights the later thread wins, as in
   the engine.
3. A picture is made in blocks of 2048 × 2048 pixels of the detail, with
   an apron, as `Laid::block`. The detail is 16 pixels for each mm or more.
   The mean in linear light gives the pixels of the screen.
4. The numbers of the look go from the engine into the text of the program
   of the card (`card_constants`). They have one place.
5. The tilt view is a ray for each pixel through the heights, with 4 rays
   for smooth edges. The light of the fabric is three pictures (the mean,
   the cosine part and the sine part), so a turn needs no new picture of the
   fabric.
6. Only what WebGL2 has: no compute program, no storage buffer, no first
   instance, no read of a depth texture (the height is also a color).
7. The trial has a window of its own: `--card-view[=<design file>]`. The
   argument is not in `--help`. The rest of the program does not use the
   module.

## Consequences

- The standard view does not change, and it does not need a graphics card.
- The trial can go away as a whole: `card_view.rs` and its folder,
  `surface/card.rs`, `card_constants` and `card_kinds` in `sheen.rs`, and
  the lines in `main.rs`.
- If the trial goes on, there are two programs of the same look. The test
  `card_has_the_look_of_today` compares them. It needs a graphics card, so
  it is an ignored test; CI does not run it.
- The texts of the window are in English only: users do not see it.
