//! Show Me (P19 Part 1 Milestone 2, ADR 0380): the program shows where a
//! command is.
//!
//! - A command name in a help topic is a link ([`target_of`]): a bold place
//!   (`**Digitize > Fills > Shape**`), or a bold name that is one command
//!   and that the topic gives with its place, or that has two words. A panel
//!   of the ribbon and an item of the File menu are places too.
//! - A click opens the tab, brings the button into view and marks it for a
//!   few seconds, with a text that says what the command does and, if it
//!   cannot run now, what to do first (`AppState::why_not`). A command in a
//!   folded panel or under an arrow has the mark on the way to it until the
//!   user opens it; then the mark goes to the command.
//! - The answers of the help search and the rows of Find a Command have
//!   **Show Me** too.
//! - While the mark shows, a Help window that covers it hides, and comes
//!   back after it.
//! - The lessons keep their own marks (`lesson.rs`); this uses the same
//!   places of the ribbon buttons (`ribbon::RECORD`) and the same paint.

use eframe::egui::{self, Color32, FontId, Pos2, Rect, Vec2};

use crate::app::AppState;
use crate::i18n::tr;
use crate::ribbon::{
    Cmd, PANEL_KEY, RibbonTab, SelInfo, button_rect, command_rect, file_item_rect, quick_rect, way_rect,
};
use crate::steps;

/// The start of a link that shows a command: then its place or its name in
/// the language of the program.
pub const LINK: &str = "show:";

/// The mark on the thing itself shows for this time (s).
const SHOW_S: f64 = 6.0;

/// The mark on the way to it (a folded panel, an arrow) waits this time (s).
const WAY_S: f64 = 20.0;

/// The ribbon scrolls to the button in this time after the start (s): the
/// widths of the panels are known after some frames.
const SCROLL_S: f64 = 0.6;

/// The widest text next to the mark, points.
const TEXT_W: f32 = 280.0;

