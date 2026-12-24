# ADR 0256: Lessons that help the user

Date: 2026-12-23 · Status: Accepted (the owner: "make those a bit more
bulletproof for new users"). It changes items 4 to 6 of ADR 0177.

## Context

The owner tried the lessons and had problems with the precision of the
clicks, with the order of the steps, and with a lesson that did not keep up
with the user. The tests of ADR 0177 had a perfect hand: they clicked the
exact middle of each mark, in the exact order. Tests with a shaky hand, with
slow clicks and with views that were on already stopped in 29 of 93 runs.

A new user has only the lessons to learn from. A lesson that stops teaches
nothing.

## Decision

1. **Clicks are not exact.** While a lesson marks a place on the canvas,
   the plugin `lesson::eyes` takes the pointer events before the program. A
   click near the mark goes to the exact mark, and a slow or shaky click is
   a click. While a tool or a sketch is in use, a click far from the mark
   changes nothing, and the lesson says so. A drag goes from ring to ring.
   With a finger, a tap on a curve point is a right click.
2. **The lesson keeps up.** What a quick user did before the step was marked
   counts: clicks, points of a shape, drags, keys and commands. A step that
   is done already is passed. A stage to read goes on when the user begins
   the stage after it. When the lesson goes on by itself, a click on its
   buttons in the next 0.7 s does nothing: the user saw Next, and Skip or Do
   It for Me is there now.
3. **Back goes back.** The lesson keeps the program at the start of each
   step (`mend::Place`: the design, the selection, the tool, the points and
   the windows). **◀ Back** and **Put It Right** put it back as one undo
   step.
4. **The lesson says what is wrong** (`mend::Trouble`): another tab, a
   window that waits, a tool that is off, points or a selection that are
   gone, a button that is off, a window over the mark. **Put It Right**
   shows for the ones that it can mend. When the same step fails again, it
   goes back to an earlier step whose design was right.
5. **Do It for Me** does the marked step with the same events as a user, and
   shows where it clicks (`lesson/auto.rs`).
6. **The mark can be seen.** The lesson scrolls to it, unfolds the way to
   it, moves the view to the marks on the canvas, and puts its own window
   where it covers least. A window that covers the full canvas of a small
   screen goes under.
7. **The work and the settings of the user are not for the lesson** (audit
   of 2026-12-23, `lesson/keep.rs`). A lesson changes only designs that it
   made: ◀ Back, Put It Right and Go On never put an old state in a design of
   the user. The machine, the hoop, the needles and the views of the user are
   kept when a lesson starts and come back when it ends, also after a crash
   (`settings.before_lesson`). `machine_back = true` in a step file says that
   the lesson changes the machine, and its last page tells the user.
8. **Each machine and each good answer** (the same audit). A lesson does not
   need the machine or the hoop of the tests: checks of the hoop are exact
   only in the test that makes the pictures. A step with `any = true` is done
   with the value of the user (a price, a number of needles, a font).
9. **Go On starts where a lesson can start**: at the last stage that begins
   with a design, a command or a tab, with the design as it was at the start
   of that stage. When there is no such place, only Start Again shows.
10. **Tests with users that are not perfect** (below), because a perfect hand
   did not find these faults.

## Tests

In `tutorial_steps.rs`, for each of the 31 lessons:

- `each_lesson_follows_its_steps`: the test does the steps (ADR 0177).
- `clumsy_clicks`, `clumsy_slow`, `clumsy_views`: a shaky hand, slow clicks,
  views that are on already.
- `each_lesson_comes_along`: the user does not wait for the lesson.
- `each_lesson_does_itself` and `each_lesson_does_itself_on_a_phone`: only
  **Do It for Me**, in a window of 1280 x 720 and of 412 x 820.
- `each_lesson_goes_on_after_a_stop`: the user closes the lesson at each
  stage and clicks Go On.
- `the_lessons_work_on_each_machine`: a generic machine, a home machine and a
  machine with many needles.
- `a_lesson_gives_the_settings_back`,
  `a_lesson_does_not_change_the_design_of_the_user`,
  `a_hidden_canvas_comes_back`, `a_price_of_the_user_is_good`.
- `each_lesson_puts_it_right`: a mistake at each step (Esc, all deleted,
  another tab, another tool), then **Put It Right**.

`the_text_of_a_stage_names_its_steps` checks in each language that the text
of a stage names the buttons that its steps click.

## Consequences

- A lesson can change pointer events only while it marks a place on the
  canvas. Without a lesson the plugin does nothing.
- The place of each step is in memory (a design shares its parts, so a copy
  is small). It is not in the settings: after a restart, a lesson goes on
  with a file of the design of its step.
- A new window that a lesson opens needs its field in `windows!`
  (`lesson/mend.rs`), else **Put It Right** does not open it again.
- The lessons for the thread stock and for the quote still write in the real
  stock and the real price list of the user. The topic of the threads says so.
- No test takes the place of a new user. The owner looks for one.
