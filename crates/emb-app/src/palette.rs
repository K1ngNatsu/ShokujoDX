//! Find a tool or a setting (Ctrl+K, P10 Milestone 7, ADR 0253): one field
//! that finds the commands, the machines, the hoops and the settings. Type a
//! part of a name or an everyday word; the arrow keys select; Enter runs;
//! Esc closes. A command that cannot run now shows dimmed and says what to
//! do first.

use std::collections::HashMap;
use std::sync::OnceLock;

use eframe::egui::{self, Key, Modifiers};
use emb_model::HoopSelection;

use crate::app::AppState;
use crate::dock::FitScreen;
use crate::i18n::tr;
use crate::ribbon::{Cmd, RibbonTab, SelInfo};

/// Most commands in the list.
const MAX_SHOWN: usize = 14;

/// The state of the open window.
#[derive(Debug, Default, Clone)]
pub struct Palette {
    pub query: String,
    pub selected: usize,
}

/// What an entry of the list does.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Cmd(Cmd),
    /// Take this machine for the design.
    Machine(String),
    /// Take this hoop for the design.
    Hoop(String),
    /// Show this tab of the ribbon: the thing is a list or a field there.
    Tab(RibbonTab),
    /// Open the Options window.
    Setting(crate::workspace::OptionPage),
}

/// One entry of the list, with its texts in the language of the program.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub act: Act,
    pub name: String,
    /// What it does, for the tooltip and the search.
    pub tip: String,
    /// Where it is, for example "Output › Machine File".
    pub place: String,
    /// More words that find it.
    words: Vec<String>,
}

/// The everyday words of the commands: for each language, the name of the
/// command in the code and its words.
fn search_words() -> &'static HashMap<String, HashMap<String, String>> {
    static ALL: OnceLock<HashMap<String, HashMap<String, String>>> = OnceLock::new();
    ALL.get_or_init(|| toml::from_str(include_str!("../../../data/search-words.toml")).unwrap_or_default())
}

/// The everyday words of `cmd` in English and in the language of the
/// program.
fn words_of(cmd: Cmd) -> Vec<String> {
    let key = format!("{cmd:?}");
    ["en", crate::i18n::current()]
        .iter()
        .enumerate()
        .filter(|(i, lang)| *i == 0 || **lang != "en")
        .filter_map(|(_, lang)| search_words().get(*lang)?.get(&key))
        .flat_map(|w| plain(w).split_whitespace().map(str::to_string).collect::<Vec<_>>())
        .collect()
}

/// The commands: those of the ribbon, each one time, in ribbon order, then
/// those that only the File menu has.
fn commands() -> Vec<Entry> {
    let mut seen: Vec<Cmd> = Vec::new();
    let mut out = Vec::new();
    let ribbon = crate::ribbon::all_commands()
        .into_iter()
        .filter(|(cmd, ..)| cmd.here())
        .map(|(cmd, tab, panel)| (cmd, format!("{} › {}", tab.label(), tr(panel))));
    let file = crate::ribbon::file_commands()
        .into_iter()
        .map(|(cmd, group)| (cmd, format!("{} › {group}", tr("File"))));
    for (cmd, place) in ribbon.chain(file) {
        if seen.contains(&cmd) {
            continue;
        }
        seen.push(cmd);
        let (_, name, tip) = cmd.meta();
        out.push(Entry {
            act: Act::Cmd(cmd),
            name: name.to_string(),
            tip: tip.to_string(),
            place,
            words: words_of(cmd),
        });
    }
    out
}

