# ADR 0185: Forty fonts of the packages come into the program

Date: 2026-12-07 · Status: Accepted (the owner's choice of 2026-12-07:
"All 40 clean ones"). It changes the place of fonts that ADR 0115 and
ADR 0116 put in the font packages.

## Context

ADR 0115 put a font in the program from a score of 85 (`quality::BUNDLE`)
and in a font package from a score of 65 (`quality::LIMIT`). ADR 0116 kept
each font in its place when a change of the converter changed its score.
After P21 the scores went up (ADR 0156: the pointed ends of columns are
not in the narrow measure): 55 fonts of the packages had a score of 85 or
more, but they stayed in the packages. The owner asked for a look at them,
to bring the good ones into the program.

The source fonts of the packages are not on the computer of this work, so
the proof pictures with the outline (`emb-cli font-audit --proof`) could
not be made. The test sheets of the fonts can be made from the font files
only.

## Decision

1. **The check.** Each of the 55 fonts got a test sheet of the basic
   letters at 20 mm (`emb-cli font-sheet <font> --sizes 20 --chars
   basic`), sewn as a picture with the 3D look (`emb-cli output
   --picture`). A font comes in when its sheet has no fault that shows:
   no fan of stitches in a thick stroke, no messy letter, no open joint.
2. **Forty fonts come in.** They are `emb_letter::bundled::EMBROIDERY`
   from `P23_EMBROIDERY` to `P17_EMBROIDERY`, after the fonts with columns
   of before and before the fill fonts. Their files are the files of the
   packages, with no change: a design that names one of them finds it in
   the program, and a font that a user imported from a package earlier is
   the same font.
3. **Fifteen fonts stay in the packages.** Seven have a small fault on the
   sheet (a messy "#", a bad joint), and eight heavy fonts have fans in
   their thick strokes. A later change of the stroke finder can bring them
   in with the same check.
4. **The package of hand fonts goes.** All its eight fonts came into the
   program. The packages are sans (5 fonts), display (9), serif (3),
   script (11), the fonts of earlier versions (1) and the Japanese fonts
   (2).
5. **The check of the change.** The corpus designs `embroidery-fonts-10`
   to `-13` show the forty fonts, ten in each design (golden snapshots).

## Consequences

- The program has 108 embroidery fonts: 98 with columns and 10 fill
  fonts. The bundled fonts are about 13 MB more in the program and in
  `emb-cli`.
- The help, the README and the tests have the new numbers
  (`help::tests::the_numbers_in_the_help_are_the_numbers_of_the_program`,
  `packaging::the_numbers_in_the_readme_are_the_numbers_of_the_program`).
- The forty fonts are in no sew-out kit yet. The owner checks fonts in the
  3D view, which matches the sew-outs.
- A font of the program that a user also has in the folder of the user's
  fonts shows one time. A converted font with the name of one of these
  fonts (or of the three of `P21_EMBROIDERY`) is a copy from a font
  package of an earlier version, and the font of the program stays: the
  files of the packages of v0.4.0 have other letters (the audit of
  2026-12-08; `bundled::was_in_package`). Another file of the user with
  the name of a font of the program (an alphabet) replaces it in the list
  (`FontLibrary::add_user_font`), and the font of the program comes back
  when that file goes (`FontLibrary::forget`).
