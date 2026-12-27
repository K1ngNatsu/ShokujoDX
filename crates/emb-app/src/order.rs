//! The Order Details window (Output > Orders, P13 Milestone 2): the
//! customer, the order number, the garment, the sizes, the placement, the
//! due date and the notes of the order of the design. The worksheet, the
//! approval sheet, the quote and the design properties CSV show them. The
//! engine work is in `emb_model::order`.

use eframe::egui;
use emb_model::order::{ColorCount, DesignStatus, MAX_COLORS, MAX_FIELD_CHARS, MAX_SIZES, OrderInfo, SizeCount};
use emb_model::quote::MAX_QUANTITY;

use crate::app::AppState;
use crate::i18n::{fill, tr};

/// The usual sizes of garments, for Add Usual Sizes.
pub const USUAL_SIZES: [&str; 6] = ["XS", "S", "M", "L", "XL", "XXL"];

/// True if `s` is a date as `YYYY-MM-DD`.
fn is_date(s: &str) -> bool {
    chrono::NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").is_ok()
}

/// The places of the product of the design, and of all products (each name
/// once), for the placement menu.
fn placements(st: &AppState) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = Vec::new();
    let first = st.doc.design().product.as_ref().map(|v| v.kind);
    for kind in first.into_iter().chain(emb_model::ProductKind::ALL) {
        for p in kind.placements() {
            if !names.contains(&p.name) {
                names.push(p.name);
            }
        }
    }
    names
}

/// A row of a grid with a text field. `true` when the field lost the focus.
pub fn text_row(ui: &mut egui::Ui, label: &str, v: &mut String, hint: &str) -> bool {
    ui.label(label);
    let r = text_field(ui, v, hint);
    ui.end_row();
    r.lost_focus()
}

/// The text field of a row.
pub fn text_field(ui: &mut egui::Ui, v: &mut String, hint: &str) -> egui::Response {
    // A longer text of a file stays.
    let limit = MAX_FIELD_CHARS.max(v.chars().count());
    ui.add(
        egui::TextEdit::singleline(v)
            .hint_text(hint)
            .char_limit(limit)
            .desired_width(220.0),
    )
}

/// A row of a grid with a date field and the button Today. `true` when the
/// change is complete.
pub fn date_row(ui: &mut egui::Ui, label: &str, v: &mut String) -> bool {
    ui.label(label);
    let end = ui.horizontal(|ui| date_field(ui, v, "YYYY-MM-DD")).inner;
    ui.end_row();
    end
}

/// The date field of a row, in a horizontal part.
pub fn date_field(ui: &mut egui::Ui, v: &mut String, hint: &str) -> bool {
    let limit = MAX_FIELD_CHARS.max(v.chars().count());
    let r = ui.add(
        egui::TextEdit::singleline(v)
            .hint_text(hint)
            .char_limit(limit)
            .desired_width(100.0),
    );
    let mut end = r.lost_focus();
    if ui.small_button(tr("Today")).clicked() {
        *v = crate::output::today();
        end = true;
    }
    if !v.trim().is_empty() && !is_date(v) {
        ui.colored_label(egui::Color32::from_rgb(230, 150, 20), tr("Not a date as YYYY-MM-DD."));
    }
    end
}

/// The list of the status of a design.
pub fn status_list(ui: &mut egui::Ui, id: &str, status: &mut Option<DesignStatus>) {
    let name = |s: Option<DesignStatus>| s.map_or(tr("Not set"), |s| tr(s.label()));
    egui::ComboBox::from_id_salt(id)
        .selected_text(name(*status))
        .show_ui(ui, |ui| {
            for s in std::iter::once(None).chain(DesignStatus::ALL.map(Some)) {
                ui.selectable_value(status, s, name(s));
            }
        });
}

