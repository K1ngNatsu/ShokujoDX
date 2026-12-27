# ADR 0341: Settings of the font converter

Date: 2026-12-27 · Status: Accepted (P32 Milestone 1).

## Context

The converter finds the columns of a TrueType font with fixed limits (ADR
0152 and later). They are right for most fonts. For a font where they are not,
the user could only correct letter after letter.

## Decision

Four settings (`stroke::Finder`), in a closed part of the Convert form and as
options of `emb-cli font`:

- **Serifs without columns**: small serifs are a part of the end of their
  stroke. The side branches at the ends of strokes are cut back 2.6 times as
  far.
- **Break angle** (70°, from 30° to 150°): a stroke becomes two columns where
  it turns more.
- **Mitre corners** (on): two columns that break at a corner end on the line
  that halves it.
- **Overlap** (8 %, from 0 to 40 %): how far a column goes into another one.
  With more than the standard, each end that is in the letter gets longer.

The split of the outline into strokes cuts at serifs and at each sharp corner.
It is off for serifs without columns and for a break angle over the standard:
it would cut there in any case.

The settings are for the conversion only. A TrueType font in lettering has the
standard ones, and the font file does not keep them.

## Consequences

The standard settings give the same columns as before, to the bit.
