//! The answer of the program to an action ("Select objects first", "Saved
//! template …"), over the lower edge of the canvas for some seconds (ADR
//! 0252). Before, it was the last small text of the status bar, and it
//! stayed there.
//!
//! `AppState::message` is the text. It goes away after its time, and when
//! the user takes a different tool.

use eframe::egui::{self, Align2, Color32, Stroke};

use crate::app::AppState;
use crate::draw::Tool;

/// The time that a text with no words shows, in seconds.
const LEAST: f64 = 3.5;
/// The time for each character.
const PER_CHAR: f64 = 0.05;
const MOST: f64 = 14.0;
/// The time in which it fades.
const FADE: f64 = 0.4;

/// The message that shows now.
#[derive(Debug, Clone, Default)]
pub struct Toast {
    text: String,
    since: f64,
    tool: Option<Tool>,
}

fn time_of(text: &str) -> f64 {
    (LEAST + PER_CHAR * text.chars().count() as f64).min(MOST)
}

impl AppState {
    /// Takes the message of this frame, and lets it go after its time.
    pub fn time_message(&mut self, now: f64) {
        if self.message.is_empty() {
            self.toast = Toast::default();
        } else if self.toast.text != self.message {
            self.toast = Toast {
                text: self.message.clone(),
                since: now,
                tool: Some(self.tool),
            };
        } else if self.toast.tool != Some(self.tool) || now - self.toast.since > time_of(&self.message) {
            self.message.clear();
            self.toast = Toast::default();
        }
    }
}

/// Shows the message over the lower edge of the canvas. Clicks go through
/// it.
pub fn show(ctx: &egui::Context, st: &mut AppState) {
    let now = ctx.input(|i| i.time);
    st.time_message(now);
    // The message waits while the first question is open: on a phone it
    // would be over it.
    if st.ask_machine.is_some() {
        st.toast.since = now;
        return;
    }
    if st.message.is_empty() {
        return;
    }
    let left = time_of(&st.message) - (now - st.toast.since);
    let wait = if left > FADE { left - FADE } else { 0.0 };
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
    let alpha = (left / FADE).clamp(0.0, 1.0) as f32;
    let canvas = st.canvas_rect.unwrap_or(ctx.content_rect());
    // The lesson window is at the bottom of the canvas: the message goes to
    // the top.
    let (at, pivot) = if st.lesson.is_some() {
        (egui::pos2(canvas.center().x, canvas.top() + 34.0), Align2::CENTER_TOP)
    } else {
        (
            egui::pos2(canvas.center().x, canvas.bottom() - 44.0),
            Align2::CENTER_BOTTOM,
        )
    };
    let width = (canvas.width() - 60.0).clamp(160.0, 560.0);
    egui::Area::new(id())
        .order(egui::Order::Foreground)
        .interactable(false)
        .pivot(pivot)
        .fixed_pos(at)
        .show(ctx, |ui| {
            ui.set_opacity(alpha);
            ui.set_max_width(width);
            let v = ui.visuals();
            egui::Frame::new()
                .fill(if v.dark_mode {
                    Color32::from_gray(48)
                } else {
                    Color32::WHITE
                })
                .stroke(Stroke::new(1.0, crate::kit::accent(v)))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(14, 8))
                .shadow(v.popup_shadow)
                .show(ui, |ui| {
                    let text = egui::RichText::new(&st.message).color(ui.visuals().strong_text_color());
                    ui.add(egui::Label::new(text).selectable(false).wrap());
                });
        });
}

/// The id of the message (it is no window: a lesson and the pictures leave
/// it out).
pub fn id() -> egui::Id {
    egui::Id::new("toast")
}

#[cfg(test)]
mod tests {
    use emb_model::{HoopCatalog, MachineCatalog};

    use super::*;

    #[test]
    fn a_message_goes_after_its_time_and_with_its_tool() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.message = "Rectangle added.".into();
        st.time_message(1.0);
        st.time_message(3.0);
        assert_eq!(st.message, "Rectangle added.");
        st.time_message(20.0);
        assert!(st.message.is_empty());
        // The same text again shows again.
        st.message = "Rectangle added.".into();
        st.time_message(21.0);
        assert!(!st.message.is_empty());
        // A different tool takes it away.
        st.set_tool(Tool::Lettering);
        st.time_message(21.1);
        assert!(st.message.is_empty());
        // The message of the change of the tool stays.
        st.set_tool(Tool::Knife);
        st.message = "Cut the object.".into();
        st.time_message(22.0);
        st.time_message(23.0);
        assert!(!st.message.is_empty());
    }
}
