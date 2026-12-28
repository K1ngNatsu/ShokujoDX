# Report: the 3D view on the graphics card, Milestone 1 (the trial)

Date: 2026-12-28 · Phase P35 (`p35-plan.md`), ADR 0370. The owner decides
about Milestone 2.

## The answer

**Is it clearly better than the view of today? In the flat view: no. In the
tilt view: yes while the view moves, and only a little at rest.**

- **Flat view (the canvas).** The two pictures look the same. Pan and zoom
  are already immediate today. The card is faster when the light turns and at
  the first view, but most of the time of a large design is the lay of the
  stitches, which stays on the processor.
- **Tilt view and turntable.** While the design turns, the card makes smooth
  threads and a smooth fabric at full size. Today has half of the pixels then,
  and they are rough. A turn takes 3 to 25 ms on the card and 125 to 150 ms
  today. At rest, the two are near each other.

**Recommendation: go on with a part of Milestone 2.** Move only the tilt view
and the turntable to the card. Keep the tiles for the canvas. The view of
today stays for computers with a slow card or with none. The reasons are at
the end.

## How to see it

- `ShokujoDX --card-view` opens the two views next to each other: today on the
  left, the card on the right, with the same place and the same light.
  `--card-view=<design file>` opens a design. Drag to pan, the wheel to zoom,
  Tilt and Turn by itself for the tilt view. The time of each picture is on the
  view. The window is in English only.
- The pictures are in `out/p35-trial` (not in the repository): 18 designs,
  each at three zooms (`-whole`, `-normal`, `-close`), close in low light
  (`-close-low`) and tilted (`-tilt`). Left is today, right is the card.

## The look

Compared with `emb_render::compare`, at the same size. "Light" is the
difference of the mean light, "areas" is the mean difference of small areas,
in linear light.

| Pictures | Light | Areas |
| --- | --- | --- |
| Flat, 16 designs | 0.6 % or less, most below 0.1 % | 0.9 % or less |
| Flat, `view-rhinestones` | up to 1.6 % | up to 1.4 % |
| Flat, `view-quilting` | up to 2.5 % | up to 5.3 % |
| Tilt, 18 designs | up to 16.8 % | 1 to 19 % |

What the eye sees:

- **Flat.** No difference in the threads, the sheen, the twist, the
  overlap, the shadows, the pile and the foam. No moire far out, and no layer
  in the wrong order.
- **Quilting** has less shadow next to its lines on the card. Its loft is made
  at 8 pixels for each mm.
- **Tilt.** The numbers compare unlike things: today has 8 pixels for each mm
  and one ray, the card has 16 and four rays. Today has noise in the fills,
  steps at the edges and stripes in the fabric. The card has none of these.
- **Tilt at rest, in the window.** Today is sharper and also good. The card is
  softer, and has pale points in a dark fill on a light fabric: the fabric in
  the small gaps, mixed in linear light.
- **Faults of the card in the tilt view.** The pale points. The foot of high foam has a thin
  pale line. The hole of cutwork is dark, and today shows the background. The
  picture of a cloth is not under the stitches.

## The numbers

Computer: Ryzen 9 9950X (32 threads), 64 GB, Windows 11. Release build, a view
of 1600 × 1000 pixels, 9 times each (3 for the slow ones), best / median in ms.
Other work ran at the same time: the processor was at 37 to 55 % before the
main measures and at 62 to 67 % after them. This load makes the times of today
(all processors) worse than on a quiet computer.

### NVIDIA GeForce RTX 5070 Ti (Vulkan)

| | 5,466 stitches | 106,576 stitches | 787,408 stitches |
| --- | --- | --- | --- |
| The lay on the processor (both views) | 31 / 32 | 310 / 310 | 2041 / 2087 |
| **First view**, today: a picture everywhere | 70 / 73 | 432 / 463 | 2371 / 2407 |
| today: all sharp | 200 / 214 | 1188 / 1193 | 4169 / 4195 |
| card: all sharp (sum of the lay, the copy and a picture) | 36 / 43 | 336 / 341 | 2167 / 2231 |
| **A change of one object**, today | 27 / 28 | 154 / 169 | 1181 / 1251 |
| card | 7 / 9 | 69 / 87 | 1019 / 1036 |
| **Pan and zoom**, today: a frame | 0.2 / 1.0 | 0.2 / 0.8 | 0.2 / 1.0 |
| today: a jump to 6 times near, sharp | 222 / 318 | 317 / 531 | 728 / 931 |
| card: any picture, whole design | 3.5 / 10.7 | 10.6 / 11.3 | 29 / 30 |
| card: any picture, 6 times near | 2.0 / 2.4 | 1.1 / 1.2 | 1.4 / 1.6 |
| **Turn of the light**, today: a quick picture | 21 / 24 | 37 / 46 | 36 / 50 |
| today: all sharp | 146 / 161 | 841 / 899 | 1922 / 1993 |
| card: all sharp | 3.5 / 10.7 | 10.6 / 11.3 | 29 / 30 |
| **Tilt view**, today: a turn, half of the pixels | 108 / 146 | 104 / 130 | 106 / 127 |
| today: a turn, all pixels | 126 / 150 | 101 / 124 | 111 / 137 |
| today: only the tilt or a pan | 6.2 / 6.8 | 5.3 / 5.9 | 5.3 / 6.0 |
| card: a turn, all pixels, 4 rays | 2.9 / 3.2 | 16.8 / 17.8 | 24 / 25 |
| card: only the tilt or a pan | 0.9 / 1.1 | 6.4 / 6.6 | 6.3 / 6.4 |
| **Memory**, both: the lay | 7 MB | 46 MB | 235 MB |
| today: the tiles | 225 MB | 253 MB | 253 MB |
| card | 229 MB | 244 MB | 352 MB |
| card: more for the tilt view | 70 MB | 62 MB | 62 MB |

