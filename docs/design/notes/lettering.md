# Lettering

This file has the notes of one area of the project. Lettering objects: the Lettering window, styles, text shaping, the layout, joints, knockout and monograms. The rules for all work and the index of all the notes are in `AGENTS.md` (ADR 0237).

## Lettering window

- The Lettering window changes the design while it is open (`AppState::preview_lettering`, one merged undo step; Cancel takes it back), and the font lists draw each name in its font (`FontLibrary::sample`, a few new samples per frame) (ADR 0090).

- A change of the font (also Bold and Italic), of the height, of the letter spacing or of the kerning keeps the middle of the letters in its place (ADR 0249: `Lettering::middle`, `Lettering::keep_middle`; `lettering::keeps_middle` says which changes, and `lettering::move_ends` moves the start and end points). A new place that changes these settings of lettering must keep the middle too. A new text keeps the start of the text; an arc, a circle or a line does not move.

## Styles

- Lettering styles (ADR 0098): `Lettering::bold`, `italic` (made styles in `emb_letter::style`; the Style buttons use a face of the family first, `lettering::styled_face`), `underline` (a `Letter` with no text) and `direction` (`TextDirection`; stacked layout in `emb_letter::layout::stacked`).

## Text shaping

- Text shaping (ADR 0114): `emb_letter::shape::shape_line` shapes a line with `unicode-bidi` (runs and directions) and `harfrust` (glyphs; a port of HarfBuzz, no C code).
- A source of letters that shapes (`LetterSource::shape`: TrueType and OpenType fonts, not embroidery fonts) gives the layout its glyphs; one `Letter` is one cluster (a ligature, a conjunct, a base with its marks: `Letter::text` can have more than one character, and `Letter::index` is the index of its first character), and the letters of a line are in the order of the text (text from right to left sews from its right end).
- `Lettering::missing_characters` lists the characters that the font does not have.
- The bundled fonts for Arabic and Devanagari are `bundled::ARABIC` (Tajawal Bold) and `bundled::DEVANAGARI` (Poppins Bold); `icons::install_with` adds them to the fonts of the screen.
- `cargo run -p emb-letter --example shape_text` prints the glyphs of a text.
- After a new version of `harfrust` or of a bundled font, the test `the_test_texts_give_the_glyphs_of_the_reference` shows a change of a glyph: look at the sewn words before you write the new glyphs down.
- The text of lettering is put in the composed form (NFC, crate `unicode-normalization`) for the search of a letter: a text from macOS has its accents as marks of their own.

## Layout and stitches

