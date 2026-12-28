# ADR 0380: Show Me

Date: 2026-12-28 · Status: Accepted (the owner: "finish out the Help and
tutorials that remain not done yet"). P19 Part 1 Milestone 2.

## Context

The help names a command as "Digitize > Appliqué > To Appliqué". The user
must then find it on the ribbon. The lessons already mark a button.

## Decision

1. A bold text of a help topic that is the place or the name of a command is
   a link (`show_me.rs`). A click opens the ribbon tab (or the File menu),
   and an orange mark is round the button for some seconds. The mark is the
   mark of the lessons (`lesson::mark_widget`), so a button in a folded panel
   or under the arrow of a drop-down button is also found.
2. The answers of the help search and the rows of Find a Command have
   **Show Me** too. In Find a Command, a click on a row still runs the
   command.
3. When the command cannot run now, the message says why. It is the text that
   the tooltip of the gray button has: there is one source for it.
4. A lesson that runs keeps its own mark: Show Me does not take it.

## Consequences

The topics did not change: each place that the tests check
(`the_places_in_the_topics_are_in_the_program`) is a link. A bold word that
is only the name of a field is not a link.
