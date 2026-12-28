# ADR 0371: The moving tilt view on the graphics card

Date: 2026-12-28 · Status: Accepted (P35 Milestone 2). The trial of ADR
0370 is gone.

## Context

The owner saw the trial and decided: the graphics card draws the tilt view
only while it moves, and the turntable. At rest, the exact picture of the
processor stays.

In the trial the card made the threads itself. So it had a second program of
each part of the look, and some parts were missing (the pictures of a cloth,
the crossing of a cord, the shadow in quilting) or were different (pale points
in a dark fill). With a change from one picture to the other, each difference
shows as a jump.

## Decision

1. **The card gets the surface of the engine**, pixel by pixel: the same
   `Surface` that the picture at rest comes from. The card does only two
   functions: `sheen::light` (the light) and `tilt::project` (the
   picture from the angle). So the stitches, foam, cords, stones, cutwork, appliqué, quilting, pile, weave and
   edge are the same, and a new part of the look needs no work here.
2. **The light of the fabric** is `fabric::Shade` in four directions of the
   light, as a mean and three waves of the direction. A turn needs no new
   picture of the fabric.
3. **Four rays for each pixel**, with their mean in linear light. The
   moving picture is smoother than the one at rest but has the same light in
   each area. With one ray it is the picture of the processor.
4. **While the view moves** (drag, wheel, the sliders, a double-click, and the new check
   box **Turn by itself**) the card draws. The surface goes to the card on a
   thread when the pointer moves over the view, so the first move is not late.
   Until it is there, the view of before shows (half of the pixels).
5. **At rest**, a thread makes the exact picture. The last picture of the card
   stays until it is there, then the exact picture comes over it in 150 ms.
   If the light, the design or the window changes in that time, the processor
   draws at once, as with no card. The card does not draw the design of another
   tab.
6. **Not on the card:** the canvas and its tiles, a drag of the light in the
   tilt view (the picture of the processor, as before), and all that goes to a
   file or a customer. The Turntable of the product view shows 24 pictures that the
   processor made, and its animation file has the same pictures. They stay with the
   processor, so a file is the same on each computer. "The turntable" of the tilt
   view is Turn by itself.
7. **The processor draws, with no message**, when there is no card, with a
   software adapter, when the setting is off, and after a fault. A fault is:
   an error of the graphics library (each call is in an error scope), a lost
   device, a surface that is larger than a texture of the card, and a card that is
   slow. Slow is: three pictures one after the
   other that take longer than 80 % of the picture of the processor (and
   longer than 16 ms). A slow card gets one ray first, then half of the pixels on each side.
   A picture that needs more than 250 ms counts as three slow ones. A card with
   much time to spare draws more again. A surface that was too slow gets a new try
   after 20 seconds, because a computer can be busy for a moment. After three
   surfaces with an error, or three slow ones with no good pictures between them,
   the card is not used until the program starts again or the setting goes on
   again.
   No picture may need seconds, or the driver stops the card. So the program
   knows the most steps of a picture before it draws it. The first pictures have
   few steps (one ray, or fewer pixels), and their time gives the speed of the
   card (`Card::plan`).
8. **The setting** is View > Thread Look > Graphics card for the moving tilt
   view. It is on, and it shows only when there is a card.
9. **No cost at rest.** The start of the program makes nothing. The pipelines
   and the surface come at the first move. The memory is free 20 seconds after the
   last move, and when the tilt view closes.
10. The numbers of the look go from the engine into the program of the card
    (`tilt::card_constants`). The formulas are in two places. The test
    `the_card_makes_the_picture_of_the_processor` compares the two pictures,
    and fails when only one of them changes. It is a normal test: it uses the
    software adapter of the system if there is no card. On a computer with no
    adapter it passes with nothing done and writes "NOT TESTED" (a warning on the
    page of the run on GitHub). It has a limit for the worst area of 16 pixels too:
    a part of the light that is only on a few threads does not show in a mean.

## What the web version needs

The web build has `tilt_card/none.rs`: the same functions, and all of them say
no. The program of the card has only what WebGL2 has (no compute, no storage
buffer, floating point textures are only read). To use it in a browser:

- `Card::load` and `Card::fabric` use threads. In a browser they need
  parts of the work in each frame.
- `Device::poll` does not wait in a browser. The time of a picture must come from
  `Queue::on_submitted_work_done` or from the time between frames.
- An error scope ends later in a browser (a promise). The errors of a frame come
  in a frame after it.
- The picture at rest is a thread too (`rest_picture`).

## Consequences

- No crate, no `unsafe` code and nothing in the engine for the graphics library.
- The surface is on the card with 25 bytes for each pixel: about 95 MB for the 4
  million pixels of a view, and up to 85 MB for the light of a fabric.
- A change of `sheen::light`, `Shade` or `tilt::project` needs the same
  change in `tilt_card/card.wgsl`.
