# ADR 0297: Letters and parts of letters in threads of their own

Date: 2026-12-27 · Status: Accepted (P27 Milestone 5).

## Context

A lettering had the thread of its object. For a name with a color for each
letter, the user broke it into objects, and then it was not text any more.
An object can sew with more than one thread since P26 (`Run::thread`, ADR
0280), and all that counts colors uses the records of the plan.

## Decision

- **A letter has a thread** (`LetterEdit::thread`; none: the thread of the
  object). It is a change by hand as the others: it stays with its letter
  when the text changes, and Reset Letter takes it away.
- **A part of a letter has a color number** (`PartTuning::color`): a font
  marks its parts, 0 is the thread of the letter. `Lettering::part_threads`
  gives the numbers their threads. A letter made from objects of more
  threads (the Alphabets window) gets the numbers from their threads. The
  flourish and the underline have the numbers 1000 and 1001. A reshaped
  letter keeps the numbers of its parts.
- **The order of the colors** (`letter_colors::color_blocks`): the parts of
  a letter that sew one after the other with one thread are a piece. A piece
  that overlaps a piece of another thread sews after it if it did so with
  one thread. The search goes through the possible orders of the blocks and
  takes the one with the fewest color changes; it keeps 200 states in a step,
  fewer for a long text (it goes on with those that sewed the most).
  On a tie, the thread of the object is first: the object before the
  lettering often has it.
- In a block, the letters sew as lettering of one thread: with the order, the
  joins and the trims of the settings. The travel runs of a font between
  parts of two threads do not sew.
- A design with such letters has **file version 2** (ADR 0281): an older
  program would sew them in one color with no message.
- Break Apart and an Ink/Stitch file have the parts as they sew, with their
  threads (ADR 0298). Outlines (SVG, EMF) and Convert to Vector have one
  vector for each thread, and the canvas draws each letter in its color.
- Mitre corners do not join two threads.
- **Team Names: the threads go by the place** (decided 2026-12-27;
  `Lettering::take_threads_by_place`). The first letter of a name gets the
  thread of the first letter of the text in the design, whatever the letter
  is. In this order, the first rule that fits counts:
  1. Each line has one thread, and there are more lines: the lines, by their
     numbers.
  2. Each word has one thread, and the words have different threads in turn
     (the pattern starts again): the words in turn.
  3. The letters have different threads in turn: the letters in turn.
  4. A line, or else a word, with one thread gives it to all its letters.
  5. The letter at the same place in the same word of the same line.

  A place that the name does not have falls away, and a letter at a place that
  the text does not have gets the thread of the object. The other changes of
  one letter (kerning, turn, shape) stay only on the same letter
  (`retarget_edits`), and so do the threads when the user changes a text.
- **An agent sets the threads** with the tool `set_letter_threads` of the MCP
  server; it takes the letters and the parts that the window offers.
- **A key design** (Keyboard Designs) from such a text has one lettering for
  each thread.

## Consequences

The letters of "HIHIHI" in three threads need two color changes. Script
letters lie over each other, so "anna" with two threads in turn needs three:
its order is the order of the text.

A color in a letter costs trims, so the text of a user with one thread keeps
its stitches to the bit: the new code runs only when a letter has a thread
that is not the one of the object.
