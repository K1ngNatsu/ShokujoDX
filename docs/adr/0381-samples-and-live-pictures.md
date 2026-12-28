# ADR 0381: Samples, Try It and pictures that the program draws

Date: 2026-12-28 · Status: Accepted (the owner: "finish out the Help and
tutorials that remain not done yet"). P19 Part 1 Milestones 1 and 5.

## Context

Most topics had no picture. A picture file for each stitch type in the
program is large: the pictures of the tutorials were 9 MB already.

## Decision

1. `try_it.rs` makes 66 small sample designs in code: each fill type, run,
   satin effect, lettering effect and specialty. No file goes in a folder of
   the user (ADR 0080).
2. The Markdown of the help gets a picture that is a sample:
   `![text](sample:<name>)`, in a line of its own or in a cell of a table.
   The program draws it from the stitches of the sample, on one thread, when
   it shows. It adds no bytes to the program, and it is always as the stitch
   engine sews now.
3. **Try It** under such a picture (or a click on it) opens the sample in a
   new tab, selects its object and opens its settings. **Help > Samples**
   shows all samples by group.
4. The other topics use the pictures of the tutorials again, where one shows
   what the text says. A picture of the full window for a topic that is not a
   tutorial comes from a scene (`docs/help/scenes/<topic>.toml`), which has
   the steps of a tutorial file.

## Consequences

A new stitch type needs its sample in `try_it::ALL` and its picture in the
topic of the stitch types. Part 1 adds 0.8 MB of picture files to the
program (the limit was 8 MB).