/// The lists and settings that are no command: their name, more words and
/// where they are.
fn places() -> Vec<Entry> {
    let tab = |t: RibbonTab, panel: &'static str| (Act::Tab(t), format!("{} › {}", t.label(), tr(panel)));
    let setting = |page| (Act::Setting(page), tr("Options").to_string());
    use crate::workspace::OptionPage as P;
    let list: [((Act, String), &'static str, &'static str); 13] = [
        (
            tab(RibbonTab::Hoop, "Machine and Hoop"),
            tr("Machine"),
            "embroidery machine brand model",
        ),
        (tab(RibbonTab::Hoop, "Machine and Hoop"), tr("Hoop"), "frame size field"),
        (
            tab(RibbonTab::Color, "Thread Chart"),
            tr("Thread Chart"),
            "madeira isacord brand colors",
        ),
        (
            tab(RibbonTab::Color, "Fabric Color"),
            tr("Fabric Color"),
            "background shirt",
        ),
        (
            tab(RibbonTab::Stitches, "Stitch Types"),
            tr("Fill Type"),
            "tatami pattern satin",
        ),
        (
            tab(RibbonTab::Stitches, "Stitch Types"),
            tr("Outline Type"),
            "run bean chain",
        ),
        (
            setting(P::Units),
            tr("Units"),
            "inches inch mm millimeters metric imperial",
        ),
        (setting(P::Look), tr("Language"), "english deutsch espanol japanese"),
        (setting(P::Look), tr("Text size"), "bigger larger font zoom scale"),
        (setting(P::Look), tr("Theme"), "dark light mode colors"),
        (setting(P::Look), tr("High contrast"), "accessibility eyes"),
        (setting(P::Files), tr("Backup"), "autosave auto save recover"),
        (setting(P::Units), tr("Grid"), "spacing snap"),
    ];
    list.into_iter()
        .map(|((act, place), name, words)| Entry {
            tip: match act {
                Act::Tab(_) => tr("Shows the tab with this list.").to_string(),
                _ => tr("Opens the Options window.").to_string(),
            },
            act,
            name: name.to_string(),
            place,
            words: words.split_whitespace().map(str::to_string).collect(),
        })
        .collect()
}

/// All entries of the list for the state `st`.
pub fn entries(st: &AppState) -> Vec<Entry> {
    let mut out = commands();
    out.extend(places());
    for m in st.machines.machines.iter() {
        out.push(Entry {
            act: Act::Machine(m.id.clone()),
            name: m.name.clone(),
            tip: tr("Use this machine for the design.").to_string(),
            place: tr("Machine").to_string(),
            words: m.brand.as_deref().map(words_in).unwrap_or_default(),
        });
    }
    for h in st.hoops.hoops.iter() {
        out.push(Entry {
            act: Act::Hoop(h.id.clone()),
            name: h.name.clone(),
            tip: tr("Use this hoop for the design.").to_string(),
            place: tr("Hoop").to_string(),
            words: Vec::new(),
        });
    }
    out
}

/// `text` as the search compares it: lower case, with no accents.
fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'à'..='å' => 'a',
            'ç' => 'c',
            'è'..='ë' => 'e',
            'ì'..='ï' => 'i',
            'ñ' => 'n',
            'ò'..='ö' => 'o',
            'ù'..='ü' => 'u',
            'ý' | 'ÿ' => 'y',
            c => c,
        })
        .collect()
}

/// The words of `text`, as the search compares them.
fn words_in(text: &str) -> Vec<String> {
    plain(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// How well a word of the search fits a list of words: a whole word (0),
/// the start of a word (1), or not (`None`). Languages that write no
/// spaces find a part of a word.
fn fits(word: &str, words: &[String]) -> Option<u8> {
    if words.iter().any(|w| w == word) {
        return Some(0);
    }
    let no_spaces = word.chars().any(|c| c as u32 >= 0x3000);
    let part = |w: &String| w.starts_with(word) || (no_spaces && w.contains(word));
    words.iter().any(part).then_some(1)
}

/// The entries that match all words of `query`, best first: the whole
/// name, the start of the name, words of the name, everyday words, then
/// words of the tooltip.
pub fn search(all: &[Entry], query: &str) -> Vec<Entry> {
    let q = plain(query.trim());
    let mut words = words_in(&q);
    if words.is_empty() {
        return all.to_vec();
    }
    // "text on an arc" is "text arc": the small words are in no name.
    if words.len() > 1 && words.iter().any(|w| !crate::help::is_stop(w)) {
        words.retain(|w| !crate::help::is_stop(w));
    }
    let mut scored: Vec<(u8, usize, &Entry)> = all
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let name = plain(&e.name);
            let (in_name, in_tip) = (words_in(&e.name), words_in(&e.tip));
            // The worst fit of the words of the search counts.
            let each = words.iter().map(|w| {
                fits(w, &in_name)
                    .map(|n| 2 + n)
                    .or_else(|| fits(w, &e.words).map(|n| 4 + n))
                    .or_else(|| fits(w, &in_tip).map(|n| 6 + n))
            });
            let worst = each.collect::<Option<Vec<u8>>>()?.into_iter().max()?;
            let score = match () {
                _ if name == q => 0,
                _ if name.starts_with(&q) => 1,
                _ => worst,
            };
            // A command comes before a machine or a hoop.
            let list = matches!(e.act, Act::Machine(_) | Act::Hoop(_));
            Some((2 * score + u8::from(list), i, e))
        })
        .collect();
    scored.sort_by_key(|(s, i, _)| (*s, *i));
    scored.into_iter().map(|(_, _, e)| e.clone()).collect()
}

