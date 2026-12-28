//! More views (P10 Milestone 6): View > New view adds up to three more
//! views of the design (with the split view, five views), each a dock tab
//! with its own zoom, pan and thread look. They work as the split view: the
//! design can be changed in each. A second design is in `beside.rs`.

use eframe::egui;

use crate::app::AppState;
use crate::i18n::tr;
use crate::tabs::SplitView;

/// The most views that View > New view adds.
pub const MAX_VIEWS: usize = 3;

impl AppState {
    /// Adds a view of the design (View > New view). Returns `false` if
    /// there are [`MAX_VIEWS`] already.
    pub fn new_view(&mut self) -> bool {
        let slot = match self.views.iter().position(Option::is_none) {
            Some(i) => i,
            None if self.views.len() < MAX_VIEWS => {
                self.views.push(None);
                self.views.len() - 1
            }
            None => {
                self.message = crate::i18n::fill("There can be {} more views. Close one first.", &[&MAX_VIEWS]);
                return false;
            }
        };
        self.views[slot] = Some(SplitView::default());
        true
    }
}

/// Puts the views of View > New view in the dock (right of the canvas,
/// together), and takes out the closed ones.
pub fn sync_views(dock: &mut egui_dock::DockState<crate::app::Tab>, st: &AppState) {
    use crate::app::Tab;
    let wanted: Vec<(Tab, bool)> = (0..crate::views::MAX_VIEWS)
        .map(|i| (Tab::View(i as u8), st.views.get(i).is_some_and(Option::is_some)))
        .collect();
    for (tab, on) in wanted {
        match (on, dock.find_tab(&tab)) {
            (true, None) => {
                // Next to a view that shows, else right of the canvas.
                let near = [Tab::View(0), Tab::View(1), Tab::View(2), Tab::Split]
                    .iter()
                    .find_map(|t| dock.find_tab(t));
                match near {
                    Some(p) => dock[p.surface][p.node].append_tab(tab),
                    None => {
                        if let Some(p) = dock.find_tab(&Tab::Canvas) {
                            dock[p.surface].split_right(p.node, 0.5, vec![tab]);
                        }
                    }
                }
                if let Some(p) = dock.find_tab(&tab) {
                    let _ = dock.set_active_tab(p);
                }
            }
            (false, Some(p)) => {
                dock.remove_tab(p);
            }
            _ => {}
        }
    }
}

/// A view of the design (a New view tab): the canvas with the view of slot `i`.
pub fn view_canvas(ui: &mut egui::Ui, st: &mut AppState, i: usize) {
    let Some(mut v) = st.views.get_mut(i).and_then(Option::take) else {
        ui.weak(tr("This view is closed."));
        return;
    };
    crate::tabs::canvas_with(ui, st, &mut v);
    if let Some(slot) = st.views.get_mut(i) {
        *slot = Some(v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn views_go_in_the_dock_and_out() {
        let mut h = Harness::new();
        let mut dock = crate::app::default_dock();
        h.st.new_view();
        h.st.new_view();
        sync_views(&mut dock, &h.st);
        let (a, b) = (
            dock.find_tab(&crate::app::Tab::View(0)).unwrap(),
            dock.find_tab(&crate::app::Tab::View(1)).unwrap(),
        );
        assert_eq!((a.surface, a.node), (b.surface, b.node), "together");
        h.st.views[0] = None;
        sync_views(&mut dock, &h.st);
        assert!(dock.find_tab(&crate::app::Tab::View(0)).is_none());
        assert!(dock.find_tab(&crate::app::Tab::View(1)).is_some());
    }

    #[test]
    fn up_to_three_more_views() {
        let mut h = Harness::new();
        assert!(h.st.new_view() && h.st.new_view() && h.st.new_view());
        assert!(!h.st.new_view(), "three at most");
        // A closed view makes room.
        h.st.views[1] = None;
        assert!(h.st.new_view());
        assert!(h.st.views.iter().all(Option::is_some));
    }
}
