# ADR 0351: The windows of the program fit a phone

Date: 2026-12-28 · Status: Accepted (request of the owner).

## Context

The web version runs on phones. The canvas and the ribbon have a layout for
a phone (ADR 0186), but the windows did not. A measure of all windows on a
phone of 390 points (`write_phone_pictures`) found about 35 windows that went
past the right edge of the screen. The user could not reach the buttons there.

There were three causes: rows of controls that never go on in a next line
(`Ui::horizontal`), two columns with a fixed width, and fixed sizes of
pictures.

## Decision

1. A screen that is less wide than 480 points is a phone (`kit::on_phone`).
   A computer and a tablet keep their windows with no change.
2. The windows use shared parts: `kit::row` (a row that goes on in a next
   line on a phone), `kit::next_line` (before a list or a slider, which egui
   does not move by itself), `kit::form` (the control is under its label) and
   `kit::picture_width`. Joined buttons (`kit::choice`) go to a new line, or
   are a list if the line has no room for them.
3. Windows with two columns get one: Fonts, My Hoops, Recognize Objects, the
   Lettering Kiosk (the picture stays at the top) and Help (a button opens the
   list of the topics).
4. If the contents of a window are still larger than the screen,
   `kit::Window` lets them scroll. So a new window can look bad on a phone,
   but each control stays in reach.
5. The test `each_window_fits_a_phone` draws the windows on two phones
   (360 × 740 in German, 390 × 844 in English). It fails if a window goes past
   the edge or scrolls to the side.

## Consequences

- A long window scrolls up and down on a phone (Fonts, Alphabets).
- A new window uses `kit::row` in place of `Ui::horizontal`.
