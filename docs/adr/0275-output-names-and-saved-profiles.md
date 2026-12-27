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
