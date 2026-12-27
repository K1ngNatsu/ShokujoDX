# ADR 0346: The place of a key design, and collections of the program

Date: 2026-12-27 · Status: Accepted (P32 Milestone 6).

## Decision

- **The place of a key.** The distance to the next key is the field that the
  file has already. The baseline has no new field: the program moves the
  objects of the key. So the format stays, and an older program types the same.
- **Drawn for the capital height**: the objects of a key keep their size next
  to the other keys. Without it, each design gets the height of a capital, and
  a small letter is as high as a large one.
- **Three more collections of the program**: Blocks, Medals and Flowers
  (`keyboard::picture_collection`). The program draws them round the letters of
  Block Sans, so there is no new file and no license.
- A key of a file with numbers or objects out of the range is left out, and a
  collection with a wrong height does not open.
- **Damaged keys.** The program leaves out a key that it cannot read. The next
  save writes the file without it, and names the key.
