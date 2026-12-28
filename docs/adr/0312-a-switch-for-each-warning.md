# ADR 0312: A switch for each warning

Status: accepted (P30 Milestone 2)

## Context

A user who knows a warning wants to switch it off. A warning about a danger
for the machine must not disappear with no trace.

## Decision

- Each warning of Design info has a kind (`canvas_options::Check`). The
  settings have the set of the kinds that are off (`quiet_checks`), for all
  designs.
- A warning that is off does not count and is not in the list.
- Eleven kinds are a danger: the machine can break a needle or a thread, or
  the design loses a part (`Check::danger`). When such a kind is off, its
  warnings go to the folded list "Switched off, but a danger" at the end of
  the check list, and the status bar says how many there are.
- The sheets do not show warnings of Design info, with or without the
  switches. So the check list is the place for the dangers, not the sheet.
- The notes on the files of the machine (P26, P29 and P33) have a kind too:
  `emb_formats::kinds_of_notes` gives it. A cut of the borer outside the
  hoop (`BorerOut`), and cut lines that are not in the file or an object that
  sews with the borer (`Borer`), are a danger. A frame that stays at a stop
  (`FrameStays`) and functions or settings that the file does not have
  (`FileLimits`) are not: the machine stops, trims or sews in another way.
- The windows and the jobs that write or send files have no folded list, so
  a danger is always there, with its switch on or off
  (`Check::told_with_files`): Export, Output Design, Output Now, the batch,
  the parts, the hoopings and their sheet, Send to USB (also from the
  library), the email and Team Names. The other notes follow the switches.
- `emb-cli` and the server for agents have no switches: they give all notes.
- The checks of the export (the hoop, the machine, objects with no stitches)
  have no switch, and an error (stitches outside the hoop field) has none.

## Consequences

Each new warning and each new note needs a kind, a name and the choice if it
is a danger. A test in `setup.rs` writes a file on each path with all
switches off and looks for the danger.
