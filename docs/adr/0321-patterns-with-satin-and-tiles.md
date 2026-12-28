# ADR 0321: Split patterns with satin, distances and artwork

Date: 2026-12-27 · Status: Accepted (P31 Milestone 2).

## Context

A program-split pattern was a list of rows: for each row, where the needle
goes in. It could not have satin and fill in one tile, its tiles touched, and
the user could not make one from a drawing.

## Decision

- `SplitPattern` gets two optional parts. `art` (`SplitArt`) has the height of
  the tile, lines, and outlines of satin areas, as parts of the tile.
  `tiling` (`Tiling`) has the distances between the tiles and the shift of
  each row of tiles. A pattern with neither is not changed, in the file and in
  its stitches.
- `emb_model::split::Tiles` gives the needle points of one row. Fills, columns
  and the pictures of the lists use it. A row gets needle points where it
  crosses a line and at the two ends of the satin; satin wider than 7 mm gets
  points between. The rest is a plain fill at the stitch length of the
  object. Points are at least 0.5 mm apart.
- `rows` of a pattern with artwork is a sample at a row distance of 0.4 mm.
- A pattern of the user is one file (`.embpattern`, JSON) in the folder
  `patterns` next to the settings file. `user_items.rs` reads and writes the
  files of all kinds of items. A file over 2 MB, a file that is no pattern and
  a pattern with numbers out of their limits (`SplitPattern::is_sound`: a tile
  of 0.5 to 200 mm, at most 400 lines and 8,000 points) do not show. A new
  item never replaces a file.
- The design keeps the whole pattern, so it needs no file of the user.
- The handles of ADR 0320 work for program splits: the place of the first
  tile, its width, and the angle of the rows. Tiles do not get larger when
  the object is scaled, as the rows of a fill do not.

## Consequences

- Eight built-in patterns have satin. All are our own drawings.
- A flexi split has no center: its tiles are measured along the column.
- A design with such a pattern has file version 2 (ADR 0281).
- Mirroring an object does not mirror its tiles, as before.
