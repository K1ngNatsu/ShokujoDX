# ADR 0189: Convert to Satin with more columns

Date: 2026-12-09 · Status: Accepted (the owner, 2026-12-09: P24, "auto
satin for odd shapes that are not exactly smooth lines and curves"). Changed
by ADR 0214 (the route).

## Context

Convert to Satin makes one satin column of a closed shape when one
column sews it well (`vector::rebuild`, `sews_well`, ADR 0041): a turning
column along its middle, or a ring column round one hole. Other shapes
became a fill with the satin stitch type (from a vector), or a fill
stayed as it was. On a tester's logo (an umbrella with ribbons and three
kanji, 51 shapes), 26 shapes stayed fills: the ribbons with their bows,
the parts of the canopy and most strokes of the kanji. Each is more than
one stroke.

The program has a way to make columns of the strokes of a shape: the
steps of lettering from shapes (ADR 0182). They split an outline into
strokes (ADR 0152), find the columns (the stroke finder), put the ends
of the columns at the corners of the outline (ADR 0154) and give the
columns an order with few trims (the route, ADR 0144). These steps are
in `emb-letter`, which uses `emb-model`, so `vector::rebuild` cannot call
them.

## Decision

1. `emb_letter::satin_columns::columns_of(rings, current)` gives one area
   the steps of lettering from shapes as one letter. The stroke finder
   sees the shape at the size of a letter whose strokes have its typical
   width (two times its area over the length of its edges) as 0.15 of the
   capital height (`STROKE_PART`, the stroke of a bold letter). The
   result is the satin columns with the satin settings of the design and
   the travel runs of the route, in the order of the route. It is `None`
   if the columns do not cover enough of the shape (the limit of the
   stitch type Auto of lettering, `GlyphShapes::columns_cover`).
2. `emb_letter::satin_columns::convert(kind, to, current, width)` is
   Convert as the program does it: `vector::from_vector` for a vector,
   `vector::rebuild` for another object. For Satin, a fill with the satin
   stitch type that it makes (a shape that one column does not sew well),
   and a fill that `rebuild` leaves as it is, become the columns of
   `columns_of` where they cover the shape. A shape that one column sews
   well stays one column.
3. The Convert command of the app (`AppState::convert_vectors`) and its
   change of a linked object call `convert`.

## Consequences

- On the tester's logo all 51 shapes become satin: 25 as one column, as
  before, and 26 as more columns (from 1 to 14), which cover 97 % to
  100 % of each shape. The thread more than 0.1 mm outside the outlines
  in the 3D view is 0.45 % of the thread (ADR 0188).
- The corpus design `convert-strokes` (the letters T, F and Y as shapes,
  and a bar) and the tests `a_shape_of_more_strokes_becomes_more_columns`
  and `a_fill_of_more_strokes_converts_to_a_column_for_each_stroke` keep
  the result.
- The columns are separate objects, with the travel runs of the route as
  running objects between them. A change of the shape later does not
  make them again (Convert again does).
- A wide area (the canopy of the umbrella) becomes wide columns with
  split stitches. A fill can be better there; Convert to Satin does what
  the user asks for.

## The audit of P24 (2026-12-09)

A probe with hard shapes (`crates/emb-cli/tests/p24_probe.rs`) and a
review found these faults. All are fixed:

1. **Time and memory.** A box with 196 holes took 2.4 s on the screen
   thread, and the route made a map for each part before it counted the
   parts. `columns_of` refuses an area with more than `MAX_RINGS` (12)
   rings, an area longer than `MAX_CAPS` (8) capital heights (line art:
   a long thin stroke) and a result with more than `MAX_COLUMNS` (24)
   satins; it checks the coverage and the count before the tuning and
   the route (`shape_letters::convert_columns`). The route counts its
   parts before it makes its maps (`route::MOST_PARTS`). A refused area
   stays as `rebuild` makes it (a fill).
2. **Holes.** A shape whose hole goes the same way as its outline lost
   the hole: the stroke finder reads outlines with the nonzero rule.
   `shape_letters::nonzero` turns such rings first (also for lettering
   from shapes, ADR 0182).
3. **Separate parts.** All the regions of a fill were one letter, so two
   separate strokes far apart were one route with long travel. `convert`
   makes the columns of each region apart; a region that does not give
   good columns stays a fill.
4. **Coverage.** The limit is `MIN_COVER` (95 %), not the limit of the
   stitch type Auto of lettering (85 %): the user asked for satin, and a
   shape with 10 % of it open is not what the user asked for.
5. **The last stroke.** The advance of the letter left no room after the
   right edge (`shape_letters::LAST_GAP`).
6. **Linked objects.** A linked piece (ADR 0025, 0026) in the selection
   stopped the whole command ("unlink it first"): a linked piece converts
   one object for one (`from_vector` or `rebuild`), and the others get
   their columns (`a_linked_piece_converts_one_for_one_with_the_others`).

