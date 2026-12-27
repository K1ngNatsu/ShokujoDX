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
   standard value is the file of before, and it is not written. The settings
   of the user are in `Settings::machine_files` by machine id, for the machines
   of the library and for those of the user. They are never in `machines.toml`:
   see "Older versions" below. An exported machine has them in a table of its
   own (`file_settings`). Each machine is read alone: a wrong value takes only
   the settings of its own machine away. `AppState::machines` always has the settings in it. So each place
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
   their trims, as the needle must lift between the parts in each format, and there
   is a trim before the frame moves out (ADR 0304). The
   check does not report the jumps. A PES, PEC or JEF machine trims at the
   jumps by itself, so a file cannot switch that off.
7. **A stop at a color change** means that the operator changes the thread, so
   the program gives the colors no needles. This counts only when the format of
   the machine has needle codes (TBF, U01). It excludes a borer (ADR 0334).
8. **A change makes all stitch plans again** (`Document::refresh_states`), in
   all tabs and for all undo steps. It is not a change of the design.

9. **A stop is in the needle sequence.** DST, TAP and EXP have one code for a
   stop and for a color change. The machine goes to the next needle that the user
   typed at each code. So the sequence has an entry for each stop, with the
   needle that sews next in this block: "1, 1 (stop), 4, 2"
   (`NeedlePlan::sequence`). The Needles window, the sheets, `CO` in the header
   of DST and the color files next to these files count the same way. This is
   for all designs with stops, also those of objects.
10. **The shortest stitch of the user** (`PlanOptions::shortest_mm`) leaves out
    only a needle point on the way: the stitch before, the stitch to the point
    and the next one go the same way (`file_settings::on_the_way`). A satin
    column narrower than the setting keeps its crossings, and a cut line keeps
    all its cuts; the check names the stitches that are shorter. The lock
    stitches get the length of the setting, or as much as there is room for: a
    longer shortest stitch never removes a lock stitch. The shortest stitch of
    the profile works as before.
11. **No trims is not for VP3.** Its records have no jump with the thread in the
    fabric, so a long way was a long stitch. A VP3 file of a machine of another
    format gets a trim before each jump.
12. **Each way out gives the notes**: Export, Output Design, a part, Batch,
    Output Hoopings, Send to USB (the design and the library), the email, Team
    Names, the orders of the kiosk (a locked kiosk shows them when it is open
    again, ADR 0347), `emb-cli` and the server for agents.

## Older versions

Version 0.9.0 refuses a machine with a key that it does not know
(`deny_unknown_fields`), and then it loads none of the machines of the user. It
does not change the file at that time, but its next save of a machine writes
over it, and all the machines are gone. Its settings file keeps the parts that it
does not know, and its import of a machine does not look at a table that it does
not know. So the settings are in these two places only. (Read in the code of
the tag v0.9.0.)

## Consequences

- The files with standard settings are the same to the byte:
  `crates/emb-cli/tests/p33b_probe.rs` writes a hash of each file of the
  corpus and of 600 random designs in the ten formats, and the files before
  and after are the same.
- Values from a file have limits (`FileSettings::in_range`): 50 empty jumps or
  stitches, 0.05 to 2 mm for the shortest stitch.
- A file setting that only a later version has is left out.
- `CO` in a DST file and the sequence are different from before for designs with
  stops. The stitches are the same.
- `emb-cli` and the server for agents know the machines of the library with
  their standard settings, as before.
- In a DST or TAP file, a long jump is several jump records, and a machine that
  cuts after a number of jumps can still cut there. The window says so.
