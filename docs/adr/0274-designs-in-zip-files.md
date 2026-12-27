# ADR 0274: The library looks inside zip files

Date: 2026-12-26 · Status: Accepted (P28 Milestone 4).

## Context

Design packs come as zip files. The user had to unpack each one to see
what is in it.

## Decision

1. **No new crate.** `emb_library::zip` reads the list of an archive and
   unpacks one file with `flate2` (pure Rust, already in `Cargo.lock` for the
   VP3, PDF and font files). A crate for zip files would bring writing,
   passwords and more methods, which the library does not need.
2. **A path in an archive** is the path of the archive and the path in it:
   `pack.zip/flowers/rose.dst`. All the parts that read a design (the scan,
   the catalog, the batch output, Send to USB) read it with
   `emb_library::zip::read_file`, which also reads the usual files.
3. **Nothing is written.** The files go to memory only, so a name such as
   `../x.dst` cannot reach another folder; names that leave the archive,
   hidden files and the resource files of macOS do not show.
4. **Limits**: 10,000 files and 16 MB for the list of an archive, 64 MB for
   a design and 1 GB for all the designs in it. A file that unpacks to more
   than the list says stops there and gives an error. The sum of the file
   (CRC-32) must be right. Archives in archives, files with a password and
   zip64 are not read.
5. **A damaged archive** has one entry in the library that says so.
6. **Open** makes a new design with no file: the archive does not change.
7. A design that also lies beside the archive (same name and size) shows
   one time: the zip file of Send by Email has copies of the files there.
8. **Folders > Look inside zip files** turns it off.
