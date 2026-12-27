# Plan: Fonts, monograms and names (phase P32)

Date: 2026-12-27 · Status: Accepted (owner, 2026-12-26: "Work through
P25-P33"). The phase is in `docs/design/parity-plan.md`.

State: Milestones 1 to 6 are done in software and audited (ADRs 0340 to
0347; the audit is in the roadmap). Open: the check of the three scripts by people
who read them, and sew-outs.

## Goal

More kinds of letters (outline, two colors, foam, appliqué, monogram
letters, Greek and Cyrillic), and full tools for monograms, teams, keys and
the kiosk.

## Rules of the phase

- A font file, a monogram, a collection of keys, a team and a kiosk of today
  open and sew the same, to the bit. The checks:
  `crates/emb-cli/tests/p27_old_designs.rs` and
  `crates/emb-cli/tests/p32_old_designs.rs` (random monograms, name sheets
  and typed keys, compared with the commit before the phase).
- No file of a bundled font changes.
- No download. The new letters come from the fonts that are in the
  repository: seven TrueType fonts, and the outlines that the embroidery
  fonts keep for their fill letters (ADR 0120). Their licenses are the SIL
  Open Font License.
- New fonts are in font packages, so the program does not get larger.
- Names of people stay in the folder of the user.

## Milestones

### 1. Font files

- A font file can have **threads** (a name and a color for each color number
  of a part, ADR 0297), **appliqué parts**, and **versions of a letter** for
  heights from a size on.
- A lettering with appliqué parts sews them as one appliqué: one stop for the
  fabric of all letters, one stop to cut it.
- **Merge fonts**: the letters of a second font go into a copy of the first.
- **Convert** gets a closed part with settings: the serifs, the angle at
  which a stroke breaks, the corners and the overlap of the strokes.
- A font file that an older program would read in a wrong way has version 2.
- *Done when:* font files of today open with no change.

### 2. Special fonts

- The font tool makes a special font from an embroidery font or a TrueType
  font: outline, two colors, foam, appliqué, monogram.
- Three packages: Outline and two-color fonts, Foam and appliqué fonts,
  Monogram fonts. A font with a fault on the proof pictures is not in them.
- The program sets up the lettering for the font: its threads, foam.
- *Done when:* each font passes the font checks and the proof pictures.

### 3. Greek, Cyrillic and Hebrew

- The measure first: the letter faults of each script, with the split into
  strokes and without it.
- A package with fonts for Greek and Cyrillic, from the fonts that are here.
- Hebrew: no open font with Hebrew letters is here. The text goes from right
  to left in embroidery fonts too, the converter takes the letters, and the
  measure runs on any font. The owner permitted the download of two fonts on
  2026-12-27, and they are in a package.
- All three are marked as a test until people who read them agree.

### 4. Monograms

- Up to 8 ornaments and 4 borders, each with its own shape, size, color and
  stitch type. Ornaments also from the designs of the user.
- Any stitch type for the letters.
- *Done when:* monograms of today open with no change.

### 5. Teams and name sheets

- A library of teams in the folder of the user.
- A column that goes only in the name of the file, and safe names of files.
- **All in one design** uses the width and the height of the hoop, and goes
  on in a next hooping when the hoop is full.
- *Done when:* a team of 40 names fills as many hoopings as it needs.

### 6. Keyboard designs and kiosk

- A baseline and a distance for each key, and more alphabets made of designs.
- The kiosk: a password to leave it, a limit of the letters, a banner, two
  lines, monograms.
- *Done when:* a visitor cannot leave the kiosk without the password.

## Then

The audit of the phase, in the roadmap.
