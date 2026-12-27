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
