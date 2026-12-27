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
- Nine kinds are a danger: the machine can break a needle or a thread, or
  the design loses a part (`Check::danger`). When such a kind is off, its
  warnings go to the folded list "Switched off, but a danger" at the end of
  the check list, and the status bar says how many there are.
- The sheets do not show warnings of Design info, with or without the
  switches. So the check list is the place for the dangers, not the sheet.
- The checks of the export (the hoop, the machine, objects with no stitches)
  have no switch, and an error (stitches outside the hoop field) has none.

## Consequences

Each new warning needs a kind, a name and the choice if it is a danger.
