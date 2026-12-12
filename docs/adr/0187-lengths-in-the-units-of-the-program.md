# ADR 0187: Lengths in the units of the program

Date: 2026-12-08 · Status: Accepted (the owner, 2026-12-08: when the units
change from metric to imperial, the whole program must change, and a field
in mm must take "3in"; then: the size range warning of lettering, the
screen calibration line and the printed sheets also take the units).

## Context

The Options window and the property bar have the units of the program
(`Settings::units`: mm or inches). The rulers, the property bar, the
hoop windows and sketch mode used them. Object Properties and most
windows did not: their fields had a fixed " mm" after the value, and
their texts said "{} mm". A field of Object Properties took a typed unit
(`parse_length` in mm), but the other fields took numbers only.

## Decision

1. **The units of a frame.** The type `Units` and the units of a thread
   are in the engine crate `emb_geom` (`emb_geom::units`: `Units`,
   `set_current`, `current`), so that the engine crates can use them. At
   the start of each frame, the app sets the units of the settings on its
   thread (`workspace::set_units`, `workspace::units` are the same
   functions), as the language of `i18n`. Code that shows a length reads
   them there, so a helper function does not need the settings. With no
   setting (the command line, the tests of the engine, the golden
   snapshots) the units are mm.
2. **One kind of length field.** A number field or a slider of a length
   in mm calls `Length::length` (an area in mm²: `Length::area`). The
   field shows the value in the units, with two decimals more for inches
   (three more for square inches), and takes a number in the units or a
   number with its own unit (`3 in`, `20 mm`, `1 1/2"`, `2 x 3 in`). The
   range, the speed and the stored value stay in mm (rule 6). The
   settings of a slider that give a unit as a text use `workspace::MM`;
   `Length::unit` makes it a length field.
3. **Texts of lengths.** A text with a length takes it as one value from
   `Units` (`fmt_dec`, `fmt_size`, `fmt_size_plain`, `fmt_range`,
   `fmt_area`, `fmt_trim`), so the translated texts have no unit of their
   own ("{} larger than the stones", not "{} mm larger"). This is also
   true for the messages of the engine crates that the program shows (the
   size range warning of lettering).
4. **Printed sheets.** The worksheet, the approval sheet, the hooping
   sheet, the hoop and rhinestone templates, the cross stitch chart, the
   font test sheet and the catalog of the library show their lengths in
   the units of the thread that makes them. The size of a design on a
   sheet shows in both units, the units of the program first
   (`Units::fmt_size_both`). In inches, the scale test line of a template
   is 2 in (`Units::whole`), and the marks on its center lines are half an
   inch apart.
5. **Long lengths.** A length of thread is in mm or m, or in inches or
   yards (`Units::fmt_thread`), and so is the sewn length of a color in
   Design info (`Units::fmt_long` from `Units::long_mm`). The length of a
   spool in the thread prices, the thread stock and the threads to buy is
   in whole m or yards (`Length::spool`, `Units::fmt_spool`), as thread is
   sold in inch countries.
6. **Screen calibration.** The line is 100 mm, or 4 in in inches
   (`setup::calibration_line_mm`).
7. **What stays in mm.** Data in files: the CSV lists (their columns say
   mm), the cut files of rhinestone templates, the SVG sizes. The script
   functions (their values are in mm, so their errors say mm), the
   parameters of the content families (their names have the unit), the
   standard sizes of buttons (names in mm and in inches), the help texts
   with fixed numbers and the examples of typed values.

## Consequences

- A test finds a fixed " mm" or "(mm)" after a field, a fixed " m" after
  a spool field, and a fixed "} mm" in the printed sheets and in the engine
  texts that the program shows (`length_fields_follow_the_units`), and a
  test draws Object Properties in inches for a fill, a satin and a line.
- A new printed text with a length takes `emb_geom::units::current()`.
- A new length field calls `.length()`; a new text of a length takes
  `workspace::units()`. A thread that takes the language of the frame
  (`i18n::set_active`: the jobs, the Picture to design wizard) takes the
  units too; other threads get mm.
- In mm, the fields, texts and sheets are the same as before.
- The audit of 2026-12-08: a length field takes each typed character, so
  it takes no `m` and no `'` (the start of `mm` and `''`;
  `parse_length` of the sketch and the draw tools still takes them).
  egui parses the text of a field again when it loses the focus, so the
  parser of a field gives back the exact value of the text that the field
  showed (`same_when_shown`): a value in inches does not change with a
  click. Commas between groups of three digits are thousands in English
  and Japanese, as in the other fields. The caches of texts (Design
  Info, the checks of Picture to Design, the font test sheet) have the
  units in their key. A length in a step file of a tutorial has its unit
  ("20 mm"), so a lesson works in each unit.

## Amendment of 2026-12-11: sliders round in the units that they show

An egui slider rounds its value to its decimals, in the unit of the value
(mm). The size slider of the kiosk had whole mm, so a typed 1 in became
25 mm (the audit of 2026-12-08); a slider with 0.1 mm made a typed 0.1 in
2.5 mm ("0.098 in"). A length slider now gets its decimals from
`Length::length_decimals(n)` or `Length::unit_decimals(suffix, n)`: `n`
decimals of mm in mm, and two decimals more in inches (0.01 mm), with the
text of the field at the decimals of the unit. A test finds a length
slider with `fixed_decimals` or `max_decimals`
(`length_sliders_round_in_the_shown_units`). A number field does not round
a typed value, so its decimals stay as they are.