The light of today and its tilt view already use all processors, so a computer
with fewer of them is slower there. The first tilt view of the card also makes
the light of the fabric one time (150 to 200 ms, on the processor).

### Other adapters (median, ms)

| | Card picture, whole | near | Tilt: a turn, full | a turn, half |
| --- | --- | --- | --- | --- |
| NVIDIA, OpenGL with the limits of WebGL2: 5,466 | 4.8 | 3.0 | 4.0 | 2.3 |
| 106,576 | 18.8 | 3.2 | 16.2 | 3.0 |
| 787,408 | 36 | 3.6 | 28 | 5.3 |
| AMD Radeon, integrated: 5,466 | 48 | 28 | 72 | 8.6 |
| 106,576 | 502 | 51 | 499 | 31 |
| 787,408 | 969 | 62 | 836 | 83 |
| Software adapter: 5,466 | 771 | 370 | 954 | 241 |
| 106,576 | 6613 | 501 | 6538 | 622 |

- "Half" is half of the pixels, half of the detail and one ray. The window
  takes it while the view moves, if a full picture takes more than 40 ms.
- The integrated adapter is the small one inside a desktop processor. No
  laptop was measured.
- The software adapter was not measured with 787,408 stitches.
- On the integrated adapter, a turn of the light of 106,576 stitches takes
  502 ms on the card and 46 ms today (a quick picture). The flat view on the
  card would be worse there.
- The software adapter is slower than today in all cases.

## The browser

From the code and the specifications. The web version was not built, and
nothing was measured in a browser.

- **WebGL2 has all that the drawing uses.** There is no compute program, no
  storage buffer, no first instance and no read of a depth texture. The run on
  OpenGL with the limits of WebGL2 passes the test of the look. That is
  evidence, not proof: a browser translates the programs again.
- **One extension is necessary**, `EXT_color_buffer_float`, for pictures with
  decimal numbers. A public survey of browsers finds it in 99.9 % of them.
  WebGPU has these formats without an extension (Rgba16Float and R32Float; no
  filter for R32Float, and the trial uses none).
- **Texture size.** The trial needs 2048 for a block. The heights of the lay
  need a larger texture for large designs. The survey finds 4096 in all
  browsers and 8192 in 98 %.
- **Memory** is the problem on a phone: a block has 200 MB of textures. Blocks
  of 1024 pixels need about a quarter of that.
- **Code that must change:** the threads of the processor in `draw.rs`, and the
  wait for the card (it does nothing in a browser, so no time can be measured
  in this way).
- The lay stays on one processor thread in the browser. The card does not make
  the first view of a large design faster there by much. The tilt view gains
  the most, because today it uses all threads.

## Not done

- No laptop, no Mac, no Linux and no phone was tested.
- The window was opened with Vulkan, OpenGL and the software adapter, and used
  with the keys. The drag and the wheel of the mouse were not tried by hand.
- The view filter, the stitch player and a product do not have an effect in the
  trial window.
- The colors of the two views are not measured against a sew-out: the trial
  compares with the view of today.

## The recommendation

**Go on with the tilt view and the turntable only.**

1. It is the one place where today is too slow for a smooth movement, and
   where the picture in the movement is clearly better.
2. If the card is slow or is not there, the tilt view of today is the way back.
   It is built and tested.
3. The canvas has no gain in the look. Its gains in time are for the light and
   the first view, which are not frequent. The cost is a second program of
   the whole look that must follow each change of the first, and a worse canvas
   on small graphics cards.

What the part needs (Milestone 2, if the owner says yes): the picture of a
cloth, the pale points in dark fills, the foot of high foam, the hole of cutwork, a check of the speed of the
card at the first tilt view, the texts in all languages, and tests on a laptop
and a Mac. The flat drawing stays as the step before the tilt view, with the
test that compares it with today.

If the owner does not see the difference in the window, the right answer is to
stop. The view of today has no fault that needs the card.
