//! The Arrange menu and the edit commands of the object menu.

use eframe::egui;
use emb_model::RunPass;

use crate::actions::Align;
use crate::app::AppState;
use crate::draw::Tool;
use crate::i18n::tr;
use crate::ribbon::Cmd;
use crate::shortcuts::item;

impl AppState {
    pub fn arrange_menu(&mut self, ui: &mut egui::Ui) {
        let n = self.selection.len();
        ui.menu_button(tr("Align"), |ui| {
            for (label, a) in [
                (tr("Left"), Align::Left),
                (tr("Centers Left-Right"), Align::CenterX),
                (tr("Right"), Align::Right),
                (tr("Top"), Align::Top),
                (tr("Centers Up-Down"), Align::CenterY),
                (tr("Bottom"), Align::Bottom),
            ] {
                if ui.add_enabled(n > 1, item(label, Cmd::Align(a))).clicked() {
                    self.align(a);
                    ui.close();
                }
            }
        });
        ui.menu_button(tr("Space Evenly"), |ui| {
            if ui
                .add_enabled(n > 2, item(tr("Left to Right"), Cmd::Space(true)))
                .clicked()
            {
                self.space_evenly(true);
                ui.close();
            }
            if ui
                .add_enabled(n > 2, item(tr("Top to Bottom"), Cmd::Space(false)))
                .clicked()
            {
                self.space_evenly(false);
                ui.close();
            }
        });
        ui.menu_button(tr("Make Same Size"), |ui| {
            ui.weak(tr("As the first selected object"));
            for (label, w, h) in [
                (tr("Width"), true, false),
                (tr("Height"), false, true),
                (tr("Width and Height"), true, true),
            ] {
                if ui.add_enabled(n > 1, item(label, Cmd::SameSize(w, h))).clicked() {
                    self.make_same_size(w, h);
                    ui.close();
                }
            }
        });
        ui.separator();
        let (mut sx, mut sy, mut rot) = self.arrange_values;
        ui.horizontal(|ui| {
            ui.label(tr("Rotate by"));
            ui.add(
                crate::workspace::drag(&mut rot)
                    .range(-360.0..=360.0)
                    .clamp_existing_to_range(false)
                    .suffix("°"),
            );
            if ui.add_enabled(n > 0, egui::Button::new(tr("Rotate"))).clicked() {
                self.rotate_selection(rot);
            }
        });
        ui.horizontal(|ui| {
            ui.label(tr("Skew"));
            ui.add(
                crate::workspace::drag(&mut sx)
                    .range(-80.0..=80.0)
                    .clamp_existing_to_range(false)
                    .suffix("° X"),
            );
            ui.add(
                crate::workspace::drag(&mut sy)
                    .range(-80.0..=80.0)
                    .clamp_existing_to_range(false)
                    .suffix("° Y"),
            );
            if ui.add_enabled(n > 0, egui::Button::new(tr("Skew"))).clicked() {
                self.skew_selection(sx, sy);
            }
        });
        self.arrange_values = (sx, sy, rot);
        if ui
            .add(item(tr("Mirror about a line…"), Cmd::Tool(Tool::MirrorLine)))
            .on_hover_text(Tool::MirrorLine.tooltip())
            .clicked()
        {
            self.set_tool(Tool::MirrorLine);
            ui.close();
        }
        if ui
            .add(item(tr("Transform by reference points…"), Cmd::Tool(Tool::RefPoints)))
            .on_hover_text(Tool::RefPoints.tooltip())
            .clicked()
        {
            self.set_tool(Tool::RefPoints);
            ui.close();
        }
        ui.separator();
        if ui.add_enabled(n > 1, item(tr("Group"), Cmd::Group)).clicked() {
            self.group_selection();
        }
        if ui.add_enabled(n > 0, item(tr("Ungroup"), Cmd::Ungroup)).clicked() {
            self.ungroup_selection();
        }
        if ui.add_enabled(n > 0, item(tr("Lock"), Cmd::Lock)).clicked() {
            self.lock_selection();
        }
        let any_locked = self.doc.design().objects().iter().any(|o| o.locked);
        if ui
            .add_enabled(any_locked, item(tr("Unlock All"), Cmd::UnlockAll))
            .clicked()
        {
            self.unlock_all();
        }
    }
}

