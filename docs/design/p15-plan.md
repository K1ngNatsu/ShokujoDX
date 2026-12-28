# Plan: the finished web version (phase P15, step 2)

Date: 2026-12-28 · Status: approved ("Get the web version finalized", owner,
2026-12-28). Step 1 was the trial (`p15-trial-report.md`).

## Goal

The program runs in a browser on a computer, a tablet and a phone as a
product, not as a trial: long work does not stop the screen, the files of the
user stay in the browser, and each command works, or says why it does not.

## What was true at the start (measured, 2026-12-28)

- The design of the trial with 120,000 stitches stopped the screen for 1.65 s
  after a move of all objects, 0.5 s after a move of one, 2.0 s in Recognize
  Objects, 2.9 s in Fabric Shows Through and 8.9 s in Lettering from Shapes (a
  usual design). `background::spawn` ran each job at once.
- Only the settings stayed in the browser. A closed tab lost the design, the
  hoops, the machines, the fonts and the assets of the user.
- File dialogs did not open; about 40 commands gave a message in place of
  their work, some gave nothing.
- The first visit downloaded 60 MB (gzip): 32 MB of embroidery fonts, 14 MB of
  help with its pictures, 14 MB of the program with its other data.
- No test ran in a browser in the CI.

## Rules of the phase

- The stitches of a design are the same byte for byte as on the desktop.
- The desktop program does not change: its files, its dialogs, its threads.
- Stable Rust, no `unsafe` in our code, no headers of a server of our own
  (GitHub Pages). So threads with shared memory are not possible.
- One code: what a page does in another way is in `emb_geom::fs::page` and in
  `emb-app/src/web/`. `web/off.rs` has the same names for the desktop.
- The page sends no file of the user and no word about the user anywhere.
- No push and no publication: the lead merges and publishes.

## Milestones

1. **No long stops** (ADR 0391). A second copy of the program in a worker does
   the long tasks. *Exit:* no stop of more than about 200 ms in usual work with
   100,000 stitches, or the reason why.
2. **Storage** (ADR 0390). `emb_geom::fs` on a disk of the page, kept in
   IndexedDB; the window Data in This Browser. *Exit:* a closed tab loses
   nothing; two tabs do not harm each other; a full storage gives a message.
3. **File dialogs** (ADR 0390). An upload, a download, or the file of the user
   where the browser can do it. *Exit:* the table of the commands below.
4. **Large designs** (ADR 0393). A word before a design that is too large for
   the memory of the device.
5. **A smaller first visit** (ADR 0392). The embroidery fonts come when they
   are needed; a button gets all for offline use.
6. **Browsers**. Tests in Chromium, Edge, Firefox and WebKit, in the repository
   and in the CI.
7. **From trial to product**. Texts, the help topic, the README, the step of
   the release workflow (not on).
8. **Ready for main**. Few and small parts for wasm; clippy clean for both.

State (2026-12-28): all eight are done in software. The table of the commands
is in `p15-commands.md`. The checks on a real iPhone, iPad and Mac are the
owner's (roadmap, "Audit of P15").

## Later (not in this step)

- The help pictures as parts that come when they are needed (after P19 is in
  main; `docs/design/notes/web.md` says how).
- The 3D view on the graphics card (P35) in the browser.
- Accounts, shared designs, a server: not planned.
