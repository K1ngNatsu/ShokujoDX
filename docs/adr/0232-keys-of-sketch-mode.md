# ADR 0232: Keys of sketch mode

Date: 2026-12-15 · Status: Accepted (the owner's request of 2026-12-15).
Adds to ADR 0071.

## Context

The owner asked for keys that choose the sketch commands, and that do
nothing out of sketch mode, where some letters have other jobs (H and V
mirror the selection).

## Decision

1. **One letter or digit for a command of the Sketch tab**
   (`emb-app/src/sketch/keys.rs`). `sketch::handle_keys` runs before the
   keys of the program (ADR 0071); it takes the key of a command and runs
   the command as its button does (`AppState::run`, so Space runs it
   again). A key with Ctrl or Command is not a sketch key. A text field
   with the focus takes its keys first. Out of sketch mode the keys of
   the program are as before.
2. **The defaults** are the first letter of the command where it is
   free: L Line, R Rectangle, C Circle, A Three-Point Arc, G Polygon,
   P Point, D Dimension, H Horizontal, V Vertical, T Trim, E Extend,
   F Fillet, O Offset, M Move, X Construction (`keys::DEFAULTS`).
3. **The user's keys.** Sketch Keys (Sketch tab, Constrain panel) opens a
   window with a field for each command (`keys::KEYED`, with an id that
   stays the same in the settings). `Settings::sketch_keys` keeps the
   keys by these ids; `None` is the defaults, and Default Keys goes back
   to them. A key that two commands have goes to the first in the list,
   and the window shows it.
4. **Where they show.** The tooltip of a button of the Sketch tab shows
   its key (`keys::publish` keeps the keys for the frame; `Cmd::keys`
   reads them), and the Keyboard Shortcuts topic has a part for sketch
   mode.

## Consequences

- A command of the Sketch tab needs an id in `keys::KEYED` (a test
  checks it).
- The defaults are our own choice (rule 3; the P14 plan does not copy
  the keys of a CAD program).

## Audit (2026-12-15)

- Only a plain key press is a sketch key: a key with Shift, Alt, Ctrl or
  Command is not (Alt+V is the Hide of the program), and a key that
  repeats while it is held runs nothing (X switched Construction on
  each repeat). All the sketch keys of a frame run, in their order
  (`keys::take`).
- No sketch key runs while a mouse button is down, and a change of the
  tool ends the drags of the tool before (a key in a drag left the drag
  behind).
- A dialog that asks (save changes, a notice, Export) takes the keys
  before sketch mode.
- In sketch mode, a key of a sketch command is not the light key of
  ADR 0129 (L is Line; it does not move the light).
- The Help window makes its topics again when the sketch keys change.
- Test: `sketch_keys_need_a_plain_key_press`.
