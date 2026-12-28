# ADR 0277: Own thread charts

Date: 2026-12-26 · Status: Accepted (P28 Milestone 6).

## Decision

1. **Thread Charts** (Colors > Thread Chart) makes a chart from the threads
   of the design, copies a chart, changes the name, the kind, the weight and
   the threads, deletes a chart and writes it to a file.
2. The charts of the program do not change. A copy of one is a chart of the
   user, and its threads keep the brand of the first chart.
3. A chart of the user is one CSV file in the folder of the imported charts
   (`threads` beside the settings), so My Assets and a backup have it. The
   file is written when the user is done with a field, not for each letter.
   An imported palette becomes a CSV file with its first change.
4. The CSV file has `code,name,color` as before, then
   `brand,kind,weight,chart`. An older program reads the first three. The
   reader knows cells in quotes; a file has at most 20,000 threads.
5. A GIMP palette has the colors, the names and the codes only. It is for
   other programs.
6. Two charts cannot have one name: the program finds a chart by its name.

## Consequences

- The change of a chart does not change the threads of a design: a design
  has its own copy of each thread. There is no undo for charts.
- (The independent audit, 2026-12-27.) An import makes a chart of the user
  with its own CSV file. It never replaces a chart: with a name that is
  there, the new chart is `Winter 2`; the same chart again only shows. (My Assets
  does the same: ADR 0328.)
- The columns after the color are read only if the first line is the one
  of this program. In other files they have other values.
- A chart with no threads is not saved, because a file with no threads
  cannot be read. The window says it. Its file keeps the threads of before
  and gets a new name of the chart.
