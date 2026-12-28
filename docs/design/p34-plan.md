# Plan: artwork, rhinestones and cross stitch (phase P34)

Date: 2026-12-28 · Status: accepted by the owner on 2026-12-28
(`parity-plan.md`, section P34).

## Goal

The user opens and saves the usual artwork files with their real size,
plans rhinestones of more shapes and changes each stone, writes with
letters that are made for stones, and draws cross stitch with the tools of
a chart program.

## Rules of the phase

- A design of today gives the same stitches, the same template files and the
  same outlines, to the bit, when it has none of the new settings.
- The readers of files are our own code, from the public descriptions of the
  formats. Each reader has limits for the size, the counts, the depth and the
  numbers. A damaged file gives a message or a part of the drawing.
- A size of a file is checked with other programs. The plan says which ones.
- The stones of a design are in one list (`Design::stones`). The canvas, the
  template, the sheets and the pictures use only this list.
- The stone letters are our own drawings.
- A color of a cross stitch that is locked does not change with any tool.

## Milestones

1. **Artwork files** (ADR 0360 and 0361). A gradient for the fill of a
   vector object: straight or round, with 2 to 16 colors. SVG in and out, PDF
   in and out. Convert to Fill makes a gradient fill of threads from it.
   Import DXF, SVGZ, PLT (HPGL) and CGM as artwork. Save outlines as PDF, EPS
   and DXF.
   *Exit:* the files open in two other programs with the right size.
2. **Rhinestones** (ADR 0362, 0363 and 0364). Stones that are not round,
   with a direction. The overlap check and the template use the real shape.
   The tool **Edit Stones** moves, turns, removes and changes single stones
   of a run or a fill. The area of the cutter on the canvas. One template
   file, or one for each color or each stone.
   *Exit:* each hole in the file fits its stone.
3. **Rhinestone fonts** (ADR 0365). Letters that are drawn as lines and that
   get their stones at listed heights, for each stone size from SS6 to SS16.
   *Exit:* no stones overlap, for each letter, size and height.
4. **Cross stitch tools** (ADR 0366). Lines, boxes and circles, outline and
   flood fill, a block to copy, mirror, turn and move, a lock for each color,
   and text on the grid.
   *Exit:* the chart shows each new stitch right.

Then the audit of the phase.

## State

The phase started on 2026-12-28.

**Milestone 1: complete in software on 2026-12-28** (ADR 0360, ADR 0361). The
size was checked in AutoCAD (DXF) and in the PDF reader of Windows and
LibreOffice (PDF). Open: the size of a DXF file and the look of an EPS file in a
second program, and PLT and CGM files of other programs.

**Milestone 2: complete in software on 2026-12-28** (ADR 0362, 0363, 0364).
`crates/emb-cli/tests/stone_files.rs` measures each hole in the SVG and DXF
files, for each round size and each shape in three sizes. Open: a cut on a real
cutter with real stones.

**Milestone 3: complete in software on 2026-12-28** (ADR 0365). Two fonts,
line letters and grid letters, with their listed heights. A test checks each
letter with SS6, SS8, SS10, SS12 and SS16 at each height: no overlap. The
letters were looked at in pictures at 7, 10, 13, 16 and 25 rows. Open: a word
in real stones.

**Milestone 4: complete in software on 2026-12-28** (ADR 0366). The tools Grid
Shapes, Fill Cells, Select Cells and Grid Text, and the lock of a color.
`crates/emb-cli/tests/cross_chart.rs` compares each cross and each line of the
chart page with the design (`cross-chart-tools` in the corpus), and the PDF was
looked at in the PDF reader of Windows.

**The audit: done on 2026-12-28.** See "Audit of P34" in `roadmap.md`. What
stays open is in section 5 of `open-work.md`.