impl AppState {
    pub fn open_palette(&mut self) {
        self.palette = Some(Palette::default());
    }

    /// Does what an entry of the search does.
    fn run_entry(&mut self, act: &Act, ctx: &egui::Context) {
        match act {
            Act::Cmd(cmd) => self.run(*cmd, ctx),
            Act::Machine(id) => self.pick_machine(id.clone()),
            Act::Hoop(id) => self.pick_hoop(HoopSelection::Preset { id: id.clone() }),
            Act::Tab(tab) => {
                let mut s = self.settings.clone();
                s.ribbon_tab = *tab;
                s.ribbon_collapsed = false;
                if !RibbonTab::visible(s.simple_mode).contains(tab) {
                    s.simple_mode = false;
                }
                self.set_settings(s);
            }
            Act::Setting(page) => {
                self.options_page = *page;
                self.show_options = true;
            }
        }
    }
}

/// The Find a Command window, if it is open.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    let Some(mut pal) = st.palette.take() else { return };
    let all = entries(st);
    let found = search(&all, &pal.query);
    let (down, up, enter, esc) = ctx.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::ArrowUp),
            i.consume_key(Modifiers::NONE, Key::Enter),
            i.consume_key(Modifiers::NONE, Key::Escape),
        )
    });
    if esc {
        return;
    }
    let shown = found.len().min(MAX_SHOWN);
    if down && shown > 0 {
        pal.selected = (pal.selected + 1).min(shown - 1);
    }
    if up {
        pal.selected = pal.selected.saturating_sub(1);
    }
    pal.selected = pal.selected.min(shown.saturating_sub(1));
    let sel = SelInfo::of(st);
    let mut run: Option<Act> = None;
    let mut show: Option<Cmd> = None;
    let mut open = true;
    crate::kit::Window::new(tr("Find a Tool or a Setting"))
        .id(egui::Id::new("Find a Command"))
        .open(&mut open)
        .resizable(false)
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 34.0))
        .default_width(420.0)
        .fit_screen(ctx)
        .show(ctx, |ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(&mut pal.query)
                    .hint_text(tr("What do you want to do?"))
                    .desired_width(f32::INFINITY),
            );
            edit.request_focus();
            if edit.changed() {
                pal.selected = 0;
            }
            ui.add_space(4.0);
            if found.is_empty() {
                ui.weak(tr("Nothing has these words. Try one word, for example \"border\"."));
            }
            for (k, e) in found.iter().take(MAX_SHOWN).enumerate() {
                let cmd = match e.act {
                    Act::Cmd(c) => Some(c),
                    _ => None,
                };
                let why = cmd.and_then(|c| st.why_not(c, &sel));
                let keys = cmd.and_then(|c| c.keys(ctx)).unwrap_or_default();
                let resp = row(ui, e, &keys, why, k == pal.selected);
                if let Some(c) = cmd
                    && show_button(ui, resp.rect, &e.name, k == pal.selected)
                {
                    show = Some(c);
                }
                if resp.clicked() || (enter && k == pal.selected) {
                    match why {
                        None => run = Some(e.act.clone()),
                        Some(why) => st.message = format!("{}: {why}", e.name),
                    }
                }
            }
            if found.len() > MAX_SHOWN {
                ui.weak(crate::i18n::fill(
                    "{} more: type more letters.",
                    &[&(found.len() - MAX_SHOWN)],
                ));
            }
        });
    if let Some(target) = show.and_then(|c| crate::show_me::target_of_command(c, st.settings.ribbon_tab)) {
        st.show_me(target);
        return;
    }
    match run {
        Some(act) => {
            // The window closes first, so a command that opens a window gets the focus.
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            st.run_entry(&act, ctx);
        }
        None if open => st.palette = Some(pal),
        None => {}
    }
}

/// The width of the Show Me button of a row.
const SHOW_W: f32 = 28.0;

/// The Show Me button at the right end of the row `row` of a command
/// (ADR 0380). Returns `true` on a click.
fn show_button(ui: &mut egui::Ui, row: egui::Rect, name: &str, on: bool) -> bool {
    let rect = egui::Rect::from_min_max(
        egui::pos2(row.right() - SHOW_W, row.top()),
        egui::pos2(row.right(), row.top() + 24.0),
    );
    let id = ui.id().with(("show me", name, row.top() as i32));
    let resp = ui.interact(rect, id, egui::Sense::click());
    let text = crate::i18n::fill("Show Me: {}", &[&name]);
    let resp = crate::a11y::named(resp, &text).on_hover_text(tr("Show where this is on the ribbon"));
    let v = ui.visuals();
    let color = if on {
        crate::kit::text_on(v.selection.bg_fill)
    } else if resp.hovered() {
        v.strong_text_color()
    } else {
        v.weak_text_color()
    };
    if resp.hovered() && !on {
        ui.painter()
            .rect_filled(rect.shrink(2.0), 4.0, v.widgets.active.weak_bg_fill);
    }
    let icon = egui_phosphor::regular::CROSSHAIR;
    let font = egui::FontId::proportional(15.0);
    ui.painter()
        .text(rect.center(), egui::Align2::CENTER_CENTER, icon, font, color);
    resp.clicked()
}

