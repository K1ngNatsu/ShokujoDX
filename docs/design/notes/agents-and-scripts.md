# Scripts and agents

This file has the notes of one area of the project. Rhai scripts and agents through MCP. The rules for all work and the index of all the notes are in `CLAUDE.md` (ADR 0237).

## Scripts

- Scripts (ADR 0067) are Rhai in the engine crate `emb-script` (`run` on a copy; the app applies the result with one edit); a new script function goes in `emb_script::register` and in `docs/help/scripts.md`; the sample scripts are `data/scripts` (`emb_script::SAMPLES`); the window is `scripts.rs`.
- Limits of a script (ADR 0251): it runs in a thread with a stack of 256 MB (Rhai can use more than the stack of the app before its own limit of the depth), with no modules, no `sleep` and no `curry`. `Limits` has the number of operations. The checks of the size are after each command that adds threads, names or notes.

## Agents through MCP

- Agents through MCP (Milestone 9, ADR 0176): `emb-cli mcp` is `emb_cli::mcp` (one design in a `Document`; a new tool is a `Tool` in `TOOLS` with its `Param`s, and each change goes through `Session::change`, one undo step; nothing but messages on standard output); `show` starts the program next to `emb-cli` (`SHOKUJODX_PROGRAM` in tests); the program asks about a file of a tab that another program saved (`file_watch.rs`, `AppState::file_known` after each open and save of a project; a new time with the same contents is not a change, P24 Milestone 1); `emb-cli` is in each package. A tool does not write over a project that the agent did not open or save, and `show` writes a copy (ADR 0250).
- The session keeps a hash of its project file (`Session::note_file`). `save_design`, `show` and `export` do not write over a file that changed after that (the user saved it in the program), and `export` not over a project file of another design; `overwrite: true` does it.
- A tool that changes the design gets the document of before back if it stops with a fault. `check_design` says when the hoop or the machine is one of the user's own (My Hoops, My Machines): the server does not read the settings of the program.
- A setting that has a range or that only some types use gets its check in `mcp::wrong_setting`: `set_settings` says what is allowed. (A setting of the model is known by itself: `is_setting` tries it with values of other kinds.)
