# Translations, help and lessons

This file has the notes of one area of the project. Translations, the help topics, the tutorials, the lessons and the pictures of the windows. The rules for all work and the index of all the notes are in `AGENTS.md` (ADR 0237).

## Translations

- Translations (ADR 0042): a new UI text goes through `crate::i18n::tr("…")`, or `crate::i18n::fill("… {} …", &[&v])` for values, then `UPDATE_LANG=1 cargo test -p emb-app i18n` makes `data/lang/template.toml` again; add the new texts to `data/lang/de.toml`, `es.toml` and `ja.toml` (a translation can drop a plural value with `{_}`); a label in a list gets `tr("…")` at its literal, and a name in a constant is shown with `tr(name)` and listed in `i18n::tests::engine_texts`; a button that the program paints or that has only an icon gets a screen reader name (`crate::a11y`).
- A message of an engine crate (an error, a warning, a label of a printed sheet) is `emb_geom::text::tr("…")` or `text::fill("… {} …", &[&v])` (a `thiserror` text: `#[error("{}", text::tr("…"))]`); names that are data (saved names, type names, labels that the code compares) stay English and are translated where they show (ADR 0083).

## Help topics

- Help topics are Markdown files in `docs/help` (in Simplified Technical English, built into the app by `emb-app/src/help.rs`); the topics of the ribbon tabs and of the keyboard are made from the ribbon, so a new command needs a clear tooltip.
- A new help file goes in `help::FILES`, with a `group` (start, tutorials, design, production, specialty, reference); a window with a help topic gets a row in `help::WINDOW_HELP`, so F1 over it opens the topic (ADR 0055); the name of the row is the id of the window, or its title if it has no id (a test checks it).
- A translated topic is a file of the same name in `docs/help/<code>/` (`build.rs` lists them); it keeps the blocks, links and code of the English topic (a test checks it), and a change of an English topic needs the same change in its translations (ADR 0084).

## Show Me, samples and other words (P19 Part 1)

- Show Me (ADR 0380, `show_me.rs`): a bold place or command name of a topic is a link that opens the tab and marks the button. The reason why a command cannot run comes from the same function as the tooltip of the gray button.
- Samples (ADR 0381, `try_it.rs`): `![text](sample:<name>)` is a picture that the program draws from a sample design (a line of its own, with **Try It**, or a cell of a table). It adds no bytes. A new stitch type gets a sample in `try_it::ALL` and its picture in the topic. `cargo test --release -p emb-app -- --ignored write_sample_pictures` writes all of them to `target/samples` to look at.
- A sample can be the start design of a tutorial too; a start design with nothing to select goes in `try_it::EMPTY`.
- A place of a button is `ribbon::command_rect(cmd)` (also `way_rect`, `file_item_rect`, `quick_rect`), not its text: two buttons, or a button and a tab, can have one text in a language or on a phone. `the_mark_is_on_the_command_and_not_on_a_thing_of_its_name` checks it.
- A step where the user types a text of their own ("for example `X`") has `any = true`; a test looks for it.
- A sample of Try It has no finding in Design Info (the tartan has its trims by design).
- The search of the help and `help_site/site.js` have the same steps for typing errors: change both.
- Sew-out Problem (ADR 0382, `doctor.rs`): a new problem gets its text, its checks and its causes outside the design. The checks use the settings of the fabric and Design Info; do not put other limits there.
- The words of the help search are in `data/help-words.toml` (ADR 0384): `stop`, `same` and `asks`. The key of `asks` is `topic#n`, where n counts all `##` and `###` headings: when a topic gets a new section, the keys after it move, and `the_first_answer_is_right` finds that. A new area of work gets a question in `help::tests::QUESTIONS`.
- The words of the command search are in `data/search-words.toml`. The topic `other-programs` has the usual words for a tool (never a word that only one maker uses); a test looks for each of them.
- Pictures of a topic that is not a tutorial come from `docs/help/scenes/<topic>.toml` (the steps of a step file, in a window of 1280 x 720; the area `screen` is the full window). `write_tutorial_pictures` makes them too.
- Lessons of users (ADR 0385, `lesson/shared.rs`): a new key of `steps::Step` needs its limit in `check_step`, and a new command that writes, sends or runs something must not be in `allowed`.

