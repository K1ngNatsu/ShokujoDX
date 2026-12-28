# ADR 0275: Names of the output files and saved output profiles

Date: 2026-12-26 · Status: Accepted (P28 Milestone 5).

## Context

A shop names its files by its own rules, some machines show eight letters
of a name only, and a shop with two machines set the files of Output
Design again for each.

## Decision

1. **Names**: a text before the names, and a running number after the name
   or in place of it (1 to 8 digits). The order number of ADR 0065 comes
   before all of it. The names of the start values do not change.
2. **The number** is a part of the output profile. The program looks in
   the folder of the output and passes the numbers that a file there has.
   The numbers are used up when the job goes in the queue, so a job that
   waits and the next one cannot get the same number. Run again from the
   Exports panel uses the number of the job: it is the same output.
3. **The project file keeps its name** in Output Design, so the design has
   one project file and not one for each output. A batch output names the
   project files as the other files.
4. **Saved profiles** (`Settings::output_profiles`) have a name, all the
   settings of the window and the folder. The settings of the window stay
   what they were (`Settings::output`); a profile that is chosen fills
   them, and "*" shows that they are different from the profile.
5. **Output Now** makes the files of Output Design with no window: in the
   folder of the profile, else in the folder of the last output. If the
   folder has another project with the name, the window opens and asks.
6. **The design keeps its file** when the folder comes from a profile or
   from Output Now: the program saves the design in its own file, and puts
   a copy of the project in the folder of the output. In the window with a
   folder that the user chooses, the project there becomes the file of the
   design, as before.
7. **The files of another design stay** (the independent audit,
   2026-12-27). The program keeps a list of its output files,
   `output-files.json` beside the settings: the file, its size and time,
   the design (its project file, and the tab in this run) and the part. A
   file is of this design if the list says so and the file did not change
   since. So Output Now needs no window after a new start. A file that is
   not in the list (of an older version) goes with the project of the same
   name beside it. The list has at most 20,000 files.
8. The check uses the names that the output writes, with the prefix, the
   order and the number, and the machine files too (`planned_files`).
   Output Design, Output Now and Output Hoopings ask. A part takes the next
   free name (`rose part 2`), and so does a batch (`rose (2)`); a batch does
   not write over its own input.
9. All files are made first and written then (`put_files`): each new file
   is created empty with "only if it is not there", so two programs cannot
   take one name. If a file came since, a running number goes on, and an
   output with no number writes nothing.
10. **Hoopings** use the same names: `RF 0012_1`, `RF 0012_2`. One output
    of hoopings takes one number.
11. Send to USB, Send by Email and `emb-cli` do not use the names of the
    profile: they have the name of the design and `_1`, `_2`. Send to USB
    replaces a file of the same name and says so (ADR 0036). `emb-cli`
    follows ADR 0250.
