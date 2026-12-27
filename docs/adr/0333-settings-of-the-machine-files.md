# ADR 0333: The settings of the machine files are in the machine profile

Date: 2026-12-27 · Status: Accepted (P33 Milestone 1; owner: "Work through
P25-P33").

## Context

The program wrote each machine file in one way. Only the trim code of DST and
TAP files had settings. Some machines need more: a stop before the first
stitch, empty jumps, a stop or a byte after the design, a file with no trims
for a machine with no trimmer, a stop in place of the code that changes the
needle, or a longer shortest stitch.

## Decision

1. **`FileSettings` in the machine profile** (`MachineProfile::file`). The
   standard value is the file of before, and it is not written. A machine of
   the library gets the settings of the user from `Settings::machine_files`; a
   machine of the user has them in its profile, so Export of the machine has
   them too. `AppState::machines` always has the settings in it. So each place
   that asks for a machine (the plan, the batch, the hoopings, the sheets, the
   jobs) gets them with no code of its own.
2. **What changes the stitches is in the stitch plan**
   (`PlanOptions::for_machine`): the start, the end, no trims, no speeds and
   the shortest stitch. So the canvas, the player, Design Info, the check, the
   trim count, the time, the sheets and each file say the same. The order is
   fixed: at the start, the jump to the first stitch, the stop, the empty
   jumps, the first stitch, the empty stitches; at the end, the last trim, the
   way to the end point, the empty jumps, the stop, the end code.
3. **What is only a code is done by the writer** (`FileSettings::for_writer`,
   in `emb_formats::write_machine_with`): the stop in place of a needle code
   (TBF, U01) and the byte 1A after the end code of DST.
4. **The format of the machine decides** (`FilePart::in_format`). A setting
   that the default format of the machine cannot hold is not in the plan and
   not in the window, and a line of the window names it. When the user writes
   another format, the writer takes the stops and the empty jumps of the start
   and the end out again, and the notes of the export say so
   (`emb_formats::file_notes`).
5. **The byte 1A** is in public descriptions of the DST format: many files
   have it after the end record. The program knows no other end codes with a
   public description.
6. **No trims**: the lock stitches stay, and the machine jumps. Cut lines keep
   their trims, as the needle must lift between the parts in each format. The
   check does not report the jumps. A PES, PEC or JEF machine trims at the
   jumps by itself, so a file cannot switch that off.
7. **A stop at a color change** means that the operator changes the thread, so
   the program gives the colors no needles.
8. **A change makes all stitch plans again** (`Document::refresh_states`), in
   all tabs and for all undo steps. It is not a change of the design.

## Consequences

- The files with standard settings are the same to the byte:
  `crates/emb-cli/tests/p33b_probe.rs` writes a hash of each file of the
  corpus and of 600 random designs in the ten formats, and the files before
  and after are the same.
- Values from a file have limits (`FileSettings::in_range`): 50 empty jumps or
  stitches, 0.05 to 2 mm for the shortest stitch.
- An older version does not read a machine file of the user with these
  settings, as with each new field of a profile. A file setting that only a
  later version has is left out.
- `emb-cli` and the server for agents know the machines of the library with
  their standard settings, as before.
- In a DST or TAP file, a long jump is several jump records, and a machine that
  cuts after a number of jumps can still cut there. The window says so.