/// One entry: its name and keys, and at the right where it is. For a
/// command that cannot run now, what to do first is under the name.
fn row(ui: &mut egui::Ui, e: &Entry, keys: &str, why: Option<&str>, on: bool) -> egui::Response {
    let width = ui.available_width();
    let height = if why.is_some() { 38.0 } else { 24.0 };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let resp = crate::a11y::named_toggle(resp, &e.name, on);
    let v = ui.visuals();
    let fill = v.selection.bg_fill;
    let (text, weak) = if on {
        ui.painter().rect_filled(rect, 4.0, fill);
        (crate::kit::text_on(fill), crate::kit::text_on(fill))
    } else {
        if resp.hovered() {
            ui.painter().rect_filled(rect, 4.0, v.widgets.hovered.weak_bg_fill);
        }
        (
            if why.is_some() {
                v.weak_text_color()
            } else {
                v.strong_text_color()
            },
            v.weak_text_color(),
        )
    };
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let y = rect.top() + 12.0;
    let small = egui::FontId::proportional(11.5);
    let place = p.layout_no_wrap(e.place.clone(), small.clone(), weak);
    let room = if matches!(e.act, Act::Cmd(_)) { SHOW_W } else { 8.0 };
    let place_x = rect.right() - room - place.size().x;
    p.galley(egui::pos2(place_x, y - place.size().y / 2.0), place, weak);
    let name = if keys.is_empty() {
        e.name.clone()
    } else {
        format!("{}   {keys}", e.name)
    };
    p.with_clip_rect(
        egui::Rect::from_min_max(rect.min, egui::pos2(place_x - 6.0, rect.bottom())).intersect(ui.clip_rect()),
    )
    .text(
        egui::pos2(rect.left() + 8.0, y),
        egui::Align2::LEFT_CENTER,
        name,
        egui::FontId::proportional(13.5),
        text,
    );
    if let Some(why) = why {
        p.text(
            egui::pos2(rect.left() + 8.0, y + 15.0),
            egui::Align2::LEFT_CENTER,
            why,
            small,
            weak,
        );
    }
    resp.on_hover_text(&e.tip)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    fn cmd_of(e: &Entry) -> Option<Cmd> {
        match e.act {
            Act::Cmd(c) => Some(c),
            _ => None,
        }
    }

    #[test]
    fn every_command_is_in_the_list_one_time() {
        let all = commands();
        assert!(all.len() > 250, "{}", all.len());
        for (i, e) in all.iter().enumerate() {
            assert!(!all[i + 1..].iter().any(|f| f.act == e.act), "{:?} two times", e.act);
        }
        for cmd in [Cmd::OptimizeOrder, Cmd::FindCommand, Cmd::SaveAs, Cmd::NewFromTemplate] {
            assert!(all.iter().any(|e| cmd_of(e) == Some(cmd)), "{cmd:?}");
        }
    }

    /// Each name in the file of the everyday words is a command.
    #[test]
    fn the_everyday_words_are_of_commands() {
        let names: Vec<String> = commands().iter().filter_map(cmd_of).map(|c| format!("{c:?}")).collect();
        let words = search_words();
        assert!(words.len() == 4 && words["en"].len() > 100);
        for (lang, list) in words {
            for (key, text) in list {
                assert!(names.contains(key), "{lang}: {key} is no command");
                assert_eq!(*text, text.to_lowercase(), "{lang}: {key}");
            }
        }
    }

    #[test]
    fn search_finds_names_first_then_words() {
        let h = Harness::empty();
        let all = entries(&h.st);
        let first = |q: &str| cmd_of(&search(&all, q)[0]);
        assert_eq!(first("shortest"), Some(Cmd::OptimizeOrder));
        assert_eq!(first("undo"), Some(Cmd::Undo));
        // A word of the tooltip only.
        let r = search(&all, "trims");
        assert!(r.iter().any(|e| cmd_of(e) == Some(Cmd::OptimizeOrder)));
        assert!(search(&all, "zzqx").is_empty());
    }

    /// The names that users of other programs know (the topic "If you know
    /// another embroidery program") find the command of the topic, in each
    /// language (P19 Part 1 Milestone 6).
    #[test]
    fn the_names_of_other_programs_find_our_command() {
        use crate::help::{Block, Span, blocks, spans};
        let mut wrong = Vec::new();
        let mut n = 0;
        for code in ["en", "de", "es", "ja"] {
            crate::i18n::set_language(code);
            let h = Harness::empty();
            let all = entries(&h.st);
            let topics = crate::help::file_topics(code);
            let topic = topics.iter().find(|t| t.id == "other-programs").unwrap();
            let rows = blocks(&topic.body).into_iter().find_map(|b| match b {
                Block::Table(rows) => Some(rows),
                _ => None,
            });
            for row in rows.unwrap().iter().skip(1) {
                let ours: Vec<String> = spans(&row[1])
                    .into_iter()
                    .filter_map(|s| match s {
                        Span::Bold(t) => Some(t),
                        _ => None,
                    })
                    .collect();
                for name in row[0].split([',', '、']) {
                    let found = search(&all, name);
                    n += 1;
                    if !found.iter().take(4).any(|e| ours.contains(&e.name)) {
                        let got: Vec<_> = found.iter().take(4).map(|e| e.name.clone()).collect();
                        wrong.push(format!("{code}: {name}: {got:?}, not {ours:?}"));
                    }
                }
            }
        }
        crate::i18n::set_active(None);
        assert!(n > 200, "{n}");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// What users type (the review of 2026-12-23): 21 of these words found
    /// nothing, and "hat" found each tooltip with "that".
    #[test]
    fn everyday_words_find_their_command() {
        use crate::draw::Tool;
        use crate::ribbon::Flag;
        let h = Harness::empty();
        let all = entries(&h.st);
        for (q, want) in [
            ("add text", Cmd::Tool(Tool::Lettering)),
            ("resize", Cmd::Tool(Tool::Select)),
            ("save dst", Cmd::Export),
            ("flip", Cmd::MirrorH),
            ("simulate", Cmd::Toggle(Flag::Player)),
            ("inches", Cmd::Options),
            ("preferences", Cmd::Options),
            ("merrow", Cmd::Borders),
            ("eraser", Cmd::Delete),
            ("pencil", Cmd::Tool(Tool::Freehand)),
            ("image", Cmd::Import),
            ("jpg", Cmd::Import),
            ("applique", Cmd::Tool(Tool::Applique)),
            ("knockdown", Cmd::Laydown),
            ("topping", Cmd::Laydown),
            ("digitize", Cmd::PictureWizard),
            ("auto digitize", Cmd::PictureWizard),
            ("distribute", Cmd::Space(true)),
            ("madeira", Cmd::ThreadsPanel),
            ("arc text", Cmd::LetteringOnLine),
            ("heart", Cmd::ClipartPanel),
            ("hat", Cmd::Puff),
            ("pes", Cmd::Export),
            ("circle", Cmd::Tool(Tool::Ellipse)),
            ("change color", Cmd::ThreadsPanel),
        ] {
            let r = search(&all, q);
            let at = r.iter().position(|e| cmd_of(e) == Some(want));
            assert!(at.is_some_and(|k| k < 5), "{q}: {want:?} is at {at:?}");
        }
        assert!(search(&all, "hat").len() < 12);
        // Machines, hoops and settings.
        let r = search(&all, "topaz 20");
        assert!(
            matches!(&r[0].act, Act::Machine(id) if id == "husqvarna_topaz20"),
            "{:?}",
            r[0]
        );
        assert!(
            search(&all, "language")
                .iter()
                .any(|e| matches!(e.act, Act::Setting(_)))
        );
    }

    #[test]
    fn ctrl_k_opens_and_enter_runs() {
        let mut h = Harness::empty();
        h.press(Modifiers::COMMAND, Key::K);
        assert!(h.st.palette.is_some());
        h.st.palette.as_mut().unwrap().query = "select all".into();
        h.frame(vec![]);
        h.press(Modifiers::NONE, Key::Enter);
        assert!(h.st.palette.is_none(), "the command ran and the window closed");
        assert!(!h.st.message.contains("cannot run"), "{}", h.st.message);
        // Esc closes it with no command.
        h.press(Modifiers::COMMAND, Key::K);
        h.press(Modifiers::NONE, Key::Escape);
        assert!(h.st.palette.is_none());
    }
}
