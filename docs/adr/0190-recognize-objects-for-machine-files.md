# ADR 0190: Recognize Objects for machine files

Date: 2026-12-09 · Status: Accepted (the owner, 2026-12-09: P24, "better
recognition of stitch zones and types in DST and other machine files").

## Context

Recognize Objects (ADR 0131 to 0134) cuts the stitches of a machine file
into parts (runs, columns, rows) and makes objects from them. On a
tester's DST (an umbrella with a canopy of tatami fill, ribbons, a handle
and three kanji), most of the canopy became satin columns: its rows are
short (1 to 7 mm), with one or two stitches each and no turn stitch, so
they go back and forth as the stitches of a satin do. Other faults on the
same file:

- The area of a fill from such rows was too small or in pieces. The line
  of a row was the median of its needle points; a row of two stitches on
  a slope has its middle needle point at any place between two row lines.
- The stitch length of a fill came from the median of the inner stitches.
  Where most rows are short, most inner stitches are the parts at the ends
  of rows, and the median was too short.
- One part can have columns of very different widths (the wide tip of a
  spear and the thin line after it). A pass of a column kept stitches up
  to 4 times the median of all the legs, so the widest stitches of the tip
  were not in a pass, and the tip lost its top stitches.
- Small parts that are no kind stayed stitch objects, also where an
  object sews the same place.

## Decision

1. **Short rows on the grid of a fill** (`parts::on_grid`). A sequence of
   legs that go back and forth is rows if at least 30 % of its legs have
   two stitches or more, the median of the shortest over the longest
   stitch of those legs is 0.6 or less, at least 10 % of them are shorter
   than the legs with one stitch fewer (their 90th percentile), and the
   legs are at one angle but for 30 % of their length. The needle points
   of a fill are on its grid, so a short row can have more stitches than
   a longer one. A program splits the stitches of a wide satin because
   they are long, so the number of stitches follows the length (the auto
   split of this program gives parts of 0.375 and 0.625 of a stitch: 0.6).
2. **The line of a short row** (`part_fills::row_line`): a row of one or
   two stitches is the middle of its ends. The ends of a row with all its
   points near the line between its ends (0.1 mm, `straight`) are its
   ends in the area (no turn to leave out). A gap of up to 1.6 row
   spacings across the rows is closed (a row that went with another part).
3. **The stitch length of rows** (`part_fills::most_common`): the most
   common length of the inner stitches, in steps of 0.1 mm with the steps
   next to each, not the median.
4. **The widest stitches of a column** (`part_objects::NEAR_LEGS`): a leg
   is in a pass up to 4 times the larger of the median of all the legs and
   the median of the 8 legs before and after it. The shortest leg stays a
   part of the median of all the legs (a local median also let turn legs
   of letters into their passes).
5. **Fewer stitch objects** (`part_objects::with_objects`): a part that
   stays stitches goes with the first object of its thread whose area
   (`shaping::area_of`, 0.5 mm out) has all its needle points.
6. **The areas of the file in the window**: the picture of the file in
   the Recognize Objects window has the color of the kind of object that
   each stitch becomes.

## Consequences

- The tester's DST: the canopy is fills (most of it was satins). Of the
  10,112 stitches, 2,678 are in parts of rows (603 before), the fills are
  8 objects with 2,692 stitches (5 with 979), and the stitch objects are
  8 with 324 stitches (22 with 770). The area that the objects sew
  again is 2,902 mm² of 2,971 mm²; cell by cell (0.25 mm) 6.3 % of the
  cells differ (8.0 % before), and with a tolerance of one cell 0.5 %
  (1.2 % before). The difference that is left is a fringe of one cell at
  the edges.
- `tests/parts.rs` keeps its numbers: 97.5 % of the stitches of the
  corpus are in parts of their kind (97.4 %), 99.3 % of the stitches of
  fills in a fill (98.9 %), 96.5 % of the fills have the type and stitch
  length of their source (95.2 %). The underlay setting of the source is
  found for 75.0 % of the fills (76.3 %): the fills of the corpus group a
  little differently.
- The leaf of the tutorial "A file from a customer" becomes the three
  objects of its source (before: six, one of them stitches); the topic,
  its translations, its steps and its pictures changed.
- A fill whose short rows have no needle point inside (all rows one
  stitch) is still a column: nothing in the stitches tells it from a
  satin. It goes with a fill of the same angle and spacing that sews just
  before it (the rule of ADR 0133).

## The audit of P24 (2026-12-09)

1. **A thin column after a wide one.** The legs of a pass were at least
   `ACROSS` of the median leg of the whole part, so a hairline 2 mm wide
   after a stem 8 mm wide was in no pass, and Accept lost its stitches
   (they went with the satin of the stem). The lower bound is now
   `ACROSS` of the smaller of the median of the part and the median of
   the `NEAR_LEGS` legs round each leg, as the upper bound
   (`a_hairline_after_a_stem_is_a_column_of_its_own`).
2. **Random stitch lengths.** With no clear peak of the inner stitch
   lengths (fewer than `PEAK_PART`, 20 %, of the stitches at the most
   common length and the steps next to it), the stitch length of a fill
   is the median (`part_fills::most_common`).
