//! Tests of the ribbon.

use eframe::egui::{Event, Modifiers, PointerButton, Pos2, RawInput};
use emb_model::{HoopCatalog, MachineCatalog};

use super::*;

fn all_cmds() -> Vec<Cmd> {
    let mut v = Vec::new();
    for tab in RibbonTab::ALL {
        for p in tab.panels() {
            for item in p.items {
                match item {
                    Large(c) => v.push(*c),
                    Small(cs) | Custom(_, cs) => v.extend_from_slice(cs),
                }
            }
        }
    }
    v.extend(QUICK);
    v
}

struct Rib {
    ctx: egui::Context,
    st: AppState,
    /// A very wide screen (no panel folds), else `width`.
    wide: bool,
    width: f32,
    height: f32,
}

impl Rib {
    fn new() -> Self {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.add_sample_objects();
        let ctx = egui::Context::default();
        icons::install(&ctx);
        Rib {
            ctx,
            st,
            wide: true,
            width: 1600.0,
            height: 900.0,
        }
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.run(events);
    }

    /// One frame with `events`, and what it gives out.
    fn run(&mut self, events: Vec<Event>) -> egui::FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                vec2(if self.wide { 4000.0 } else { self.width }, self.height),
            )),
            events,
            ..Default::default()
        };
        let st = &mut self.st;
        let mut out = self.ctx.run_ui(input, |ui| {
            egui::Panel::top("ribbon").show(ui, |ui| show(ui, st));
        });
        out.textures_delta.clear();
        out
    }

    fn rect(&self, label: &str) -> Rect {
        RECTS.with(|r| {
            r.borrow()
                .iter()
                .find(|(l, _)| l == label)
                .map(|(_, r)| *r)
                .unwrap_or_else(|| panic!("no button {label}"))
        })
    }

    fn click(&mut self, label: &str) {
        self.click_at(self.rect(label).center());
    }

    fn click_at(&mut self, p: Pos2) {
        let ev = |pressed| Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(p)]);
        self.frame(vec![ev(true)]);
        self.frame(vec![ev(false)]);
    }
}

/// The tooltip of a gray button says what to do first, and the screen
/// reader knows that the button is off (the audit of 2026-12-23: the
/// tooltip of a button that works showed).
#[test]
fn the_tooltip_of_a_gray_button_says_why() {
    let mut r = Rib::new();
    r.ctx.enable_accesskit();
    r.st.settings.ribbon_tab = RibbonTab::Arrange;
    r.st.selection.clear();
    r.frame(vec![]);
    let at = r.rect("Group").center();
    r.frame(vec![Event::PointerMoved(at)]);
    let mut nodes = Vec::new();
    for _ in 0..90 {
        let out = r.run(vec![]);
        nodes = out
            .platform_output
            .accesskit_update
            .map(|u| u.nodes)
            .unwrap_or_default();
    }
    let says = |n: &egui::accesskit::Node| n.value() == Some("Select two or more objects first.");
    assert!(nodes.iter().any(|(_, n)| says(n)));
    let off = |n: &egui::accesskit::Node| n.label() == Some("Group") && n.is_disabled();
    assert!(nodes.iter().any(|(_, n)| off(n)));
}

/// No ribbon tab needs the scroll bar in a window 1366 points wide (a
/// common laptop screen): the panels that do not fit fold into one
/// button each, and a click on it shows the panel.
#[test]
fn simple_mode_has_fewer_tabs_and_large_buttons() {
    let mut r = Rib::new();
    r.st.save_settings = false;
    r.st.settings.ribbon_tab = RibbonTab::Artwork;
    r.frame(vec![]);
    r.click("Help");
    r.frame(vec![]);
    r.click("Simple Mode");
    assert!(r.st.settings.simple_mode);
    // A tab that simple mode does not have: the first tab shows.
    r.st.settings.ribbon_tab = RibbonTab::Artwork;
    r.st.run(Cmd::Toggle(Flag::SimpleMode), &r.ctx.clone());
    r.st.run(Cmd::Toggle(Flag::SimpleMode), &r.ctx.clone());
    assert_eq!(r.st.settings.ribbon_tab, RibbonTab::Digitize);
    r.wide = false;
    r.width = 1366.0;
    for &tab in RibbonTab::visible(true) {
        r.st.settings.ribbon_tab = tab;
        for _ in 0..3 {
            r.frame(vec![]);
        }
        let w = PANELS_W.with(|w| w.get());
        assert!(w <= 1366.0, "the simple {} tab is {w} points wide", tab.label());
        // Only large buttons, and each is on the full ribbon too (for the help).
        for p in tab.panels_in(true) {
            for item in p.items {
                match item {
                    Large(c) => assert!(tab_of(*c, tab).is_some(), "{c:?}"),
                    // The Help tab is the same in both modes.
                    Small(cs) if tab != RibbonTab::Help => panic!("small buttons in simple mode: {cs:?}"),
                    Small(_) => {}
                    Custom(..) => {}
                }
            }
        }
    }
    // The tab row has the simple tabs only.
    r.frame(vec![]);
    assert!(RECTS.with(|x| x.borrow().iter().all(|(l, _)| l != "Artwork")));
    r.click("View");
    r.frame(vec![]);
    r.click("Simple Mode");
    assert!(!r.st.settings.simple_mode);
}

