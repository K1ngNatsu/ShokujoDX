# ADR 0345: A library of teams, file names and name sheets in many hoopings

Date: 2026-12-27 · Status: Accepted (P32 Milestone 5).

## Context

**All in one design** made one part as wide as the hoop and as high as the list
needed. A list was only in its design. A value of a list was always sewn.

## Decision

- **Hoopings.** `teamnames::layout_pages` fills the field of the hoop (inside
  the safety margin) and goes on in a next part. The design has the parts next
  to each other and a hooping layout (ADR 0332) with a straight split line in
  the space between them, so all outputs that know hoopings write one file for
  each part. Each part sews color by color. No registration marks: each
  hooping is a piece of fabric of its own. At most 60 parts.
- With a hoop with more than one position, and with no hoop, the layout is one
  part, as before.
- **A column for the file name** (`TeamColumn::file_only`): it has no object
  and sews nothing. An older program shows it as a column with no lettering.
- **Names of files**: `teamnames::file_part` permits letters, digits, spaces
  and "-_.", no dot or space at an end, no name of a device of Windows (also
  COM¹), 60 characters and 120 bytes. **Save each name** writes all files or
  none, and never over a file that is not from the names of this design
  (`output_files::put_files`). `emb_geom::file::write_all` first writes all
  files with other names. If a rename fails, the old files come back.
- **The library of teams** (`teams.rs`): one JSON file for each team in the
  folder `teams` next to the settings. A list goes to the columns of a design
  by the titles, then by the order. A team is not a part of an asset package,
  because it has names of people. The program reads 20,000 rows and 50 columns.

## Consequences

- A list of 40 names needs no work by hand.
- A person who can read the settings folder can read the teams. The help says
  where they are.
