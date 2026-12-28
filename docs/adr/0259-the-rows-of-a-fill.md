# ADR 0259: The rows of a fill: offsets, random part, ends and pull

Date: 2026-12-26 · Status: Accepted (P25 Milestone 3).

## Context

The needle points of a tatami row were always a quarter of the stitch length
after those of the row before. The user could not select another pattern, and
a large fill can show lines. All rows ended on the edge, with two needle
points at each turn. The pull compensation was one length for both ends.

## Decision

1. **`FillParams::row_offsets`** (`RowOffsets`): the offset of row `k` in
   percent of the stitch length, as two steps (after the even rows and after
   the odd rows, added up) or as a list that repeats. The offset comes from
   the number of the row in the grid of the design, so two fills with the
   same settings line up, as before. Two steps of 25 % are the standard rows
   to the bit.
2. **`row_random_percent`**: each grid point moves by up to 0.3 stitch
   lengths to each side (at 100 %), from a hash of its row and its number.
   So a stitch has 0.4 to 1.6 times its length, two needle points do not
   meet, and the same object gives the same stitches each time.
3. **`row_ends`** (`RowEnds`):
   - *Square*: as before.
   - *Slanted*: one needle point at each turn. Of the two points of a turn,
     the one nearer to the edge stays, so an edge that is not square to the
     rows keeps its place. Where the edge runs almost along the rows (the
     points are more than 0.3 stitch lengths apart), both stay. The step to
     the next row is a stitch of the rows, not travel, when the way is free.
   - *Staggered*: each second row ends some mm before the edge (0.5 mm at
     the start, at most 30 % of the row at each end).
4. **Pull compensation**: `pull_b_mm` is the length at the end that the angle
   points to, and `pull_percent` adds a part of the length of each row at
   both ends, at most 2 mm. When a mirror or a turn makes the angle point the
   other way, the two ends change places, and the own offsets of the rows
   mirror too (`RowOffsets::mirror`).
5. **Which fills**: the offsets and the random part are for tatami and
   gradient (`FillPattern::has_row_offsets`); a split has a pattern of its
   own. The ends and the pull are for all fills with straight rows in
   sections (`has_rows`: also program split and user split). The panel shows
   the part **Rows** only for these. The other fills keep their one pull
   compensation.
6. The engine has these settings in `fill::RowSplit`, so the other callers of
   the tatami rows (underlay, textures, tartan, lace) do not change.
7. Ink/Stitch files: equal steps are `staggers` (the reader gave a warning
   for a number other than 1 and 4 before), and `pull_compensation_percent`
   is the percent. The writer names the settings that the format does not
   have.

## Consequences

- With slanted ends, the thread is thinner in the last 2 to 4 mm before the
  edge, and the underlay can show there. The help says to use them below a
  border.
- A move of the design by a part of the spacing changes the random part, as
  it changes the rows.
