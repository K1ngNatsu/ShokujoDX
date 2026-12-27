# Plan: pictures and appliqué (phase P29)

Date: 2026-12-27 · Status: approved with the parity plan
(`parity-plan.md`).

## Goal

A user of appliqué works with real fabric. The design shows the picture of
each fabric, the machine moves the hoop out when the user must put the
fabric on or cut it, and the pieces come out of the printer at full size.
A drawing with many areas becomes appliqué with one click for each area.
Pictures are data of the user: a design can keep more than one.

## Rules of the phase

- A design with none of the new settings gives the same stitches, the same
  machine files and the same project file, to the bit. A probe compares
  random designs with the program before the phase.
- The data of a picture is in the design one time, shared (`Arc`): an undo
  step, a copy of an object or a colorway does not copy it.
- An older program must not lose pictures or stops with no message: a design
  with a new part has file version 2 (ADR 0281).
- The frame never moves out of the field that the machine has.
- A size of a garment that has no public source is marked as an example, and
  the user can change it.

## Milestones

1. **Pictures in a design** (ADR 0300). More than one backdrop, each with its
   place, strength, lock and show. Paste a picture from the clipboard. A
   picture of a fabric behind the design, at its real size, in the file and
   for each colorway. Exit: a design with no picture has the same file.
2. **Fabric and products** (ADR 0301, 0302). The picture of a fabric on each
   appliqué piece, on the canvas, in the 3D look and on the approval sheet.
   Garments in sizes, and a design placed by a measure from the collar or
   the seam. Exit: the 3D view and the approval sheet show the fabric.
3. **Appliqué steps** (ADR 0303). An offset of the placement line, a line to
   cut along, and the covers satin, zigzag, E stitch, blanket stitch and
   raised satin. Exit: old designs sew the same to the bit, and the pictures
   of each cover on curves, corners and holes look right.
4. **Frame-out** (ADR 0304). The hoop moves out before the stops to place and
   to cut the fabric. Exit: each format that can hold it has the move, the
   stop and the way back to the exact place. The owner's Tajima runs the
   files of `tools/make-sewout-kit-p29.py`.
5. **Fill with Fabric** (ADR 0305). A click on an area between lines makes it
   appliqué. Merge and separate pieces. Exit: a drawing with 20 areas, with
   small gaps and T joints, takes 20 clicks.
6. **Pattern sheet** (ADR 0306). A PDF with the pieces at full size, with
   numbers that agree with the worksheet, over more than one page if
   necessary. Exit: the size in the PDF is within 0.5 mm.

Then the audit of the phase.

## State

The phase started on 2026-12-27. Milestones 1 to 6 are done in software, and
the phase has its audit ("Audit of P29" in the roadmap).

Open: the files of `tools/make-sewout-kit-p29.py` on the owner's Tajima
(Milestone 4: does the frame go out before each stop, and come back to the
exact place?).
