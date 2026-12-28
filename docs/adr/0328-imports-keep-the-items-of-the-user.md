# ADR 0328: Imports keep the items of the user

Date: 2026-12-27 · Status: Accepted (after P31, a decision of the owner).

## Context

An import in My Assets kept a motif, a pattern, a stamp or a blend of the user
and gave the new one a number (ADR 0327). A font, a template, a chart or a
clipart file with the same file name was replaced with no question. There was
a second fault: the program knows many items by the name **in** the file. A
font with another file name and the same family took the place of the font of
the user, in old designs too. A chart with the same name was copied and did
not show. The program looked for a file and wrote it later, so two programs
could write over the file of each other.

## Decision

- One function adds each file: `incoming::Shelf::add`. My Assets (files and
  packages), **Import Chart**, the import of the Alphabets window and the
  conversion of an Ink/Stitch font use it.
- The item of the user stays. The new one is `Mine 2`, `Mine 3`, …: the number
  is in the name that the lists show, and this name is in the file. It is the
  family of a font (with its style), the name of a chart, of a clipart design
  and of a library item, and the file name of a template. The names of the
  items of the program are in use too. A file whose name only is in use gets a
  number in the file name (`leaf-2`).
- So a design, the template for New and the chart that shows go on with the
  item of the user. The threads of a design are its own copies.
- A file that the program cannot read does not come into the folder, and the
  message names it.
- The same item again writes no file, also when it has a number. The message
  says **There already**, or the name that the new item got.
- Two names that differ only in the case of their letters are one name, on all
  systems the same way, as in the file system of Windows. The same item with
  such a name is **There already** too, and another item gets a number.
- `emb_geom::file::write_new` never writes over a file: the full temporary
  file gets the name as a hard link, which the system refuses if the name is
  in use. A disk with no hard links uses `create_new`. The file `.import.lock`
  in the folder is locked during an import, so two programs do not give one
  name to two items. The system opens the lock when a program ends.
- A font package of the program (its `README.txt` starts with `ShokujoDX font
  package:`) replaces an older font of the same source font with the same
  name. It does not replace a font of the user: the field `own` of an
  `.embfont` file says that the user made it or changed its letters. A file
  of version 0.9.0 or earlier does not have the field, so the first font that
  a package replaces stays in the folder `fonts/earlier`.
- A copy of a font that was in a package and is in the program now is **There
  already** (ADR 0185).
- **Save as Template** with its warning, the corrections of letters, and a
  TrueType font that is converted again with the same name replace as before.
  A conversion does not replace a font that is no conversion of the same
  source font.
- My Hoops is one file: an import adds the hoops with a new id, as before.

## Consequences

- An item that comes with a number is not the same file as before: a chart
  becomes a CSV file, and the program writes the font again.
- The design of another person that comes with a font `Mine` uses the font
  `Mine` of the user when its text changes, not `Mine 2`.
- A package that has only one style of a family that the user has gives this
  style a number, and not the other styles.
- Two fonts with one name that an earlier version put in the folder stay as
  they are.
