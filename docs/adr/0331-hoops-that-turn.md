# ADR 0331: Hoops that turn between two positions

Date: 2026-12-26 · Status: Accepted (owner: "Work through P25-P33"; phase
P33, Milestone 4). It adds to ADR 0032.

## Context

A multi-position hoop (ADR 0032) moves to the next place of the machine
arm, and the fabric stays in it. Some large hoops do not move: the user
takes the hoop off, turns it by half a turn and puts it on again. The
machine then sews the other side of the hoop upside down. The file of that
side must be turned by 180°.

## Decision

- **`HoopPosition::half_turn`.** The center of a position (`x_mm`, `y_mm`)
  is a place on the frame, and the frame does not change, so the center
  does not turn. The size does not change: a rectangle is the same after
  half a turn. Only the machine file of the position turns.
- **The angle comes from the hoop.** A layout keeps the number of the
  position, as before. `Hooping::angle_deg(&hoop)` adds 180° when that
  position has a half turn. A field in the layout too could disagree with
  a hoop that the user changed. Project files do not change.
- **The turn is about the middle of the field**, as the hoop angle always
  is. The middle of the field of the machine file is the center of the
  position on the frame, straight or turned, so no offset is necessary.
- **A hoop that turns gets registration marks.** The positions of a hoop
  that moves have no marks, because the fabric stays in the hoop. After
  half a turn an error of the middle of the frame shows two times. The
  user can take the marks out.
- **The sheets say it.** The hooping sheet has the step for the half turn
  and, with marks, the step for the marks. The worksheet of a position now
  shows the field of the position. Before, it showed the field of all
  positions together, which the machine never has in one file.
- **Built-in hoops:** the DESIGNER Majestic Hoop and the creative Grand
  Dream Hoop (360 x 350 mm), the Giga Hoop of Janome (230 x 200 mm), and
  the two multi-position hoops of Brother (130 x 300 and 100 x 172 mm).
  The sizes come from public pages of the makers. The makers do not give a
  drawing with the center of each field, so the centers come from the
  sizes and from symmetry, and they are UNVERIFIED in `data/hoops.toml`.
  Hoops with no size of the field of a position are not in.

- **Each layout with a hooping writes the files of its hoopings**
  (amendment, the independent audit). A layout with one hooping, for
  example one side of a hoop that turns, is not the plain design: its file
  is turned, and its middle is the middle of the field. All that writes the
  machine files of a design takes the hoopings from one place
  (`Design::hoopings_of`, in the program `file_views`): Send to USB, the
  email, Output Design, Batch Output, `emb-cli output`, `emb-cli convert`
  and the export of the MCP server. The files are `name_1`, `name_2`. If
  the hoop of the layout is not in the list, there is an error, not a plain
  file. Export writes one file with the name that the user gives, so it
  keeps the plain design and its warning. A picture and a stitch list of
  `convert` have all of the design, with a message.

## Consequences

- A hoop file and a layout of today give the files of today to the bit.
- A test makes the way back with the hoop only, not with the code of the
  hoopings: each point of each machine file goes back on the fabric and
  is at its place in the design, with the hoop straight and turned, and
  with each design rotation. A test in the program does it with files that
  it writes and reads back.
- Some machines stop in the middle of one file for the half turn. The
  program writes two files.