## The help as a website and a manual

- `cargo test --release -p emb-app -- --ignored write_help_site --nocapture` writes the site, the manuals and the movies to `target/help-site` (ADR 0387, 0388; `help_site/`, test code). `EMB_HELP_MOVIES=0` keeps the movies of before, `EMB_HELP_MOVIES=<code>` makes only the movies of a language (the CI has a computer for each), `EMB_TUTORIAL=<id>` makes one movie, `EMB_HELP_URL=https://…/` adds the addresses for search engines.
- `site.js` has the same search as `help.rs` (`tokens`, `stem`, `search`): change both together. With Node.js on the computer, the command asks the questions of the help test in both.
- The manual prints only the characters of the standard PDF fonts and Japanese. A new sign in a topic needs its text in `manual::printable` (`the_manual_can_print_the_help`).
- The site is at `https://k1ngnatsu.github.io/ShokujoDX/help/` (ADR 0397). `web.yml` makes it with `help-site.yml` and publishes it with the web version (a push to `trial/browser`; by hand with `practice`: a test that publishes nothing). `node tools/web-help.mjs` tests the two together: put the site in `target/web/help` first. A change of the help is on the web only after the next publication.

## Tutorials

- Tutorials (P19 Part 2, ADR 0162): the head of a tutorial has its card (`path` of `help::PATHS`, `time`, `level`, `before`); the Help window, the contents and the topic `help::TUTORIALS_ID` show the paths.
- A picture in the help is a line `![text](name)`: `docs/help/pictures/<name>.png` (the canvas, no text) or `docs/help/pictures/<code>/<name>.png` (a window, one for each language), built in by `build.rs`.
- A link `[text](sample:<name>)` opens a start design of `emb-app/src/samples.rs`.
- Each tutorial with steps has `docs/help/steps/<id>.toml`, which `tutorial_steps.rs` (test code) does in the whole program in the four languages (`each_tutorial_runs_in_each_language`, one test for each tutorial: commands by their English place, buttons by their English text, checks of the design, the pictures of the topic in its order).
- A change of a command, a button or a step changes the topic, its translations and the step file together; then make the pictures again (`cargo test --release -p emb-app -- --ignored write_tutorial_pictures`) and look at them.
- Each bold place with " > " in a tutorial must be a tab and panel, a command or a File menu item (`the_places_in_the_tutorials_are_in_the_program`).
- A step clicks canvas points in mm (`clicks`: `[x, y]` a corner, `[x, y, 1]` a curve point), types (`type`), sets the field after a label (`set`) or the list item after a label (`choose`, through the search field of a long list), clicks a text field by its hint (`field`), opens a part that folds only if it is folded (`unfold`: a click on a part that is open folds it) or adds a font file as a font of the computer (`font_file`); a start picture is drawn in `samples.rs` from the same points that the steps click; each tutorial is a test of its own, so `cargo test -p emb-app custom_font` runs the tests of one (`EMB_TUTORIAL=<id>` makes the pictures of one tutorial).
- Steps do not write files in the folders of the user (no font conversion, no saved correction).
- `dock::docked` stacks the windows of each egui pass, not of each frame (a frame can have two passes).
- The tutorial steps scroll a long list with the mouse wheel (`choose`); a step must not show the Clipart tab (it writes the built-in clipart into the folder of the user).
- A button of a step that is not in a window or a menu is found on the ribbon. So a renamed menu item can click the ribbon button of the same name: give such a step an `expect` (`on = "View > Show > Thread Look"`).
- The message near the canvas (`toast.rs`) is not a window for the lessons and the pictures (`steps::windows`).
- Do not build the program while `write_tutorial_pictures` runs: the build reads the same picture files.
- A step clicks a command under the arrow of a drop-down button through `ribbon::MORE_KEY`.

## Lessons

