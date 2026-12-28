---
id: own-lessons
title: Write your own lesson
group: reference
keywords: own lesson, my lesson, write a lesson, teach, training, shop, new people, course, emblesson, toml, share a lesson, import a lesson
---
# Write your own lesson

A shop can write lessons for its people: how you make your cap badge, or
how you prepare an order. A lesson is a text file with the ending
`.emblesson`. It works as the lessons of the program: it shows one step at a
time, marks what to click and checks the design.

## Add and share lessons

- To add a lesson, use **My Assets**, then **Import** at **Lessons**. It then
  shows in [All tutorials](tutorials), under "Lessons of your own".
- **Export** there writes all your lessons to one zip file for the other
  computers of the shop.

## An example

Make this text with a text editor (for example Notepad), and save it as
`gold-dot.emblesson`. (In Notepad, first set **Save as type** to **All
files**: the name then gets no `.txt` at its end.)

```
title = "A gold dot with a border"
minutes = 5
text = """
Our first badge, for new people in the shop.

## Draw the dot

1. Click **Ellipse**.
2. Drag from corner to corner. Hold Ctrl to get a circle.

## Add the border

1. Click the dot with the **Select** tool.
2. Click **Border**. The window shows the settings of the border.
"""

[[step]]
item = ["Draw the dot", 1]
open = "first-steps"

[[step]]
command = "Digitize > Basic Shapes > Ellipse"

[[step]]
item = ["Draw the dot", 2]
drag = [[-30.0, -30.0], [30.0, 30.0]]
holding = ["ctrl"]
expect = { objects = 1 }

[[step]]
item = ["Add the border", 1]
command = "Digitize > Select > Select"

[[step]]
click = [0.0, 0.0]
expect = { selected = 1 }

[[step]]
item = ["Add the border", 2]
command = "Digitize > Decorate > Border"
expect = { window = "Border" }
```

## The parts of a lesson

- `text` is what the user reads. Each `##` line starts a section, and the
  numbered items are the steps. Two stars at each side make a word bold.
- `[[step]]` is one thing that the user does. `item` tells which numbered
  item it is for: the section and the number.
- The names of tabs, commands, buttons and windows are the English names.
  The lesson finds them in each language of the program.
- Points on the canvas are in mm from the center: to the right, and down.
- `expect` is the check: the lesson goes on when the design is so.

| Step | What the user does |
|---|---|
| `open` | Opens a start design of the program. |
| `command` | Clicks a command: "Tab > Panel > Command". |
| `click`, `clicks`, `drag` | Clicks or drags on the canvas. |
| `thread` | Clicks a thread of the design. |
| `button`, `field`, `type`, `set`, `choose` | Works in a window: a button, a text field, a text, a value, a list. |
| `key`, `close` | Pushes Enter, Escape, Delete or Tab, or closes a window. |

The checks of `expect` are `objects`, `selected`, `kinds`, `threads`,
`colors`, `holes`, `window`, `on`, `fabric` and `shows`.

## What a lesson cannot do

A lesson can come from another person, so it can do only little: it marks
and checks, and you do each step. It cannot write files, send, start
scripts or change your options, and it has no **Do It for Me**. If a file is
not correct, the import tells you the step and the reason.
