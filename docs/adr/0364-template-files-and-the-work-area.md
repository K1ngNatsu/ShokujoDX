# ADR 0364: Template files for each color, and the work area

Status: accepted (P34 Milestone 2)

## Context

A template with all colors in one file needs the user to put each color in its
holes by hand. Shops cut a template for each color. And a template that is
larger than the cutter shows only at the cutter.

## Decision

- `StoneTemplate::parts` splits a template: one file, a file for each color, or
  a file for each kind of stone. Each part has all registration marks and the
  page of the whole template, so the templates lie on each other. The name of
  the color or of the stone goes at the end of the file name.
- The template on paper (PDF) of Output Design stays one file with all stones:
  its first page is the key.
- **Specialty > Template** opens a window with the clearance, the files, the
  work area and a list of the stones. The same setting is in Output Design, and
  `emb-cli bling --templates colors` does it, too. A file of a part that is
  there already needs a yes.
- The work area is a width and a height in the settings of the user, off at
  first. We do not list cutters: a user knows the size of the mat. The canvas
  shows it round the middle of the template, green, and red if the template with
  its marks does not fit, also not turned by 90°. It is a warning only.
- The settings are in `OutputProfile`, not in the design.

- With a clearance larger than the space between two stones, their holes run
  into each other, and the cutter makes one hole of them.
  `StoneTemplate::crossing_holes` counts them; the window and `emb-cli` say it.
- **Replace** replaces only the files that the question named. If the design or
  the files changed since then, the program asks again.

## Consequences

- The program does not cut a large template in parts.
