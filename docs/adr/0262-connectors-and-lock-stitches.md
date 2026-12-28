# ADR 0262: Connectors and lock stitches

Date: 2026-12-26 · Status: Accepted (P25 Milestone 6).

## Context

An object had its lock stitches on or off at a trim, always 4 stitches of
0.5 mm. The way to the next object was automatic, a trim, "never" (a travel
stitch or a jump, by the distance) or hidden travel. The length of travel
stitches was fixed.

## Decision

1. **`Functions::ties`** (`Ties`): *when* (at a trim; also at a way with no
   trim that is longer than a distance; at each object), *how many* (an even
   number: each stitch forward has its stitch back, so the needle ends where
   it was) and *how long*. A trim has lock stitches in all three cases:
   without them the thread comes loose. The boxes **Tie-In** and **Tie-Off**
   still turn each end off.
2. The end of a way belongs to the object that ends and the start to the
   object that starts, each with its own settings. The ways between the runs
   of one object get no lock stitches.
3. **`TrimMode::Run`** and **`TrimMode::Jump`**: the user decides, at any
   distance. **Never** stays: it means "no trim, the best of the two by the
   distance".
4. **`Design::travel_stitch_mm`** is a setting of the design, as the trim
   distance is. `None` keeps one stitch over a gap up to the trim distance
   and 2.5 mm on longer ways. The travel inside of an object has the settings
   of the object and does not change.
5. The standard values are 0 or not in the file, so old designs are the same
   to the bit; the snapshots of the travel and of the trims do not change.

## Consequences

- Limits for wrong files: 12 lock stitches, 3 mm, not past the needle point
  that they go to; travel stitches from 0.5 mm to 12 mm.
- Ink/Stitch files: **Each object** is `force_lock_stitches`, which the
  reader now takes. The other settings are not in the file, and the writer
  says so.
- The fix of machine files makes standard lock stitches: a machine file has
  no settings of objects.
