# ADR 0390: The files of a page

Date: 2026-12-28 · Status: Accepted.

## Context

The program reads and writes its files with `std::fs`, in about 60 places:
settings, hoops, machines, fonts, assets, backups, designs. In a browser each
of these calls fails, and a file dialog cannot open. The trial kept only the
settings (in `localStorage`).

A browser has two places for files. **OPFS** has files, but quick calls only
in a worker, and Safari had no way to write from the page for a long time.
**IndexedDB** works in all browsers and in all of their versions that can run
the program, but each call gives its answer later. The program needs the answer
at once.

## Decision

1. The program uses `emb_geom::fs` in place of `std::fs`. On the desktop the
   module *is* `std::fs`. For wasm32 it has the same names on a disk of the
   page (`fs::page::Disk`). A test finds a call of `std::fs` that is not in
   the list of the desktop-only files (`the_program_uses_its_own_files`).
2. `web/files.js` is the disk. At the start it reads all files from IndexedDB
   into the memory of the page; a read is a read of this memory. A write goes
   into the memory at once and to IndexedDB right after, all waiting files in
   one transaction. When the page hides or closes, the rest goes at once.
3. The folders: `/ShokujoDX` (settings, backups, fonts, assets), `/Designs`
   (the designs of the user, also the folder of the Design Library), and
   `/Uploads` and `/Downloads`, which are only in memory.
4. `crate::dialog` has the file dialogs. In a page, Open is an upload, and a
   file that the program writes to `/Downloads` goes out as a download. In
   Chrome and Edge, Save asks for a file of the computer and writes in it each
   time; the other browsers get a download, and the design also stays in
   `/Designs`.
5. Two tabs: each tab tells the others which files changed
   (`BroadcastChannel`), and holds a lock with its number (Web Locks), so a new
   tab does not take the backups of a tab that runs.
6. The limit is 90 % of the room that the browser says it has. A write over it
   gives an error, as a full disk does. If the storage is off (a private
   window), all works in memory, and the program says that nothing stays.
7. File > Data in This Browser shows the room and the designs, gives all as
   one zip file, takes it in again, and deletes all. It exists only in a page.

Added by the review of the same day:

8. If the browser has no room for a design, Save still gives the file to the
   user, and a message says that the design does not stay in the browser.
9. Import All puts all its files in the storage or none of them
   (`disk.replace`). It takes only files in its two folders
   (`web/import_list.rs`), and the open designs go to the backups first.
10. When Import All or Delete All fails, the page goes on and keeps what comes.
    A connection to the storage that the browser ended starts again, one time.
11. The link to a file of the computer goes away with its design. Two saves in
    one file do not run at the same time.

## Consequences

- All files of the user are in memory. A user with hundreds of large designs
  or Japanese fonts of 30 MB uses that much memory; the files of a design are
  small (10 to 500 KB), so this is good until the numbers say other.
- Safari deletes the data of a page after 7 days with no visit, unless the
  page is on the Home Screen. The window and the help say it.
- The change of a file in two tabs in the same second: the last one stays, as
  with two programs on a desktop.
