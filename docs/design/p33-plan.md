# Plan: Machine files and hoops (phase P33)

Date: 2026-12-26 · Status: Accepted (owner, 2026-12-26: "Work through
P25-P33 in the order of: Phase begin, Milestone (go one by one), Phase
complete, Phase Audit, next phase"). The phase is in
`docs/design/parity-plan.md`.

State: Milestones 3, 4 and 5 are done (2026-12-26). The first part
(Milestones 3, 4 and 5) went at the same time as P25 and P28, because it
needs nothing from P26. Milestones 1 (ADR 0333), 2 (ADR 0334) and 6
(ADR 0335) are done in software (2026-12-27). Open: the borer needs a tester
with a borer, and the HUS and SEW files need a machine of each kind. Until
then the program marks them as a test.

## Goal

The program writes the machine details that shops need, reads the stitches
of other programs with limits that the user can set, and cuts a design
that is larger than the hoop with no visible join.

## Rules of the phase

- With the standard values, a design, a settings file, a hoop file and a
  machine file of today give the result of today to the bit. One change is
  wanted: a design with hoopings where an object did not fit and was not
  cut (with a warning) is now cut.
- New fields have a serde default and are not written when they have it.
- Values from a file have limits (`project::out_of_range`, the check of
  the hoop catalog, or a limit in the engine).
- The sizes of hoops come from public pages of the machine makers. A
  value that no maker page gives is marked UNVERIFIED, or it is not in.

## Milestones

### 1. Machine settings (after P26, ADR 0333)

- `emb_model::FileSettings` in the machine profile (`MachineProfile::file`,
  not written when standard): the start (a stop, empty jumps, empty
  stitches), the end (a trim, empty jumps, a stop, the end mark of DST),
  no trims, no speed codes, a stop in place of the needle change, and the
  shortest stitch.
- What changes the stitches is done in the stitch plan
  (`PlanOptions::for_machine`), so the canvas, the check, the trim count, the
  time, the sheets and all the machine files have the same. What is only a
  code is done by the writer.
- A setting that the format of the machine cannot hold is not done, and the
  window says why.
- Hoop > Machine Settings has a closed part **Machine Files** for each
  machine. For a machine of the user, the settings go in its profile (and in
  the file that Export writes); for a machine of the library, in the settings
  of the program.
- *Done when:* the standard settings give the files of today, byte for byte:
  the corpus and 600 random designs in the ten formats, before and after
  (`crates/emb-cli/tests/p33b_probe.rs`).

### 2. Borer (after P26, ADR 0334)

- Public descriptions: the manual of the boring device of Tajima and the
  manual of a Barudan machine. The borer is on a needle bar, and the machine
  bores when it changes to that needle. No format has a code of its own for
  it in a public description. So borer in is a color change to the borer, and
  borer out is the next color change.
- **Specialty > Cutwork** gets the kit **Borer (test)**: one object with
  a color of its own (`Thread::borer`), no lock stitches and no trims.
- The machine profile has the needle of the borer (no thread goes on it) and
  the offset of the knife, for a Tajima that does not add it (its Step 1).
- Formats: DST and TBF (Tajima) and U01 (Barudan). The other formats have no
  description, so the program says that the file does not have the borer.
- Marked as a test until a borer sews it.
- *Done when:* a tester with a borer cuts clean holes in the right places.

### 3. Recognition limits (ADR 0330)

- `emb_art::parts::Limits`: the widest satin, the longest stitch, the
  nearest and the farthest rows of a fill, the angle of rows, the shortest
  run and the smallest object. `parts`, `objects` and `recognize` get a
  form that takes the limits; the forms of today use the standard values.
- What is out of a limit does not go: it becomes the next simpler kind (a
  wide satin a fill, open rows a line) or stays stitches.
- The Recognize Objects window gets a closed part **Limits** with the
  fields and **Standard Values**. A change makes the objects again on a
  thread; the picture, the list and the counts follow. The window keeps
  the choice for each object only while the objects are the same.
- The settings of the program keep the limits (they also count for
  "Recognize objects when a file opens").
- *Done when:* the exit tests of `parts.rs` and `outlines.rs` do not
  change with the standard limits, and a wide satin, a line that is too
  short and a sparse fill change kind at their limits.

### 4. Hoops with several positions (ADR 0331)

- `HoopPosition::half_turn`: the hoop is on the machine turned by half a
  turn in this position. The place of the field is on the frame as before;
  the machine file of the position is turned 180°.
- The angle of a hooping comes from the hoop (`Hooping::angle_deg(hoop)`),
  so a layout and a changed hoop always agree.
- The hoop editor: **Half turn** for each position, and **Add turned
  position**, which puts the last position on the other side of the middle
  of the frame.
- The canvas, Preview Hoopings, the hooping sheet and the worksheet of
  each position say that the hoop is turned. The sheet has the step "Take
  the hoop off, turn it half a turn, put it on again".
- Built-in hoops with several positions from public pages of the makers.
- *Done when:* each position gets its marks and its file, and each stitch
  lands at its right place on the fabric (a test puts the machine files
  back on the fabric and compares them with the design).

### 5. Cut large designs (ADR 0332)

- An object that does not fit goes whole to another hooping where it fits;
  else it is cut:
  - **Satin column:** across the column at a stitch (a pair of the
    rails), near the split line, where each part fits its field. The parts
    overlap along the column by the join overlap.
  - **Lettering:** between letters; the letters of each hooping are one
    lettering object. A letter that is larger than the field is cut in its
    parts (satins, fills, lines), as those objects.
  - **Cross stitch:** along its grid; each cross and each line is in one
    hooping.
  - **Stitch objects:** between stitches; the parts are tied in and off.
- The overlap is thin: ADR 0332 says how, and why.
- *Done when:* the parts agree within 0.3 mm at the cut.

### 6. More files to write (ADR 0335)

HUS and SEW, as a test: no tester has a machine for them now. Each one is
written from public descriptions, read back with our reader and with
pyembroidery (which is on the computer of the owner). A format that cannot be
proved is left out. The other files that the program reads wait for a
tester.

- *Done when:* a machine of a tester sews the file. Until then the lists of
  formats say that the file is a test.

## Audit

After Milestone 5: "Audit of P33, first part" in the roadmap. After
Milestones 1, 2 and 6: the second part.
