# ADR 0261: Limits of the corners, and the parts of a satin fill

Date: 2026-12-26 · Status: Accepted (P25 Milestone 5).

## Context

A line with a width has mitre, cap or lap corners, but the angle of a
corner (45°), the longest mitre (2 half widths) and the overlap of a lap
(half the width) were constants. The Fixed-Width Column tool made mitre
corners only. The parts of a satin fill met with an overlap of a quarter
spacing, and their travel had a fixed margin.

## Decision

1. **`LineBorder::limits`** (`CornerLimits`): `angle_deg`, `mitre` and
   `lap_percent`. The file has them only when they are not the standard. The
   standard uses the constants of before, so old designs are the same to the
   bit. The longest mitre counts for open and for closed lines.
2. **A mitre that is cut off** gets a flat end. The stitches at the flat
   spread along the inside of both sides. If all of them went into the inside
   corner, the outside would be open, because the spacing is the mean of the
   two sides.
3. **Fixed-Width Column** has a choice **Corners** in the property bar.
   Mitre makes the satin column of before. Cap and Lap make a line with a
   satin width. A satin column has only its two sides; a middle line in it
   would be wrong after each edit of a side. The line with a width has the
   middle line, all corner settings and all column settings already, so
   there is no new kind of geometry.
4. **Turning** with one angle line or none makes a tatami fill with straight
   rows, also when the current fill type is another one, at the angle of the
   line or of the current properties. It said "Not
   enough points" before.
5. The plan asks for an overlap and a travel margin of turning fills. A
   turning fill is one column with no parts and no travel, so these settings
   are where the parts are: in fills of columns (`section_overlap_mm`,
   `DirectionLine::rest_angle_deg` for the parts that the direction line does
   not reach). `travel_margin_mm` is for all fills with travel from the
   common `Travel` of the object.
6. An overlap goes only under a part that is not sewn yet. On top of a sewn
   part, its end and the travel from there would show.

## A change of the stitches of before

This is for all fills that sew their parts as columns: the fill type
**Columns** with each of its column types (satin, and also open ones such as
zigzag or contour), and the flexi split.

The travel between the parts went across parts that were sewn, on top of
their long stitches. This is a fault that shows. The first form of the
correction went round the sewn parts in each fill. It was better in total,
but the independent audit of the phase found designs that it made worse (43
of 8,093 with more trims). So now the engine makes the way of before first.
Only where 0.5 mm or more of its travel shows on sewn stitches (measured as
in design info, `Sewer::shown_mm`), it makes two more ways, which go round
the sewn parts and take a part that is a little farther first when its way
is clean:

- `Ways::Middle`: from the middle of the last line of a part to the middle
  of the first line of the next one, as before;
- `Ways::Edge`: from the last needle point of a part to the first one of the
  next, so the travel does not go across a part to reach the edge.

One of them is used only if it has no more trims, with each trim distance,
and at least 0.5 mm less travel that shows. Else the stitches of before
stay, to the bit. The numbers for the two sets of random designs of the
audit:

| Designs | Changed | More trims | Fewer trims | More travel shows | Travel that shows |
| --- | --- | --- | --- | --- | --- |
| 8,093 of all kinds | 1,066 | 0 | 27 | 0 | 6,572 mm, now 1,788 mm |
| 6,000 fills of columns | 4,852 | 0 | 0 | 0 | 68,401 mm, now 1,887 mm |

No golden snapshot of before the phase changes.

The time has a limit that is a count, so the result is the same on each
computer: at most 400 parts, and at most `MAX_WORK` steps of the search for
each way (about 0.2 s more for a very large fill). A fill that is over a
limit keeps the way of before.

A fill with own settings of its parts (overlap, travel margin, own angle
away from the line) starts its needle path again, with a trim, where there
is no way round the sewn parts. A travel margin of 0.3 mm is the standard
one, not an own setting. With an own margin, travel that would lie on sewn
rows goes at the standard margin.

## Consequences

- Limits for wrong files: an angle of 5° to 175°, a mitre of 1 to 5 half
  widths, an overlap of a lap up to 2 widths, an overlap and a margin up to
  10 mm.
- An Ink/Stitch file has no corner limits. The writer says so.
