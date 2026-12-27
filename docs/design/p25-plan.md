# Plan: Stitch control (phase P25)

Date: 2026-12-26 · Status: Accepted (owner, 2026-12-26: "Work through
P25-P33 in the order of: Phase begin, Milestone (go one by one), Phase
complete, Phase Audit, next phase"). The phase is in
`docs/design/parity-plan.md`.

State: complete in software on 2026-12-26, with its audit. What came out
in another way than this plan says is in the ADRs 0257 to 0263 (for
example, a column of fixed width with cap or lap corners is a line with a
width, ADR 0261).

## Goal

A user can set how runs, satin, fills, underlay and connectors sew, not
only switch them on or off. The later phases use these settings.

## Rules of the phase

- Each new setting is a field with a serde default that is left out of the
  file when it has this default. With the default, the stitches are those of
  v0.9.0 to the bit: the golden snapshots do not change.
- The new controls are in parts of the panel that are closed at the start
  (**Effects**, or a part of their own).
- Values from a file go through `project::out_of_range` or a limit in the
  engine, so that a wrong file cannot ask for much time or memory.
- Random numbers come from `effects::hash01` (ADR 0003).
- A design that uses a new setting opens in an older program without the
  setting. The file version stays 1 (Milestone 1 has the ADR).

## Milestones

### 1. Runs

*State: complete (ADR 0257).*

- `RunningParams::curve_gap_mm` (0: off): the largest distance of a stitch
  from the line. The stitch length follows the curve: a chord of a circle of
  radius r at the distance g has the length 2·√(2·r·g). The points lie at
  even parts of the integral of 1/length, so the steps change slowly and are
  the same from both ends; a stitch that is still too far from its line gets
  a point in the middle. Networks (redwork, branching) and ripples use it.
  It is the setting `running_stitch_tolerance_mm` of Ink/Stitch files.
- The bean count is a list (1, 3, 5, 7, 9) in place of the box **Triple**.
- `RunningParams::sculpt`: two kinds of stitches in turn, each with its
  length, how many times it sews and how many come in a row.
- *Done when:* a run round a circle of 3 mm stays within the set distance,
  and Reverse gives the same needle points.

### 2. Underlay

*State: complete (ADR 0258).*

- The list of underlays gets **Own layers**: the layers with their inset,
  spacing and angle, in the order to sew; add, remove, move. It starts with
  the layers that the setting of today selects for the object. The inset can
  be negative (the layer goes past the edge).
- `UnderlayLayer` gets the stitch length of walks and rows.
- `FillParams::underlay_by_section`: each section of the rows sews its
  underlay and then its rows.
- *Done when:* layers can be kept in a style and used on another object.

### 3. Fill rows

*State: complete (ADR 0259).*

- `FillParams::rows` (`RowPattern`): the offset of each row, as two numbers
  (forward, back) or as a list, and a random part.
- `FillParams::row_ends`: square (today), slanted (one needle point at each
  turn) and staggered (each second row ends short, so the edge is not one
  line of holes).
- Pull compensation for each end of the rows and in percent of the row.
- *Done when:* the same design gives the same stitches each time.

### 4. Satin density

*State: complete (ADR 0260).*

- `SatinParams::spacing_table`: the auto spacing as a list of widths with
  their percent. Empty: the formula of today. A button puts the table of the
  object in the settings for the next objects through a style.
- `SatinParams::thread_percent`: the spacing for the weight of the thread,
  with a button that takes it from the thread.
- `SatinParams::times`: each stitch sews 1, 3 or 5 times.
- `SatinParams::short`: the distance and the inset of short stitches.
- *Done when:* the table 0 mm: 130 %, 5 mm: 80 % gives the stitches of the
  formula.

### 5. Corners and turning fills

*State: complete (ADR 0261).*

- `CornerLimits`: the angle from which a corner is a corner, the longest
  mitre and the overlap of a lap. Borders have it now as constants.
- Satin columns of fixed width keep their center line and corner
  (`Corner`), so they can be cap and lap too.
- Turning fills: an overlap of the sections at the stitch angle lines, a
  margin for the travel and an angle when no line is set.
- *Done when:* the pictures of the corners have no open corner.

### 6. Connectors

*State: complete (ADR 0262).*

- `Functions` gets how a tie sews: when (before and after a trim, always,
  or when the way is longer than a distance), how many stitches, and their
  length. `TrimMode` gets **Run** and **Jump** as choices of the user, and
  the design gets the length of travel stitches.
- *Done when:* the snapshots of the travel and of the trims do not change.

### 7. Swatches and sew-out

*State: complete in software (ADR 0263); the sew-out is open.*

- `emb_letter::swatch` gets the new settings; a corpus design
  `stitch-control` has one patch for each; a kit `out/p25-sewout`.
- The owner looks at the 3D view or sews the kit.

## Then

The audit of the phase, in the roadmap.
