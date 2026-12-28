# ADR 0323: Motifs that fit, return rows, warps and one motif with a click

Date: 2026-12-27 · Status: Accepted (P31 Milestone 4).

## Context

A motif fill had one motif, cut at the edge, and one warp (a ball). A motif
run had motifs of one size, each square to its own part of the line: on a
curve or at a corner, two motifs could go over each other.

## Decision

- `emb_model::motif_fill::MotifGrid` has the rows of a motif fill: where each
  row is, the size of its motifs and the warp. The engine sews it, and the
  handles of Pattern Layout are at one of its motifs. With no new setting it
  gives the rows of before to the bit.
- `MotifMore` has the new settings of a motif fill: the motif of the return
  rows, **Fit the shape** (whole motifs and rows from side to side), **Whole
  motifs only**, and a warp with an amount. The perspective makes the length,
  the height and the distance of the rows smaller at the same rate, so the
  columns of motifs go to one point. A real picture of a floor would make the
  rows near the far side much closer than the thread is wide.
- The ball at 100 % stays the old value `globe`, so older programs read it.
- `MotifRun::fit_curves`: two motifs share one line between them, the
  bisector of their directions (a rib). A motif bends between its two ribs.
  Where the ribs meet on one side, the motif is less high on that side, so it
  stays in its own part. The motifs start again at the corners of the line,
  and a motif whose ends come close to each other is cut in two. A motif that
  is longer than its repeat (a loop) is made to fit its repeat.
- `MotifRun::end_percent` is the size of the last motif against the first.
- The program turns **Fit corners and curves** on when the user makes a new
  motif run. It is off in a design of before. A design with it has file
  version 2 (ADR 0281).
- **Place Motif** makes a line object with the needle points of one motif. So
  each tool for lines works on it.
- A motif file must be in limits (4000 needle points). A motif of a file that
  is not is not in the list.

## Consequences

- The rule is for a motif and the next one. A line that comes back near
  itself, or that crosses itself, can still have motifs over other motifs.
- With **Fit the shape** and no warp, the rows have no center to drag. A drag
  of the center turns the fit off.
- On a very tight curve the motifs are flat on the inner side.
