# ADR 0298: Letters keep their real gaps, and a text can be cut by thread

Date: 2026-12-27 · Status: Accepted (independent review of P27). Changes ADR
0281, 0291, 0292, 0293 and 0297.

## Context

An independent review of P27 found that rules of thumb put letters over each
other: 3.5 % less space in a fit, "half way up the letters" on the bottom of
a badge, 1.15 of the height for upright letters. It also found code that
decided from the thread of the object, when its letters or a color change at
a stitch gave it more threads. And two writers of parts had an order of their
own.

## Decision

**The gaps of the letters** (`emb-letter/src/gaps.rs`). The sides of a letter
are measured in 32 bands for the capital height. Two letters must keep 2 % of
the height, and 0.3 mm or more, if they have it in the font. Two letters that
touch in the font (a script) stay as they are, but get no nearer.

- A fit takes 3.5 % of the height at most, and less if the letters are near.
  Then comes the width, then the size, as before. The space that it takes
  scales with the letters.
- A line of a badge gets the space that its letters need where they are, on
  its arc. Then it gets shorter, if it is longer than its place.
- Upright letters are apart when their shapes are apart: side by side, or
  one over the other with 0.15 of the height between them.

**The threads of an object in their order** (`DesignObject::sew_threads`,
`first_thread`, `last_thread`). The order of the color blocks of a lettering
no longer depends on the needle before it. All that changes the sew order
for the colors looks at the thread at the start and at the end of an object,
and keeps the order of before if the new one has more changes. The app also
counts in the stitch plan when a color changes inside an object.

**The parts as they sew** (`emb_stitch::object::sewn_parts`). The Ink/Stitch
file and Break Apart take the parts from the code that sews the letters: its
order, its directions, its joins, and no travel run that does not sew.

**Lettering of one thread** (`LetterPiece`). Team Names in one design cuts a
text with letters in more threads into one object for each thread, so each
color sews one time over all the names. The object is still text: a new
layout makes all letters and keeps those of its thread. Text whose letters
lie over each other, so that a thread must sew two times, stays one object.

**A color change at a stitch ends at the next letters with a thread of their
own** (ADR 0280). For all other objects it goes on to the end of the object.

**File version 2** (ADR 0281, `Lettering::needs_version_2`). A program before
P27 shows an error of the reader for an oval, a badge, full alignment, right
to left and the join along the baseline: version 2 gives its clear message.
It reads a design with a slant, a width, a fit, a flourish, upright letters
on a curve, a table of spaces or letters in threads, but drops the setting,
and its next change of the text gives other letters: version 2 too. The
order of the lines keeps version 1: the same letters sew, only the way of
the needle changes. Open stitch types keep version 1 too: version 0.9.0 has
them. A design with none of these settings has the same file as before.

**Take from Lettering** moves no letter of the text it takes from: a pair
that is there more times gets the opposite kerning by hand. With the kerning
of the text off, its kerning by hand stays.

## Consequences

The tests of the review are in `crates/emb-letter/tests/p27_spacing.rs` and
`crates/emb-cli/tests/p27_probe.rs`. A line on the sharp end of an oval gets
one space for all its letters, so it is wider than it must be in its flat
part.
