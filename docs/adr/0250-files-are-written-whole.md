# ADR 0250: Files are written whole, and work does not go

Date: 2026-12-21 · Status: Accepted (the review of 2026-12-21).

## Context

The review found ways to lose work with no message:

- A save wrote over the file in its place. A full disk or a crash in the
  middle left a cut file, and the file of before was gone.
- eframe 0.36 does not call `ui` for a minimized window, only `logic`. So
  a minimized program made no backups, had no heartbeat, did not read its
  inbox and did not see the request to close the window. ADR 0175 said
  that the frame repaints.
- A settings, hoop or machine file that the program could not read became
  the start values, and the next change wrote them over the file.
- An output or a batch wrote the project file of a design over the project
  file of another design with the same name.

## Decision

- **Whole files** (`emb_geom::file::write`). The bytes go to a new file
  in the same folder (`.pid-n.tmp`), then to the disk, and then the
  new file takes the name. The file of before is there until that moment.
  If the folder does not permit a new file, the file is written in its
  place as before. Projects, embroidery fonts, backups, settings, hoops,
  machines, jobs, keys, scripts, monograms, motifs and exports use it. A
  new place that writes a file of the user uses it too.
- **Work with no window** (`EmbApp::background`, called by `App::logic`):
  the request to close, the backups and the heartbeat, the inbox and the
  jobs. It does not draw. A step that must also run in a minimized window
  goes there.
- **A file that cannot be read stays.** The program keeps a copy with
  `.bad` in its name and says so (`workspace::keep_bad_file`). The settings
  are read part by part: a bad part gets its start values, the other parts
  stay. A backup that cannot be read stays in its folder.
- **A project file of another design stays.** An output does not write over
  it: the window says so and has the check box **Replace that design**. A
  batch leaves the project file as it is, writes the other files and says so.
- **The same rule out of the window** (audit of 2026-12-23): `emb-cli output`
  leaves a project file with other contents and says so; `--replace` writes
  over it, and `script --out` stops with an error without it. The agent tools
  `save_to` and `test_swatches` do not write over a project that the agent did
  not open or save, and `show` writes a copy, not the saved file of the user.

## Consequences

- A save needs the space of the new file and of the file of before for a
  moment.
- The new file has the rights of the file of before, and a link stays a
  link (its target gets the bytes).
- Tests: `emb_geom::file`, and the tests with each change in `backup.rs`,
  `output.rs`, `workspace.rs`, `hoops.rs` and `tabs.rs`.