/// The sizes and their pieces, one in each row. `true` at the end of a
/// change.
fn sizes_ui(ui: &mut egui::Ui, o: &mut OrderInfo) -> bool {
    let mut end = false;
    let mut remove = None;
    egui::Grid::new("order_sizes")
        .num_columns(3)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            for (i, s) in o.sizes.iter_mut().enumerate() {
                let r = ui.add(egui::TextEdit::singleline(&mut s.size).desired_width(60.0));
                end |= r.lost_focus();
                let count = s.count;
                let r = ui.add(
                    crate::workspace::drag(&mut s.count)
                        .range(0..=MAX_QUANTITY)
                        .clamp_existing_to_range(false)
                        .suffix(crate::kit::pieces(count)),
                );
                end |= r.lost_focus() || r.drag_stopped();
                if crate::a11y::named(ui.small_button(egui_phosphor::regular::X), tr("Remove the size")).clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    if let Some(i) = remove {
        o.remove_size(i);
        end = true;
    }
    end
}

/// The table of garment colors and sizes (P28 Milestone 1). `true` at the
/// end of a change.
fn table_ui(ui: &mut egui::Ui, o: &mut OrderInfo) -> bool {
    let mut end = false;
    let (mut no_size, mut no_color) = (None, None);
    egui::ScrollArea::horizontal().id_salt("order_table").show(ui, |ui| {
        egui::Grid::new("order_table").spacing([6.0, 4.0]).show(ui, |ui| {
            ui.label(tr("Garment color"));
            for (i, s) in o.sizes.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let r = ui.add(egui::TextEdit::singleline(&mut s.size).desired_width(34.0));
                    end |= r.lost_focus();
                    if crate::a11y::named(ui.small_button(egui_phosphor::regular::X), tr("Remove the size")).clicked() {
                        no_size = Some(i);
                    }
                });
            }
            ui.strong(tr("Total"));
            ui.end_row();
            let n = o.sizes.len().max(1);
            for (i, c) in o.colors.iter_mut().enumerate() {
                c.counts.resize(n, 0);
                let r = ui.add(
                    egui::TextEdit::singleline(&mut c.color)
                        .char_limit(MAX_FIELD_CHARS)
                        .desired_width(110.0),
                );
                end |= r.lost_focus();
                for v in &mut c.counts {
                    let r = ui.add(
                        crate::workspace::drag(v)
                            .range(0..=MAX_QUANTITY)
                            .clamp_existing_to_range(false),
                    );
                    end |= r.lost_focus() || r.drag_stopped();
                }
                if !o.sizes.is_empty() {
                    ui.label(c.total().to_string());
                }
                if crate::a11y::named(
                    ui.small_button(egui_phosphor::regular::X),
                    tr("Remove the garment color"),
                )
                .clicked()
                {
                    no_color = Some(i);
                }
                ui.end_row();
            }
        });
    });
    if let Some(i) = no_size {
        o.remove_size(i);
        end = true;
    }
    if let Some(i) = no_color {
        o.colors.remove(i);
        end = true;
    }
    end
}