**Left as it is.** A narrow stroke becomes a narrow satin, not a run, as
the user asked for satin (lettering makes runs of columns under 0.8 mm,
ADR 0145). The travel runs of the route are plain running objects with
the trim settings of the design. The command runs on the screen thread;
the limits keep it short (the probe: no case over 1 s). A background job
is open work.

## Wide bridges (2026-12-09, a report of the tester)

The tip of an umbrella (a cone with a base 3.6 mm wide on an arc 1.5 mm
wide) became three columns: the cone with its last stitches in a fan to
one corner of its base, and the two halves of the arc, which went into
the triangle under the cone. Lettering from shapes made the same. The
bridge across the base of the cone is the cut that it needs, but a
bridge of a letter is at most `BRIDGE_MAX` (1.3) typical widths long,
and the base is 2.4 widths.

**Decision.** Shapes that are not letters get wide bridges
(`split::split_with` with `wide`, `stroke::strokes_split_wide`,
`GlyphShapes::with_split_wide`; `shape_letters::strokes_of` asks for
them for Convert to Satin and for lettering from shapes):

- A wide bridge is at most `WIDE_MAX` (4) typical widths long.
- The stroke that ends on it is about as wide as it (`wide_end`: half
  the length of the bridge into the stroke, the shape along the bridge
  is at least `WIDE_PART` of its length). Where two strokes meet, the
  gap between them is not a wide stroke.
- The directions of the outline at its ends are measured over half a
  typical width (`WIDE_SPAN`), not over the span of the corners of
  letters: the corners at the base of the cone are round, and over a
  short span they were 43° off the edge of the arc.
- As the other optional links, the shapes keep a wide bridge only if
  `glyph::split_faults` is no worse with it.

Fonts do not get wide bridges, so the fonts of the program and the
letter benches do not change. The shapes bench (`emb-cli letter-faults
--shapes`) gives the numbers of P23 again, and of the 51 shapes of the
tester's design, only the umbrella tip changes: two columns, 99.9 %
cover in place of 98.8 %
(`a_cone_on_a_thin_arc_is_a_column_on_a_column`,
`a_wide_stroke_on_a_thin_one_gets_a_wide_bridge`).

## One column of a thin wavy line (2026-12-09, a report of the tester)

A wavy line 0.66 mm wide (the scalloped edge under a ribbon) became one
column with no stitches at its two ends (1.5 mm and 0.8 mm), and the
stitches crossed at a sharp bend. The one column comes from
`vector::turning_column`: the rails are the outline between the first and
the last line across the spine (`spine::cross_lines`). The spine had a
point for each mm and a moving mean over five points: over waves 5 mm
long, the mean went across the waves, the spine left the shape, and its
ends were on a side of the line, not at its ends.

**Decision.**

- The points of the spine are at most half the typical width
  (2 area / edge) apart (`spine::middles`), so the mean stays in the shape.
  Only Convert uses `spine::spine`.
- A column made from a shape goes on to the ends of the shape
  (`SatinGeometry::from_outline_to_ends`): where the outline goes on more
  than `END_GAP_MM` (0.5 mm) beyond the first or the last line, a new line
  is the edge of a flat or a slanted end (between the corners where the
  outline turns more than 60° from the way out, `END_TURN_COS`), or a line
  `END_TIP_MM` (0.05 mm) in from the point of a pointed or a round end.
  `turning_column` uses it if the column sews well, else the column of
  before. The turning tool of the user keeps `from_outline`: the user's
  first and last lines are the ends.
- `sews_well` does not count a pair along the outline (the edge of a flat
  end) as outside.

Of the 51 shapes of the tester's design, the wavy line now sews from end
to end, and the lowest cover of a converted shape went from 93.8 % to
96.5 % (`the_spine_of_a_thin_wavy_band_follows_its_waves`,
`a_column_from_a_shape_goes_on_to_its_ends`,
`a_thin_wavy_band_is_one_column_from_point_to_point`).

## Amendment of 2026-12-11: Convert to Satin runs on a thread

The limits of the audit of P24 keep the columns of one shape under 0.1 s,
but many selected shapes still stopped the screen for seconds, with no
way to stop. Convert to Satin now runs on a thread (`vectors::ConvertJob`):
the command takes the objects as they are (their `Arc`s), the thread
makes the new kinds of each object (`vectors::converted`) and looks at a
stop flag between objects, and the frame takes the result
(`AppState::poll_convert_job`). A window shows the progress and a Stop
button when it takes more than 0.3 s, so a short conversion shows no
window.

- The result goes into the design as one undo step only if each object is
  as it was when the job started; else a message says to use it again.
- One Convert to Satin at a time: the Convert commands cannot be used
  while it runs. The job of another tab waits for its tab, and the job of
  a closed tab stops. While the Lettering window is open, the result
  waits, as the result of Lettering from Shapes does.
- To Fill and To Outline are quick and stay on the screen thread, and the
  selected sketches convert before the job starts.
- Tests call `poll_convert_job(true)` after Convert to Satin; the
  tutorial steps wait for the job.
