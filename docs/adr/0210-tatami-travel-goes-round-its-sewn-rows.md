# ADR 0210: Tatami travel goes round its sewn rows

Date: 2026-12-11 · Status: Accepted (the owner's choice of 2026-12-11:
travel that shows on the tester pictures first).

## Context

The travel between the sections of a tatami fill goes along its rows and
its edge where it can (ADR 0166): a step along the rows lies between two
rows, and a step across them costs more (`ACROSS_ROWS_COST`). The search
does not know which rows are sewn. A fill of Picture to Design on a
tester picture (an area with a slot from one side and a hole) went from
the end of the part over the slot to the next part straight across a
part sewn before it: 8.1 mm of travel on top of its rows (travel that
shows, ADR 0167). The travel of circular and guided fills already goes
round their sewn rows (ADR 0168), but tatami fills did not use it.

The trial of a color order (ADR 0208) found the same fault: a black fill
that sewed later had 11 mm of its own travel on its rows.

The measures of the tester pictures with the threads of their colors (the
probe of the wizard put all objects on one thread, so travel between
colors counted) gave travel that shows on three pictures: this fill, and
the travel inside lettering from shapes on two logos.

## Decision

- The top rows of a tatami fill keep a grid of the cells that they sew
  (`Sewer::track_sewn`, as for curved fills). ADR 0181 measured a first form
  of this, with no limit, and did not use it.
- The travel between sections takes the way along the rows as before
  (`Travel::edge_path_rows`). Only when that way crosses sewn rows for
  more than `KEEP_OVER_SEWN_MM` (1 mm, away from the edge) does a search
  go round them (`Travel::edge_path_rows_sewn`). There a step costs more
  by `OVER_SEWN_COST` times the sine of its angle to the rows, from
  `CROSS_ROWS_DEG` (20°, the angle at which `shown_travel` says that
  travel crosses a stitch). A step along the rows lies between two rows
  and costs nothing more.
- The way with less length on sewn rows is kept. If it still crosses
  more than `MAX_OVER_SEWN_MM` (2 mm), the needle path starts again, as
  for curved fills.

A search with the sewn cost for each section was tried first. The grid
has cells of 1 mm, so it also counted travel near the turns of the rows,
which the measure takes as hidden: the travel of fills that showed
nothing became up to 59 mm longer. With the way along the rows kept
where it crosses at most 1 mm, only the travel that crossed sewn rows
changes.

## Consequences

- The tester picture: 0 mm of travel on top of stitches in place of
  8.1 mm, 0.2 mm more travel, no new trim. The anime drawing: 13 mm more
  travel, nothing that shows before or after. The other eleven tester
  pictures and logos do not change.
- The corpus, the golden snapshots, the travel snapshot, the parts and
  the picture bench do not change.
- The fault that the trial of a color order found (ADR 0208) is of this
  kind; the trial was not measured again.
- Test: `shown_travel::tests::tatami_travel_goes_round_its_sewn_rows`
  (the corners of the fill of the tester picture; it failed with 8 mm).
