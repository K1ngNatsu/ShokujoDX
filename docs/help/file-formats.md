---
id: file-formats
title: File formats
group: reference
keywords: format, file, extension, read, write, open, import, export, dst, vp3, pes, pec, exp, jef, xxx, sew, hus, shv, tbf, tap, u01, dsb, dsz, 10o, dat, embproj, svg, pdf, ai, emf, wmf, eps, svgz, plt, hpgl, cgm, png, jpeg, bmp, tiff, gif, gpl, csv, dxf, zip, inkstitch, ink/stitch
---
# File formats

## Machine files the program writes

| Format | Machines | Colors |
|---|---|---|
| DST | Tajima, most multi-needle machines | no |
| VP3 | Husqvarna Viking, Pfaff | yes |
| PES | Brother, Babylock | yes |
| PEC | Brother (the machine part of PES) | yes |
| EXP | Melco, Bernina | no |
| JEF | Janome | yes |
| XXX | Singer | yes |
| TBF | Tajima, with needles and colors | yes |
| TAP | Happy | no |
| U01 | Barudan, with the slow function | no |
| HUS | Husqvarna Viking (a test) | yes |
| SEW | Janome (a test) | yes |

For a format with no colors, **Output Design** can write thread color
files (INF, EDR, COL) next to the machine file. TBF and U01 files have the
needle of each color (see **Hoop > Needles**); for DST, TAP and EXP the
worksheet gives the needle sequence to type on the machine. DST and TAP have no trim
code: see **Hoop > Machine Settings**.

**HUS** and **SEW** are a test: the program and another reader read these
files back, but no machine has sewn one yet. Use VP3 for a Husqvarna
Viking and JEF for a Janome if the machine reads them, and test a HUS or a
SEW file on scrap fabric first. A stop is a color change to the same color
in both. A SEW file has at most 12 colors, and a stop counts as one: the
program says so and does not write a design with more. A SEW file has no
trim code: the machine cuts the thread at a long jump.

## Machine files the program reads

**File > Open** and **Artwork > Import** read these formats, as stitch
objects:

DST, VP3, PES, PEC, EXP, JEF, XXX, SEW, HUS, SHV, TBF, TAP, DSB, DSZ,
10O, 100, U01, DAT, EXY, FXY, GT, STX, PHB, PHC, BRO, EMD, INB, JPX, KSM,
MAX, MIT, NEW, PCD, PCQ, PCS, PCM, SPX, STC, ZHS and ZXY.

A machine file has needle points, not shapes. To scale it and keep the
density, use **Artwork > Convert > Recognize Objects** (running objects,
satin columns and fills with their settings) or **Recognize Outlines**
(fills of the area).

## Ink/Stitch files

Ink/Stitch keeps its settings in SVG files. **File > Open** opens an SVG
file of Ink/Stitch as a new design, and **Artwork > Import** adds its
objects to the open design. The shapes become objects with their stitch
types and settings:

- Fills: tatami, contour, guided, circular, meander, cross stitch and
  linear gradient, with the angle, the row spacing, the stitch length and
  the underlay.
- Satin columns: the rails and the rungs, the spacing, the pull
  compensation and the underlay.
- Lines: running stitch, bean stitch, zigzag, ripple and manual stitches.
- Commands: trim, stop, the start and end points and the target point. A
  shape or a layer that Ink/Stitch does not sew becomes a vector object.

The thread colors are the colors of the shapes. If the file names a
thread palette that is a chart of the program, the threads get their
names and numbers. A setting that the program does not read is in the
notes that show after the file opens.

**Output > Export for Ink/Stitch** (also in the File menu) writes the
design as an SVG file of Ink/Stitch: fills, satin columns, lines,
lettering (the parts of its letters) and appliqué (the placement lines,
the tack-down lines and the cover columns, with a stop after each step),
with their settings and commands. The notes list the objects and the
settings that Ink/Stitch does not have. **Lettering > Fonts > Ink/Stitch
Font…** converts a lettering font of Ink/Stitch: see [Lettering](lettering).

## Other files

| File | Read | Write | Use |
|---|---|---|---|
| EMBPROJ | yes | yes | The project of this program: all objects and settings. |
| SVG | yes | yes | Vector artwork and Ink/Stitch designs in; outlines, the design picture and cutter files out. |
| PDF | yes | yes | Vector artwork in; outlines, worksheets, charts and templates out. |
| AI, EPS, PS, EMF, WMF | yes | EPS, EMF | Vector artwork. |
| SVGZ, PLT (HPGL), CGM | yes | no | Vector artwork: a packed SVG file, a plotter file, a binary CGM picture. |
| CDR | no | no | No public description: save the file as SVG, PDF or EPS. |
| PNG, JPEG, BMP, TIFF, GIF | yes | PNG, GIF | Backdrop pictures in; design pictures and animated GIF pictures out. |
| DXF | yes | yes | Drawings in, as artwork or as a sketch; outlines, appliqué cutter files and rhinestone templates out. |
| CSV | yes | yes | Thread charts, team names and the thread stock in; design properties, the design list, the thread stock and the threads to buy out. |
| GPL | yes | no | Thread charts (GIMP palettes). |
| EMBFONT, BDF, FON | yes | EMBFONT | Embroidery fonts and alphabets; bitmap fonts. |
| TTF, OTF | yes | no | TrueType and OpenType fonts of the computer. |
| ZIP | yes | yes | Asset packages; the files of Send by email. |

## Projects and older versions of the program

A project (EMBPROJ) opens in an older version of the program if that version
can sew it in the same way. If the design has a setting that version 0.9.0
does not know, for example repeated satin stitches, own lock stitches or
letters with a thread of their own, that version says that the file is newer
and does not open it. It does not know a second backdrop picture and pictures
of fabrics: it opens the design without them, and when it saves the design,
they are gone.

## Names of machines and formats

The names of machines, file formats and thread brands in this program are
the trademarks of their owners. They only tell which files the program
reads and writes. The makers did not test or approve the program. Test
each new design on scrap fabric first.
