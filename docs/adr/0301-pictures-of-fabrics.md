# ADR 0301: Pictures of fabrics

Date: 2026-12-27 · Status: accepted · Phase: P29 Milestones 1 and 2

## Context

The background of a design and the pieces of appliqué had a color and a
weave (ADR 0127, 0128). A customer of appliqué chooses a printed fabric: the
approval sheet must show it.

## Decision

- A design keeps each picture of a fabric one time, in
  `Design::fabric_pictures`: its bytes, its mean color and its **real
  width**, which is one repeat of the fabric. The background
  (`background_picture`, also for each colorway) and the pieces
  (`AppliquePiece::picture`) name it by a number. Fifty pieces of one fabric
  have one picture in the file.
- The picture is on the piece, not in the appliqué settings: a style that
  the user saves has no picture of one design in it.
- A new picture is made upright and at most 2048 pixels long, on white
  where it is clear. It is a PNG, or a JPEG when the PNG is large.
- **Its place**: the middle of the picture is at the middle of the area of
  the piece, with a turn and a move. The fabric goes with the piece when it
  moves, turns or changes its size; it does not change its own size. A
  mirror does not turn the picture round, because the fabric has a right
  side. The fabric behind the design keeps its place on the canvas.
- **Where it shows**: the canvas (each look), the 3D look and the tilted
  view, pictures, the approval sheet, the printed sheets with a picture, and
  `emb-cli view`. The 3D look puts the weave and the light on the picture.
  Where one color must do (a flat vector sheet, the contrast check, a color
  of a file), the mean color shows.
- The picture is drawn from zoom levels, each the mean of the one before in
  linear light, so a small view has no moiré and keeps its mean color.
- To set a color for the background or for a piece takes its picture away:
  what the user chose last shows. The design keeps the background colors of
  before a picture (`background_before`, also for each colorway): they come
  back when the picture goes. In a design of before this rule, the mean color
  of the picture stays.
- A copy of a piece in another design takes its fabric with it.
- **Appliqué from Selection** gives each new piece the color and the picture
  of the fabric that it has most of.
- A picture does not change what sews: the design keeps file version 1 (ADR
  0281).

## Consequences

- The size on the screen is right only when the user sets the real width.
  The program cannot know it from the photo.
- The edge of a photo that does not repeat shows as a seam.
