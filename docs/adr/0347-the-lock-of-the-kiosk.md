# ADR 0347: The lock of the kiosk

Date: 2026-12-27 · Status: Accepted (P32 Milestone 6).

## Context

A shop puts the kiosk in front of visitors. A click on **Exit kiosk** went to
the program, with all its files.

## Decision

- The settings of the kiosk are in `kiosk.json` next to the settings of the
  program: the password, a limit of the letters, a banner, two lines,
  monograms, and the folder of the orders.
- **The password** is not in the file. The file has a salt of 16 bytes and a
  hash with PBKDF2, HMAC-SHA-256 and 300,000 rounds (`kiosk_lock.rs`, with the
  crate `sha2`, which was in the tree through `lopdf`). The test vectors of
  PBKDF2 are a test. After five wrong passwords, the next one waits 30 seconds.
- **The locked kiosk is a frame of its own** (`draw_locked_kiosk`): only the
  screen of the kiosk is drawn. The shortcuts, the ribbon, the other windows
  and the files that drop on the window are not blocked one by one; their code
  does not run. The request to close the window is refused and asks for the
  password. The inbox for files of a second start is not read, and a second
  start shows the locked kiosk too.
- **The fonts.** Visitors see the embroidery fonts of the program and of its
  packages (`bundled::PACKAGED`), not the fonts that the user made or added:
  such a font can have a license that does not permit it. The owner selects
  other fonts in the settings (`KioskConfig::fonts`).
- **No letter goes away with no word.** A monogram has letters of its own, not
  those of the name. The kiosk shows the letters over the limit and the
  characters that the font does not have.
- **An order can sew.** The kiosk refuses an order with a letter that does not
  sew, with no stitches, or larger than the hoop. The text for the visitor shows
  while they type, and **Save the Design** is off. A change of the design takes
  the message of the last order away.
- A monogram font shows only for a monogram. A template that does not open says
  so in the kiosk; the parameters of a template keep their standard values; a
  new choice takes the place of the last design and makes no tab.
- **A second program** can change `kiosk.json` too: a change writes only the
  settings that changed here.
- **The visitor gets no window for files.** **Save the Design** writes the
  project and the machine file in the folder of the orders, with a free name.
  The notes on these files (ADR 0333) are for the shop: they show when the
  locked kiosk is open again.
- The program starts in the locked kiosk until somebody exits it with the
  password.
- **The way back**: with no `kiosk.json`, there is no password. The help says
  how, and it says that the lock is no protection from a person who can use the
  files of the computer.

## Limits

- The system stays open: the task bar, the task manager, a second user. The
  help names the kiosk mode of the system.
- An agent that runs on the computer (MCP) works on files with the rights of the
  user. It cannot open a file in the locked kiosk, but it can read and write
  files, also `kiosk.json`.
