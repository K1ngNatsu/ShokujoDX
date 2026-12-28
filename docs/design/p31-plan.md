# Plan: decorative stitching (phase P31)

Date: 2026-12-27 · Status: approved with the parity plan
(`parity-plan.md`, owner, 2026-12-26: "Work through P25-P33").

## Goal

The user moves, sizes and turns a pattern with the pointer, makes patterns,
stamps, motifs and blends of their own, and sees the cord before the cord is
on the fabric.

## Rules of the phase

- A design with none of the new settings gives the same stitches and the same
  files, to the bit. The proof: `emb-cli convert` of 600 random designs with
  the settings of before (`p31_probe.rs`, `old_designs`), with the program of
  the base commit and with this branch.
- A pattern, a stamp, a motif or a blend of the user is in the design that
  uses it. The folders of My Assets are only the shelf that it comes from.
- A file of a pattern, a stamp, a motif or a blend can come from anybody:
  there are limits for its size, its counts and its numbers, and a wrong file
  gives a message.
- Random looks come from a hash with a number that the user can change, so
  the stitches are the same each time (ADR 0003).
- The preview of a drag is the design itself: each frame of a drag puts the
  new values in the object (one undo step), and the plan of the canvas makes
  its stitches. So the preview is the result.
- All motifs, patterns, stamps and blends are our own designs.

## Milestones

1. **Layout on the canvas** (ADR 0320). `PatternLayout` in the settings of a
   fill: the center, the size, the turn and the hole of a pattern. One
   function says which handles a pattern has and where they are
   (`emb_model::layout`), and one tool, **Pattern Layout**, draws and drags
   them. Offset, spiral and maze fills can have their rings round a point of
   the user; radial and circular fills get a hole in the middle. Motif fills,
   pattern fills, stamps and the 3D warp use the same handles.
   *Exit:* the same handles work for each later milestone.
2. **Pattern fills** (ADR 0321). A pattern can have areas of satin and areas
   of fill; distances between the tiles and an offset of the rows of tiles; a
   pattern made from artwork; My Patterns in My Assets.
   *Exit:* a pattern of the user is in My Assets and can be shared.
3. **Carving stamps** (ADR 0322). A stamp made from the selected objects or
   from a drawing; My Stamps in My Assets; stamps on satin.
   *Exit:* a stamp of the user works on fills and on satin splits.
4. **Motifs** (ADR 0323). A second motif for the return rows, motifs that fit
   the shape, only whole motifs; motif runs that grow or shrink and that do
   not overlap on curves; a click places one motif; globe and perspective.
   *Exit:* no motif overlaps the next one on the test curves.
5. **Curved fills** (ADR 0324). Even density for contour, radial and guided
   fills; one guide line for more than one fill; a fill between two curves.
   *Exit:* the density map shows even density in the test shapes.
6. **Hand, edge and cord** (ADR 0325 and 0326). The hand look has a value for
   each kind of movement; a jagged edge for each side; a cord with a width, a
   color and a length, in the 3D view, the pictures and the worksheet.
   *Exit:* the 3D view shows the cord.
7. **Color blends** (ADR 0327). At least 24 blends of our own, blends of the
   user, density profiles on more fill types, and the stitches and trims of a
   blend before it is made.
   *Exit:* at least 24 blends are in the program.

Then the audit of the phase.

## State

The phase started on 2026-12-27.

- **Milestone 1 is done** (ADR 0320).
- **Milestone 2 is done** (ADR 0321).
- **Milestone 3 is done** (ADR 0322).
- **Milestone 4 is done** (ADR 0323).
- **Milestone 5 is done** (ADR 0324).
- **Milestone 6 is done** (ADR 0325 and 0326).
- **Milestone 7 is done** (ADR 0327).
- **The audit is done** (`roadmap.md`, "Audit of P31").
