# ADR 0310: Keyboard shortcuts of the user

Date: 2026-12-27 · Status: Accepted (P30 Milestone 1). It adds to ADR 0010
(the commands) and ADR 0232 (the keys of sketch mode, which stay as they
are).

## Context

Only 30 commands had a key, and the keys were constants in the code. Users
of other programs know other keys, keyboards of other countries have other
signs, and a person who does one command 200 times each day wants a key for
it.

## Decision

- **One table** (`emb-app/src/shortcuts.rs`): each command of the ribbon and
  of the File menu (`shortcuts::commands`) can have a key. The keys, the
  tooltips, the menus, the messages and the help all take the key from it.
- **The id of a command** in the settings and in files is its name in the
  code (`Cmd` as text). `shortcut_ids.txt` has the ids of all versions; a
  test fails when one goes, so a new name in the code cannot take the key of
  a user away with no word.
- **The settings keep only the changes** (`Settings::shortcuts`): a settings
  file of a user with the standard keys does not change, and a new standard
  key of a later version comes to each user. A key that does not read, or
  that the computer needs, gives the standard key of the command.
- **The text of a key** in files is English ("Ctrl+Shift+D"). Ctrl means Cmd
  on macOS. On the screen the keys have the names of the keyboard of the
  language (Strg, Umschalt, Entf), as in the help.
- **Other keyboards**: a shortcut is the sign that the key types, as egui
  gives it (for a key with no such sign, for example Ü, the place of the key
  on a US keyboard). The window takes a key by a push, so the user gives what
  their keyboard has.
- **One key is one command.** A push with one more modifier than the key of a
  command is another key: with no command of its own, it does nothing.
  (Before, Ctrl+Shift+J did Join. With keys that a user can move, that ran the
  wrong command: with Save As on F12, Ctrl+Shift+S wrote over the file.) Only
  Shift is free, and only for the signs that some keyboards type with Shift
  and others without it: `+`, `=`, `:`, `?`, `!`, `|`. `{` and Shift+`[` are
  one key, and so are `}` and Shift+`]`. There is no command whose key is
  such a sign with a Shift that counts, so no other command can run.
- **Refused keys**: Ctrl with Alt (this is AltGr on Windows),
  the keys of the canvas and of the windows (Esc, Enter, Space, Tab, the
  arrow keys, Page Up and Down, comma and period), F1 and F6, Cut, Copy and
  Paste (they come as events of the clipboard and always work), the text size
  and the keys of the system.
- **A key never fires while the user types**: a field that has the keyboard
  takes all keys. Find a Command works from a field only with Ctrl or with a
  function key. The text of a key that ran a command goes too, so a field
  that opens does not get it.
- **AltGr** types @, €, [ and more on many keyboards. The window layer
  (winit) does not say Ctrl+Alt for it: on Windows it takes both away, so
  AltGr+Q comes as a plain Q and then the text "@". A push is a sign of AltGr
  when the right Alt key is down and no Alt modifier is there, or when a
  letter key types a sign that is no letter. Such a push runs nothing, and the
  window does not keep it. A letter of another alphabet (Q types "й") is a
  normal key.
- **Cut, Copy and Paste** can have one more key. Ctrl+X, Ctrl+C and Ctrl+V come
  as events of the clipboard and always work. A key of the user for Paste asks
  the window for the text of the clipboard; if none comes, the program takes a
  picture, or its own objects.
- **Delete and Select All** have their key also in the Reshape tool and in
  sketch mode, where they act on the nodes and on the parts of the sketch.
- **Reset to defaults** in the options keeps the keys and the sets. The window
  of the shortcuts has its own button for the standard keys.
- **The draw tools come first**: digits are a length while the user draws,
  and B and Delete act on the selected nodes in the Reshape tool.
- **Clashes**: the window is a draft. A push of a key that has a command asks
  first (**Use It Here** or **Keep It There**), and **Use These Keys** and
  **Save Set** are off while two commands have the same key (a file or a hand
  can make that). If such settings come from outside, the key of the user
  comes before a standard key, then the first command of the ribbon.
- **Sets** have a name in the settings and go through `.embkeys` files (JSON).
  A file that is not one, or that a newer version of the program wrote (the
  field `version`), changes nothing.
- **The help**: a key in a topic is a link, `[Ctrl+S](key:Save)`. It reads
  well as plain Markdown, and the program puts the key of now in its place. A
  command with no key shows its place ("File > Save").
- **The kiosk** of a shop has no keys of the user. The locked kiosk does not
  call `handle_shortcuts` at all.

## Consequences

- A new command is in the window by itself. Its id goes in
  `shortcut_ids.txt` (a test says how).
- A text that names a key takes it from `shortcuts::said`, and a topic takes
  a `key:` link. A menu item of a command is `shortcuts::item`.
- A new key of the canvas or of a window goes in `shortcuts::refused`.