/// The names that the screen reader gets in one frame.
fn reader_names(r: &mut Rib) -> Vec<String> {
    r.ctx.enable_accesskit();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(4000.0, 900.0))),
        ..Default::default()
    };
    let st = &mut r.st;
    let mut out = r.ctx.run_ui(input, |ui| {
        egui::Panel::top("ribbon").show(ui, |ui| show(ui, st));
        egui::CentralPanel::default().show(ui, |ui| crate::canvas::show(ui, st));
    });
    out.textures_delta.clear();
    let update = out.platform_output.accesskit_update.expect("the screen reader tree");
    update
        .nodes
        .iter()
        .filter_map(|(_, n)| n.label().map(str::to_string))
        .collect()
}

#[test]
fn a_screen_reader_reads_the_ribbon_and_the_canvas() {
    let mut r = Rib::new();
    r.frame(vec![]);
    let names = reader_names(&mut r);
    // The tabs, the quick buttons and the buttons of the Digitize tab,
    // which the program paints itself.
    for want in ["Digitize", "Lettering", "Undo", "Save"] {
        assert!(names.iter().any(|n| n == want), "{want} in {names:?}");
    }
    for (cmd, tab, _) in all_commands() {
        if tab == RibbonTab::Digitize {
            let label = cmd.meta().1;
            assert!(names.iter().any(|n| n == label), "{label}");
        }
    }
    assert!(
        names.iter().any(|n| n.starts_with("Design canvas:")),
        "the canvas has a name"
    );
}

#[test]
fn f6_puts_the_keyboard_focus_on_the_ribbon() {
    let mut r = Rib::new();
    r.frame(vec![]);
    assert!(focus_ribbon(&r.ctx));
    r.frame(vec![]);
    let first = r.ctx.memory(|m| m.focused()).expect("a ribbon button has the focus");
    // Tab goes to the next button.
    let tab = |pressed| Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    r.frame(vec![tab(true), tab(false)]);
    r.frame(vec![]);
    let next = r.ctx.memory(|m| m.focused()).expect("the focus stays in the ribbon");
    assert_ne!(first, next);
}

