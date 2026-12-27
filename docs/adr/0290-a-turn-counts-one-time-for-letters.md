# ADR 0290: A turn of lettering counts one time for the angle of its rows

Date: 2026-12-27 · Status: Accepted (P27).

## Context

A turn or a mirror of a lettering object changed its fill settings
(`Lettering::fill`: the angle, the underlay layers, the two pulls) and its
placement. `Lettering::apply_params` then turned the angle of the settings
by the placement again. Lettering with rows at 45°, turned by 30°, showed
75° and sewed at 75°. The next change of any setting (the density, one
letter, the fabric) made the rows 105°.

## Decision

The settings of a lettering are its settings as it lies in the design: the
panel shows them so, and `ObjectKind::transform` keeps them so.
`apply_params` gives them to the letters as they are. Only the angle that a
font adds to a part (`PartTuning::angle_deg`) is an angle in the letter, and
it turns with the placement.

A design keeps its letters, so an old design with turned lettering opens and
sews the same. The first change of its lettering then makes the rows as the
panel shows them.
