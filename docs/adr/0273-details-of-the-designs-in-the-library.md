# ADR 0273: The details of the designs in the library

Date: 2026-12-26 · Status: Accepted (P28 Milestone 4). It adds to ADR 0035.

## Context

A shop looks for "the design for Riverside that is due next week". The
library found a design by its name, folder, notes, threads and numbers
only.

## Decision

1. **An entry of the index has the details** (`emb_library::Details`): the
   customer, the order number, the reference, the contact, the sales
   person, the dates, the garment, the status and the tags. The index has
   a new version, so the first scan reads the files again.
2. **A project file keeps its details in itself** (the order, the status
   and the tags of ADR 0270). **A machine file has no place for them**: its
   details are in `details.json` beside the index, by the path of the file.
   A file next to each design would fill the folders of the user.
3. **Search**: a word looks in the details too. The filters are
   `customer:`, `order:`, `ref:`, `contact:`, `sales:`, `garment:`, `status:`
   (English or the language of the program), `tag:`, and `due:` and
   `ordered:` with a day, a month, a year, `<`, `>`, a range or `none`. Sort
   by customer, due date and status; group by customer and status. A design
   with no value comes last in both directions.
4. **The Design Details window** changes one or more designs. It shows the
   values that all of them have, and only a value that the user changes
   goes to them. The program reads each project file, changes it and saves
   it. A design that is open in a tab does not change: the tab would write
   over it.
5. The list has columns for the customer, the due date and the status if a
   design has details and the panel is wide enough. The CSV list has the
   new columns only then too.

## Consequences

- A machine file that moves to another folder or gets another name loses
  its details (a known limit in `open-work.md`).
- One order in 5,000 designs is found in some milliseconds
  (`an_order_in_5000_designs_is_found_in_less_than_a_second`).
- Two programs can be open: a save reads `details.json` again and changes
  only the values that the user changed (the independent audit,
  2026-12-27).
- For designs with different values, **Clear** takes a value out of all of
  them.
