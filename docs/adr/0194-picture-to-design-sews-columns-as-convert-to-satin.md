# ADR 0194: Picture to Design sews its columns as Convert to Satin

Date: 2026-12-10 · Status: Accepted (the owner's request of 2026-12-10,
after the test of the picture tools with two logos, ADR 0193).

## Context

The owner saw that the satins of Picture to Design look older than the
satins of Convert to Satin and of Lettering from Shapes, and asked if the
newer column engine changes the wizard.

It did not. The wizard (`emb_art::smart`, `area_objects` and
`area_kinds`) made its satins with `click::objects(.., ClickStitch::Satin,
..)`, which calls the stroke finder of ADR 0028 directly: no split of the
outline into strokes (ADR 0152), no tuning of the ends, no route with
travel runs (ADR 0144), and no check that the columns cover the area.
Convert to Satin (`emb_letter::satin_columns::convert`, ADR 0189) has all
of these steps: one column if `sews_well` passes, else the steps of
lettering from shapes as one letter, and `None` if the columns do not
cover the area (`MIN_COVER`).

Lettering from Shapes (ADR 0182) takes only fills and vectors, so it
cannot take the satins of the wizard after Finish.

A probe on the two logos of the owner's test, at the default detail
(0.4 mm), with the Convert engine in the wizard:

| Logo | Trims | Covered | Outside the art | Stitch time |
|---|---|---|---|---|
| Black logo (letters) | 102 → 57 | 98.2 → 98.5 % | 30.4 → 30.5 % | 38 ms → 2.5 s |
| Round badge | 81 → 66 | 100 → 100 % | 1.4 → 1.5 % | 49 → 193 ms |

With the start points of the decision below, the trims are 52 and 60
(`emb-cli bench`, the same settings).

The joints of the letters are cleaner (one column through the R, smooth
curves in the a and the c).

The probe also showed a fault of Convert to Satin. The stitch engine
starts a satin column at its end nearer to the needle, if the column has
no start point. The first column of a route has no object before it, so
it could sew the other way. Then the travel run after it started at the
far end of the column: a jump across the shape. In a T of 24 mm, the jump
was 20 mm, with a trim.

## Decision

- **The wizard sews satins with the Convert engine.** `smart::columns`
  gives the objects of `satin_columns::convert(&fill, ConvertTo::Satin,
  ..)` for an area. If Convert gives nothing, or a fill, the area has no
  satin, and Auto makes it a fill (as before when the satin finder found
  no column). A satin line of line art tries the Convert engine first and
  keeps the old stroke finder as a fallback: a line must be a run or a
  narrow satin.
- **Routed columns keep the direction of their route.**
  `satin_columns::route_starts` gives a start point to each satin column
  that the object before it ends on (a travel run, or a column that joins
  it), or that the object after it starts on: the middle of its start
  rung. The wizard (preview and Finish), Convert to Satin in the app, the
  picture bench and the corpus set these start points
  (`DesignObject::start`). A single column gets no start point.
- **The CLI takes 1 color** (`emb-cli bench --colors 1`), as the wizard
  does (ADR 0193).

## Consequences

- Satin areas of the wizard get fewer trims and the joints of Lettering
  from Shapes. The text of a logo at the default detail is still poor if
  its letters are less than about 1.5 mm wide: the letters run together
  in the picture before the trace. At a fine detail (0.15 mm), the line
  art rule (ADR 0054) makes such letters runs along their middles.
  These are open (a later step: text areas of a picture through
  `shape_letters`, and line art that leaves letters alone).
- The stitch time of a picture with many letters is longer (2.5 s for
  the black logo). The wizard makes its previews on a background job
  with a stop flag, so the window does not stop.
- Tests: `smart::tests::a_shape_of_strokes_sews_as_columns_with_no_trim`
  (a T: at least two satins, a travel run of the route, no trim between
  the first and the last stitch, the rails in the T; it fails with the
  old stroke finder) and
  `satin_columns::tests::routed_columns_keep_the_direction_of_their_route`
  (the T, F and Y shapes: no move longer than 6 mm with the start points;
  the T jumped 20 mm with none).
- Snapshots: the picture bench changes a little (covered 100.0 → 99.9 %,
  outside 15.1 → 14.9 % for the first picture, a few stitch counts; the
  same trims). The golden `smart-logo` has 5 fewer stitches and its
  satin ends inside the outline (x max 53.0 → 52.7 mm). The golden
  `convert-strokes` changes because its columns now sew in the order of
  their route.
