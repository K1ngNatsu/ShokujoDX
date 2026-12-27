# ADR 0260: Density, repeats and short stitches of satin

Date: 2026-12-26 · Status: Accepted (P25 Milestone 4).

## Context

**Auto spacing** used one formula for the spacing at each width of a column.
A user of another thread or another fabric could not change it. A satin
stitch could sew only one time, and the short stitches had a fixed distance
(0.25 mm) and a fixed length (15 % of the width).

## Decision

1. **`SatinParams::spacing_table`**: lines of a width and a spacing in
   percent. Between two lines the percent changes evenly; past the ends the
   nearest line counts. The formula of before is a straight line with two
   limits, so a table of three lines (0 mm: 130 %, 3 mm: 100 %, 5 mm: 80 %)
   gives its stitches. An empty table uses the formula itself, so old
   designs are the same to the bit. The user gets the standard table when
   the box **Own table** goes on.
2. **`thread_percent`** multiplies the spacing of satin and raised satin.
   The button **From the thread** takes it from the weight of the thread
   (`thread::width_factor`). It is a separate number and not a change of the
   spacing, so the density of the object stays readable, and a change of the
   thread does not change the stitches until the user says so.
3. **`repeats`**: each top stitch sews 1, 3 or 5 times (a file can have up to
   9) on its needle points, for all column types. A stitch that a split cuts
   repeats part by part, so no thread lies loose. The underlay and the puff
   caps sew one time.
4. **`short_distance_mm`** and **`short_percent`**; 0 is the standard. These
   are the settings `short_stitch_distance_mm` and `short_stitch_inset` of
   Ink/Stitch files, which the reader and the writer now keep.
5. A table goes to the next objects with a style or with **Make Current**, as
   all settings of a column do. There is no table for the program: a design
   must sew the same on each computer.
6. Limits for wrong files: 16 lines, a spacing from 25 % to 400 %, a short
   distance up to 1 mm, short stitches up to 40 % shorter.

## Consequences

- A column with 3 repeats and its normal spacing is three times as dense; the
  help says to use a larger spacing. The density map shows it.
- An Ink/Stitch file has one spacing for the column: the writer gives it the
  spacing for the thread, and names the repeats as not in the file.
