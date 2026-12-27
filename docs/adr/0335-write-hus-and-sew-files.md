# ADR 0335: The program writes HUS and SEW files, as a test

Date: 2026-12-27 · Status: Accepted as a test (P33 Milestone 6; owner: "Work
through P25-P33"). It becomes a full function when a machine of each kind sews
a file.

## Context

The program read HUS (Husqvarna Viking) and SEW (Janome) files, but did not
write them. The two formats have public descriptions in the KDE community wiki
(Viking_Embroidery_Format and Janome_Embroidery_Format), and pyembroidery (MIT)
reads them. It does not write them. We have no sample file and no machine.

## Decision

1. **Two writers of our own**, `hus::write` and `sew::write`, from the
   descriptions and our readers. No other format in this milestone.
2. **HUS**: the header with the number of records, the colors and the extents,
   the nearest color of the table of 29 threads for each block, and the three
   streams (commands, x moves, y moves). A stream is Huffman code in blocks with
   the end token 510 (`hus/compress.rs`). The writer makes no back-references:
   it is simpler, each stream is a normal stream for a reader, and a file is a
   little larger.
3. **SEW**: the header of 12 colors, the stitches of each color, the pictures
   (one bit for each dot) and the stitches from 0x1D78, with the commands that
   SEW shares with JEF.
4. **A stop is a color change to the same color** in both: no description has a
   code for a stop. Two threads one after the other never get the same entry of
   the table, so the machine stops between them.
5. **A SEW file has room for 12 colors.** The writer refuses a design with more
   and says why (`why_not_written`). It does not write a file that a machine can
   read in a wrong way.
6. **SEW has no trim code**: the notes of the export say so, as for JEF.
   Both have no move of the frame before a stop (ADR 0304), and a note says so.
7. **They are a test in each list** (`TEST_FORMATS`): the Export window, the
   formats of Output Design, the formats of a machine of the user, the help and
   the README. No machine of the library has them, so no user gets such a file
   without a choice.

## The proof

- Our reader gives back each needle point, trim (HUS) and color change of the
  corpus and of random designs (`crates/emb-cli/tests/hus_sew.rs`).
- pyembroidery, which is another reader, reads the files of the corpus with the
  same needle points and color changes (`tools/check-writers.py`).
- The compression comes back for streams of 0 to 200,000 bytes, also for the
  counts that make the longest codes.

## What is not known

- No machine and no program of a maker has read a file.
- SEW: 12 values after the colors. The description saw 8, 0 and 255 there; the
  writer writes 0. The description says that the number of stitches of a color is
  "minus a few"; the writer writes the number of needle points.
- SEW: the size of the last picture. The writer takes 120 x 96 dots, the size
  that fits in its place.
- HUS: a value of two bytes after the name (0 here), and if a machine needs the
  back-references of the compression or has a limit for the colors.
- JEF and SEW machines cut the thread at a long jump. From which length a SEW
  machine does it is not known.
