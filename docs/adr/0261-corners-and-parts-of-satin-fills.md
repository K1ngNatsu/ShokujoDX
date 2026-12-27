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
4. **Turning** with one angle line or none makes a tatami fill at the angle
   of the line, or at the angle of the current properties. It said "Not
   enough points" before.
5. The plan asks for an overlap and a travel margin of turning fills. A
   turning fill is one column with no parts and no travel, so these settings
   are where the parts are: in satin fills (`section_overlap_mm`,
   `DirectionLine::rest_angle_deg` for the parts that the direction line does
   not reach). `travel_margin_mm` is for all fills with travel from the
   common `Travel` of the object.
6. An overlap goes only under a part that is not sewn yet. On top of a sewn
   part, its end and the travel from there would show.

## A change of the stitches of before

The travel between the parts of a satin fill went across parts that were
sewn, on top of their long stitches. This is a fault that shows (the 3D view
of a ring with a satin fill). It now goes round them, along the edge, as in
the tatami fills (ADR 0210), and where the way to the nearest part crosses, a
part that is a little farther with a clean way goes first. If there is no
such way, the travel crosses as before: the test `svg_satin` and P22 say that
a satin fill of one shape has no trims inside it. Only a fill with own
settings of its parts (overlap, travel margin, own angle away from the line)
starts again there, with a trim. The golden snapshots `texture-fills` and
`patterns` change for this reason (a different way of the travel, 2 mm
shorter in each; the numbers of trims are the same).

## Consequences

- Limits for wrong files: an angle of 5° to 175°, a mitre of 1 to 5 half
  widths, an overlap of a lap up to 2 widths, an overlap and a margin up to
  10 mm.
- An Ink/Stitch file has no corner limits. The writer says so.
