---
id: options
title: Options
group: reference
keywords: keyboard shortcuts, change keys, options, settings, preferences, appearance, dark, light, high contrast, text size, language, units, mm, inches, grid, rulers, guides, snap, nudge, arrow keys, backup, hoop margin, safety margin, paste, duplicate offset, zoom step, display colors, density limit, thread price, spool, bobbin, currency, screen calibration, reset, new version, update, check for updates, network, privacy, open tabs, one program, crosshair, mouse wheel, scroll, ruler zero, origin, switch off warnings
---
# Options

**View > Options** (or **File > Options**) opens the Options window. Changes
apply at once and stay for the next start. **Reset to defaults** sets all
options back. The buttons at the top select a page.

## Look

- **Appearance**: **Dark theme** or **Light theme**. **High contrast**: black
  and white panels with strong lines, for low vision.
- **Text size**: the size of all text and buttons. **Ctrl+Plus**,
  **Ctrl+Minus** and **Ctrl+0** change it too.
- **Language**: English, Deutsch, Español or 日本語. The help topics are
  in the same language (a topic with no translation is in English).
- **Tools**: **All tools**, or **Simple Mode** (fewer tools, larger
  buttons).
- **Panels**: **Reset the Panels** puts all the panels back in their
  places (Sequence at the left, Object Properties at the right, the
  others as icons on the bars) and opens the closed ones.

**Display colors**: The colors of the **Grid**, the **Guides**, the **Hoop**
and the **Selection** on the canvas. Set **Own color** to choose a color;
else the color of the theme shows.

## Units and grid

- **Units**: **Millimeters** or **Inches**. All the lengths of the
  program show in these units: the fields, the messages and the printed
  sheets. Lengths of thread show in m or in yards. In a length field you
  can also type a value in other units, for example 3 in or 20 mm.
- **Grid**: **Show** and **Snap to grid**; the **Grid spacing** and
  **Major line every**.
- **Rulers and guides**: **Show rulers** and **Snap to guides**; the
  **Snap distance**.
- **Same in X and Y**: off, the grid has another spacing up and down.
- **Snap in**: **X and Y**, **X only** or **Y only**. With one direction,
  the other place of a point stays where the pointer is.
- **Hoop safety margin**: the distance inside the hoop field. Stitches
  outside it get a warning.

**Screen calibration**: Hold a ruler to the screen. Change the **Scale**
until the line is 100 mm long (4 in when the units are inches), or type the
length you measure in **Measured** and click **Apply**. Then **Zoom 100 %**
shows the real size. **Reset** sets the value of the operating system again.

## Mouse and keys

- **Pan**: with **Endless pan** (on at the start), the pointer goes to the
  other side of the canvas when a pan comes to an edge.
- **Mouse wheel**: **Zooms** (as at the start), or **Scrolls** the canvas
  up and down, with Shift to the sides. Then Ctrl and the wheel zoom.
- **Pointer**: **Crosshair over the canvas** shows two lines through the
  pointer. **Scroll at the edge while drawing** moves the canvas when you
  draw or drag and the pointer is at its edge.
- **Number fields**: with **Mouse wheel changes the value** (on at the
  start), the mouse wheel on a number field or a slider changes its value
  by one step for each notch.
- **Arrow key nudge** and **Shift + arrow nudge**: how far the arrow keys
  move the selection.
- **Keyboard**: **Change Shortcuts** opens the window of the keys (below).
- **Zoom in and out by**: the zoom step of Zoom in and Zoom out.

## Change the keys

**Help > Help > Change Shortcuts** gives a key to each command.

- Type a part of a name in the search field, click the key of the command,
  then push the new key. Esc changes nothing.
- If another command has the key, the program asks: **Use It Here** takes it
  from the other command. **Use These Keys** works only when each key has
  one command.
- The **×** takes the key off a command. The arrow gives the standard key
  back.
- Some keys do not change: Esc, Enter, Space, the arrow keys, the keys of the
  stitch cursor, F1, F6, and the keys of Cut, Copy and Paste. Ctrl and Alt
  together type a character on many keyboards, so they are not a shortcut.
- Cut, Copy and Paste can have one more key.
- A key with no Ctrl never works while you type in a field.
- **Save Set** keeps the keys with a name, so you can change between sets.
  **Save File** writes them to a file, and **Open File** shows the keys of a
  file, for example on another computer.

The tooltips, the menus and the help show your keys. Sketch mode has its own
keys: **Sketch > Constrain > Sketch Keys**.

## Files and backup

- **Machine files**: with **Recognize objects when a file opens** (off at
  the start), a machine file opens as running objects, satin columns and
  fills, not as stitch objects.
- **Open tabs**: with **Open them again at the next start** (on at the
  start), a quit keeps the open designs with their changes, and the next
  start opens them again.
- **Files**: with **Open in the program that runs** (on at the start), a
  file that you open while the program runs opens in a tab of it.
- **Automatic backup**: designs with changes go to a backup folder every
  1 to 60 minutes (2 at the start), or **off**. After a crash, the program offers to recover them.

## Editing

- **Paste (Ctrl+V)**: where Paste puts the copies (the same place, moved,
  the hoop center or the stitch cursor).
- **Duplicate offset**: how far right and down a duplicate goes.
- **Reshape**: **Show the handles of all nodes** (else only the selected
  node shows its handles).

## Checks and prices

**Warnings** has a switch for each warning of Design info. A warning with ⚠
is a danger for the machine or the design. When it is off, it does not count
any more, but it stays in the folded list **Switched off, but a danger** at
the end of the warnings. Stitches outside the hoop field are an error and
have no switch. The switches are also for the notes on what a machine file
does not have. The windows and the jobs that write or send files always tell
a danger, for example cut lines of a borer that are not in the file.

- **Density limit**: the number of layers of thread that the density map
  and Design info allow (5 at the start). Design info allows 3 layers
  more in free-standing lace and at puff objects: they are dense by
  design.
- **Fabric shows through** and **Thread height limit**: the limits of the
  two checks of [Checking](checking) with the same names (25 % and 1.2 mm
  at the start).
- **Top thread spool** and **Bobbin**: the length and the **price** of
  one, and the **Currency** (the text before the cost, for example $ or
  €). Design info and the worksheet then show the thread cost. A price of
  0 gives no cost.

## New versions

The program can look for a new version when it starts.

- **Check at the start**: at the start, and not more than one time each
  day, the program asks GitHub for the newest version. If a newer
  version exists, a window shows its version and its changes.
- **Check Now** (also **File > Check for Updates…** and **Help > Check
  for Updates**) looks at once.
- The check sends no data about you or your designs. The program does
  not download and does not install a new version: **Open Download
  Page** opens the page of the version in your browser, and you install
  it as before. Your settings and your designs stay.
- **Skip This Version** stops the notice for that version.
- The Windows installer and the first start ask if you want the check.
  With the check off, the program does not use the network.

The help keeps the questions that it has no answer for, at most 100, in
your settings on this computer. It does not send them. **Questions with No
Answer** in the Help window (**Help > Help**) shows the list, and you can
copy or clear it there.

## Settings in other places

- The machine times, the DST trims and the machine files: **Hoop > Machine Settings**. See
  [Machines and hoops](machines-and-hoops).
- The hoop placement and the auto start and end: **Hoop > Hoop Options**.
- The shaping options: **Artwork > Combine Shapes**.
- The files of Output design: the Output design window. See [Files and
  output](files-and-output).
