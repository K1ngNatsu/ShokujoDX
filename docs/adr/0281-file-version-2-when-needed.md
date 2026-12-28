# ADR 0281: File version 2, only when a design needs it

Date: 2026-12-27 · Status: Accepted (P26 Milestone 1).

## Context

ADR 0257 keeps the file version at 1: an older program drops a setting that
it does not know and sews the default, and that is a small difference. It
also says when a new version is right: when an older program would sew
something wrong or lose an object.

Functions at stitches (ADR 0280) are such a case. Without a color change, a
part sews in another color. Without a stop, the operator does not put on the
foam or the fabric, and the machine sews over it. The older program shows no
message, and when it saves the design, the functions are gone.

## Decision

1. The program writes **version 2 only for a design that needs it**
   (`project::version_of`): a design with a stop or a color change at a
   stitch, and later with other functions of that weight
   (`StitchFunction::is_needed`). The kept originals of cuts and the extra
   designs of a product count too.
2. All other designs keep version 1, the same bytes as before. A trim at a
   stitch does not need version 2: without it, a thread lies a little longer.
3. The program reads versions 1 and 2. An older program refuses version 2
   with its message that a newer program made the file.

## Consequences

- A user with an older version cannot open such a design until the user takes
  the functions away or gets the new version. The help says so.
- The version of a file can go back to 1 when the last such function goes.
- ADR 0298 adds the settings of lettering that need version 2.

## Amendment (2026-12-27): all settings that are new since version 0.9.0

The rule counts for P25, P28 and P33 too: a setting that version 0.9.0 cannot
read, or drops and then sews other stitches, gives version 2. The settings of
objects are in `new_settings.rs`. The types of the file were compared with the
tag v0.9.0, and a file with each setting, marked as version 1, was opened with
the program of that tag (`tests/file_version.rs` writes the files).

| Setting that is new since 0.9.0 | What 0.9.0 does with it | Version |
| --- | --- | --- |
| Connector **Run** or **Jump** (`TrimMode`) | cannot read the file | 2 |
| Lock stitches: when, how many, how long (`Functions::ties`) | sews the standard ones | 2 |
| Length of the travel stitches (`Design::travel_stitch_mm`) | sews the standard one | 2 |
| Curve gap, pattern of a sculpture run (`RunningParams`) | sews all stitches in the set length | 2 |
| Corner limits of a line with a width (`LineBorder::limits`) | sews the standard corners | 2 |
| Spacing table, spacing for the thread, repeats, short stitches (`SatinParams`), also of a border, a cover or lettering | sews the standard ones | 2 |
| Stitch length of an underlay layer (`UnderlayLayer`) | sews the standard length | 2 |
| Rows: offsets, random points, ends, the pull at the other end and in percent; the underlay by section; overlap, travel margin and other angle of the parts (`FillParams`) | sews the standard rows and parts | 2 |
| Stop, color change, needle out at a stitch (P26) | leaves them out | 2 |
| An object inside another one (P26) | sews it after its host, so another thread can be on top | 2 |
| Trim, empty stitches, empty jumps at a stitch (P26) | leaves them out | 1, as decided above |
| Appliqué: the offset of the placement line, the cutting line, the frame out at the stops, the edge stitches and the turn at the corners of the cover (`AppliqueParams`, P29) | leaves them out; sews another cover, and no stop to cut | 2, where they change what sews: not a setting of a step that is off, and not the corners of a cover with open sides |
| More than one backdrop picture, pictures of fabrics, the background of before a picture (P29) | leaves them out; the stitches are the same | 1 |
| The place where the frame goes out to, with no appliqué that uses it; the size of the product (P29) | leaves them out; the stitches are the same | 1 |
| Letters of P27 | ADR 0298 | 2, but not the order of the lines |
| Fabric, steps and cover of letters that are appliqué (P32, ADR 0340) | does not sew the letters | 2 |
| Status and words of the design, the details of an order, a colorway that is not on the sheets, the part of a thread (P28) | leaves them out; the stitches are the same | 1 |
| A borer (`Thread::borer`, P33, ADR 0334) | sews the cut lines with a needle and a thread | 2 |
| A position of a hoop with a half turn, the limits of the recognition, the cut between hoopings, the settings of the machine files (P33) | nothing of them is in the file of a design | 1 |
| The layout of a pattern: own center, size, turn and hole (`FillParams::layout`, P31, ADR 0320) | sews the pattern in the middle, with no hole | 2, not a setting that the fill type does not use |
| A split pattern with artwork or distances of the tiles (`SplitPattern`, P31, ADR 0321) | sews the sample rows, with no distances | 2 |
| Carving stamps on satin (`SatinParams::stamps`, `FillParams::stamps_on_satin`, P31, ADR 0322) | sews the satin with no stamps | 2 |
| More settings of a motif fill (`MotifMore`, P31, ADR 0323) | sews the motif fill with no such settings | 2 |
| Motifs of a run that grow or fit the curves (`MotifRun::end_percent`, `fit_curves`, P31, ADR 0323) | sews motifs of one size | 2 |
| Even density of curved fills (`FillParams::even_density`, P31, ADR 0324) | sews the rows closer together in narrow parts | 2 |
| The parts of the hand look (`hand_look`, P31, ADR 0325) | does not move or repeat the stitches | 2 |
| A jagged edge of side B (`jagged_b_mm`, P31, ADR 0325) | sews side B as side A | 2 |
| The width of a cord and the spacing of its zigzag (`RunningParams::cord`, P31, ADR 0326) | sews the zigzag 2 mm wide | 2 (its color and name: 1) |
| The rows of a layer of a blend (`share`, P31, ADR 0327) | sews all rows in each layer | 2 |
| A density profile of a curved fill or a motif fill (`FillParams::curve_profile`, P31, ADR 0327) | sews even rows | 2 (an old profile with no effect: 1) |
| Stones that are not round (`Stone::shape`, P34, ADR 0362) | reads round stones, and makes round holes in the template | 2 |
| Changes of single stones (`Bling::edits`, P34, ADR 0363) | puts the stones back where the run or the fill puts them | 2 |
| Letters of rhinestones (`BlingLayout::Text`, P34, ADR 0365) | cannot read the design | 2 |
| A gradient of artwork (`VectorStyle::gradient`, P34, ADR 0360) | shows one color; artwork sews nothing | 1 |

- A new setting in **Current Properties** or in a style does not give version
  2: no object sews with it yet. Each of them can be read by 0.9.0.
- The column type **Program split** is not new: 0.9.0 has it and reads it.
- A setting at its standard value is not in the file, and the file is the same
  to the bit as before.