- In Auto, the layout chooses one stitch for the columns of the text (ADR 0142, 0143: `glyph::auto_stitches` from the typical width between the two sides of the columns, `glyph::column_width`, not `Strokes::max_width`, which is the size of a junction: satin up to `AUTO_MAX_SATIN_MM`, 12 mm, with the auto split of 7 mm, else tatami columns); the sources give satin columns, and `Lettering::apply_params` keeps a tatami column of Auto (a new place that sets the satin settings of letter parts must keep it too).
- The layout gives the source the size of a letter in the design for the choice of columns or fills: the scale of its edit and `Envelope::max_stretch` (ADR 0181); the Auto stitch of the columns of TrueType lettering is chosen after the envelope.
- A column that the Auto stitch of the layout makes a run is a stroke (`PartTuning::stroke`): the stitch engine does not mark it as travel in a fixed letter (ADR 0211), and its first point goes to the needle where the part before it ends (a travel run's first point is taken out; ADR 0212).

## Japanese, Chinese and Korean text

- The height of new lettering with Japanese, Chinese or Korean characters is the height of those characters (ADR 0145: `Lettering::character_height`, `layout::height_unit`, `LetterSource::character_height`; a saved design keeps its size), a column of a TrueType letter narrower than 0.8 mm sews as a run in Auto (`glyph::thin_run`), and `LetterSource::text_size_range` gives the size range of such text.

## Joints of letters

- Less thread at the joints of letters (ADR 0163): the underlay of a column goes at even steps along it (`Column::even_pairs`; the top stitches keep a needle point at each rung that is one stitch spacing or more from the next and where pivots start or end (a fan of pivots on one side is one part; a part whose pairs cross keeps the pairs of `Column::pairs`), `Column::sewn_pairs`, ADR 0219, so rungs closer than the stitches do not make a column dense; `Column::pairs` has a pair at each rung and is a measure); in a lettering object a satin part sews no underlay where another satin or fill part of the same letter lies (and `satin::JOINT_MARGIN_MM` round it; `satin::satin_on`, `LetterSewer::parts`), with walks so no long stitch comes of it (`satin::walk_to`; the walks of the underlay stay in the column and go the short way round a ring, `satin::Way`, ADR 0222); a lock stitch is at least the shortest stitch of the machine (`Builder::min_lock`); new lettering and monograms get `Design::fabric_change`.
- `monogram::tests::the_monogram_templates_sew_with_no_warning` checks the templates (also on towel).
- A puff column of a letter sews no end stitches at an end that lies in a part of the letter sewn before it (`satin::satin_on` gets `before`, `LetterSewer::parts` marks the sewn parts; ADR 0165).

## Knockout

- Lettering knockout (ADR 0093): with `Lettering::knockout` set, all the objects that sew after the lettering and sew an area (`knockout::cuts_lettering`) cut it; `Design::settle_knockouts` (run by `Document` after each edit) makes its area, and `emb_stitch::knockout` cuts the letters when they sew (satins stay satins); Flatten and Remove Overlaps use lettering through `shaping::cut_area_of`.

## Monograms and envelopes

- The oval envelope uses the middle `envelope::OVAL_ARC` of an ellipse (no vertical ends), and the oval and diamond monogram styles make the text smaller so that the middle initial is `MonogramSpec::height_mm` high (`monogram::fit_envelope`, ADR 0164).
- Monograms (ADR 0344): a spec with the default values must give the same stitches and the same text in the file. An ornament from objects keeps its objects in the spec (`MAX_ORNAMENT_PARTS`).
- Name sheets (`teamnames::layout_pages`, ADR 0345): one part for each hooping, with a `HoopingLayout` that has a split line between the parts. The library of teams is `teams.rs` in the app: names of people, so not in asset packages.
- A name of a file from data of the user goes through `teamnames::file_part` (app).
- Keyboard designs (ADR 0346): the baseline of a key is the place of its objects, not a field.
- Team names (`emb_letter::teamnames`): a name over the width limit is made smaller from the full height of its column (`TeamColumn::shown_height_mm`, `full_height`), so a short name after a long one has the full height again. The threads of letters go to a name by their places (`Lettering::take_threads_by_place`, ADR 0297); the other edits only to the same letter.

## Control of lettering (P27)

- Text with no setting of P27 has the letters, the file and the stitches of v0.9.0 to the bit: `crates/emb-cli/tests/p27_old_designs.rs` (make the file of hashes with the commit before your change, then compare). The probe of the audit is `random_settings_together_are_right` in `p27_probe.rs`: a new setting of lettering goes in its `random_lettering`.
- The places for a new setting: the field with a serde default that is not written, `project::out_of_range`, `Lettering::scale` lengths, `multi_props::LETTERING` (several texts), `LEFT_OUT` in `mcp.rs`, `letter_control::changes_*` (does it need a new layout?).
- The size of a line is `layout::Look` (height, width, space), not `Lettering::height_mm`: a fit and a badge change it for each line, and `Lettering::lines` has the result for the size warnings (ADR 0292, 0293).
- The other routes (ADR 0294): `layout::other_routes` and `turned.rs` run only for lines that sew against their script or join along the baseline. Ask a source for `parts` before `fixed`: a font file knows only then if the letter has a route (the audit of P27).
- Column types that are not a full satin (`object::is_open`) have no travel under them, because it shows (ADR 0295).
- Flourishes, like the underline, are letters with no text (ADR 0296). A place that counts or colors letters must leave out letters with an empty text.
- The space between letters comes from `gaps::Edges` (ADR 0298), not from the advance: use it for each new way to move letters nearer. The test `p27_spacing.rs` looks for letters that lie on each other.
- What a lettering sews, in its order, is `emb_stitch::object::sewn_parts` (Ink/Stitch, Break Apart). Do not walk `Lettering::parts` for an output.
- For the order of colors, use `DesignObject::first_thread` and `last_thread`, not `thread` and not `threads().last()` (that list has each thread one time).
- A new setting that an older program refuses or drops with no word goes in `Lettering::needs_version_2` (ADR 0298).
- Threads of letters (ADR 0297): `Lettering::thread_of` gives the thread of a part, `Lettering::color_blocks` the order of the colors. All code that needs the threads of an object uses `DesignObject::threads`. A new thread field of lettering goes in `named_threads` and `named_threads_mut`.