/// What Show Me can show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// A command on the ribbon: its tab and the English title of its panel.
    Command(Cmd, RibbonTab, &'static str),
    /// An item of the File menu: the command, its group and its text there.
    File(Cmd, &'static str, &'static str),
    /// A command that is only next to the File button (Undo, Redo).
    Quick(Cmd),
    /// A panel of the ribbon (its English title).
    Panel(RibbonTab, &'static str),
}

impl Target {
    #[cfg(test)]
    pub fn command(self) -> Option<Cmd> {
        match self {
            Target::Command(c, ..) | Target::File(c, ..) | Target::Quick(c) => Some(c),
            Target::Panel(..) => None,
        }
    }
}

/// The target of a command: its place on the ribbon (the tab `open` first),
/// else in the File menu, else next to the File button.
pub fn target_of_command(cmd: Cmd, open: RibbonTab) -> Option<Target> {
    let all = crate::ribbon::all_commands();
    let on = |tab: Option<RibbonTab>| {
        all.iter()
            .find(|(c, t, p)| *c == cmd && tab.is_none_or(|x| x == *t) && *p != tr("Quick access"))
            .map(|(c, t, p)| Target::Command(*c, *t, p))
    };
    let in_file = || {
        crate::ribbon::FILE_GROUPS.iter().find_map(|g| {
            let (cmd, item) = (g.items)().into_iter().find(|(c, _)| *c == cmd)?;
            Some(Target::File(cmd, (g.name)(), item))
        })
    };
    let quick = || all.iter().any(|(c, ..)| *c == cmd).then_some(Target::Quick(cmd));
    on(Some(open)).or_else(|| on(None)).or_else(in_file).or_else(quick)
}

/// The target of a bold text with " > ", in the language of now.
fn target_of_place(text: &str) -> Option<Target> {
    let place: Vec<&str> = text.split(" > ").map(str::trim).collect();
    if let Some((cmd, group, item)) = steps::file_command_at(&place) {
        return Some(Target::File(cmd, group, item));
    }
    if let Ok((cmd, tab, panel)) = steps::command_at(&place) {
        return Some(Target::Command(cmd, tab, panel));
    }
    let [tab, panel] = place.as_slice() else { return None };
    let tab = RibbonTab::ALL.into_iter().find(|t| t.label() == *tab)?;
    let (_, _, title) = crate::ribbon::all_commands()
        .into_iter()
        .find(|(_, t, p)| *t == tab && tr(p) == *panel)?;
    Some(Target::Panel(tab, title))
}

/// The commands that a topic names with one bold name, by that name (in the
/// language of now). A name is a command here when the topic also gives its
/// place, when it is a command of the ribbon tab `tab` (the topic of a tab),
/// or when only one command has it and its English name has two words: "Fill"
/// and "Save" are also fields and buttons of windows.
fn names_of(body: &str, tab: Option<RibbonTab>) -> std::collections::HashMap<String, Target> {
    let mut out = std::collections::HashMap::new();
    let all = crate::ribbon::all_commands();
    let bolds = bold_texts(body);
    for text in &bolds {
        if text.contains(" > ") {
            if let Some(t @ (Target::Command(..) | Target::File(..))) = target_of_place(text)
                && let Some(name) = text.rsplit(" > ").next()
            {
                out.entry(name.trim().to_string()).or_insert(t);
                out.insert(text.clone(), t);
            } else if let Some(t) = target_of_place(text) {
                out.insert(text.clone(), t);
            }
        }
    }
    for text in bolds.iter().filter(|t| !t.contains(" > ")) {
        if out.contains_key(text) {
            continue;
        }
        let same: Vec<_> = all
            .iter()
            .filter(|(c, t, p)| {
                c.meta().1 == text
                    && *p != tr("Quick access")
                    && tab.is_none_or(|x| x == *t || c.meta().1.contains(' '))
            })
            .collect();
        let Some((cmd, t, panel)) = same.iter().find(|(_, t, _)| tab == Some(*t)).or(same.first()).copied() else {
            continue;
        };
        let one = same.iter().all(|(c, ..)| c == cmd);
        if tab == Some(*t) || (one && two_words(*cmd)) {
            out.insert(text.clone(), Target::Command(*cmd, *t, panel));
        }
    }
    out
}

/// The name of `cmd` has two words or more, in English (a word such as
/// "Fill" is also a field or a kind).
fn two_words(cmd: Cmd) -> bool {
    let lang = crate::i18n::active();
    crate::i18n::set_active(None);
    let two = cmd.meta().1.contains(' ');
    crate::i18n::set_active(lang);
    two
}

/// The bold texts of a Markdown text, each one time, with one space between
/// the words.
fn bold_texts(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut take = |t: &str| {
        for s in crate::help::spans(t) {
            if let crate::help::Span::Bold(b) = s
                && !out.contains(&b)
            {
                out.push(b);
            }
        }
    };
    for b in crate::help::blocks(body) {
        match b {
            crate::help::Block::Heading(_, t) | crate::help::Block::Para(t) => take(&t),
            crate::help::Block::List(_, items) => items.iter().for_each(|t| take(t)),
            crate::help::Block::Table(rows) => rows.iter().flatten().for_each(|t| take(t)),
            crate::help::Block::Picture(..) | crate::help::Block::Code(_) => {}
        }
    }
    out
}

/// The commands that the texts of one topic name.
#[derive(Debug, Clone, Default)]
pub struct Names(std::collections::HashMap<String, Target>);

impl Names {
    /// The names of the topic `id` with the text `body`.
    pub fn of(id: &str, body: &str) -> Names {
        let tab = RibbonTab::ALL.into_iter().find(|t| crate::help::ribbon_id(*t) == id);
        Names(names_of(body, tab))
    }

    pub fn get(&self, text: &str) -> Option<Target> {
        self.0.get(text).copied()
    }

    /// The first name of a command in `text` (Markdown).
    pub fn first_in(&self, text: &str) -> Option<String> {
        bold_texts(text).into_iter().find(|t| self.get(t).is_some())
    }

    #[cfg(test)]
    pub fn all(&self) -> impl Iterator<Item = (&String, &Target)> {
        self.0.iter()
    }
}

/// The mark that shows now.
#[derive(Debug, Clone)]
pub struct Shown {
    pub target: Target,
    /// The time of its first frame.
    since: Option<f64>,
    /// The time from which the mark is on the thing itself.
    found: Option<f64>,
    /// The place of the mark in the last frame, and if it is the thing
    /// itself (else the way to it).
    pub at: Option<(Rect, bool)>,
    /// The Help window was over the mark: it is hidden until the mark goes.
    pub hides_help: bool,
}

impl AppState {
    /// Shows where `target` is: opens its tab and marks it.
    pub fn show_me(&mut self, target: Target) {
        let mut target = target;
        // The tools of a sketch show only while a sketch is open: the way
        // there is Start Sketch.
        let sketch = matches!(
            target,
            Target::Command(_, RibbonTab::Sketch, _) | Target::Panel(RibbonTab::Sketch, _)
        );
        if sketch && self.sketch.is_none() {
            self.message = tr("Start or open a sketch first.").into();
            if let Some(t) = target_of_command(Cmd::StartSketch, RibbonTab::Artwork) {
                target = t;
            }
        }
        if let Target::Command(_, tab, _) | Target::Panel(tab, _) = target {
            let mut s = self.settings.clone();
            s.ribbon_tab = tab;
            s.ribbon_collapsed = false;
            // Simple mode hides the tab or the panel.
            let hidden = s.simple_mode && !simple_has(target);
            if hidden {
                s.simple_mode = false;
                self.message = tr("Simple mode hides this command: the full ribbon is on now.").into();
            }
            self.set_settings(s);
            // A short screen (a phone held across) shows its panels only when
            // they are asked for.
            self.ribbon_peek = Some(tab);
        }
        self.palette = None;
        self.shown = Some(Shown {
            target,
            since: None,
            found: None,
            at: None,
            hides_help: false,
        });
    }

    /// Shows the target of a `show:` link of the topic with `names`.
    pub fn show_link(&mut self, text: &str) {
        let target = target_of_place(text).or_else(|| {
            let all = crate::ribbon::all_commands();
            let (cmd, ..) = all.iter().find(|(c, ..)| c.meta().1 == text)?;
            target_of_command(*cmd, self.settings.ribbon_tab)
        });
        match target {
            Some(t) => self.show_me(t),
            None => self.message = crate::i18n::fill("The command \"{}\" is not on the ribbon.", &[&text]),
        }
    }
}

/// The ribbon of simple mode has the target.
fn simple_has(target: Target) -> bool {
    match target {
        Target::Command(cmd, tab, _) => {
            RibbonTab::visible(true).contains(&tab) && crate::ribbon::simple_commands(tab).contains(&cmd)
        }
        Target::Panel(tab, panel) => {
            RibbonTab::visible(true).contains(&tab) && crate::ribbon::simple_panels(tab).contains(&panel)
        }
        Target::File(..) | Target::Quick(_) => true,
    }
}

/// The button that the ribbon must bring into view in this frame.
pub fn wanted(st: &AppState, now: f64) -> Option<Rect> {
    let s = st.shown.as_ref()?;
    let new = s.since.is_none_or(|t| now - t < SCROLL_S);
    s.at.filter(|_| new).map(|(r, _)| r)
}

/// `true` while the item `cmd` of the File menu must come into view.
pub fn wants_item(st: &AppState, cmd: Cmd, now: f64) -> bool {
    st.shown.as_ref().is_some_and(|s| {
        matches!(s.target, Target::File(c, ..) if c == cmd) && s.since.is_none_or(|t| now - t < SCROLL_S)
    })
}

/// The place of the target: of the thing itself (`true`), or of the way to
/// it.
fn find(st: &AppState, target: Target) -> Option<(Rect, bool)> {
    let folded = |panel: &str| button_rect(&steps::folded_name(panel), true).map(|r| (r, false));
    match target {
        Target::File(cmd, group, _) => file_item_rect(cmd)
            .map(|r| (r, true))
            .or_else(|| button_rect(&format!("File > {group}"), true).map(|r| (r, false)))
            .or_else(|| button_rect("File", false).map(|r| (r, false))),
        Target::Quick(cmd) => quick_rect(cmd).map(|r| (r, true)),
        Target::Panel(tab, panel) => button_rect(&format!("{PANEL_KEY}{}", tr(panel)), true)
            .map(|r| (r, true))
            .or_else(|| folded(panel).map(|(r, _)| (r, true)))
            .or_else(|| button_rect(tab.label(), false).map(|r| (r, false))),
        Target::Command(cmd, tab, panel) => {
            if st.settings.ribbon_tab != tab {
                return button_rect(tab.label(), false).map(|r| (r, false));
            }
            // (The menu of a drop-down button notes its items while it is
            // open.)
            command_rect(cmd)
                .map(|r| (r, true))
                .or_else(|| way_rect(cmd).map(|r| (r, false)))
                .or_else(|| folded(panel))
                .or_else(|| button_rect(tab.label(), false).map(|r| (r, false)))
        }
    }
}

/// The mark of the frame. Call it at the end of the frame, when the ribbon
/// and the windows have their places.
pub fn frame(ctx: &egui::Context, st: &mut AppState) {
    let Some(mut s) = st.shown.take() else { return };
    if st.kiosk.is_some() {
        return;
    }
    let now = ctx.input(|i| i.time);
    if s.since.is_none() {
        s.since = Some(now);
        if let Target::File(_, group, _) = s.target {
            crate::ribbon::show_file_group(ctx, group);
        }
    }
    let since = s.since.unwrap_or(now);
    // The user went to another tab.
    if let Target::Command(_, tab, _) | Target::Panel(tab, _) = s.target
        && st.settings.ribbon_tab != tab
        && s.at.is_some()
    {
        end(st, &s, false);
        return;
    }
    let was = s.at;
    s.at = find(st, s.target);
    // A click on the thing itself: the user knows it now.
    let clicked = ctx.input(|i| i.pointer.any_click().then(|| i.pointer.interact_pos()).flatten());
    if let (Some((r, true)), Some(p)) = (was, clicked)
        && r.contains(p)
        && now - since > 0.2
    {
        end(st, &s, true);
        return;
    }
    // The File menu that the program opened is closed: the mark ends.
    let closed = matches!(s.target, Target::File(..)) && s.found.is_some() && !matches!(s.at, Some((_, true)));
    if let Some((_, true)) = s.at {
        s.found.get_or_insert(now);
    } else {
        s.found = None;
    }
    let over = match s.found {
        Some(from) => now - from > SHOW_S,
        None => now - since > WAY_S,
    };
    if over || closed {
        end(st, &s, false);
        return;
    }
    if let Some((r, itself)) = s.at {
        let help = ctx.memory(|m| m.area_rect(egui::Id::new("Help")));
        let phone = crate::kit::on_phone(ctx);
        if st.help.open && (phone || help.is_some_and(|h| h.expand(4.0).intersects(r))) {
            s.hides_help = true;
        }
        crate::lesson::mark_widget(ctx, r);
        bubble(ctx, st, &s, r, itself);
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
    st.shown = Some(s);
}

/// The mark goes. `used`: the user clicked the command; the help that was
/// hidden stays closed then.
fn end(st: &mut AppState, s: &Shown, used: bool) {
    if s.hides_help && used {
        st.help.open = false;
    }
}

/// The texts next to the mark: the name, what it does, and what to do first.
fn texts(st: &AppState, s: &Shown, itself: bool) -> (String, String, Option<String>) {
    match s.target {
        Target::Panel(_, panel) => (tr(panel).to_string(), String::new(), None),
        Target::Command(cmd, ..) | Target::File(cmd, ..) | Target::Quick(cmd) => {
            let (_, name, tip) = cmd.meta();
            if !itself {
                let way = crate::i18n::fill("Click here: \"{}\" is in this list.", &[&name]);
                return (name.to_string(), way, None);
            }
            let why = st.why_not(cmd, &SelInfo::of(st));
            let why = why.map(|w| crate::i18n::fill("It cannot run now. {}", &[&w]));
            (name.to_string(), tip.to_string(), why)
        }
    }
}

/// The text under the mark (over it, if there is no room).
fn bubble(ctx: &egui::Context, st: &AppState, s: &Shown, mark: Rect, itself: bool) {
    let (name, tip, why) = texts(st, s, itself);
    let v = ctx.global_style().visuals.clone();
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("show me")));
    let screen = ctx.content_rect().shrink(8.0);
    let width = TEXT_W.min(screen.width() - 20.0);
    let line =
        |text: &str, size: f32, color: Color32| p.layout(text.to_string(), FontId::proportional(size), color, width);
    let mut rows = vec![line(&name, 15.0, v.strong_text_color())];
    if let Some(why) = &why {
        rows.push(line(why, 13.0, v.warn_fg_color));
    }
    if !tip.is_empty() {
        rows.push(line(&tip, 13.0, v.text_color()));
    }
    let gap = 4.0;
    let size = Vec2::new(
        rows.iter().map(|g| g.size().x).fold(0.0, f32::max),
        rows.iter().map(|g| g.size().y + gap).sum::<f32>() - gap,
    ) + Vec2::splat(20.0);
    let x = (mark.center().x - size.x / 2.0).clamp(screen.left(), (screen.right() - size.x).max(screen.left()));
    let below = mark.bottom() + 12.0;
    let y = if below + size.y <= screen.bottom() {
        below
    } else {
        (mark.top() - 12.0 - size.y).max(screen.top())
    };
    let rect = Rect::from_min_size(Pos2::new(x, y), size);
    p.rect(
        rect,
        6.0,
        v.window_fill,
        egui::Stroke::new(1.5, crate::lesson::MARK),
        egui::StrokeKind::Inside,
    );
    let mut at = rect.min + Vec2::splat(10.0);
    for g in rows {
        let h = g.size().y + gap;
        p.galley(at, g, v.text_color());
        at.y += h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pictures::{Studio, base};
    use eframe::egui::Event;

    fn names(id: &str) -> Names {
        let ctx = crate::test_util::ready_context();
        let all = crate::help::all_topics(&ctx);
        let t = all
            .iter()
            .find(|t| t.id == id)
            .unwrap_or_else(|| panic!("no topic {id}"));
        Names::of(id, &t.body)
    }

    /// Each place of a command in the help is a link, in each language, and
    /// no field or button of a window is one.
    #[test]
    fn the_names_of_commands_in_the_help_are_links() {
        let mut found = 0;
        for lang in ["en", "de", "es", "ja"] {
            crate::i18n::set_language(lang);
            let ctx = crate::test_util::ready_context();
            for t in crate::help::all_topics(&ctx) {
                let n = Names::of(&t.id, &t.body);
                found += n.all().count();
                for (text, target) in n.all() {
                    // A name leads to the command of that name.
                    if let (Some(cmd), false) = (target.command(), text.contains(" > "))
                        && matches!(target, Target::Command(..))
                    {
                        assert_eq!(cmd.meta().1, text, "{lang}/{}", t.id);
                    }
                }
            }
        }
        crate::i18n::set_language("en");
        assert!(found > 4000, "{found}");
        let n = names("canvas");
        assert!(n.get("Zoom 100 %").is_some());
        for text in ["Esc", "Ctrl", "Fill", "Save", "Width", "Cancel"] {
            assert!(names("lettering").get(text).is_none(), "{text}");
        }
        // The topic of a tab: the command of this tab.
        let n = names("ribbon-view");
        assert!(matches!(n.get("Grid"), Some(Target::Command(_, RibbonTab::View, _))));
    }

    struct Screen {
        studio: Studio,
        app: crate::app::EmbApp,
        size: Vec2,
        time: f64,
    }

    impl Screen {
        fn new(size: Vec2) -> Screen {
            Screen::in_language(size, "en")
        }

        fn in_language(size: Vec2, lang: &str) -> Screen {
            let mut st = base(lang);
            st.save_settings = false;
            let mut s = Screen {
                studio: Studio::new(),
                app: crate::app::EmbApp::for_test(st),
                size,
                time: 0.0,
            };
            s.frames(6, vec![]);
            s
        }

        fn frames(&mut self, n: usize, mut events: Vec<Event>) {
            for _ in 0..n {
                self.studio.input(&mut self.app, self.size, std::mem::take(&mut events));
                self.time += 1.0;
            }
        }

        fn show(&mut self, target: Target) -> Option<(Rect, bool)> {
            self.app.state().show_me(target);
            self.frames(20, vec![]);
            self.app.state().shown.as_ref().and_then(|s| s.at)
        }

        fn click(&mut self, at: Pos2) {
            let ev = |pressed| Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            self.frames(1, vec![Event::PointerMoved(at)]);
            self.frames(1, vec![ev(true)]);
            self.frames(1, vec![ev(false)]);
            self.frames(3, vec![]);
        }
    }

    /// Each command of the ribbon and of the File menu gets its mark, on the
    /// button or on the way to it, on a large screen, a laptop and a phone,
    /// and the mark is on the screen.
    #[test]
    fn each_command_gets_its_mark() {
        for size in [
            Vec2::new(3840.0, 1200.0),
            Vec2::new(1366.0, 768.0),
            Vec2::new(412.0, 820.0),
            // A phone held across: the panels open over the canvas.
            Vec2::new(844.0, 390.0),
        ] {
            let mut s = Screen::new(size);
            let screen = Rect::from_min_size(Pos2::ZERO, size).expand(1.0);
            let ribbon = crate::ribbon::all_commands().into_iter().map(|(c, ..)| c);
            let file = crate::ribbon::file_commands().into_iter().map(|(c, _)| c);
            let mut seen: Vec<Cmd> = Vec::new();
            let mut bad: Vec<String> = Vec::new();
            for cmd in ribbon.chain(file) {
                if seen.contains(&cmd) || matches!(cmd, Cmd::Sketch(_)) {
                    continue;
                }
                seen.push(cmd);
                let target = target_of_command(cmd, RibbonTab::Digitize);
                let target = target.unwrap_or_else(|| panic!("{cmd:?} has no target"));
                let Some((at, itself)) = s.show(target) else {
                    bad.push(format!("{cmd:?} has no mark"));
                    continue;
                };
                if !screen.contains_rect(at) {
                    bad.push(format!("{cmd:?}: the mark {at:?} is not on the screen"));
                }
                if let Target::Command(_, tab, _) = target
                    && button_rect(tab.label(), false) == Some(at)
                {
                    bad.push(format!("{cmd:?}: the mark is only on its tab"));
                }
                if size.x > 3000.0 && !itself && way_rect(cmd).is_none() {
                    bad.push(format!("{cmd:?}: the mark is not on its button"));
                }
            }
            assert!(bad.is_empty(), "at {size:?}: {bad:#?}");
            assert!(seen.len() > 250);
        }
    }

    /// A command with the name of a tab or of another command (also only in
    /// a translation: Center and Middle are one word in German) has the mark
    /// on its own button, and an item of the File menu has it in the menu,
    /// not on the small button next to File.
    #[test]
    fn the_mark_is_on_the_command_and_not_on_a_thing_of_its_name() {
        let mut tried = 0;
        for lang in ["en", "de", "es", "ja"] {
            crate::i18n::set_language(lang);
            for size in [Vec2::new(1366.0, 768.0), Vec2::new(360.0, 740.0)] {
                let mut s = Screen::in_language(size, lang);
                let ribbon = crate::ribbon::all_commands();
                let file = crate::ribbon::file_commands();
                let names: Vec<(Cmd, &str)> = ribbon.iter().map(|(c, ..)| (*c, c.meta().1)).collect();
                let double = |c: Cmd| {
                    let name = c.meta().1;
                    RibbonTab::ALL.iter().any(|t| t.label() == name)
                        || names.iter().any(|(o, n)| *o != c && *n == name)
                        || c == Cmd::New
                        || c == Cmd::Save
                };
                let mut marks: Vec<(Cmd, Rect)> = Vec::new();
                let all = ribbon.iter().map(|(c, ..)| *c).chain(file.iter().map(|(c, _)| *c));
                for cmd in all.filter(|c| double(*c) && !matches!(c, Cmd::Sketch(_))) {
                    if marks.iter().any(|(c, _)| *c == cmd) {
                        continue;
                    }
                    let target = target_of_command(cmd, RibbonTab::Digitize).unwrap();
                    let (at, itself) = s.show(target).unwrap();
                    if !itself {
                        continue;
                    }
                    tried += 1;
                    let what = format!("{lang} {size:?} {cmd:?} {at:?}");
                    let screen = Rect::from_min_size(Pos2::ZERO, size);
                    assert!(screen.contains_rect(at), "{what}");
                    for t in RibbonTab::ALL {
                        assert_ne!(button_rect(t.label(), false), Some(at), "{what}: the tab");
                    }
                    if matches!(target, Target::File(..)) {
                        assert!(at.width() > 100.0, "{what}: not in the menu");
                    }
                    let tab = s.app.state().settings.ribbon_tab;
                    let other = marks.iter().find(|(c, r)| {
                        *r == at
                            && !matches!(target, Target::File(..))
                            && ribbon.iter().any(|(o, t, _)| o == c && *t == tab)
                    });
                    assert_eq!(other, None, "{what}");
                    marks.push((cmd, at));
                }
            }
        }
        crate::i18n::set_language("en");
        assert!(tried > 40, "{tried}");
    }

    /// A folded panel has the mark until the user opens it; then the button
    /// in it has the mark. A click on the button ends it.
    #[test]
    fn the_mark_goes_from_the_folded_panel_to_the_button() {
        let mut s = Screen::new(Vec2::new(412.0, 820.0));
        let target = target_of_command(Cmd::Tool(crate::draw::Tool::Column), RibbonTab::Digitize).unwrap();
        let (way, itself) = s.show(target).unwrap();
        assert!(!itself, "the panel is folded on a phone");
        s.click(way.center());
        let (at, itself) = s.app.state().shown.as_ref().and_then(|s| s.at).unwrap();
        assert!(itself, "{at:?}");
        s.click(at.center());
        assert!(s.app.state().shown.is_none());
        assert_eq!(s.app.state().tool, crate::draw::Tool::Column);
    }

    /// In simple mode a command that it hides turns the full ribbon on, and
    /// a command that it has does not.
    #[test]
    fn simple_mode_gives_way() {
        let mut s = Screen::new(Vec2::new(1366.0, 768.0));
        s.app.state().settings.simple_mode = true;
        let show = |s: &mut Screen, c| {
            let t = target_of_command(c, RibbonTab::Digitize).unwrap();
            s.show(t).is_some()
        };
        assert!(show(&mut s, Cmd::Export));
        assert!(s.app.state().settings.simple_mode);
        assert!(show(&mut s, Cmd::Offsets));
        assert!(!s.app.state().settings.simple_mode);
        // A tool of a sketch: Start Sketch has the mark.
        let c = Cmd::Sketch(crate::ribbon::SketchCmd::Tool(crate::sketch::SketchTool::Line));
        assert!(show(&mut s, c));
        let shown = s.app.state().shown.clone().unwrap();
        assert_eq!(shown.target.command(), Some(Cmd::StartSketch));
    }

    /// A click on a command name in the Help window shows the command, and
    /// the text says why it cannot run now.
    #[test]
    fn a_link_in_the_help_shows_the_command() {
        let mut s = Screen::new(Vec2::new(1366.0, 768.0));
        s.app.state().open_help("ribbon-edit", None);
        s.frames(3, vec![]);
        s.app.state().show_link("Edit > Clipboard > Paste");
        s.frames(5, vec![]);
        let st = s.app.state();
        let shown = st.shown.clone().expect("a mark");
        assert_eq!(shown.target.command(), Some(Cmd::Paste));
        assert_eq!(st.settings.ribbon_tab, RibbonTab::Edit);
        let (_, _, why) = texts(st, &shown, true);
        assert!(why.is_some_and(|w| w.contains("Copy an object first")));
        st.show_link("No such thing");
        assert!(st.message.contains("No such thing"));
    }
}
