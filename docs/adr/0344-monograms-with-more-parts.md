# ADR 0344: Monograms with more borders, ornaments and stitch types

Date: 2026-12-27 · Status: Accepted (P32 Milestone 4).

## Context

A monogram had one border, one kind of ornament and satin letters.

## Decision

- `MonogramSpec` has more fields with default values: up to four borders
  (`more_borders`), up to eight single ornaments (`more_ornaments`), the column
  pattern of the border, and the look of the letters (`letters`). A spec with
  the default values gives the same stitches and the same text in the file.
- An ornament has its place (eight places round the letters), size, color,
  stitch and space. It can be a design of the user: from the selected objects
  or from a file, up to 400 objects. The objects are in the spec, so the
  monogram needs no other file.
- **An object outside a design** (`emb_model::Loose`): a part of an ornament
  keeps the color of each thread that its letters name, its start and end, its
  machine functions and its functions at stitches. In a new design each thread
  number becomes a thread of that design. Before, a lettering with a second
  color kept the numbers of its own design, and the new design could not be
  saved. The pictures of its fabrics (ADR 0301) are in the ornament, each one
  time (`Ornament::fabrics`), and go in the new design with new numbers. So a
  design with such a monogram has each picture two times in its file: in the
  design and in the settings of the monogram. A key of a keyboard collection has only shapes and colors: a lettering
  in it loses the threads of its letters.
- A change of a monogram keeps the threads that the user gave to the colors of
  the font.
- `project::out_of_range` checks the numbers and the objects of the spec.
- The file version stays 1. An older program sews the same objects. It only
  loses the added settings, and then makes the monogram again without them.
- **Save as Template** replaces a template with the same name only when the
  user chooses it a second time.

## Consequences

- The new settings are in closed parts of the window.
