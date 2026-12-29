# Production and shop tools

This file has the notes of one area of the project. Production numbers, quotes, orders, thread stock and test swatches. The rules for all work and the index of all the notes are in `AGENTS.md` (ADR 0237).

## Production numbers

- The density map is `emb_render::density` (layers of thread, ADR 0044) and the thread use `emb_model::thread_use`; `emb_cli::summary` makes the golden snapshots, so new numbers go in `emb_cli::production`.

## Quotes, orders and thread stock

- Quotes and run times (ADR 0064) are `emb_model::quote` (`quote`, `run_time`; money in cents with `cents` and `money_text`); price lists are `Settings::price_lists`, the heads and hooping times are in `SewTimes`; the window is `quote.rs`.
- Order details (ADR 0065) are `Design::order` (`emb_model::order::OrderInfo`); change them with `AppState::set_order` (one undo step for each field); the window is `order.rs`; the sheets show `SheetData::order`, and the barcode uses `SheetData::barcode_text`.
- P28 (ADR 0270): the name of a color block is `Thread::part`; the status and the tags are `Design::status` and `Design::tags` (`AppState::set_status_and_tags`). The table of colors and sizes is `OrderInfo::colors`; `OrderInfo::cleaned` writes its sums in `sizes`, `quantity` and `garment_color`, so other code reads only these. A new column of the CSV goes in `sheet::CSV_MORE`, not in `csv_header`. The pictures of the shop windows and sheets are the scenes with "shop" in their names.
- Report settings (ADR 0271): `Settings::report` is an `emb_render::report::ReportSettings`; `report::Report` has them with the logo picture. A sheet with a header uses `sheet::first_header`; each other sheet (templates, hoopings, chart, catalog) gets the name of the company with `Report::stamp`. A new part of a sheet that the user can leave out is a `report::Section`. The logo is a copy in the settings folder (`report/`), read one time (`AppState::refresh_logo`). `emb-cli` has no report settings.
- Colorway sheet and color films (ADR 0272) are `emb_render::color_sheets` (`colorways`, `films`). `output::SheetKind` is the list of sheets of Print Preview; `Colorway::no_sheet` leaves a colorway out.
- Output names and saved profiles (ADR 0275) are `output_names.rs`: `output_name` makes each name, `AppState::take_output_numbers` uses up running numbers when a job goes in the queue (call it one time for each job; Run again keeps the numbers). A part of the design (ADR 0276) is `parts.rs`: `design_part` gives the design and its plan; an output of a part writes no project. Save Picture is `save_picture.rs`; it works in view coordinates.
- Output files (ADR 0275) are written by `output_files.rs` only: `make_files` makes the bytes, and `Names::write` with a `Claim` finds a free name and writes them (`put_files`). `Ledger` (`AppState::output_files`) is the list of the files of each design. A new file kind of Output Design goes in `make_files` and in `planned_files` (a test compares them). `write_files` is for tests.
- The thread use takes a `thread_use::Sewing` (the thickness of the fabric and the part of the bobbin thread; `Catalogs::sewing`); the parts of the user are `Settings::bobbin_shares` (ADR 0278). Compare Machines is `compare_machines.rs`. Thread charts of the user (ADR 0277) are `thread_charts.rs`: one CSV file for each chart in the folder of the imported charts, written by `save_my_chart`; the file format is `ThreadChart::to_csv` and `parse_csv`.
- The probe of the audit of P28 is `p28_probe.rs`: long and Japanese texts on all the sheets. A new sheet or a new field of the order goes in it.
- The lists and the notes of a sheet go on to a next page with `emb_render::page::Flow` (`line` for each line, `room` for a part that stays together): `approval`, `quote_sheet`, `hooping_sheet::overview` and the key of the cross stitch chart return all their pages, and the lines to sign are on the last one. Do not cut a list at the end of a page.
- Thread stock (ADR 0066) is `Settings::thread_stock` (`emb_model::stock`); the threads in stock are also the chart `stock::STOCK_CHART`, last in `AppState::charts` (`refresh_stock_chart` after a change of the stock), so color matching takes the chart that shows (`AppState::chart`); the window is `stock.rs`.

## Test swatches

- Test swatches (Milestone 3, ADR 0170) are `emb_letter::swatch` (`SwatchSetting::value_in` and `set`: a new setting for swatches needs both, for each kind that has it; labels in `sheet::LABEL_FONT`, Soft Round, at `sheet::label_height`), the window `test_swatches.rs` (a new design tab) and `emb-cli swatch`; labels use `Units::fmt_fine`.
- The settings of P25 in the swatches (ADR 0263) are `SwatchSetting::ALL[8..]`, with their own `set_p25`; `SwatchSetting::unit` is the unit in the window and in the labels. A new one needs a name in the four languages, start values in `test_swatches.rs`, and a line in the texts of `emb-cli swatch` and of the MCP tool.
