# ADR 0253: The ribbon follows the work of the user

Date: 2026-12-23 · Status: Accepted (the owner). Changes ADR 0010, 0055, 0058
and 0183.

## Context

The stitch types were on the Edit tab, Export was on the Design tab, and
the hoop was on two tabs. In a window 1536 points wide, 156 of 340
buttons were behind folded panels. Of 28 everyday words, 21 found nothing
in Find a Command.

## Decision

- **Tabs**: Digitize, Stitches, Lettering, Artwork, Specialty, Edit,
  Arrange, Color, Hoop, View, Output, Help. Stitches has the stitch types,
  the direction and the machine functions. Hoop has the machine, the hoop,
  the hoopings, the fabric and the repeats. Output has all that leaves the
  program. The settings of version 0.8 with the tabs Design or Hooping
  open the Hoop tab.
- **Top row**: Export, Send to USB, the search, the options and the arrow
  that folds the ribbon show in each tab, at the right.
- **Folding** (`fit_panels`): in a narrow window the names of the small
  buttons go first, then a panel folds. The panels with `main` give way
  last.
- **Search** (`palette.rs`): it finds the commands of the ribbon and of
  the File menu, the machines, the hoops and the settings. The everyday
  words are in `data/search-words.toml`, for each language. A word of a
  tooltip matches only from its start.
- **Reasons** (`AppState::why_not`): a command that cannot run says what
  to do first, in its tooltip and in the search.
- **Border**: one command and one window for the three kinds of border
  (plain, decorative, linked). They were Add Border, Borders and Border
  Trace.
- **Import**: one command for each kind of file (`import.rs`). The user
  picks a file, then the program asks what to make of it. The File menu
  keeps a command for each way.
- **Names**: Shape is Fill Shape, Column C is Fixed-Width Column, Manual
  is Single Stitches, Complex Fill is Fill with Holes, Guide Line is Bend
  Rows, Guide Lines is Follow Lines.
- **Dots**: a name in the code has no "…". The buttons and the menus add
  it to a command that opens a window (`Cmd::opens_window`).

## Consequences

- A new command needs its place, `opens_window` if it opens a window, a
  reason in `why_not` if it can be off, and search words if users call it
  by another name.
