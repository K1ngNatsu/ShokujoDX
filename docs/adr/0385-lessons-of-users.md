# ADR 0385: Lessons of users and shops

Date: 2026-12-28 · Status: Accepted (the owner: "finish out the Help and
tutorials that remain not done yet"). P19 Part 1 Milestone 3, item 4. It uses the lessons of ADR 0177 and the
assets of ADR 0061.

## Context

A shop wants to teach its own work. A lesson is a list of steps that can
click a button of the program for the user. A file from a person that the
user does not know must not do harm.

## Decision

1. A lesson is one text file, `.emblesson` (TOML): the title, the text
   (Markdown of the help) and the steps of a tutorial file. It is an asset:
   **File > My Assets** imports, exports and removes it, and a dropped file
   asks as other assets do.
2. The reader takes only the keys that it knows, and only commands of the
   work on the design (`shared::allowed`): none of the File menu, of
   **Output** and of **Help**, and none that writes or sends a file, runs a
   script or changes the options, the keys or the layout of the panels. Else the file does not read, with a message
   that says the step.
3. **Do It for Me** is off for a lesson of a user. So no click comes from the
   file: it only shows and marks.
4. Limits: 200 kB, 300 steps, a text of 60,000 characters with 3000 parts,
   1000 points in a step, and limits for each text
   and number. A larger file does not read.
5. A lesson opens only start designs and samples of the program, and it names
   no file.

## Consequences

The topic "Your own lessons" has an example that a test reads. A lesson file
has no pictures.
