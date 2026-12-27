# ADR 0293: A badge is one lettering object with its own baseline

Date: 2026-12-27 · Status: Accepted (P27 Milestone 3).

## Context

A badge has a text over the top of a ring, a straight text in the middle and
a text along the bottom that reads from left to right. With three objects,
each change of a text means that the user puts it in the middle again, and a
change of the size means three changes.

## Decision

`Baseline::Badge` gives each line of one text its place: the first line on
the top arc, the last line on the bottom arc, the lines between them
straight in the middle. The origin of the lettering is the middle of the
badge, so the lines keep their places when a text changes.

- The two arcs are in one ring. The letters of the bottom hang on the inside
  of its outer oval, so their feet are on the outside and the text reads the
  right way up. They get more space, because their tops are nearer to each
  other than their feet: as much as their real shapes need (ADR 0298).
- An arc goes to 75° on each side at most, and the straight lines stay in
  the oval with a space of 0.4 of their height. A line that is longer gets
  shorter in the way that the user selected (ADR 0292). It never gets longer.
- **Badge Lettering** opens the Lettering window with one field for each
  part. It is the same text with line breaks, so each function for lettering
  (Team Names, copy, scripts, the Ink/Stitch writer) works with it. In a list
  for Team Names, such a text is in quotes: its line breaks are a part of it.

## Consequences

The lines of a badge can have threads of their own (ADR 0297). The alignment and the envelope do not count in a
badge.