/// Edit commands for the selected objects, in the object menu.
pub fn edit_items(ui: &mut egui::Ui, st: &mut AppState) {
    let crate::ribbon::SelInfo {
        fills,
        holes,
        lines,
        single_line,
        single_shape,
        vectors,
        ..
    } = crate::ribbon::SelInfo::of(st);
    ui.menu_button(tr("Edit Objects"), |ui| {
        if ui
            .add(item(tr("Break Apart"), Cmd::BreakApart))
            .on_hover_text(tr("One object per separate part"))
            .clicked()
        {
            st.break_apart();
            ui.close();
        }
        if ui
            .add(item(tr("Join"), Cmd::Join))
            .on_hover_text(tr("One object from the selected objects of one kind and color"))
            .clicked()
        {
            st.join_selection();
            ui.close();
        }
        if ui
            .add_enabled(lines + vectors > 0, item(tr("Close Gaps…"), Cmd::CloseGaps))
            .on_hover_text(tr("Join the ends of the selected lines where they are near"))
            .clicked()
        {
            st.open_close_gaps();
            ui.close();
        }
        if ui
            .add(item(tr("Knife…"), Cmd::Tool(Tool::Knife)))
            .on_hover_text(Tool::Knife.tooltip())
            .clicked()
        {
            st.set_tool(Tool::Knife);
            ui.close();
        }
        ui.separator();
        let open = st.selected_count(crate::editing::has_open_part) > 0;
        if ui
            .add_enabled(open, item(tr("Close Shape"), Cmd::CloseShape(false)))
            .clicked()
        {
            st.close_shapes(false);
            ui.close();
        }
        if ui
            .add_enabled(open, item(tr("Close with Curve"), Cmd::CloseShape(true)))
            .clicked()
        {
            st.close_shapes(true);
            ui.close();
        }
        let reversible = st.selected_count(crate::editing::reversible) > 0;
        if ui
            .add_enabled(reversible, item(tr("Reverse Direction"), Cmd::Reverse))
            .clicked()
        {
            st.reverse_selection();
            ui.close();
        }
        let satins = st.selected_count(|k| matches!(k, emb_model::ObjectKind::Satin { .. })) > 0;
        if ui.add_enabled(satins, item(tr("Swap Sides"), Cmd::SwapSides)).clicked() {
            st.swap_sides();
            ui.close();
        }
        if st.selected_count(crate::editing::stone_pattern) > 0
            && ui.add(item(tr("To Single Stones"), Cmd::ToSingleStones)).clicked()
        {
            st.make_single_stones();
            ui.close();
        }
        ui.separator();
        if ui
            .add_enabled(fills == 1, item(tr("Add Hole…"), Cmd::Tool(Tool::AddHole)))
            .clicked()
        {
            st.set_tool(Tool::AddHole);
            ui.close();
        }
        if ui
            .add_enabled(holes, item(tr("Remove Holes"), Cmd::RemoveHoles))
            .clicked()
        {
            st.remove_holes();
            ui.close();
        }
        if ui
            .add_enabled(holes, item(tr("Fill Holes"), Cmd::FillHoles))
            .on_hover_text(tr("A new fill object in each hole"))
            .clicked()
        {
            st.fill_holes();
            ui.close();
        }
        if ui
            .add_enabled(single_shape, item(tr("Stitch Angle…"), Cmd::Tool(Tool::StitchAngle)))
            .clicked()
        {
            st.set_tool(Tool::StitchAngle);
            ui.close();
        }
        if ui
            .add_enabled(
                single_shape,
                item(tr("Direction Line…"), Cmd::Tool(Tool::DirectionLine)),
            )
            .on_hover_text(tr("Stitches across a line that you draw through the shape"))
            .clicked()
        {
            st.set_tool(Tool::DirectionLine);
            ui.close();
        }
        ui.separator();
        if ui
            .add_enabled(single_line, item(tr("Continue Line"), Cmd::ContinueLine))
            .clicked()
        {
            st.continue_line();
            ui.close();
        }
        if ui
            .add_enabled(lines > 0, item(tr("Redwork"), Cmd::Redwork))
            .on_hover_text(tr(
                "Join the lines into one object; each line is sewn two times and it ends where it starts",
            ))
            .clicked()
        {
            st.make_network(RunPass::Redwork);
            ui.close();
        }
        if ui
            .add_enabled(lines > 0, item(tr("Branching"), Cmd::Branching))
            .on_hover_text(tr(
                "Join the lines into one object, sewn with the fewest lines sewn two times",
            ))
            .clicked()
        {
            st.start_branching();
            ui.close();
        }
        if ui
            .add(item(tr("Closest Join"), Cmd::ClosestJoin))
            .on_hover_text(tr(
                "Each object ends at the point nearest to the next one, which starts there",
            ))
            .clicked()
        {
            st.closest_join();
            ui.close();
        }
    });
    ui.menu_button(tr("Arrange"), |ui| st.arrange_menu(ui));
}
