# ADR 0361: DXF, PLT, CGM and SVGZ in, PDF, EPS and DXF out

Status: accepted (P34 Milestone 1)

## Context

A DXF file opened only as a sketch, and plotter files and CGM did not open.
Outlines left the program only as SVG and EMF.

## Decision

- The readers are our own code in `emb-formats` (`dxf.rs`, `hpgl.rs`,
  `cgm.rs`), from the public descriptions: the DXF reference, the HP-GL and
  HP-GL/2 reference, ISO/IEC 8632. No new crate. `drawing.rs` has the parts
  that they share: arcs, ellipses, splines, the limits, and `chain`, which
  joins lines that meet at a place with exactly two ends. Ends that are nearer
  than 0.01 mm are at one place.
- **DXF** reads lines, arcs, circles, ellipses, polylines with arcs, splines,
  hatches, solids, blocks with their scale, turn, mirror and rows, dimensions
  as they are drawn, colors by layer and block, and leaves out layers that are
  off. The size comes from the unit of the file. With no unit, one unit is one
  millimetre, and a message says so. A DXF file now asks: objects, artwork,
  lines or **a sketch**, which was the only way before.
- **PLT** reads HP-GL and the vector part of HP-GL/2: 40 units are one
  millimetre, with the scale and the window of the file. A file with a scale and no window
  or paper size gets a message: its size is not sure. Of more pages, only the
  first comes in.
- **CGM** reads the binary form. The text form gets a message. A file with no
  metric scale has no size: its longer side becomes 100 mm, and a message says
  so.
- **SVGZ** is SVG in gzip. The reader stops at 256 MB of text, so a small file
  cannot fill the memory. The other readers have limits for the shapes
  (200,000), the points (4,000,000), the depth of blocks (12) and the drawn
  parts of blocks.
- What a reader does not know gives a count in the message: missing blocks of a
  DXF file, and marks and other parts of a CGM file.
- Text in these files does not come in. A message says how many texts.
- **PDF and EPS out** have one page of the size of the shapes plus 1 mm, at
  real size, with gradients. EPS has the mean color first and the gradient over
  it on a PostScript 3 device, so an old device shows the shape, too.
- **DXF out** is the form R12, in mm, as lines with a layer for each color.
  R12 has no curves of the third degree and all programs read it. A curve is a
  line with a deviation of at most 0.01 mm.
- `emb-cli artwork <in> <out>` changes a file of one type into another, and all
  commands of `emb-cli` that take a design take these files.

## What was checked

- The three files out in LibreOffice (the review of P34): the PDF and the DXF of
  a frame of 100 × 60 mm have 100 × 60 mm there, with the right way up, the hole
  and the gradient.
- DXF out: AutoCAD 2026 shows 105 × 70 mm, as the shapes have, the unit mm and 0
  errors of its audit. LibreOffice opens the file with the right shapes, but it
  scales each DXF file to its page, so it does not show the size. So the size
  in a second program is open.
- PDF: the reader of Windows (page 108 × 73 mm, the gradients show) and
  LibreOffice.
- EPS: only our own reader. LibreOffice took the file in as a frame and did not
  draw it, and this computer has no other PostScript program.
- DXF in: a drawing that AutoCAD 2026 made from a script with known sizes, in
  the forms 2018 and R12. It is in the tests (`tests/corpus/artwork`).
- CGM: LibreOffice reads the sample of our tests with the same shapes. We had no
  CGM file of another program.
- PLT: only samples that we wrote from the description.

## Consequences

- A PLT or CGM file of a special program can have parts that we did not see. The
  message says what the reader left out.
- CDR stays closed: it has no public description.
