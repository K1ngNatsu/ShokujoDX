# Touch in the desktop program (P15 step 3 for the desktop)

Date: 2026-12-07 · Status: Accepted (the owner, 2026-12-07: "Start
touch"; planned by the owner on 2026-11-22, next before the release
v0.7.0). ADR 0186. See "P15. Browser version" in `docs/design/roadmap.md`
and "Touch in the desktop program" in `docs/design/open-work.md`.

## Goal

The desktop program works on a Windows touch screen (a tablet, a
2-in-1 computer, a touch monitor) as the browser trial works on a phone
and a tablet: a finger can pan, zoom, select, drag a handle, draw and
finish a shape, and use the panels with no mouse and no keyboard. A
computer with a mouse does not change.

## What we know

- On Windows, `winit` (0.30) gets touch and pen input through the pointer
  messages of Windows and gives each finger and the pen to egui as a
  touch (`WindowEvent::Touch`). It does not give the mouse messages that
  Windows makes from a touch, so no input comes two times. `egui-winit`
  makes the first finger also the pointer (a press, moves, a release),
  so a tap is a click, and egui makes a long press a right click.
- So the touch code of the browser trial (`trial/browser`, commits
  ff2d8ba to 56d3eb0, `docs/design/p15-trial-report.md` there) works on
  the desktop with no change of its rules. The code of the page (the
  touch hint of the first frame, the pen filter, the text field of the
  page for handwriting, the loader) is only for the browser.
- The program today has from the trial: the touch bar of the draw tools
  (Next or Finish, Remove Point, Cancel, Done), the long press for the
  menus, the ruler menu, one rule for the parts of a tool
  (`Tool::enter_goes_on`), and the popup of a folded ribbon panel that
  holds its lists.

## Milestones

1. **Two fingers and one touch signal.** `AppState::touch_seen` (egui saw
   a touch) is the one signal for touch behavior. Two fingers on the
   canvas pan, and a pinch zooms about the middle between them; from the
   second finger until all fingers are up, the tools take no input
   (`AppState::touch_gesture`), so a pinch does not move an object, make
   a selection box or add a point. Test: a pinch in the test harness
   (`Harness::pinch`).
2. **Targets for a finger.** One rule, `AppState::reach`: on a touch
   screen a point or a line takes a touch from `canvas::FINGER_REACH`
   (20 points) at least, and the tools take the nearest target in reach
   (`canvas::nearest`): the selection handles, the sketch, Reshape,
   lettering handles, hooping, guides and marks, Trim Segment. The
   handles are larger on a touch screen, and the rotate handle is
   farther from the box. The sketch picks a point or a curve from 18
   points.
3. **Tools on a touch screen.** A tool never holds a touch screen: the
   touch bar shows while a tool other than Select is on (Done when no
   shape is in work). The tools of one action and the tools that make
   one object go back to Select after it; the line tools stay on until
   Done. The sketch has its own touch bar (Length, Add Dimension,
   Cancel, Done).
4. **Panels and windows for a touch screen.** The line between two
   panels is wider for a finger; a button at the edge of the canvas
   hides and shows the side panels (the dock is kept); a screen that is
   narrower than 700 points and taller than wide has the side panels
   under the canvas; a window is never wider than the screen; the row of
   the ribbon tabs scrolls with a finger when it is wider than the
   window.

Each milestone is ported from the trial with its tests, the help in the
four languages where a behavior changes, and a note in this plan.

## Done (2026-12-07)

All four milestones are done in the software. Tests:
`canvas::tests::two_fingers_zoom_about_their_middle_pan_and_move_nothing`,
`a_mouse_is_not_a_touch_screen`, `a_finger_reaches_farther_and_takes_the_nearest`,
`reshape::tests::a_finger_takes_the_nearest_node_from_farther`,
`sketch::tests::on_a_touch_screen_the_bar_makes_a_dimension_and_picks_are_wider`,
`draw::tests::line_tools_stay_on_a_touch_screen_until_done`,
`guides::tests::on_a_touch_screen_a_mark_tool_has_a_way_out`,
`app::dock_tests::a_tall_narrow_screen_has_the_side_panels_under_the_canvas`,
`the_side_panels_hide_and_come_back` and
`ribbon::tests::a_swipe_scrolls_the_tabs_of_a_narrow_window`. The help
has the section "Touch screens" in the canvas topic. The exit (below) is
the owner's check. Released in v0.7.0 (2026-12-07).

## Not in this plan

- Only for the browser: the touch hint of the first frame, the pen
  filter and the long press of a pen (on Windows the pen is a touch, so
  the long press of egui opens the menu), the text field of the page for
  handwriting, the simple mode and the text size of a first visit on a
  phone or a tablet, the ribbon of a short screen (a phone held across).
- The Start page does not hide the side panels on the desktop.

## Exit

On a Windows touch screen (the owner): with fingers only, make a design
with lettering and a drawn shape, pan and zoom, move, scale and turn an
object with its handles, change a property in a side panel, and write
the machine file. Also check: the keyboard of the screen in a text field,
a long press of the pen, and a pinch on the touchpad of a laptop (it
zooms as before).
