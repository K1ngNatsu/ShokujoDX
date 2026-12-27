# Production and shop tools

This file has the notes of one area of the project. Production numbers, quotes, orders, thread stock and test swatches. The rules for all work and the index of all the notes are in `CLAUDE.md` (ADR 0237).

## Production numbers

- The density map is `emb_render::density` (layers of thread, ADR 0044) and the thread use `emb_model::thread_use`; `emb_cli::summary` makes the golden snapshots, so new numbers go in `emb_cli::production`.

## Quotes, orders and thread stock

- Quotes and run times (ADR 0064) are `emb_model::quote` (`quote`, `run_time`; money in cents with `cents` and `money_text`); price lists are `Settings::price_lists`, the heads and hooping times are in `SewTimes`; the window is `quote.rs`.
- Order details (ADR 0065) are `Design::order` (`emb_model::order::OrderInfo`); change them with `AppState::set_order` (one undo step for each field); the window is `order.rs`; the sheets show `SheetData::order`, and the barcode uses `SheetData::barcode_text`.
- The lists and the notes of a sheet go on to a next page with `emb_render::page::Flow` (`line` for each line, `room` for a part that stays together): `approval`, `quote_sheet`, `hooping_sheet::overview` and the key of the cross stitch chart return all their pages, and the lines to sign are on the last one. Do not cut a list at the end of a page.
- Thread stock (ADR 0066) is `Settings::thread_stock` (`emb_model::stock`); the threads in stock are also the chart `stock::STOCK_CHART`, last in `AppState::charts` (`refresh_stock_chart` after a change of the stock), so color matching takes the chart that shows (`AppState::chart`); the window is `stock.rs`.

## Test swatches

- Test swatches (Milestone 3, ADR 0170) are `emb_letter::swatch` (`SwatchSetting::value_in` and `set`: a new setting for swatches needs both, for each kind that has it; labels in `sheet::LABEL_FONT`, Soft Round, at `sheet::label_height`), the window `test_swatches.rs` (a new design tab) and `emb-cli swatch`; labels use `Units::fmt_fine`.
- The settings of P25 in the swatches (ADR 0263) are `SwatchSetting::ALL[8..]`, with their own `set_p25`; `SwatchSetting::unit` is the unit in the window and in the labels. A new one needs a name in the four languages, start values in `test_swatches.rs`, and a line in the texts of `emb-cli swatch` and of the MCP tool.
