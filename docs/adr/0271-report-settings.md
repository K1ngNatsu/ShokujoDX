# ADR 0271: Report settings for all the sheets

Date: 2026-12-26 · Status: Accepted (P28 Milestone 2).

## Context

The worksheet, the approval sheet and the quote sheet had no name of the
shop on them, and each shop got all the parts of a sheet. The barcode had
the order number or the file name only.

## Decision

1. **One setting for all the sheets**: `emb_render::report::ReportSettings`
   in the settings of the user (`Settings::report`), and not in the design:
   a design that goes to another shop prints with the company of that shop.
2. **The sheets for a person who reads** (worksheet, approval sheet, quote
   sheet, colorways, color films) have the company, the address and the
   logo over the title of the first page. The picture gets smaller by the
   same height, so the company makes no new page. **The technical sheets**
   (hooping sheet, templates at real size, cross-stitch chart, catalog)
   get only the name in their top margin (`Report::stamp`): their pages
   are full to the margins, and a template must keep its scale.
3. **The logo is a copy** in the folder `report` of the settings folder,
   at most 1000 pixels, as PNG. Its name comes from its pixels, so a new
   logo has a new name and two uses of one logo are one file. The settings
   keep the file name only, and the program reads no other folder with it.
4. **Sections**: the settings keep the sections that do NOT print. So a
   section of a later version prints until the user hides it.
5. **Terms** print over the lines to sign, on the approval sheet and the
   quote sheet.
6. **The barcode text** is a text with fields in braces, for example
   `{order}/{customer}`. An empty result gives the text of before. A code
   that is wider than 130 mm does not print, and the window says so:
   before, it printed over the name of the design.
7. **Colorways**: a colorway can stay off the sheets
   (`Colorway::no_sheet`), and one setting puts all the others at the end
   of the worksheet and the approval sheet.

## Consequences

- The start values print each sheet as before.
- `emb-cli` prints with no company: it does not read the settings of the
  program.
- Tests: `the_report_settings_change_the_sheets` and `report_window`.
