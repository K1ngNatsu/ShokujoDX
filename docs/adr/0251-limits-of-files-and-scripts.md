# ADR 0251: Limits of files and scripts

Date: 2026-12-21 · Status: Accepted (the review of 2026-12-21). It adds to
ADR 0067 (scripts) and ADR 0138 (EPS files).

## Context

A damaged file, or a script with an error, could stop the program: a file
with a million records of no length was read for hours, a PDF form that
draws itself had no end, a small EPS file filled the memory, and a script
could wait for ever or use all the memory. An overflow of the stack is no
panic, so `catch_unwind` does not help: the program goes, with the work.

## Decision

- **Each reader has limits** for what a file can ask for: the depth of
  parts in parts, the number of shapes, the size of a picture and of an
  unpacked stream. The limits are many times larger than real files need.
- **Over a limit, a reader keeps what it has** and says so in the import
  report, if the rest is still a drawing. If not, it gives an error. It
  does not panic.
- **The work of a reader is linear** in the size of the file. The trims of
  a stitch file are found in one pass (`common::interpolate_trims`).
- **A script runs in its own thread** with a stack of 256 MB, in a release
  and in a debug build. It cannot load modules, cannot wait (`sleep`) and
  cannot make functions with values in them (`curry`: a copy of a copy had
  no limit). The number of threads of the design, the length of the names
  and notes and the length of the messages have limits.
- **An expression of the sketch mode** has at most 10,000 characters, 500
  parts and 64 levels.

## Consequences

- A test gives each reader the damaged file of its fault, with a time
  limit where the fault was a loop.
- A new reader, and a new command of the scripts, gets its limits and the
  test in the same change.
