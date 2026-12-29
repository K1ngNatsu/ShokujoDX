# ADR 0237: The notes of each area and a short CLAUDE.md

Date: 2026-12-16 · Status: Accepted (the owner's request of 2026-12-16).
Changes the place of the project notes of `CLAUDE.md`; adds rule 12 to
the "Instructions for Claude Code" of `docs/SPEC.md`. The file is
`AGENTS.md` since 2026-12-29 (ADR 0396).

## Context

Each Claude Code session reads `CLAUDE.md` before it starts. The file
had the copy of the rules of the spec and the "Project notes": about
50 notes, some of them more than 20,000 characters long. Each phase and
each audit added to them. On 2026-12-16 the file was 109 KB (about
27,000 tokens), so each session used a large part of its context on
notes of areas that its task did not touch. A long file is also harder
to follow: a rule in the middle of a long note is easy to miss.

## Decision

- The notes of each area are in a file of their own in
  `docs/design/notes/` (19 files: phases, the design model, object
  commands and tools, the stitch engine, machine files, lettering,
  fonts, lettering from shapes, pictures, sketch, the 3D view, the
  product view, the program window, translations and help, content,
  production, scripts and agents, packages, and tests).
- `CLAUDE.md` keeps the copy of the rules of the spec, a few notes for
  all work (the name of the program, the ADRs, `Document::edit`,
  `emb_geom::math`, the egui version, the reference product, the golden
  tests), a short list of the rules for all work, and an index of the
  notes files.
- A new note goes in the notes file of its area. A rule that applies to
  all work also gets a line in the list of `CLAUDE.md`.
- Rule 12 of the spec says this.

The text of the notes did not change: a script cut each note at the
places where its area changes and wrote one bullet for each sentence
in the file of its area. A check compared the words of the old notes
and of the new files (no word lost), and each name in backticks of the
old notes is in the new files.

## Consequences

- `CLAUDE.md` is about 8 KB. A session reads the notes of the areas of
  its task only.
- A session must open the notes file of an area before it changes the
  area. The first rule of the list in `CLAUDE.md` says this.
- No code reads `CLAUDE.md`, the spec or the notes, and the CI does not
  run for a change of these files only.
