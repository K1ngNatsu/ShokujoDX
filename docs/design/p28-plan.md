# Plan: shop, reports, orders and library (phase P28)

Date: 2026-12-26 · Status: Accepted (the owner approved the plan of
P25 to P36 and the order of the work). All six milestones are done and
audited ("Audit of P28" in the roadmap).

## Goal

The sheets, the orders and the library fit the work of a shop. Today a
design keeps one simple order, all the sheets have one fixed look, the
library knows nothing of the orders, and Output Design has one profile.

## Rules of this phase

- A design file and a settings file of today open with no change. With the
  standard settings, the sheets and the files are the same as before.
- A new user does not see more than today: the new settings are in parts
  that are folded, or in a window of their own.
- The engine parts are in `emb-model`, `emb-render` and `emb-library`; the
  windows are in `emb-app`.

## Milestone 1: order details and status (ADR 0270)

- **Names for color blocks.** A thread of the design gets the name of the
  part that it sews (`Thread::part`, for example "leaves"). The name is
  the same in all colorways, because the leaves stay the leaves when their
  green changes. The Threads panel edits it; the Sequence panel, the
  worksheet and the approval sheet show it.
- **More order fields**: contact, sales person, reference and order date
  (`OrderInfo`).
- **Colors and sizes in one table.** `OrderInfo::colors` has a row for
  each garment color with a count for each size. The sums stay in the
  fields of before (`sizes`, `quantity`, `garment_color`), so the quote,
  the CSV and an older program have the right numbers.
- **Status of the design** (`Design::status`): requested, in work, in
  review, approved, sent to production. A template and a new design from
  a design have none.

**Done when:** the names and the status are on the worksheet.

## Milestone 2: report settings (ADR 0271)

- `emb_render::report::ReportSettings` in the settings of the program:
  company, address, logo, terms, the sections that print, all the
  colorways or only the one that shows, and the text of the barcode.
- The window **Report Settings** (Output > Print).
- The worksheet, the approval sheet, the quote and the new sheets of
  Milestone 3 start with the company and the logo. The technical sheets
  (hooping sheet, templates, cross stitch chart, catalog) have them in one
  line at the top edge.
- The logo is a copy in the settings folder, so the user can move the file.
- A colorway can stay off the sheets (`Colorway::no_sheet`).

**Done when:** one setting serves all the sheets.

## Milestone 3: new sheets (ADR 0272)

- **Colorway summary**: a picture of each colorway with its threads.
- **Color films**: a picture for each thread, in sew order, with the rest
  of the design in light gray.
- Both are in Print Preview and in Output Design (off by default).

**Done when:** both sheets print on A4 and Letter.

## Milestone 4: library (ADR 0273, ADR 0274)

- The index keeps the order details, the status and the tags. Filters
  `customer:`, `order:`, `ref:`, `due:`, `ordered:`, `status:` and `tag:`;
  the dates take a day, a month, `<`, `>` and a range. Sort by due date
  and customer, group by customer and status.
- **Edit Details** changes the details of a file: a project file gets them
  in its order; for a machine file, which has no place for them, the
  library keeps them (`details.json`).
- **Zip files**: the scan lists the designs in them. The reader is our own
  code on `flate2`, which the program has already. Limits: the number of
  files, the size of each file and of all files. Nothing is written to the
  disk.

**Done when:** the library finds one order in 5,000 files in less than one
second (a test measures it).

## Milestone 5: output (ADR 0275, ADR 0276)

- **File names** with a prefix and a running number, after the name or in
  place of it (for machines that show only a few characters).
- **Saved profiles** with a name and a folder, and the command **Output
  Now**, which writes the files of the selected profile with no window.
- **A part of the design**: the selected objects, only the embroidery, or
  only the rhinestones. The project file does not change.
- **Save Picture**: the whole design, the view as it shows, or an area
  that the user draws.

**Done when:** one click writes the files of the selected profile.

## Milestone 6: threads and machines (ADR 0277, ADR 0278)

- **Thread charts** that the user makes and edits, with export as CSV and
  as a GIMP palette. The CSV keeps all: codes, brands, kind and weight.
- **Bobbin share** for each fabric and for each machine, for the thread
  use, the costs and the threads to buy.
- **Compare Machines**: the run time of a piece and of the order on the
  machines of the user, in a table.

**Done when:** a chart that is exported and opened again is the same.

## Audit

The review of all the changes: old files, undo, empty and very long
values, the four languages, the sheets with long texts and with Japanese,
damaged zip files, and the names of the files. The result is in "Audit of
P28" in the roadmap; the limits that stay are in `open-work.md`.
