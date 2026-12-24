# ADR 0183: The File menu in groups

Date: 2026-12-07 · Status: Accepted (the owner's request of 2026-12-07:
"the File drop down menu is really crowded, and even when I know what I'm
looking for it is still a search to read through the list"). The
structure follows the application menu of the reference CAD program,
which the owner showed; its commands are ours.
The File menu has more groups now; ADR 0253 has them.

## Context

The File menu was one list of 31 items: new, open, save, close, the
imports, the exports, the send commands, output, print, assets, options,
updates, about and exit. Most items had a name only, so a user had to
read the whole list to find a command.

## Decision

1. **Groups at the left** (`emb-app/src/ribbon/file_menu.rs`,
   `FILE_GROUPS`): New, Open, Save, Import, Export, Send, Print, Manage
   and Close, each a large button with an icon and an arrow. A click on
   New, Open, Save or Close does that command at once when its commands
   showed before the press of the pointer; the other groups only show
   their commands. With a keyboard or a touch screen (the pointer comes
   to the group with the press), the first click shows the commands of
   the group, and the second does its command, so Close All and the other
   commands of the group can be reached (the audit of 2026-12-07).
2. **A page at the right** with the name of the group and its commands.
   Each command has its icon, its name (the name of the old list, so the
   help still finds "File > Item"), its keys, and a line under the name
   that says what it does (the tooltip of the command). A command that
   cannot run now is dim.
3. **The recent designs** show at the right when the menu opens (the name
   of each file and its folder), and under the commands of Open.
4. **Options and Exit** are buttons at the bottom of the menu.
5. A group shows its page when the pointer stops on it or goes over it up
   or down. A pointer that goes to the right (to a command) does not
   change the page until it stops, so a move from a group to a command
   does not show the pages of the groups that it goes over. A click in
   the menu that is not on a command keeps it open
   (`PopupCloseBehavior::CloseOnClickOutside`); a command closes it.
6. The two sides are at least 420 points high, so the menu does not
   change its size from group to group; a longer page scrolls.
7. The menu fits the screen (the owner's phone, 2026-12-12: the commands
   went past the right edge of the browser version). The commands take
   the width from the groups to the right edge of the screen (at most 390
   points), and both sides scroll on a low screen. With less than 260
   points for the commands (a phone held upright), the menu has one
   column: first the groups, then a tap on a group shows its commands
   under a row with an arrow and the name of the group, which goes back
   to the groups (`file_menu::one_column`). A tap on New, Open, Save or
   Close there shows the commands; it does not do the main command.

## Consequences

- Each command of the old list is in exactly one group (a test checks
  it: `ribbon::tests::the_file_menu_shows_the_commands_of_a_group`).
- `ribbon::tests::the_file_menu_fits_a_narrow_screen` checks the menu at
  390 and 600 points wide.
- The tutorial test reads the items of each group
  (`tutorial_steps::Runner::file_menu`), so the places "File > Item" of
  the help are still checked.
- The pictures of the windows have the scenes "file menu Recent" and
  "file menu Export".