- Lessons (P19 Part 2 Milestone 6, ADR 0177): each tutorial is a lesson in the program (`lesson.rs`, the **Lesson** window).
- The step model, the checks and the search for widgets are program code in `steps.rs` (the lessons and `tutorial_steps.rs` share them); a step with `item = ["<## heading>", n]` starts a stage that shows that numbered item of the topic (0: the whole section) and the items after it; a step with only `item` is a stage to read; each numbered item before "If it does not look right" is in a stage; `test_only = true` marks a step that the topic does not ask for (an Esc that closes a menu).
- The lesson finds widgets through the screen reader tree (the plugin `lesson::Eyes`, on while a lesson shows) and the places of the ribbon buttons (`ribbon::RECORD`, `ribbon::button_rect`), not in the lesson and Help windows; its checks leave out stitches, trims, size and warnings (`Expect::misses` with `exact` false).
- The tests `the_places_in_the_topics_are_in_the_program` and `the_places_in_the_texts_are_in_the_program` check each place of the ribbon ("Hoop > Machine and Hoop") in the topics and in the texts, in each language. When a command moves, they name the texts to correct.
- A new step file needs its markers; `each_lesson_follows_its_steps` checks that the lesson marks what each step clicks and sees each step done.
- A lesson helps the user (ADR 0256): `lesson/eyes.rs` moves clicks to the marks, `lesson/mend.rs` keeps the place of each step for **◀ Back** and **Put It Right**, and `lesson/auto.rs` is **Do It for Me**. A new window that a step opens goes in `windows!` in `mend.rs`.
- A lesson on a slow computer: while the program works (`mend::busy`), a design that is not ready is not a mistake, and **Do It for Me** waits a moment after the work, because the window can change its height. The test is `a_slow_preview_is_not_a_mistake`; `wizard::slow` makes the previews slow. CI runs the tests in debug, on slow computers: a test that passes only in release here can fail there.
- `lesson/keep.rs` keeps the settings of the user during a lesson and gives them back; a new setting that a lesson changes goes in `BeforeLesson` (or `MachineBefore`). A lesson may change only a design that it made (`Lesson::own`). `any = true` in a step takes the value of the user; `machine_back = true` at the top of a step file is for a lesson that changes the machine.
- The step keys `panel` and `part` name the ribbon panel (or the part of a window) that a field is in, so the lesson can mark the way to it when it is folded. A `test_only` step is not for the user: do not put a step there that the next step needs (a window to close).
- The tests of the lessons have users that are not perfect (`clumsy_*`, `each_lesson_comes_along`, `each_lesson_puts_it_right`, `each_lesson_does_itself` and `…_on_a_phone`). `EMB_LESSON_SLIPS=all` tries each lesson with all kinds of mistakes (4 minutes); `EMB_LESSON_SHOTS=<folder>` writes a picture of a lesson that stops.
- `dock::put_under` puts a window under the lesson when it covers the full canvas; `ribbon::folded_popup` is the open popup of a folded panel.
- Each topic of the Help window has its own scroll place: a topic with no mark opens at its start, and **◀ Back** shows the place where the user was.
- The place of a stopped lesson is `Settings::lessons`; a help link `lesson:<id>` starts one.

## Pictures of the windows and the help

- The pictures of the help and of the windows are written with `pictures::write_png` (no alpha channel where no pixel is see-through, the best compression; `write_help_pictures_smaller` writes the help pictures again with no change of a pixel).
- Pictures of the windows (ADR 0110): `cargo test --release -p emb-app -- --ignored write_window_pictures --nocapture` draws each ribbon tab, panel and command window in the four languages with no screen (`emb-app/src/pictures.rs`, test code only; `EmbApp::draw` is one frame of the program) and writes `target/window-pictures/index.html` and `report.txt`.
- Run it after a change of a window or of the translations, and look at the pictures (`EMB_PICTURES_ONLY=word` makes a part of them); `changed.txt` lists the pictures that changed since the run before (the hashes of the pictures are in `hashes.txt`), so look at these first.
- A window that no ribbon command opens needs a scene in `pictures::scenes`.
- A name that is data (a fabric, a design with no name) shows through `tr`, and built-in names go in `i18n::tests::engine_texts`.

## Japanese text on sheets

- Japanese text (ADR 0111): the PDF writer (`emb_render::pdf`) prints wide characters (`page::wide`) in a standard Japanese font that is not embedded, part by part with the Latin text; `page::text_width_mm` and `page::wrap` count a wide character as two and break lines at it, so measure and wrap sheet text with them.
- Each Japanese font of the computer (`icons::CJK_FONTS`) has a vertical correction from the pictures of the windows; a font that is not checked has 0.