/// The list of the commands says that a command is on a tab: then its button,
/// or the menu that has it, is drawn there (the review of P30: Previous View
/// was in the list and had no button).
#[test]
fn each_command_of_a_tab_is_drawn() {
    let mut r = Rib::new();
    r.width = 6000.0;
    let mut missing = Vec::new();
    for tab in RibbonTab::ALL {
        r.st.settings.ribbon_tab = tab;
        if tab == RibbonTab::Sketch {
            r.st.start_sketch();
        }
        r.frame(vec![]);
        r.frame(vec![]);
        for (c, t, panel) in all_commands() {
            // (Reset the Panels is in the open list of Panels.)
            if t != tab || QUICK.contains(&c) || c == Cmd::ResetPanels {
                continue;
            }
            let label = c.meta().1;
            let menu = format!("{MORE_KEY}{label}");
            if !RECTS.with(|x| x.borrow().iter().any(|(l, _)| l == label || *l == menu)) {
                missing.push(format!("{tab:?} > {panel}: {c:?} {label}"));
            }
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn every_tab_fits_a_laptop_screen_in_every_language() {
    // Longer German labels fold more panels, but every tab still fits.
    for code in ["de", "es", "ja"] {
        crate::i18n::set_language(code);
        let mut r = Rib::new();
        r.wide = false;
        r.width = 1366.0;
        for tab in RibbonTab::ALL {
            r.st.settings.ribbon_tab = tab;
            for _ in 0..3 {
                r.frame(vec![]);
            }
            let w = PANELS_W.with(|w| w.get());
            assert!(w <= 1366.0, "{code}: the {} tab is {w} points wide", tab.label());
        }
    }
    crate::i18n::set_language("en");
}

#[test]
fn the_sketch_tab_buttons_take_clicks_at_every_width() {
    for width in [1366.0, 1456.0, 1600.0, 1920.0] {
        let mut r = Rib::new();
        r.st.save_settings = false;
        r.wide = false;
        r.width = width;
        r.st.selection.clear();
        r.st.start_sketch();
        for _ in 0..3 {
            r.frame(vec![]);
        }
        let label = crate::i18n::tr_as(crate::i18n::TRIM_CURVE, "Trim");
        if RECTS.with(|x| x.borrow().iter().any(|(l, _)| l == label)) {
            r.click(label);
            assert_eq!(
                r.st.sketch.as_ref().unwrap().tool,
                crate::sketch::SketchTool::Trim,
                "width {width}"
            );
        }
    }
}

#[test]
fn every_tab_fits_a_laptop_screen() {
    let mut r = Rib::new();
    r.wide = false;
    r.width = 1366.0;
    for tab in RibbonTab::ALL {
        r.st.settings.ribbon_tab = tab;
        // The first frame measures the panels; the next ones fold.
        for _ in 0..3 {
            r.frame(vec![]);
        }
        let w = PANELS_W.with(|w| w.get());
        assert!(w <= 1366.0, "the {} tab is {w} points wide", tab.label());
    }
    // A folded panel opens and its buttons work.
    r.st.settings.ribbon_tab = RibbonTab::Artwork;
    for _ in 0..3 {
        r.frame(vec![]);
    }
    // In a narrow window the panels that few users need fold first.
    r.width = 640.0;
    for _ in 0..4 {
        r.frame(vec![]);
    }
    let is_folded = |p: &Panel| RECTS.with(|x| x.borrow().iter().any(|(l, _)| *l == folded_label(p)));
    let k = ARTWORK
        .iter()
        .rposition(|p| is_folded(p) && !matches!(p.items[0], Custom(..)))
        .expect("a panel of the Artwork tab folds");
    assert!(!ARTWORK[k].main, "{}", ARTWORK[k].title);
    r.click(&folded_label(&ARTWORK[k]));
    let (_, label, _) = match ARTWORK[k].items[0] {
        Large(c) => c.meta(),
        Small(cs) => cs[0].meta(),
        Custom(..) => unreachable!(),
    };
    r.frame(vec![]);
    assert!(
        RECTS.with(|x| x.borrow().iter().any(|(l, _)| l == label)),
        "{label} shows in the open panel"
    );
    // A wide window folds nothing.
    r.width = 4000.0;
    for _ in 0..4 {
        r.frame(vec![]);
    }
    assert!(!ARTWORK.iter().any(is_folded));
}

/// The search, Export, Send to USB and the options are in each tab, also
/// in a narrow window (ADR 0253).
#[test]
fn the_top_row_always_has_export_and_the_search() {
    let mut r = Rib::new();
    r.wide = false;
    for width in [420.0, 900.0, 1366.0, 1920.0] {
        r.width = width;
        for tab in [RibbonTab::Digitize, RibbonTab::Hoop] {
            r.st.settings.ribbon_tab = tab;
            for _ in 0..3 {
                r.frame(vec![]);
            }
            for cmd in [Cmd::Export, Cmd::SendToUsb, Cmd::FindCommand, Cmd::Options] {
                let rect = r.rect(cmd.meta().1);
                assert!(
                    rect.left() >= 0.0 && rect.right() <= width,
                    "{cmd:?} at {rect:?} in a window of {width}"
                );
            }
        }
    }
}

/// A name in the code has no "…": the buttons and the menus add it to the
/// commands that open a window (ADR 0253).
#[test]
fn only_the_buttons_add_the_dots() {
    for (cmd, _, _) in all_commands() {
        assert!(!cmd.meta().1.contains('…'), "{cmd:?}");
        assert_eq!(cmd.button_text().ends_with('…'), cmd.opens_window());
    }
}

/// A command that cannot run says what to do first (ADR 0253).
#[test]
fn a_command_that_cannot_run_says_why() {
    let st = AppState::new(
        emb_model::HoopCatalog::builtin(),
        emb_model::MachineCatalog::builtin(),
        String::new(),
    );
    let s = SelInfo::of(&st);
    let mut off = 0;
    for (cmd, _, _) in all_commands() {
        assert_eq!(st.why_not(cmd, &s).is_none(), st.can(cmd, &s), "{cmd:?}");
        off += usize::from(!st.can(cmd, &s));
    }
    assert!(off > 60, "{off}");
    assert_eq!(st.why_not(Cmd::Undo, &s), Some("There is no change to undo."));
}

/// Two commands of one tab with the same icon look like one command.
/// The tutorials share the icon of a tutorial; the 2× zoom buttons show
/// text, not their icon.
#[test]
fn the_commands_of_a_tab_have_different_icons() {
    let mut same = Vec::new();
    for tab in RibbonTab::ALL {
        let mut seen: Vec<(Icon, Cmd)> = Vec::new();
        for (cmd, t, _) in all_commands() {
            if t != tab
                || seen.iter().any(|(_, c)| *c == cmd)
                || matches!(cmd, Cmd::HelpTopic(id) if id.starts_with("tutorial-"))
                || matches!(cmd, Cmd::ZoomTwice(_))
            {
                continue;
            }
            let icon = cmd.meta().0;
            if let Some((_, other)) = seen.iter().find(|(i, _)| *i == icon) {
                same.push(format!("{}: {:?} and {:?}", tab.label(), other, cmd));
            }
            seen.push((icon, cmd));
        }
    }
    assert!(same.is_empty(), "{}", same.join("\n"));
}

/// The name of a large button (also of a folded panel) has two lines at
/// most in each language, so it does not go over the panel title (owner
/// report of 2026-10-26).
#[test]
fn large_button_names_have_two_lines_at_most() {
    let ctx = egui::Context::default();
    for code in ["en", "de", "es", "ja"] {
        crate::i18n::set_language(code);
        let mut long = Vec::new();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let mut labels: Vec<String> = Vec::new();
            for tab in RibbonTab::ALL {
                for simple in [false, true] {
                    for p in tab.panels_in(simple) {
                        labels.push(folded_label(p));
                        for item in p.items {
                            if let Large(c) = item {
                                labels.push(c.meta().1.to_string());
                            }
                        }
                    }
                }
            }
            for label in labels {
                let (w, size) = large_fit(ui, &label);
                let rows = ui
                    .painter()
                    .layout(label.clone(), FontId::proportional(size), Color32::WHITE, w - 4.0)
                    .rows
                    .len();
                if rows > 2 {
                    long.push(format!("{code}: {label} ({rows} lines at {w})"));
                }
            }
        });
        out.textures_delta.clear();
        assert!(
            long.is_empty(),
            "{}",
            long.join(
                "
"
            )
        );
    }
    crate::i18n::set_language("en");
}

#[test]
fn every_tool_is_on_the_ribbon() {
    let cmds = all_cmds();
    for tool in Tool::ALL {
        assert!(cmds.contains(&Cmd::Tool(tool)), "{tool:?} is not on the ribbon");
    }
}

#[test]
fn every_command_runs_on_a_selection() {
    let mut r = Rib::new();
    let ctx = r.ctx.clone();
    let (start, steps) = (r.st.doc.design().clone(), r.st.doc.undo_len());
    let mut changed = 0;
    for cmd in all_cmds() {
        if cmd.opens_dialog() {
            continue;
        }
        r.st.select_all();
        let s = SelInfo::of(&r.st);
        if r.st.can(cmd, &s) {
            r.st.run(cmd, &ctx);
        }
        r.st.set_tool(Tool::Select);
        // Each change is one undo step, and undo gives the start design again.
        if r.st.doc.undo_len() > steps {
            changed += 1;
            assert_eq!(r.st.doc.undo_len(), steps + 1, "{cmd:?}");
            r.st.undo();
            assert!(r.st.doc.design().same_content(&start), "{cmd:?}");
        }
    }
    assert!(changed > 20, "only {changed} commands changed the design");
}

#[test]
fn every_tab_draws() {
    let mut r = Rib::new();
    r.st.select_all();
    for tab in RibbonTab::ALL {
        // The Sketch tab shows only in sketch mode.
        if tab == RibbonTab::Sketch {
            r.st.start_sketch();
        }
        r.st.settings.ribbon_tab = tab;
        r.frame(vec![]);
        r.frame(vec![]);
        let (_, first, _) = match tab.panels()[0].items[0] {
            Large(c) => c.meta(),
            Small(cs) => cs[0].meta(),
            Custom(..) => continue,
        };
        r.rect(first);
    }
}

#[test]
fn click_a_tab_and_a_tool() {
    let mut r = Rib::new();
    r.frame(vec![]);
    r.click("Arrange");
    assert_eq!(r.st.settings.ribbon_tab, RibbonTab::Arrange);
    r.click("Digitize");
    r.click("Ellipse");
    assert_eq!(r.st.tool, Tool::Ellipse);
    // A disabled command does nothing: no selection, so no Knife.
    r.st.selection.clear();
    r.click("Edit");
    r.click("Knife");
    assert_eq!(r.st.tool, Tool::Ellipse);
}

#[test]
fn view_buttons_toggle() {
    let mut r = Rib::new();
    r.frame(vec![]);
    r.click("View");
    let grid = r.st.settings.show_grid;
    r.click("Grid");
    assert_eq!(r.st.settings.show_grid, !grid);
    r.click("Stitch Cursor");
    assert!(r.st.cursor.is_some());
    r.click("Stitch Cursor");
    assert!(r.st.cursor.is_none());
}

#[test]
fn collapse_and_expand() {
    let mut r = Rib::new();
    r.frame(vec![]);
    r.click("Collapse");
    assert!(r.st.settings.ribbon_collapsed);
    // The panels are gone; a click on a tab brings them back.
    assert!(RECTS.with(|x| x.borrow().iter().all(|(l, _)| l != "Select All")));
    r.click("Edit");
    assert!(!r.st.settings.ribbon_collapsed);
    assert_eq!(r.st.settings.ribbon_tab, RibbonTab::Edit);
    r.frame(vec![]);
    r.rect("Select All");
}

#[test]
fn undo_from_the_quick_access_buttons() {
    let mut r = Rib::new();
    r.frame(vec![]);
    let n = r.st.doc.design().objects().len();
    r.click("Undo");
    assert_eq!(r.st.doc.design().objects().len(), 0, "sample objects are one undo step");
    r.click("Redo");
    assert_eq!(r.st.doc.design().objects().len(), n);
}

/// One finger on a touch screen from `from` to `to` in steps, then up (as
/// eframe on the web: the finger also moves and presses the pointer).
fn swipe(r: &mut Rib, from: Pos2, to: Pos2) {
    use egui::TouchPhase;
    let touch = |phase, pos| crate::test_util::touch(0, phase, pos);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    r.frame(vec![
        Event::PointerMoved(from),
        button(from, true),
        touch(TouchPhase::Start, from),
    ]);
    for i in 1..=10 {
        let p = from + (to - from) * (i as f32 / 10.0);
        r.frame(vec![Event::PointerMoved(p), touch(TouchPhase::Move, p)]);
    }
    r.frame(vec![button(to, false), touch(TouchPhase::End, to), Event::PointerGone]);
    r.frame(vec![]);
}

#[test]
fn a_swipe_scrolls_the_tabs_of_a_phone() {
    let mut r = Rib::new();
    r.wide = false;
    r.width = 390.0;
    // The first frame on a phone (web::touch_hint).
    r.frame(crate::test_util::touch_screen());
    r.frame(vec![]);
    let before = r.rect("Output");
    assert!(before.left() > 390.0, "the last tab does not show on a phone");
    // The tabs have a row of their own, so more than one shows.
    assert!(r.rect("Lettering").right() < 390.0, "{:?}", r.rect("Lettering"));
    assert!(r.rect("Digitize").top() >= r.rect("File").bottom());
    let y = r.rect("Digitize").center().y;
    swipe(&mut r, Pos2::new(330.0, y), Pos2::new(40.0, y));
    let after = r.rect("Output");
    assert!(after.left() < before.left() - 200.0, "{before:?} {after:?}");
    // A swipe is not a tap on the tab under the finger.
    assert_eq!(r.st.settings.ribbon_tab, RibbonTab::Digitize);
}

#[test]
fn a_short_screen_shows_the_panels_of_a_tab_over_the_canvas() {
    let mut r = Rib::new();
    r.wide = false;
    r.width = 844.0;
    r.height = 390.0;
    r.frame(vec![]);
    // Only the tabs show.
    assert!(RECTS.with(|x| x.borrow().iter().all(|(l, _)| l != "Fonts")));
    r.click("Lettering");
    assert_eq!(r.st.ribbon_peek, Some(RibbonTab::Lettering));
    r.frame(vec![]);
    // A command closes the panels.
    r.click("Fonts");
    assert_eq!(r.st.ribbon_peek, None);
    r.frame(vec![]);
    assert!(RECTS.with(|x| x.borrow().iter().all(|(l, _)| l != "Fonts")));
    // A second tap on a tab closes its panels.
    r.click("Edit");
    r.click("Edit");
    assert_eq!(r.st.ribbon_peek, None);
}

/// The names and places of the widgets for a screen reader, in one frame.
fn reader_nodes(r: &mut Rib) -> Vec<(String, Rect)> {
    r.ctx.enable_accesskit();
    crate::test_util::reader_nodes(&r.run(vec![]))
}

#[test]
fn a_list_in_a_folded_panel_opens_and_picks() {
    // A phone: the panel Machine and Hoop of the Hoop tab folds into a
    // button, and its Machine list is a list in a popup (it did not open).
    let mut r = Rib::new();
    r.wide = false;
    r.width = 390.0;
    r.st.settings.ribbon_tab = RibbonTab::Hoop;
    // A machine with a brand: the closed box shows "Brand · name", as its
    // list (the audit of 2026-12-08: the box had no brand).
    r.st.start_on_machine("husqvarna_topaz20", None);
    r.frame(vec![]);
    r.frame(vec![]);
    let folded = RECTS.with(|x| {
        x.borrow()
            .iter()
            .find(|(l, _)| l.starts_with("Machine and Hoop"))
            .map(|(_, r)| *r)
            .expect("the panel is folded on a phone")
    });
    r.click_at(folded.center());
    let current =
        r.st.machines
            .get(r.st.doc.design().machine.as_deref().unwrap_or(""))
            .map(crate::my_machines::machine_label);
    let current = current.unwrap_or_else(|| tr("None").to_string());
    assert!(current.contains(" · "), "{current}");
    let nodes = reader_nodes(&mut r);
    let combo = nodes
        .iter()
        .find(|(l, _)| *l == current)
        .map(|(_, r)| *r)
        .unwrap_or_else(|| panic!("the Machine list shows in the popup: {nodes:?}"));
    r.click_at(combo.center());
    // The first other machine in the order of the list (a machine far down
    // the list is under the edge of the small screen).
    let other = crate::my_machines::machine_menu(&r.st.machines)
        .into_iter()
        .find(|m| Some(m.id.as_str()) != r.st.doc.design().machine.as_deref())
        .map(|m| (m.id.clone(), crate::my_machines::machine_label(m)))
        .expect("a second machine");
    let nodes = reader_nodes(&mut r);
    let item = nodes
        .iter()
        .find(|(l, _)| *l == other.1)
        .map(|(_, r)| *r)
        .unwrap_or_else(|| panic!("the list of machines opens: {nodes:?}"));
    r.click_at(item.center());
    assert_eq!(r.st.doc.design().machine.as_deref(), Some(other.0.as_str()));
    // The closed box shows the new machine.
    let nodes = reader_nodes(&mut r);
    assert!(nodes.iter().any(|(l, _)| *l == other.1), "{nodes:?}");
    // A click on the ribbon outside the popups closes the panel.
    r.click("Digitize");
    assert!(reader_nodes(&mut r).iter().all(|(l, _)| *l != other.1));
}

/// More than one folded panel: a command that opens a window closes the
/// panel that is open, also if it is not the first one (the popup stayed
/// over the Print Preview window).
#[test]
fn a_command_that_opens_a_window_closes_its_folded_panel() {
    let mut r = Rib::new();
    r.wide = false;
    r.width = 390.0;
    r.st.settings.ribbon_tab = RibbonTab::Edit;
    r.frame(vec![]);
    r.frame(vec![]);
    let folded: Vec<Rect> = RECTS.with(|x| {
        let caret = egui_phosphor::regular::CARET_DOWN;
        x.borrow()
            .iter()
            .filter(|(l, _)| l.ends_with(caret))
            .map(|(_, r)| *r)
            .collect()
    });
    assert!(folded.len() > 1, "two panels are folded on a phone");
    r.click_at(folded[1].center());
    assert!(folded_popup(&r.ctx).is_some(), "the panel is open");
    close_folded(&r.ctx);
    r.frame(vec![]);
    r.frame(vec![]);
    assert!(folded_popup(&r.ctx).is_none(), "the panel closed");
}

/// The File menu (the owner's request of 2026-12-07): the recent designs
/// when it opens, the commands of the group under the pointer, and a
/// pointer that goes to the right over a group does not change the page.
#[test]
fn the_file_menu_shows_the_commands_of_a_group() {
    let mut r = Rib::new();
    r.st.save_settings = false;
    r.st.settings.recent = vec![std::path::PathBuf::from("designs/rose.embproj")];
    let has = |label: &str| RECTS.with(|x| x.borrow().iter().any(|(l, _)| l == label));
    r.frame(vec![]);
    r.click("File");
    r.frame(vec![]);
    assert!(has("rose.embproj"));
    assert!(!has("Export Machine File…"));
    let mut seen = Vec::new();
    for g in &FILE_GROUPS {
        let at = r.rect(&format!("File > {}", (g.name)())).center();
        r.frame(vec![Event::PointerMoved(at)]);
        r.frame(vec![]);
        for (cmd, text) in (g.items)() {
            assert!(has(text), "{text} is not on the page {}", (g.name)());
            assert!(!seen.contains(&cmd), "{cmd:?} is in two groups");
            seen.push(cmd);
        }
        assert_eq!(has("rose.embproj"), g.page == FilePage::Open);
    }
    // To the right over Export from Import: Import stays until the pointer
    // stops.
    let import = r.rect("File > Import");
    let export = r.rect("File > Export");
    r.frame(vec![Event::PointerMoved(Pos2::new(
        import.left() + 2.0,
        import.center().y,
    ))]);
    r.frame(vec![Event::PointerMoved(Pos2::new(
        export.center().x,
        export.top() + 4.0,
    ))]);
    assert!(has("Insert Machine File…") && !has("Export Machine File…"));
    r.frame(vec![]);
    assert!(has("Export Machine File…") && !has("Insert Machine File…"));
    // A command runs and the menu closes.
    r.click("File > Manage");
    r.click("About…");
    assert!(r.st.about_window);
    r.frame(vec![]);
    assert!(!has("File > Manage"));
    // It opens on the recent designs again.
    r.click("File");
    r.frame(vec![]);
    assert!(has("rose.embproj") && !has("My Assets…"));
    // A press with no pointer on it first (a touch screen, a keyboard):
    // the first click on Close shows its commands, so Close All can be
    // reached; it does not close the design.
    let close = r.rect("File > Close").center();
    let tap = |pressed| Event::PointerButton {
        pos: close,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    r.frame(vec![Event::PointerMoved(close), tap(true)]);
    r.frame(vec![tap(false)]);
    r.frame(vec![]);
    assert!(has("Close All"), "the page of Close shows");
    assert!(has("File > Close"), "the menu is open");
}

/// The File menu fits the screen (the owner's phone, 2026-12-12: the
/// commands went past the right edge). On a tablet held upright the
/// commands take the width that is left; on a phone the menu has one
/// column: the groups, then the commands of a group with a row that goes
/// back to the groups.
#[test]
fn the_file_menu_fits_a_narrow_screen() {
    let has = |label: &str| RECTS.with(|x| x.borrow().iter().any(|(l, _)| l == label));
    let right_of_menu = || {
        RECTS.with(|x| {
            x.borrow()
                .iter()
                .filter(|(l, _)| l.starts_with("File > ") || l.ends_with('…'))
                .map(|(_, r)| r.right())
                .fold(0.0_f32, f32::max)
        })
    };
    for width in [390.0, 600.0] {
        let mut r = Rib::new();
        r.st.save_settings = false;
        r.wide = false;
        r.width = width;
        r.frame(vec![]);
        r.click("File");
        r.frame(vec![]);
        let tap = |r: &mut Rib, label: &str| {
            let at = r.rect(label).center();
            let button = |pressed| Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            r.frame(vec![Event::PointerMoved(at), button(true)]);
            r.frame(vec![button(false), Event::PointerGone]);
            r.frame(vec![]);
        };
        tap(&mut r, "File > Import");
        assert!(
            has("Import Artwork (SVG, PDF, DXF)…"),
            "the commands of Import show at {width}"
        );
        assert!(
            right_of_menu() <= width,
            "the menu goes past the right edge at {width}: {}",
            right_of_menu()
        );
        if width < 400.0 {
            // One column: the groups do not show beside the commands.
            assert!(!has("File > Export") && has("File > Back"));
            tap(&mut r, "File > Back");
            assert!(has("File > Export") && !has("Import Artwork (SVG, PDF, DXF)…"));
            tap(&mut r, "File > Export");
            assert!(has("Export Machine File…"));
        } else {
            assert!(has("File > Export") && !has("File > Back"));
        }
    }
}

/// In a narrow window on a touch screen (a tablet held upright), the row
/// of the tabs scrolls with a finger, and the arrow that folds the ribbon
/// stays at the right (ADR 0186).
#[test]
fn a_swipe_scrolls_the_tabs_of_a_narrow_window() {
    let mut r = Rib::new();
    r.wide = false;
    r.width = 600.0;
    r.frame(crate::test_util::touch_screen());
    r.frame(vec![]);
    let before = r.rect("Output");
    assert!(before.left() > 600.0, "the last tab does not show");
    let collapse = r.rect("Collapse");
    assert!(collapse.right() <= 600.0, "the arrow shows: {collapse:?}");
    let y = r.rect("Digitize").center().y;
    swipe(&mut r, Pos2::new(400.0, y), Pos2::new(40.0, y));
    let after = r.rect("Output");
    assert!(after.left() < before.left() - 200.0, "{before:?} {after:?}");
    // A swipe is not a tap on the tab under the finger.
    assert_eq!(r.st.settings.ribbon_tab, RibbonTab::Digitize);
}

#[test]
fn each_command_of_the_sketch_tab_can_have_a_key() {
    // ADR 0232: the Sketch Keys window lists each command of the Sketch
    // tab (but itself), each id one time, and the defaults are usable.
    use crate::sketch::keys;
    for p in RibbonTab::Sketch.panels() {
        for item in p.items {
            let cs = match item {
                Large(c) => std::slice::from_ref(c),
                Small(cs) | Custom(_, cs) => cs,
            };
            for c in cs {
                let Cmd::Sketch(c) = c else { continue };
                if *c != SketchCmd::Keys {
                    assert!(keys::id_of(*c).is_some(), "{c:?} has no key id");
                }
            }
        }
    }
    let mut ids = std::collections::BTreeSet::new();
    for (id, _) in keys::KEYED {
        assert!(ids.insert(*id), "{id} two times");
    }
    for (id, k) in keys::DEFAULTS {
        assert!(ids.contains(id), "{id}");
        assert!(keys::parse(k).is_some(), "{k}");
    }
    assert!(keys::shadowed(&keys::default_map()).is_empty());
}

/// On a full HD screen, the panels that showed their names in English
/// before P30 still do: a new command must not take the names of the others.
/// (Group and Lock had no room before.)
#[test]
fn the_names_show_on_a_full_hd_screen() {
    for (tab, no_room) in [(RibbonTab::Arrange, "Group and Lock"), (RibbonTab::Digitize, "")] {
        let mut r = Rib::new();
        r.wide = false;
        r.width = 1920.0;
        r.st.settings.ribbon_tab = tab;
        // The first frame measures the panels.
        for _ in 0..3 {
            r.frame(vec![]);
        }
        let mut fit = Vec::new();
        let mut out = r.ctx.clone().run_ui(RawInput::default(), |ui| {
            // The ribbon has a margin of 8 on each side.
            fit = widgets::fit_panels(ui, &r.st, tab, 1904.0);
        });
        out.textures_delta.clear();
        let full: f32 = (0..fit.len())
            .map(|i| r.st.ribbon_widths[&(tab, i, widgets::Fit::Full)])
            .sum();
        for (p, f) in tab.panels().iter().zip(fit) {
            assert!(
                f == widgets::Fit::Full || p.title == no_room,
                "{}: {f:?}, all names need {full}",
                p.title
            );
        }
    }
}