/// The Order Details window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.show_order {
        return;
    }
    let mut open = true;
    let mut o = st.order();
    let mut status = st.doc.design().status;
    // The text as the user types it: "club, " is one tag and a comma. If
    // the tags of the design are not the ones of the text (Undo), the text
    // goes: it would bring them back (the audit of P28).
    st.tags_text = st.tags_text.take().filter(|(_, t)| *t == st.doc.design().tags);
    let mut tags = match &st.tags_text {
        Some((text, _)) => text.clone(),
        None => st.doc.design().tags.join(", "),
    };
    let tags_before = tags.clone();
    let places = placements(st);
    let on_product = st
        .doc
        .design()
        .product
        .as_ref()
        .and_then(|v| v.placement_of(st.doc.design()))
        .map(|p| p.name);
    let price = st.current_quote().filter(|_| st.price_list().is_set()).map(|(q, _)| q);
    let currency = st.settings.thread_prices.currency.clone();
    let mut end_merge = false;
    let mut quote_window = false;
    crate::dock::docked(
        crate::kit::Window::new(tr("Order Details")).id(egui::Id::new("Order Details")),
        ctx,
        egui::Id::new("Order Details"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    // Room for the list (egui gives a fixed window 420 points).
    .default_height(crate::dock::list_height(st.canvas_rect, 640.0))
    .show(ctx, |ui| {
        egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
            ui.label(tr(
                "The order of this design. The worksheet, the approval sheet and the quote show it, \
                 and it is saved with the design.",
            ));
            egui::Grid::new("order_details")
                .num_columns(2)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    end_merge |= text_row(ui, tr("Order number"), &mut o.number, tr("For example A-1042"));
                    end_merge |= text_row(ui, tr("Customer"), &mut o.customer, "");
                    end_merge |= text_row(ui, tr("Garment"), &mut o.garment, tr("For example Polo shirt"));
                    if o.colors.is_empty() {
                        end_merge |= text_row(ui, tr("Garment color"), &mut o.garment_color, "");
                    }
                    ui.label(tr("Placement"));
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut o.placement)
                                .hint_text(on_product.unwrap_or(""))
                                .desired_width(160.0),
                        );
                        end_merge |= r.lost_focus();
                        let menu = egui::ComboBox::from_id_salt("order_placement")
                            .selected_text("")
                            .width(24.0)
                            .show_ui(ui, |ui| {
                                for name in &places {
                                    if ui.selectable_label(o.placement == *name, *name).clicked() {
                                        o.placement = name.to_string();
                                        end_merge = true;
                                    }
                                }
                            });
                        crate::a11y::named(menu.response, tr("Choose a placement"));
                    });
                    ui.end_row();
                    end_merge |= date_row(ui, tr("Due date"), &mut o.due);
                    ui.label(tr("Status"));
                    status_list(ui, "order_status", &mut status);
                    ui.end_row();
                });
            ui.separator();
            ui.strong(if o.colors.is_empty() {
                tr("Sizes")
            } else {
                tr("Colors and sizes")
            });
            if o.sizes.is_empty() && o.colors.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(tr("Quantity"));
                    let mut n = o.total_quantity();
                    let r = ui.add(
                        crate::workspace::drag(&mut n)
                            .range(1..=MAX_QUANTITY)
                            .clamp_existing_to_range(false)
                            .suffix(crate::kit::pieces(o.total_quantity())),
                    );
                    if r.changed() {
                        o.quantity = n;
                    }
                    end_merge |= r.lost_focus() || r.drag_stopped();
                });
                ui.weak(tr("Add sizes to give the pieces of each size."));
            }
            if o.colors.is_empty() {
                end_merge |= sizes_ui(ui, &mut o);
            } else {
                end_merge |= table_ui(ui, &mut o);
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(o.sizes.len() < MAX_SIZES, egui::Button::new(tr("Add a Size")))
                    .clicked()
                {
                    o.add_size("");
                    end_merge = true;
                }
                if o.sizes.is_empty()
                    && ui
                        .button(tr("Add Usual Sizes"))
                        .on_hover_text(tr("XS, S, M, L, XL and XXL with 0 pieces each."))
                        .clicked()
                {
                    o.sizes = USUAL_SIZES
                        .iter()
                        .map(|s| SizeCount {
                            size: s.to_string(),
                            count: 0,
                        })
                        .collect();
                    end_merge = true;
                }
                if ui
                    .add_enabled(
                        o.colors.len() < MAX_COLORS,
                        egui::Button::new(tr("Add a Garment Color")),
                    )
                    .on_hover_text(tr("A table with the pieces of each garment color and size."))
                    .clicked()
                {
                    if o.colors.is_empty() {
                        o.start_colors();
                    } else {
                        o.colors.push(ColorCount::default());
                    }
                    end_merge = true;
                }
            });
            if !o.sizes.is_empty() || !o.colors.is_empty() {
                ui.label(crate::kit::count(
                    o.total_quantity() as usize,
                    "1 piece in all.",
                    "{} pieces in all.",
                ));
            }
            ui.separator();
            // Open when one of its values is set.
            let more = [&o.contact, &o.sales_person, &o.reference, &o.ordered, &tags]
                .iter()
                .any(|v| !v.trim().is_empty());
            egui::CollapsingHeader::new(tr("More Details"))
                .id_salt("order_more")
                .default_open(more)
                .show(ui, |ui| {
                    egui::Grid::new("order_more")
                        .num_columns(2)
                        .spacing([12.0, 4.0])
                        .show(ui, |ui| {
                            end_merge |= text_row(ui, tr("Contact"), &mut o.contact, "");
                            end_merge |= text_row(ui, tr("Sales person"), &mut o.sales_person, "");
                            end_merge |= text_row(
                                ui,
                                tr("Customer reference"),
                                &mut o.reference,
                                tr("The order number of the customer"),
                            );
                            end_merge |= date_row(ui, tr("Order date"), &mut o.ordered);
                            end_merge |= text_row(ui, tr("Tags"), &mut tags, tr("For example club, sport"));
                        });
                    ui.weak(tr(
                        "The library finds the design by its tags. Put a comma between them.",
                    ));
                });
            ui.strong(tr("Notes for this order"));
            let r = ui.add(
                egui::TextEdit::multiline(&mut o.notes)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            end_merge |= r.lost_focus();
            ui.separator();
            ui.horizontal(|ui| {
                match &price {
                    Some(q) => ui.label(fill(
                        "Price: {} ({} for each piece).",
                        &[
                            &emb_model::quote::money_text(&currency, q.total),
                            &emb_model::quote::money_text(&currency, q.each),
                        ],
                    )),
                    None => ui.weak(tr("No price: set the prices in the Quote window.")),
                };
                if ui.button(tr("Quote")).clicked() {
                    quote_window = true;
                }
            });
            if ui
                .button(tr("Clear Order"))
                .on_hover_text(tr("Remove all the order details of this design."))
                .clicked()
            {
                o = OrderInfo::default();
                status = None;
                end_merge = true;
            }
        });
    });
    st.set_order(o);
    if tags == tags_before {
        st.set_status_and_tags(status, st.doc.design().tags.clone());
    } else {
        let new = emb_model::order::tags_from(&tags);
        st.set_status_and_tags(status, new.clone());
        st.tags_text = Some((tags, new));
    }
    if end_merge {
        st.tags_text = None;
        st.doc.end_merge();
    }
    if quote_window {
        st.show_quote = true;
    }
    if !open {
        st.show_order = false;
        st.tags_text = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn dates_and_placements() {
        assert!(is_date("2026-11-02"));
        assert!(!is_date("next Friday"));
        let h = Harness::new();
        let p = placements(&h.st);
        assert!(p.contains(&"Left chest"));
        assert_eq!(p.iter().filter(|n| **n == "Left chest").count(), 1);
    }

    #[test]
    fn the_order_goes_on_the_sheets_and_in_the_file_names() {
        let mut h = Harness::new();
        h.st.set_order(OrderInfo {
            number: "A-1042".into(),
            customer: "Riverside FC".into(),
            sizes: vec![
                SizeCount {
                    size: "M".into(),
                    count: 20,
                },
                SizeCount {
                    size: "L".into(),
                    count: 4,
                },
            ],
            ..OrderInfo::default()
        });
        h.st.doc.end_merge();
        let mut s = h.st.settings.clone();
        s.price_lists = vec![emb_model::quote::PriceList {
            per_1000: 1.0,
            ..Default::default()
        }];
        h.st.set_settings(s);
        let d = h.st.current_sheet_data();
        assert_eq!(d.order.as_ref().unwrap().total_quantity(), 24);
        assert!(d.price.as_deref().unwrap().ends_with("for 24 pieces"));
        assert_eq!(d.barcode.as_ref().unwrap().1, "A-1042");
        // Output design with the order number in the file names.
        let dir = std::env::temp_dir().join(format!("emb-order-{}", std::process::id()));
        let plan = h.st.plan_view().plan.clone();
        let profile = crate::output::OutputProfile {
            order_in_names: true,
            csv: true,
            ..Default::default()
        };
        let files = crate::output::write_files(
            h.st.doc.design(),
            &plan,
            h.st.catalogs(),
            &profile,
            &dir,
            "rose",
            crate::output::Project::Write,
        )
        .unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names.iter().any(|n| n == "A-1042 rose.csv"), "{names:?}");
        let csv = std::fs::read_to_string(dir.join("A-1042 rose.csv")).unwrap();
        assert!(csv.contains(",A-1042,Riverside FC,,24,,"), "{csv}");
        std::fs::remove_dir_all(&dir).ok();
        // Undo takes the order back in one step.
        h.st.doc.undo();
        assert!(h.st.doc.design().order.is_none());
    }

    /// Finding 10 of the audit of P28.
    #[test]
    fn undo_with_an_unfinished_tag_stays_undone() {
        let mut h = Harness::new();
        let st = &mut h.st;
        st.show_order = true;
        // As the window leaves it while the user types.
        st.set_status_and_tags(None, vec!["club".into()]);
        st.tags_text = Some(("club, ".into(), vec!["club".into()]));
        let ctx = egui::Context::default();
        let frame = |st: &mut AppState| {
            let mut out = ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), st));
            out.textures_delta.clear();
        };
        frame(st);
        assert_eq!(st.tags_text.as_ref().unwrap().0, "club, ", "the comma stays");
        st.doc.undo();
        frame(st);
        frame(st);
        assert!(st.doc.design().tags.is_empty() && st.tags_text.is_none());
        assert!(st.doc.can_redo());
    }

    #[test]
    fn the_status_and_the_tags_are_steps_of_undo() {
        let mut h = Harness::new();
        let n = h.st.doc.undo_len();
        h.st.set_status_and_tags(None, Vec::new());
        assert_eq!(h.st.doc.undo_len(), n, "no change, no step");
        h.st.set_status_and_tags(Some(DesignStatus::Approved), vec!["club".into()]);
        assert_eq!(h.st.doc.undo_len(), n + 1);
        let d = h.st.current_sheet_data();
        assert_eq!(d.status, Some(DesignStatus::Approved));
        h.st.doc.undo();
        assert!(h.st.doc.design().status.is_none() && h.st.doc.design().tags.is_empty());
    }

    #[test]
    fn the_table_draws_and_changes_nothing() {
        let mut h = Harness::new();
        let mut o = OrderInfo {
            garment_color: "Navy".into(),
            quantity: 5,
            ..OrderInfo::default()
        };
        o.start_colors();
        for size in ["", "M", "L"] {
            if !size.is_empty() {
                o.add_size(size);
            }
            h.st.set_order(o.clone());
            h.st.doc.end_merge();
            let before = h.st.doc.undo_len();
            h.st.show_order = true;
            let st = &mut h.st;
            for _ in 0..2 {
                let mut out = h.ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), st));
                out.textures_delta.clear();
            }
            assert_eq!(h.st.doc.undo_len(), before, "{size}");
        }
        assert_eq!(h.st.order().sizes_text(), "M 5");
    }

    #[test]
    fn the_window_draws() {
        let mut h = Harness::new();
        h.st.show_order = true;
        let st = &mut h.st;
        let mut out = h.ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), st));
        out.textures_delta.clear();
        assert!(h.st.show_order);
        assert!(h.st.doc.design().order.is_none(), "drawing the window changes nothing");
    }
}
