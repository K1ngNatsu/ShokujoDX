//! The keyboard shortcuts of the user (P30 Milestone 1, ADR 0310).
//!
//! Each command of the ribbon and of the File menu can have a key. The
//! settings keep only the keys that the user changed, by the id of the
//! command ([`id`]); the other commands have their standard keys. All parts
//! of the program ask this module for the key of a command: the keys
//! ([`presses`]), the tooltips and menus ([`text`]), the messages ([`said`])
//! and the help ([`in_help`]). The keys of sketch mode are their own table
//! (`sketch::keys`, ADR 0232).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use eframe::egui::{self, Event, Key, KeyboardShortcut, Modifiers};
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::i18n::{fill, tr, tr_as};
use crate::ribbon::{Cmd, SelInfo};

/// The file name ending of a set of shortcuts.
pub const FILE_EXTENSION: &str = "embkeys";
/// The largest file that the program reads, in bytes.
const MAX_FILE: u64 = 1_000_000;
/// The longest name of a set.
const MAX_NAME: usize = 60;

/// The keys that a user changed: the id of the command and its key as
/// [`Keys::code`] writes it. An empty text: the command has no key.
pub type KeyMap = BTreeMap<String, String>;

/// The shortcuts in the settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutSettings {
    /// The keys in use.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub keys: KeyMap,
    /// The sets that the user saved.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<KeySet>,
}

impl ShortcutSettings {
    pub fn is_standard(&self) -> bool {
        *self == ShortcutSettings::default()
    }
}

/// A set of shortcuts with a name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeySet {
    pub name: String,
    pub keys: KeyMap,
}

/// The file of a set.
#[derive(Serialize, Deserialize)]
struct KeyFile {
    /// Always [`KIND`].
    kind: String,
    version: u32,
    #[serde(default)]
    name: String,
    keys: KeyMap,
}

const KIND: &str = "shokujodx-shortcuts";
/// The version of the files that this program writes and reads.
const VERSION: u32 = 1;

// ---- A key with its modifiers ----

/// A key with the modifiers that it needs. `cmd` is Ctrl, and Cmd on macOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keys {
    pub cmd: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Key,
}

const fn plain(key: Key) -> Keys {
    Keys {
        cmd: false,
        shift: false,
        alt: false,
        key,
    }
}

const fn ctrl(key: Key) -> Keys {
    Keys {
        cmd: true,
        ..plain(key)
    }
}

const fn ctrl_shift(key: Key) -> Keys {
    Keys {
        shift: true,
        ..ctrl(key)
    }
}

impl Keys {
    /// The key of a key press. `None`: the Ctrl key of a Mac, which is not
    /// its key for commands.
    pub fn of(key: Key, m: Modifiers) -> Option<Keys> {
        (!m.ctrl || m.command).then_some(Keys {
            cmd: m.command,
            shift: m.shift,
            alt: m.alt,
            key,
        })
    }

    /// The same press on each keyboard: with Shift, `[` gives `{` on most
    /// keyboards, and a sign that needs Shift on one keyboard needs none on
    /// another one.
    fn norm(self) -> Keys {
        match self.key {
            Key::OpenCurlyBracket => Keys {
                key: Key::OpenBracket,
                shift: true,
                ..self
            },
            Key::CloseCurlyBracket => Keys {
                key: Key::CloseBracket,
                shift: true,
                ..self
            },
            Key::Plus | Key::Equals | Key::Colon | Key::Questionmark | Key::Exclamationmark | Key::Pipe => {
                Keys { shift: false, ..self }
            }
            _ => self,
        }
    }

    /// The text in the settings and in a file. It is the same on each
    /// computer and in each language.
    pub fn code(self) -> String {
        let mut s = String::new();
        for (on, name) in [(self.cmd, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
            if on {
                s.push_str(name);
            }
        }
        s + self.key.name()
    }

    /// Reads [`Keys::code`].
    pub fn parse(text: &str) -> Option<Keys> {
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let key = Key::from_name(parts.pop()?)?;
        let mut k = plain(key);
        for p in parts {
            let on = match p {
                "Ctrl" => &mut k.cmd,
                "Alt" => &mut k.alt,
                "Shift" => &mut k.shift,
                _ => return None,
            };
            if std::mem::replace(on, true) {
                return None;
            }
        }
        Some(k)
    }

    /// The text for the user, with the names of the keys on their keyboard.
    pub fn text(self, ctx: &egui::Context) -> String {
        let mut m = Modifiers::NONE;
        m.command = self.cmd;
        m.shift = self.shift;
        m.alt = self.alt;
        if ctx.os().is_mac() {
            return ctx.format_shortcut(&KeyboardShortcut::new(m, self.key));
        }
        let mut s = String::new();
        for (on, n) in [(self.cmd, 0), (self.alt, 1), (self.shift, 2)] {
            if on {
                s.push_str(tr_as(KEY_NAMES[n].0, KEY_NAMES[n].1));
                s.push('+');
            }
        }
        let name = KEY_NAMES[3..].iter().find(|(_, en)| match self.key {
            Key::Delete => *en == "Del",
            Key::Quote => false,
            k => *en == k.name(),
        });
        s.push_str(match (name, self.key) {
            (Some((key, en)), _) => tr_as(key, en),
            (None, Key::Quote) => "'",
            (None, Key::IntlBackslash) => "<",
            (None, Key::Minus) => "-",
            (None, k) => k.symbol_or_name(),
        });
        s
    }
}

/// The names of keys that are not the same on each keyboard: the key of the
/// translation and the English name.
pub(crate) const KEY_NAMES: [(&str, &str); 8] = [
    ("Ctrl (key)", "Ctrl"),
    ("Alt (key)", "Alt"),
    ("Shift (key)", "Shift"),
    ("Del (key)", "Del"),
    ("Home (key)", "Home"),
    ("End (key)", "End"),
    ("Insert (key)", "Insert"),
    ("Tab (key)", "Tab"),
];

// ---- The commands ----

/// The id of a command in the settings and in a file of shortcuts.
pub fn id(cmd: Cmd) -> String {
    format!("{cmd:?}")
}

/// The commands that can have a key: those of the ribbon and of the File
/// menu, each one time, with their place ("Arrange", "File"). The commands
/// of sketch mode have their own keys (`sketch::keys`).
pub fn commands() -> Vec<(Cmd, &'static str)> {
    let mut out: Vec<(Cmd, &'static str)> = Vec::new();
    let ribbon = crate::ribbon::all_commands()
        .into_iter()
        .map(|(c, tab, _)| (c, tab.label()));
    let file = crate::ribbon::file_commands().into_iter().map(|(c, _)| (c, tr("File")));
    for (c, place) in ribbon.chain(file) {
        if !matches!(c, Cmd::Sketch(_)) && !out.iter().any(|(x, _)| *x == c) {
            out.push((c, place));
        }
    }
    out
}

/// The keys that come to the program as an event of the clipboard, not as a
/// key: they always work.
fn fixed(cmd: Cmd) -> bool {
    matches!(cmd, Cmd::Cut | Cmd::Copy | Cmd::Paste)
}

/// The standard keys of a command: the first one shows.
pub fn standard(cmd: Cmd) -> &'static [Keys] {
    match cmd {
        Cmd::New => &const { [ctrl(Key::N)] },
        Cmd::Open => &const { [ctrl(Key::O)] },
        Cmd::Save => &const { [ctrl(Key::S)] },
        Cmd::SaveAs => &const { [ctrl_shift(Key::S)] },
        Cmd::Import => &const { [ctrl(Key::I)] },
        Cmd::Export => &const { [ctrl(Key::E)] },
        Cmd::FindCommand => &const { [ctrl(Key::K)] },
        Cmd::Undo => &const { [ctrl(Key::Z)] },
        Cmd::Redo => &const { [ctrl(Key::Y), ctrl_shift(Key::Z)] },
        Cmd::Cut => &const { [ctrl(Key::X)] },
        Cmd::Copy => &const { [ctrl(Key::C)] },
        Cmd::Paste => &const { [ctrl(Key::V)] },
        Cmd::Duplicate => &const { [ctrl(Key::D)] },
        Cmd::CopyAgain => &const { [ctrl_shift(Key::D)] },
        Cmd::Delete => &const { [plain(Key::Delete)] },
        Cmd::SelectAll => &const { [ctrl(Key::A)] },
        Cmd::SelectNext => &const { [plain(Key::Tab)] },
        Cmd::SelectPrev => {
            &const {
                [Keys {
                    shift: true,
                    ..plain(Key::Tab)
                }]
            }
        }
        Cmd::Join => &const { [ctrl(Key::J)] },
        Cmd::RotateCw => &const { [ctrl(Key::R)] },
        Cmd::RotateCcw => &const { [ctrl_shift(Key::R)] },
        Cmd::MirrorH => &const { [plain(Key::H)] },
        Cmd::MirrorV => &const { [plain(Key::V)] },
        Cmd::HideSelected => {
            &const {
                [Keys {
                    alt: true,
                    ..plain(Key::V)
                }]
            }
        }
        // Sew order = stacking order, so these follow the usual "bring
        // forward / send backward" keys.
        Cmd::ToStart => &const { [ctrl_shift(Key::OpenBracket)] },
        Cmd::BackOne => &const { [ctrl(Key::OpenBracket)] },
        Cmd::ForwardOne => &const { [ctrl(Key::CloseBracket)] },
        Cmd::ToEnd => &const { [ctrl_shift(Key::CloseBracket)] },
        Cmd::ZoomExtents => &const { [plain(Key::Home)] },
        Cmd::ZoomIn => &const { [plain(Key::Plus), plain(Key::Equals)] },
        Cmd::ZoomOut => &const { [plain(Key::Minus)] },
        Cmd::TurnProduct => &const { [ctrl_shift(Key::T)] },
        _ => &[],
    }
}

/// Why the user cannot give the key `k` to a command. `None`: it is free
/// for the commands.
pub fn refused(k: Keys, mac: bool) -> Option<&'static str> {
    use Key::*;
    let canvas = tr("The canvas, the draw tools and the windows need this key.");
    let system = tr("The system of the computer needs this key.");
    let plain_key = !k.cmd && !k.alt;
    Some(match k.key {
        ShiftLeft | ShiftRight | ControlLeft | ControlRight | AltLeft | AltRight | SuperLeft | SuperRight => {
            tr("Push one more key with it.")
        }
        // A press with Ctrl and Alt is also AltGr: @ on a German keyboard.
        _ if k.cmd && k.alt => tr("Ctrl and Alt together type a character on many keyboards."),
        Escape | Enter | Backspace | Space | Tab | ArrowDown | ArrowLeft | ArrowRight | ArrowUp | PageUp | PageDown
        | Comma | Period => canvas,
        F1 | F6 => tr("F1 opens the help, and F6 goes to the ribbon."),
        Copy | Cut | Paste => tr("Cut, Copy and Paste have this key."),
        C | X | V if k.cmd => tr("Cut, Copy and Paste have this key."),
        Delete if k.shift && plain_key => tr("Cut, Copy and Paste have this key."),
        Insert if k.shift || k.cmd => tr("Cut, Copy and Paste have this key."),
        Plus | Minus | Equals | Num0 if k.cmd => tr("This key changes the size of all text."),
        F10 | BrowserBack => system,
        F4 if k.alt => system,
        Q | H | M if mac && k.cmd => system,
        _ => return None,
    })
}

// ---- The table ----

/// The keys of all commands, made from the settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// Each command with its keys, in the order of [`commands`].
    rows: Vec<(Cmd, Vec<Keys>)>,
}

/// Two commands that have the same key: the key, the command that gets it
/// and the other one.
#[derive(Debug, Clone, PartialEq)]
pub struct Clash {
    pub keys: Keys,
    pub first: Cmd,
    pub second: Cmd,
}

/// The key that `map` gives to `cmd`: `None` if the map does not say it, or
/// if this computer cannot use what it says.
fn own(map: &KeyMap, cmd: Cmd, mac: bool) -> Option<Option<Keys>> {
    let text = map.get(&id(cmd))?;
    if text.trim().is_empty() {
        return Some(None);
    }
    let k = Keys::parse(text)?;
    (standard(cmd).contains(&k) || refused(k, mac).is_none()).then_some(Some(k))
}

impl Table {
    /// The keys of `map`, and the clashes. A key of the user comes before a
    /// standard key, then the first command in the order of the ribbon.
    pub fn new(map: &KeyMap, mac: bool) -> (Table, Vec<Clash>) {
        let cmds = commands();
        let mut rows: Vec<(Cmd, Vec<Keys>)> = cmds.iter().map(|(c, _)| (*c, Vec::new())).collect();
        let mut clashes = Vec::new();
        let mut used: Vec<(Keys, Cmd)> = Vec::new();
        for of_user in [true, false] {
            for row in &mut rows {
                let cmd = row.0;
                let mine = own(map, cmd, mac);
                let want: Vec<Keys> = match (of_user, mine) {
                    (true, Some(k)) => k.into_iter().collect(),
                    (false, None) => standard(cmd).to_vec(),
                    // The keys of the clipboard always work.
                    (false, Some(_)) if fixed(cmd) => standard(cmd).to_vec(),
                    _ => continue,
                };
                for (n, k) in want.into_iter().enumerate() {
                    match used.iter().find(|(u, _)| u.norm() == k.norm()) {
                        // A second standard key gives way: the first one
                        // still runs the command.
                        Some(_) if n > 0 => {}
                        Some((_, first)) if *first != cmd => clashes.push(Clash {
                            keys: k,
                            first: *first,
                            second: cmd,
                        }),
                        Some(_) => {}
                        None => {
                            used.push((k, cmd));
                            row.1.push(k);
                        }
                    }
                }
            }
        }
        (Table { rows }, clashes)
    }

    pub fn keys_of(&self, cmd: Cmd) -> &[Keys] {
        self.rows.iter().find(|(c, _)| *c == cmd).map_or(&[], |(_, k)| k)
    }

    /// The command that has exactly this key.
    pub fn owner(&self, k: Keys) -> Option<Cmd> {
        self.rows
            .iter()
            .find(|(_, v)| v.iter().any(|x| x.norm() == k.norm()))
            .map(|(c, _)| *c)
    }

    /// The command that a press of `k` runs. A press with one more modifier
    /// is another key: without its command it does nothing, so a key that the
    /// user moved never runs the command of its neighbor.
    pub fn command(&self, k: Keys) -> Option<Cmd> {
        self.owner(k)
    }
}

/// The table of the frame, with what it was made from.
struct Current {
    map: KeyMap,
    mac: bool,
    lang: String,
    table: Table,
    texts: Vec<(Cmd, String)>,
}

thread_local! {
    static CURRENT: RefCell<Option<Rc<Current>>> = const { RefCell::new(None) };
}

/// Keeps the keys of the settings for the frame, for the parts of the
/// program that show them.
pub fn publish(ctx: &egui::Context, s: &ShortcutSettings) {
    let mac = ctx.os().is_mac();
    let lang = crate::i18n::current();
    let same = CURRENT.with_borrow(|c| {
        c.as_ref()
            .is_some_and(|c| c.map == s.keys && c.mac == mac && c.lang == lang)
    });
    if !same {
        let c = make(ctx, &s.keys, mac, lang);
        CURRENT.set(Some(Rc::new(c)));
    }
}

fn make(ctx: &egui::Context, map: &KeyMap, mac: bool, lang: &str) -> Current {
    let table = Table::new(map, mac).0;
    let texts = table
        .rows
        .iter()
        .filter_map(|(c, k)| Some((*c, k.first()?.text(ctx))))
        .collect();
    Current {
        map: map.clone(),
        mac,
        lang: lang.to_string(),
        table,
        texts,
    }
}

/// The current table; the standard one before the first frame.
fn current() -> Rc<Current> {
    CURRENT.with_borrow_mut(|c| {
        let lang = crate::i18n::current();
        match c {
            Some(c) if c.lang == lang => c.clone(),
            _ => {
                let map = c.as_ref().map(|c| c.map.clone()).unwrap_or_default();
                let ctx = egui::Context::default();
                // The names of the keys, no symbols: a new context has no fonts.
                ctx.set_os(egui::os::OperatingSystem::Windows);
                let new = Rc::new(make(&ctx, &map, cfg!(target_os = "macos"), lang));
                *c = Some(new.clone());
                new
            }
        }
    })
}

/// `true` if a command has the key `k` now.
#[cfg(target_arch = "wasm32")]
pub fn owned(k: Keys) -> bool {
    current().table.owner(k).is_some()
}

/// The key of a command, as text, if it has one.
pub fn text(cmd: Cmd) -> Option<String> {
    current().texts.iter().find(|(c, _)| *c == cmd).map(|(_, t)| t.clone())
}

/// A menu item with the key of its command.
pub fn item(label: &str, cmd: Cmd) -> egui::Button<'_> {
    match text(cmd) {
        Some(k) => egui::Button::new(label).shortcut_text(k),
        None => egui::Button::new(label),
    }
}

/// The key of a command for a message. With no key: the place of the
/// command ("Edit > Undo"), so the message still says what to do.
pub fn said(cmd: Cmd) -> String {
    text(cmd).unwrap_or_else(|| {
        let name = cmd.meta().1;
        match commands().into_iter().find(|(c, _)| *c == cmd) {
            Some((_, place)) => format!("{place} > {name}"),
            None => name.to_string(),
        }
    })
}

/// The changed keys of the table, for a cache of texts that shows them.
pub fn published() -> KeyMap {
    current().map.clone()
}

/// The start of a link of the help that is a key: `[Ctrl+Z](key:Undo)`.
pub const LINK: &str = "key:";

/// The Markdown text of a topic with the keys of now: each link
/// `[Ctrl+Z](key:Undo)` becomes the bold key of the command.
pub fn in_help(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(at) = rest.find("](key:") {
        let (Some(open), Some(end)) = (rest[..at].rfind('['), rest[at..].find(')')) else {
            break;
        };
        let what = &rest[at + 2 + LINK.len()..at + end];
        let shown = commands()
            .into_iter()
            .find(|(c, _)| id(*c) == what)
            .map_or_else(|| rest[open + 1..at].to_string(), |(c, _)| said(c));
        out.push_str(&rest[..open]);
        out.push_str(&format!("**{shown}**"));
        rest = &rest[at + end + 1..];
    }
    out + rest
}

// ---- The keys of a frame ----

/// The commands of the keys that the user pushed in this frame, taken from
/// the input, and if the key only repeats because it is held. The text that
/// such a key types goes too: else a field that the command opens gets it.
pub fn presses(ctx: &egui::Context) -> Vec<(Cmd, bool)> {
    let now = current();
    // The standard keys of the clipboard come as its events.
    let event = |c: Cmd, k: Keys| fixed(c) && standard(c).iter().any(|x| x.norm() == k.norm());
    take_if(ctx, |k| now.table.command(k).filter(|c| !event(*c, k)))
}

/// Takes the key of one command from the input. While the user types in a
/// field: only a key that types nothing (with Ctrl, or a function key).
pub fn take(ctx: &egui::Context, cmd: Cmd) -> bool {
    let typing = ctx.memory(|m| m.focused()).is_some();
    let now = current();
    let silent = |k: Keys| k.cmd || function_key(k.key);
    !take_if(ctx, |k| {
        ((!typing || silent(k)) && now.table.command(k) == Some(cmd)).then_some(cmd)
    })
    .is_empty()
}

fn function_key(k: Key) -> bool {
    let n = k.name();
    n.len() > 1 && n.starts_with('F') && n[1..].chars().all(|c| c.is_ascii_digit())
}

/// For each event: it is a key that types a sign with AltGr (@ is AltGr+Q on
/// a German keyboard). The window system layer gives such a press as the plain
/// key Q, with no modifier (winit takes Ctrl and Alt away on Windows, and
/// other systems do not have them). So it is never the key of a command.
pub(crate) fn typed_with_altgr(i: &egui::InputState) -> Vec<bool> {
    let right_alt = |e: &Event| {
        matches!(
            e,
            Event::Key {
                key: Key::AltRight,
                pressed: true,
                ..
            }
        )
    };
    // The right Alt key of a keyboard with no AltGr is Alt.
    let altgr = !i.modifiers.alt && (i.keys_down.contains(&Key::AltRight) || i.events.iter().any(right_alt));
    (0..i.events.len())
        .map(|n| {
            let Event::Key { key, modifiers: m, .. } = &i.events[n] else {
                return false;
            };
            // Also with no sign of the right Alt key: a letter that types no
            // letter. (A digit can type a sign: AZERTY.)
            let letter = key.name().len() == 1 && key.name().as_bytes()[0].is_ascii_uppercase();
            let sign = match i.events.get(n + 1) {
                Some(Event::Text(t)) => !t.is_empty() && !t.chars().any(char::is_alphanumeric),
                _ => false,
            };
            !m.alt && (altgr || letter && sign)
        })
        .collect()
}

fn take_if(ctx: &egui::Context, mut find: impl FnMut(Keys) -> Option<Cmd>) -> Vec<(Cmd, bool)> {
    ctx.input_mut(|i| {
        let mut altgr = typed_with_altgr(i).into_iter();
        let mut out: Vec<(Cmd, bool)> = Vec::new();
        let mut typed = false;
        i.events.retain(|e| match (e, altgr.next().unwrap_or(false)) {
            (
                Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                },
                sign,
            ) => {
                typed = false;
                let key = Keys::of(*key, *modifiers).filter(|_| !sign);
                let Some(c) = key.and_then(&mut find) else {
                    return true;
                };
                if !out.iter().any(|(x, _)| *x == c) {
                    out.push((c, *repeat));
                }
                typed = true;
                false
            }
            // The text of the key that was taken.
            (Event::Text(_), _) if typed => {
                typed = false;
                false
            }
            _ => true,
        });
        out
    })
}

impl AppState {
    /// Runs the command of a shortcut. The keys that the program always had
    /// work as before: they do nothing when there is nothing to do, and
    /// Space does not repeat them.
    pub(crate) fn run_shortcut(&mut self, cmd: Cmd, repeat: bool, ctx: &egui::Context) {
        use emb_model::Step;
        match cmd {
            Cmd::Export => self.open_export(),
            Cmd::SaveAs => {
                self.save_as();
            }
            Cmd::Save => {
                self.save();
            }
            Cmd::New => self.request(crate::file::Pending::New),
            Cmd::Open => self.request(crate::file::Pending::Open(None)),
            Cmd::Import => self.import_any_dialog(),
            Cmd::HideSelected => self.hide_selection(),
            Cmd::TurnProduct => self.turn_product(),
            Cmd::ZoomIn => self.zoom_by(1.5),
            Cmd::ZoomOut => self.zoom_by(1.0 / 1.5),
            Cmd::SelectNext => self.select_step(true),
            Cmd::SelectPrev => self.select_step(false),
            Cmd::Duplicate => self.duplicate_selection(),
            Cmd::Join => {
                if self.selection.len() > 1 {
                    self.join_selection();
                }
            }
            Cmd::RotateCw | Cmd::RotateCcw | Cmd::MirrorH | Cmd::MirrorV if self.selection.is_empty() => {}
            Cmd::RotateCw => self.rotate_selection(90.0),
            Cmd::RotateCcw => self.rotate_selection(-90.0),
            Cmd::MirrorH => self.mirror_selection(true),
            Cmd::MirrorV => self.mirror_selection(false),
            Cmd::Undo => self.undo(),
            Cmd::Redo => self.redo(),
            Cmd::Delete if self.sketch.is_none() => self.delete_selected(),
            Cmd::ZoomExtents => self.fit_requested = true,
            Cmd::SelectAll => self.select_all(),
            Cmd::ToStart => self.sequence_selected(tr("Move to Start"), |d, ids| d.move_objects_to_start(ids)),
            Cmd::ToEnd => self.sequence_selected(tr("Move to End"), |d, ids| d.move_objects_to_end(ids)),
            Cmd::BackOne => {
                self.sequence_selected(tr("Move Back One"), |d, ids| d.step_objects(ids, Step::Backward));
            }
            Cmd::ForwardOne => {
                self.sequence_selected(tr("Move Forward One"), |d, ids| d.step_objects(ids, Step::Forward));
            }
            Cmd::FindCommand => self.open_palette(),
            // A key of the user for the clipboard: as Ctrl+X, Ctrl+C and Ctrl+V.
            Cmd::Cut | Cmd::Copy | Cmd::Paste if repeat || self.drag.is_some() || self.kiosk.is_some() => {}
            Cmd::Cut => self.cut_selection(ctx),
            Cmd::Copy => self.copy_selection(ctx),
            Cmd::Paste => {
                self.paste_key.ask();
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                ctx.request_repaint();
            }
            // A key that the user gave to a command: as its button. Not again
            // and again while the key is held, and not in a drag or in the
            // kiosk of a shop, which has no such button.
            _ if repeat || self.drag.is_some() || self.kiosk.is_some() => {}
            _ => match self.why_not(cmd, &SelInfo::of(self)) {
                None => self.run(cmd, ctx),
                Some(why) => self.message = format!("{}: {why}", cmd.meta().1),
            },
        }
    }
}

// ---- Files ----

/// Reads the file of a set: its name and its keys.
pub fn read_file(p: &std::path::Path) -> Result<KeySet, String> {
    let bad = || tr("This file has no keyboard shortcuts of the program.").to_string();
    // (An upload of the browser has no metadata.)
    if emb_geom::fs::metadata(p).is_ok_and(|m| m.len() > MAX_FILE) {
        return Err(bad());
    }
    let bytes = emb_geom::fs::read(p).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(bad());
    }
    let f: KeyFile = serde_json::from_slice(&bytes).map_err(|_| bad())?;
    if f.kind != KIND {
        return Err(bad());
    }
    if f.version > VERSION {
        return Err(tr(
            "A newer version of the program wrote this file of keyboard shortcuts. Update the program first.",
        )
        .into());
    }
    let name = if f.name.trim().is_empty() {
        p.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        f.name
    };
    Ok(KeySet {
        name: name.trim().chars().take(MAX_NAME).collect(),
        keys: f.keys,
    })
}

/// Writes the file of a set.
pub fn write_file(p: &std::path::Path, set: &KeySet) -> Result<(), String> {
    let f = KeyFile {
        kind: KIND.into(),
        version: VERSION,
        name: set.name.clone(),
        keys: set.keys.clone(),
    };
    let text = serde_json::to_string_pretty(&f).map_err(|e| e.to_string())?;
    emb_geom::file::write(p, text).map_err(|e| format!("{}: {e}", p.display()))
}

// ---- The window ----

/// The Change Shortcuts window. Its changes are a draft: they work after
/// **Use These Keys**.
#[derive(Debug, Clone, Default)]
pub struct ShortcutsWindow {
    /// The keys that the window shows (`None`: the window is closed).
    pub draft: Option<KeyMap>,
    query: String,
    only_changed: bool,
    /// The command that waits for its key.
    pub waits: Option<Cmd>,
    /// The key that the user pushed is the key of another command: the
    /// command, the key and the other command.
    pub ask: Option<(Cmd, Keys, Cmd)>,
    /// What to say under the list (an answer or an error).
    pub note: String,
    /// The name of the set for **Save Set**.
    pub name: String,
}

impl AppState {
    /// Opens the Change Shortcuts window with the keys in use, or closes it.
    pub fn toggle_shortcuts(&mut self) {
        let w = &mut self.shortcuts_window;
        if w.draft.is_some() {
            *w = ShortcutsWindow::default();
            return;
        }
        let s = &self.settings.shortcuts;
        let name = s.sets.iter().find(|x| x.keys == s.keys).map(|x| x.name.clone());
        *w = ShortcutsWindow {
            draft: Some(s.keys.clone()),
            name: name.unwrap_or_default(),
            ..Default::default()
        };
    }

    /// While the window waits for a key, it takes all keys. `true`: it took
    /// them.
    pub(crate) fn shortcut_waits(&mut self, ctx: &egui::Context) -> bool {
        let Some(cmd) = self.shortcuts_window.waits else {
            return false;
        };
        // The window closed, or a question of the program is in front of it.
        if self.shortcuts_window.draft.is_none() || self.asks() {
            self.shortcuts_window.waits = None;
            return false;
        }
        let mut got = None;
        let mut sign = false;
        ctx.input_mut(|i| {
            let mut altgr = typed_with_altgr(i).into_iter();
            i.events.retain(|e| {
                let typed = altgr.next().unwrap_or(false);
                let k = match e {
                    Event::Key { key, pressed: true, .. } if typed => {
                        sign |= !modifier(*key);
                        None
                    }
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => Keys::of(*key, *modifiers),
                    Event::Copy | Event::Cut | Event::Paste(_) => Some(ctrl(Key::C)),
                    Event::Key { .. } | Event::Text(_) => None,
                    _ => return true,
                };
                got = got.or(k.filter(|k| !modifier(k.key)));
                false
            });
        });
        if let Some(k) = got {
            self.push_shortcut(cmd, k, ctx.os().is_mac());
        } else if sign {
            self.shortcuts_window.note = tr("AltGr types a character with this key. Push another key.").into();
        }
        true
    }

    /// Gives the key `k` to `cmd` in the draft of the window, or asks when
    /// another command has it.
    pub fn push_shortcut(&mut self, cmd: Cmd, k: Keys, mac: bool) {
        let w = &mut self.shortcuts_window;
        let Some(draft) = &w.draft else { return };
        w.note.clear();
        w.ask = None;
        if k == plain(Key::Escape) {
            w.waits = None;
            return;
        }
        if let Some(why) = refused(k, mac).filter(|_| !standard(cmd).contains(&k)) {
            // The window still waits: the user can push another key.
            w.note = why.to_string();
            return;
        }
        w.waits = None;
        let owner = Table::new(draft, mac).0.owner(k).filter(|c| *c != cmd);
        match owner {
            Some(other) => w.ask = Some((cmd, k, other)),
            None => set_key(w.draft.as_mut().expect("the draft"), cmd, Some(k)),
        }
    }

    /// The answer **Use It Here**: the other command loses the key.
    pub fn take_shortcut_from(&mut self, mac: bool) {
        let w = &mut self.shortcuts_window;
        if let (Some((cmd, k, other)), Some(draft)) = (w.ask.take(), w.draft.as_mut()) {
            // A second key of the other command stays.
            let left = Table::new(draft, mac).0;
            let left = left.keys_of(other).iter().copied().find(|x| x.norm() != k.norm());
            set_key(draft, other, left);
            set_key(draft, cmd, Some(k));
        }
    }

    /// **Use These Keys**: the draft becomes the keys of the program.
    pub fn use_shortcuts(&mut self) {
        if let Some(keys) = self.shortcuts_window.draft.take() {
            let mut s = self.settings.clone();
            s.shortcuts.keys = keys;
            self.set_settings(s);
            self.shortcuts_window = ShortcutsWindow::default();
            self.message = tr("The new keyboard shortcuts work now.").into();
        }
    }

    /// Keeps the draft as a set with the name of the window. A set of the
    /// same name takes the new keys.
    pub fn save_shortcut_set(&mut self) {
        let name: String = self.shortcuts_window.name.trim().chars().take(MAX_NAME).collect();
        let Some(keys) = self.shortcuts_window.draft.clone().filter(|_| !name.is_empty()) else {
            return;
        };
        let mut s = self.settings.clone();
        match s.shortcuts.sets.iter_mut().find(|x| x.name == name) {
            Some(x) => x.keys = keys,
            None => s.shortcuts.sets.push(KeySet {
                name: name.clone(),
                keys,
            }),
        }
        s.shortcuts.sets.sort_by_key(|x| x.name.to_lowercase());
        self.set_settings(s);
        self.shortcuts_window.note = fill("The set {} is saved.", &[&name]);
        self.shortcuts_window.name = name;
    }

    /// Shows the keys of a file in the window (they work after **Use These
    /// Keys**).
    pub fn open_shortcut_file(&mut self, p: &std::path::Path) {
        let w = &mut self.shortcuts_window;
        w.waits = None;
        w.ask = None;
        match read_file(p) {
            Ok(set) => {
                let known = commands();
                let lost = set
                    .keys
                    .iter()
                    .filter(|(k, v)| {
                        !known.iter().any(|(c, _)| id(*c) == **k) || !(v.trim().is_empty() || Keys::parse(v).is_some())
                    })
                    .count();
                w.note = if lost == 0 {
                    fill(
                        "The keys of {} show here. They work after Use These Keys.",
                        &[&set.name],
                    )
                } else {
                    fill(
                        "The keys of {} show here. The program does not know {} of them.",
                        &[&set.name, &lost],
                    )
                };
                w.name = set.name;
                w.draft = Some(set.keys);
            }
            Err(e) => w.note = e,
        }
    }
}

/// Sets the key of `cmd` in a map of changes: the standard key is no change.
fn set_key(map: &mut KeyMap, cmd: Cmd, k: Option<Keys>) {
    let same = match k {
        Some(k) => standard(cmd).first() == Some(&k),
        None => standard(cmd).is_empty(),
    };
    if same {
        map.remove(&id(cmd));
    } else {
        map.insert(id(cmd), k.map(Keys::code).unwrap_or_default());
    }
}

fn modifier(k: Key) -> bool {
    use Key::*;
    matches!(
        k,
        ShiftLeft | ShiftRight | ControlLeft | ControlRight | AltLeft | AltRight | SuperLeft | SuperRight
    )
}

/// What the user clicked in the window.
enum Act {
    Wait(Cmd),
    Clear(Cmd),
    Standard(Cmd),
    Take,
    Keep,
}

/// The rows of the list: the clashes first, then the commands by their
/// place.
enum Row {
    Head(String),
    Command(Cmd),
}

fn rows(w: &ShortcutsWindow, draft: &KeyMap, clashes: &[Clash]) -> Vec<Row> {
    let words: Vec<String> = w.query.to_lowercase().split_whitespace().map(str::to_string).collect();
    let mut out = Vec::new();
    if !clashes.is_empty() {
        out.push(Row::Head(tr("Commands with the same key").into()));
        let mut seen: Vec<Cmd> = Vec::new();
        for c in clashes.iter().flat_map(|c| [c.first, c.second]) {
            if !seen.contains(&c) {
                seen.push(c);
                out.push(Row::Command(c));
            }
        }
    }
    let mut place = "";
    for (c, p) in commands() {
        let name = c.meta().1.to_lowercase();
        let keys = text_in(draft, c).to_lowercase();
        let fits = words
            .iter()
            .all(|w| name.contains(w.as_str()) || keys.contains(w.as_str()));
        if !fits || w.only_changed && !draft.contains_key(&id(c)) {
            continue;
        }
        if p != place {
            out.push(Row::Head(p.to_string()));
            place = p;
        }
        out.push(Row::Command(c));
    }
    out
}

/// The key of a command in the draft, for the search.
fn text_in(draft: &KeyMap, cmd: Cmd) -> String {
    match draft.get(&id(cmd)) {
        Some(t) => t.clone(),
        None => standard(cmd).first().map(|k| k.code()).unwrap_or_default(),
    }
}

/// The Change Shortcuts window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    let Some(draft) = st.shortcuts_window.draft.clone() else {
        return;
    };
    let mac = ctx.os().is_mac();
    let (table, clashes) = Table::new(&draft, mac);
    let mut w = st.shortcuts_window.clone();
    let mut open = true;
    let mut act = None;
    let (mut use_keys, mut save_set, mut delete_set) = (false, false, false);
    let (mut open_file, mut save_file, mut cancel) = (false, false, false);
    let mut choose: Option<KeySet> = None;
    let wid = egui::Id::new("Change Shortcuts");
    let height = crate::dock::list_height(st.canvas_rect, 330.0);
    use crate::dock::FitScreen;
    crate::kit::Window::new(tr("Change Shortcuts"))
        .id(wid)
        .open(&mut open)
        .resizable(false)
        .default_height(height + 200.0)
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(ctx.content_rect().center())
        .fit_screen(ctx)
        .show(ctx, |ui| {
            ui.set_width(520.0_f32.min(ctx.content_rect().width() - 40.0));
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Key set"));
                let sets = &st.settings.shortcuts.sets;
                let now = if draft.is_empty() {
                    tr("Standard keys").to_string()
                } else {
                    sets.iter()
                        .find(|s| s.keys == draft)
                        .map_or_else(|| tr("Own keys").to_string(), |s| s.name.clone())
                };
                egui::ComboBox::from_id_salt("shortcut_set")
                    .selected_text(now)
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(draft.is_empty(), tr("Standard keys")).clicked() {
                            choose = Some(KeySet::default());
                        }
                        for s in sets {
                            if ui.selectable_label(s.keys == draft, &s.name).clicked() {
                                choose = Some(s.clone());
                            }
                        }
                    });
                if ui
                    .button(tr("Open File…"))
                    .on_hover_text(tr("Show the keys of a file, for example from another computer."))
                    .clicked()
                {
                    open_file = true;
                }
                if ui
                    .button(tr("Save File…"))
                    .on_hover_text(tr(
                        "Write these keys to a file, for another computer or another person.",
                    ))
                    .clicked()
                {
                    save_file = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Name"));
                ui.add(
                    egui::TextEdit::singleline(&mut w.name)
                        .desired_width(180.0)
                        .char_limit(MAX_NAME),
                );
                let there = st.settings.shortcuts.sets.iter().any(|s| s.name == w.name.trim());
                let text = if there { tr("Replace Set") } else { tr("Save Set") };
                let can = !w.name.trim().is_empty() && clashes.is_empty();
                save_set = ui
                    .add_enabled(can, egui::Button::new(text))
                    .on_hover_text(tr("Keep these keys as a set with this name."))
                    .clicked();
                delete_set = there && ui.button(tr("Delete Set")).clicked();
            });
            ui.separator();
            crate::kit::row(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut w.query)
                        .hint_text(tr("Find a command or a key"))
                        .desired_width(240.0),
                );
                ui.checkbox(&mut w.only_changed, tr("Only my keys"));
            });
            let rows = rows(&w, &draft, &clashes);
            let row_h = 24.0;
            egui::ScrollArea::vertical()
                .max_height(height)
                .min_scrolled_height(height.min(160.0))
                .auto_shrink([false, true])
                .show_rows(ui, row_h, rows.len(), |ui, shown| {
                    for r in &rows[shown] {
                        match r {
                            Row::Head(t) => {
                                ui.allocate_ui(egui::vec2(ui.available_width(), row_h), |ui| {
                                    ui.set_min_height(row_h);
                                    ui.horizontal_centered(|ui| ui.strong(t));
                                });
                            }
                            Row::Command(c) => {
                                if let Some(a) = command_row(ui, *c, &table, &clashes, &draft, &w, row_h) {
                                    act = Some(a);
                                }
                            }
                        }
                    }
                });
            if rows.is_empty() {
                ui.weak(tr("No command has these words."));
            }
            ui.separator();
            // The answer line has a fixed place, so the list does not move.
            let line = |ui: &mut egui::Ui| {
                if let Some((cmd, k, other)) = w.ask {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        fill("{} is the key of {}.", &[&k.text(ctx), &other.meta().1]),
                    );
                    if ui
                        .button(tr("Use It Here"))
                        .on_hover_text(fill(
                            "{} gets the key, and {} loses it.",
                            &[&cmd.meta().1, &other.meta().1],
                        ))
                        .clicked()
                    {
                        act = Some(Act::Take);
                    }
                    if ui.button(tr("Keep It There")).clicked() {
                        act = Some(Act::Keep);
                    }
                } else if !w.note.is_empty() {
                    ui.label(&w.note);
                } else if let Some(c) = clashes.first() {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        fill(
                            "{} and {} have the same key. Change one of them.",
                            &[&c.first.meta().1, &c.second.meta().1],
                        ),
                    );
                } else {
                    ui.weak(tr("Click a key, then push the new key. Esc: no change."));
                }
            };
            ui.allocate_ui(egui::vec2(ui.available_width(), 40.0), |ui| {
                ui.set_min_height(40.0);
                ui.horizontal_wrapped(line);
            });
            crate::kit::row(ui, |ui| {
                let r = crate::kit::main_button(ui, clashes.is_empty(), tr("Use These Keys"));
                use_keys = r
                    .on_disabled_hover_text(tr("Two commands have the same key. Change one of them first."))
                    .clicked();
                cancel = crate::kit::button(ui, tr("Cancel")).clicked();
            });
        });
    // The keys are for the window again after a click in it.
    let mut keep = w.draft.clone().unwrap_or(draft);
    match act {
        Some(Act::Wait(c)) => {
            w.waits = if w.waits == Some(c) { None } else { Some(c) };
            w.ask = None;
            w.note.clear();
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        Some(Act::Clear(c)) => set_key(&mut keep, c, None),
        Some(Act::Standard(c)) => {
            // The standard key can be the key of another command now.
            let std = standard(c).first().copied();
            let owner = std.and_then(|k| Table::new(&keep, mac).0.owner(k)).filter(|o| *o != c);
            match (std, owner) {
                (Some(k), Some(o)) => w.ask = Some((c, k, o)),
                _ => {
                    keep.remove(&id(c));
                }
            }
        }
        Some(Act::Keep) => w.ask = None,
        Some(Act::Take) | None => {}
    }
    if matches!(act, Some(Act::Clear(_) | Act::Standard(_))) {
        w.waits = None;
        w.note.clear();
    }
    if let Some(s) = choose {
        keep = s.keys;
        w.name = s.name;
        w.waits = None;
        w.ask = None;
        w.note.clear();
    }
    w.draft = Some(keep);
    st.shortcuts_window = w;
    if matches!(act, Some(Act::Take)) {
        st.take_shortcut_from(mac);
    }
    if save_set {
        st.save_shortcut_set();
    }
    if delete_set {
        let mut s = st.settings.clone();
        let name = st.shortcuts_window.name.trim().to_string();
        s.shortcuts.sets.retain(|x| x.name != name);
        st.set_settings(s);
        st.shortcuts_window.name.clear();
    }
    if open_file {
        let dialog = crate::dialog::FileDialog::new().add_filter(tr("Keyboard shortcuts"), &[FILE_EXTENSION]);
        crate::dialog::open_then(dialog, st, |st, p| st.open_shortcut_file(&p));
    }
    if save_file {
        let set = KeySet {
            name: st.shortcuts_window.name.trim().to_string(),
            keys: st.shortcuts_window.draft.clone().unwrap_or_default(),
        };
        let name = if set.name.is_empty() {
            tr("Keyboard shortcuts")
        } else {
            &set.name
        };
        if let Some(p) = crate::dialog::FileDialog::new()
            .add_filter(tr("Keyboard shortcuts"), &[FILE_EXTENSION])
            .set_file_name(format!("{}.{FILE_EXTENSION}", emb_model::order::file_text(name)))
            .save_file()
        {
            st.shortcuts_window.note = match write_file(&p, &set) {
                Ok(()) => fill("Saved as {}.", &[&p.display()]),
                Err(e) => e,
            };
        }
    }
    if use_keys {
        st.use_shortcuts();
    } else if cancel || !open {
        st.shortcuts_window = ShortcutsWindow::default();
    }
}

/// One command of the list: its name, its key and the buttons for it.
fn command_row(
    ui: &mut egui::Ui,
    c: Cmd,
    table: &Table,
    clashes: &[Clash],
    draft: &KeyMap,
    w: &ShortcutsWindow,
    height: f32,
) -> Option<Act> {
    let mut act = None;
    let ctx = ui.ctx().clone();
    let (_, name, tip) = c.meta();
    let clash = clashes.iter().find(|x| x.first == c || x.second == c);
    let changed = draft.contains_key(&id(c));
    let key = clash
        .map(|x| x.keys)
        .or_else(|| table.keys_of(c).first().copied())
        .map(|k| k.text(&ctx));
    ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
        ui.set_min_height(height);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            use crate::a11y::Named;
            let small = |ui: &mut egui::Ui, on: bool, icon: &str, text: &str| {
                let b = egui::Button::new(icon).min_size(egui::vec2(24.0, 20.0));
                let r = ui.add_visible(on, b);
                on && r.on_hover_text(text).named(&format!("{text}: {name}")).clicked()
            };
            if small(
                ui,
                changed,
                egui_phosphor::regular::ARROW_COUNTER_CLOCKWISE,
                tr("Standard key"),
            ) {
                act = Some(Act::Standard(c));
            }
            if small(ui, key.is_some() && !fixed(c), egui_phosphor::regular::X, tr("No key")) {
                act = Some(Act::Clear(c));
            }
            let waits = w.waits == Some(c);
            let text = if waits {
                tr("Push a key…").to_string()
            } else {
                key.unwrap_or_else(|| "–".into())
            };
            let mut text = egui::RichText::new(text);
            if clash.is_some() {
                text = text.color(ui.visuals().warn_fg_color);
            } else if changed {
                text = text.strong();
            }
            let b = egui::Button::selectable(waits, text)
                .frame_when_inactive(true)
                .min_size(egui::vec2(130.0, 20.0));
            let r = ui.add(b).on_hover_text(tr("Click, then push the new key."));
            if r.named(&fill("The key of {}", &[&name])).clicked() {
                act = Some(Act::Wait(c));
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                ui.add(egui::Label::new(name).truncate()).on_hover_text(tip);
            });
        });
    });
    act
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    fn press(k: Keys) -> Vec<Event> {
        let mut m = Modifiers::NONE;
        if k.cmd {
            m = m.plus(Modifiers::COMMAND);
            m.ctrl = !cfg!(target_os = "macos");
            m.mac_cmd = cfg!(target_os = "macos");
        }
        m.shift = k.shift;
        m.alt = k.alt;
        let ev = |pressed| Event::Key {
            key: k.key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: m,
        };
        let mut v = vec![Event::ModifiersChanged(m), ev(true)];
        if !k.cmd && k.key.name().len() == 1 {
            v.push(Event::Text(k.key.name().to_lowercase()));
        }
        v.extend([ev(false), Event::ModifiersChanged(Modifiers::NONE)]);
        v
    }

    fn map(keys: &[(Cmd, &str)]) -> KeyMap {
        keys.iter().map(|(c, k)| (id(*c), k.to_string())).collect()
    }

    fn with(h: &mut Harness, keys: &[(Cmd, &str)]) {
        h.st.save_settings = false;
        h.st.settings.shortcuts.keys = map(keys);
    }

    /// The ids of the commands are in the settings of the users: a command
    /// with a new name loses its key there. The list has each id that was in
    /// a release. (`UPDATE_SHORTCUT_IDS=1` adds the new ones.)
    #[test]
    fn the_ids_of_the_commands_stay() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shortcut_ids.txt");
        let ids: Vec<String> = commands().into_iter().map(|(c, _)| id(c)).collect();
        let mut seen = std::collections::HashSet::new();
        assert!(ids.iter().all(|i| seen.insert(i)), "each id is of one command");
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let old: Vec<&str> = old.lines().collect();
        if std::env::var("UPDATE_SHORTCUT_IDS").is_ok() {
            let mut all: Vec<&str> = old.iter().copied().chain(ids.iter().map(String::as_str)).collect();
            all.sort_unstable();
            all.dedup();
            std::fs::write(&path, all.join("\n") + "\n").unwrap();
            return;
        }
        let gone: Vec<_> = old.iter().filter(|o| !ids.iter().any(|i| i == *o)).collect();
        assert!(gone.is_empty(), "ids that the settings of users have: {gone:?}");
        let new: Vec<_> = ids.iter().filter(|i| !old.contains(&i.as_str())).collect();
        assert!(
            new.is_empty(),
            "UPDATE_SHORTCUT_IDS=1 cargo test -p emb-app the_ids: {new:?}"
        );
    }

    /// The standard keys do not change (the plan of P30).
    #[test]
    fn the_standard_keys_are_the_keys_of_before() {
        // CopyAgain is new in P30 (ADR 0313).
        let have: Vec<String> = commands()
            .into_iter()
            .filter(|(c, _)| !standard(*c).is_empty())
            .map(|(c, _)| {
                let k: Vec<String> = standard(c).iter().map(|k| k.code()).collect();
                format!("{}={}", id(c), k.join(" "))
            })
            .collect();
        let want = "New=Ctrl+N Open=Ctrl+O Save=Ctrl+S Undo=Ctrl+Z Redo=Ctrl+Y|Ctrl+Shift+Z \
            Duplicate=Ctrl+D CopyAgain=Ctrl+Shift+D Delete=Delete SelectAll=Ctrl+A SelectNext=Tab SelectPrev=Shift+Tab \
            Cut=Ctrl+X Copy=Ctrl+C Paste=Ctrl+V Join=Ctrl+J RotateCw=Ctrl+R RotateCcw=Ctrl+Shift+R \
            MirrorH=H MirrorV=V HideSelected=Alt+V ToStart=Ctrl+Shift+OpenBracket \
            BackOne=Ctrl+OpenBracket ForwardOne=Ctrl+CloseBracket ToEnd=Ctrl+Shift+CloseBracket \
            ZoomExtents=Home ZoomIn=Plus|Equals ZoomOut=Minus TurnProduct=Ctrl+Shift+T \
            FindCommand=Ctrl+K SaveAs=Ctrl+Shift+S Import=Ctrl+I Export=Ctrl+E";
        let mut want: Vec<String> = want.split_whitespace().map(|s| s.replace('|', " ")).collect();
        let mut have = have;
        want.sort();
        have.sort();
        assert_eq!(have, want);
        let (_, clashes) = Table::new(&KeyMap::new(), false);
        assert_eq!(clashes, []);
    }

    #[test]
    fn each_key_reads_back_from_its_code() {
        for key in Key::ALL {
            for n in 0..8 {
                let k = Keys {
                    cmd: n & 1 > 0,
                    shift: n & 2 > 0,
                    alt: n & 4 > 0,
                    key: *key,
                };
                assert_eq!(Keys::parse(&k.code()), Some(k), "{}", k.code());
            }
        }
        for bad in [
            "",
            "+",
            "Ctrl",
            "Ctrl+",
            "Ctrl+Ctrl+A",
            "Meta+A",
            "ctrl+A",
            "A+Ctrl",
            "Ctrl+Ä",
        ] {
            assert_eq!(Keys::parse(bad), None, "{bad}");
        }
    }

    /// With Shift, `[` is `{` on most keyboards: both are one key.
    #[test]
    fn a_bracket_with_shift_is_one_key_on_each_keyboard() {
        let t = Table::new(&KeyMap::new(), false).0;
        for k in [Key::OpenBracket, Key::OpenCurlyBracket] {
            assert_eq!(t.command(ctrl_shift(k)), Some(Cmd::ToStart));
        }
        assert_eq!(t.command(ctrl(Key::OpenBracket)), Some(Cmd::BackOne));
        // A plus sign with Shift (a US keyboard) and with none (a German one).
        for shift in [true, false] {
            let k = Keys {
                shift,
                ..plain(Key::Plus)
            };
            assert_eq!(t.command(k), Some(Cmd::ZoomIn));
        }
        // The equals sign needs Shift on a German keyboard.
        let equals = Keys {
            shift: true,
            ..plain(Key::Equals)
        };
        assert_eq!(t.command(equals), Some(Cmd::ZoomIn));
        // One more modifier is another key.
        assert_eq!(t.command(ctrl_shift(Key::J)), None);
    }

    /// A key that the user moved or removed does nothing: it does not run the
    /// command whose key has one modifier less.
    #[test]
    fn a_moved_key_runs_no_other_command() {
        for (cmd, new, before) in [
            (Cmd::SaveAs, "F12", "Ctrl+Shift+S"),
            (Cmd::Redo, "F7", "Ctrl+Shift+Z"),
            (Cmd::HideSelected, "", "Alt+V"),
            (Cmd::ToStart, "", "Ctrl+Shift+OpenBracket"),
            (Cmd::RotateCcw, "", "Ctrl+Shift+R"),
            (Cmd::SelectPrev, "", "Shift+Tab"),
        ] {
            let t = Table::new(&map(&[(cmd, new)]), false).0;
            assert_eq!(t.command(Keys::parse(before).unwrap()), None, "{before}");
        }
        // In the program: Ctrl+Shift+Z does not undo.
        let mut h = Harness::new();
        with(&mut h, &[(Cmd::Redo, "F7")]);
        h.st.select_all();
        h.st.duplicate_selection();
        let n = h.st.doc.design().objects().len();
        h.frame(press(ctrl_shift(Key::Z)));
        assert_eq!(h.st.doc.design().objects().len(), n);
    }

    /// The key of the user for Cut, Copy and Paste works.
    #[test]
    fn a_key_for_the_clipboard() {
        let mut h = Harness::new();
        with(&mut h, &[(Cmd::Cut, "F7"), (Cmd::Copy, "F8"), (Cmd::Paste, "F9")]);
        h.st.select_all();
        let n = h.st.doc.design().objects().len();
        assert!(n > 0);
        h.frame(press(plain(Key::F8)));
        assert_eq!(h.st.clipboard.as_ref().map(|c| c.objects.len()), Some(n));
        h.st.clipboard = None;
        h.frame(press(plain(Key::F7)));
        assert_eq!(h.st.doc.design().objects().len(), 0);
        // The system has no text for a test: the objects of the program come.
        h.frame(press(plain(Key::F9)));
        for _ in 0..3 {
            h.frame(vec![]);
        }
        assert_eq!(h.st.doc.design().objects().len(), n, "one time");
        // With an answer of the system, too.
        h.frame(press(plain(Key::F9)));
        let text = serde_json::to_string(h.st.clipboard.as_ref().unwrap()).unwrap();
        h.frame(vec![Event::Paste(text)]);
        for _ in 0..3 {
            h.frame(vec![]);
        }
        assert_eq!(h.st.doc.design().objects().len(), 2 * n);
    }

    /// A letter for Undo, for a sketch command or for another one never runs
    /// while a field has the keyboard: also not in the picture wizard, which
    /// has its own Undo.
    #[test]
    fn a_letter_for_undo_in_the_picture_wizard() {
        use crate::test_util::logos;
        let mut h = logos::harness(&logos::black());
        h.st.save_settings = false;
        h.st.open_wizard();
        let w = h.st.wizard.as_mut().unwrap();
        w.step = crate::wizard::Step::Background;
        w.remove_at(180, 50);
        w.wait_for_edit();
        let undone = |h: &Harness| h.st.wizard.as_ref().unwrap().note.starts_with("Last change undone");
        assert!(!undone(&h));
        with(&mut h, &[(Cmd::Undo, "U")]);
        let field = egui::Id::new("some field");
        h.ctx.memory_mut(|m| m.request_focus(field));
        h.frame(press(plain(Key::U)));
        assert!(!undone(&h), "the letter is for the field");
        h.ctx.memory_mut(|m| m.surrender_focus(field));
        h.frame(press(plain(Key::U)));
        assert!(undone(&h));
    }

    /// Reset to defaults in the options keeps the keys and the sets.
    #[test]
    fn a_reset_of_the_options_keeps_the_keys() {
        let mut s = crate::workspace::Settings {
            snap_px: 3.0,
            ..Default::default()
        };
        s.shortcuts.keys = map(&[(Cmd::Group, "F7")]);
        s.shortcuts.sets = vec![KeySet::default()];
        let r = s.reset();
        assert_eq!(r.shortcuts, s.shortcuts);
        assert_ne!(r.snap_px, 3.0);
    }

    /// AltGr+Q types @ on a German keyboard, and comes as a plain Q: it runs
    /// nothing, and the window does not keep it.
    #[test]
    fn a_sign_of_altgr_is_no_key() {
        let key = |key, pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let mut h = Harness::new();
        with(&mut h, &[(Cmd::Duplicate, "Q"), (Cmd::Export, "M")]);
        h.st.select_all();
        let n = h.st.doc.design().objects().len();
        // The text says it, also when the right Alt key does not come.
        h.frame(vec![key(Key::Q, true), Event::Text("@".into()), key(Key::Q, false)]);
        assert_eq!(h.st.doc.design().objects().len(), n);
        // AltGr+M types a letter: the right Alt key says it.
        h.frame(vec![key(Key::AltRight, true)]);
        h.frame(vec![key(Key::M, true), Event::Text("µ".into())]);
        assert!(h.st.export.is_none());
        h.st.toggle_shortcuts();
        h.st.shortcuts_window.waits = Some(Cmd::Group);
        h.frame(vec![key(Key::E, true), Event::Text("€".into())]);
        assert_eq!(h.st.shortcuts_window.draft.as_ref().map(BTreeMap::len), Some(2));
        assert!(h.st.shortcuts_window.ask.is_none() && !h.st.shortcuts_window.note.is_empty());
        assert_eq!(h.st.shortcuts_window.waits, Some(Cmd::Group));
        h.st.toggle_shortcuts();
        // Without AltGr, also a key that types a letter of another alphabet.
        h.frame(vec![key(Key::AltRight, false)]);
        h.frame(vec![key(Key::Q, true), Event::Text("й".into()), key(Key::Q, false)]);
        assert_eq!(h.st.doc.design().objects().len(), 2 * n);
    }

    /// The moved key of Delete and of Select All does what the standard key
    /// does: the nodes of Reshape and the parts of a sketch.
    #[test]
    fn a_moved_delete_key_is_for_the_nodes_and_the_sketch() {
        use emb_geom::{Path, Point};
        for (code, k) in [(None, plain(Key::Delete)), (Some("F7"), plain(Key::F7))] {
            let mut h = Harness::empty();
            if let Some(code) = code {
                with(&mut h, &[(Cmd::Delete, code), (Cmd::SelectAll, "F8")]);
            }
            let p = |x, y| Point::new(x, y);
            let pts = [p(0.0, 0.0), p(20.0, 0.0), p(25.0, 10.0), p(20.0, 20.0), p(0.0, 20.0)];
            let id = h.st.doc.edit("t", |d| {
                let t = d.add_thread("a", emb_model::Rgb(1, 2, 3));
                d.add_object(
                    t,
                    emb_model::ObjectKind::Fill {
                        outer: Path::polygon(&pts),
                        holes: Vec::new(),
                        params: Default::default(),
                    },
                )
            });
            h.st.selection.set(id);
            h.st.set_tool(crate::draw::Tool::Reshape);
            h.frame(vec![]);
            let at = h.screen(p(25.0, 10.0));
            h.click(egui::PointerButton::Primary, at);
            assert!(h.st.has_selected_nodes());
            h.frame(press(k));
            let d = h.st.doc.design();
            let outer = d.object(id).and_then(|o| o.kind.paths().next().cloned());
            assert_eq!(
                outer.expect("the object stays").flatten(0.1)[0].points.len(),
                4,
                "{code:?}"
            );
            // Sketch mode: the parts of the sketch, and no object.
            h.st.set_tool(crate::draw::Tool::Select);
            h.st.selection.clear();
            h.st.start_sketch();
            h.st.edit_sketch("t", None, |sk| {
                sk.add_point(p(0.0, 0.0));
            });
            let all = if code.is_some() { plain(Key::F8) } else { ctrl(Key::A) };
            h.frame(press(all));
            assert!(!h.st.sketch.as_ref().unwrap().selection.is_empty(), "{code:?}");
            h.frame(press(k));
            assert!(h.st.sketch.as_ref().unwrap().selection.is_empty(), "{code:?}");
            assert!(h.st.doc.design().object(id).is_some());
        }
    }

    /// Each command of the ribbon takes a key, and the key runs it.
    #[test]
    fn each_command_can_get_a_key() {
        let k = ctrl(Key::B);
        for (c, _) in commands() {
            let (t, clashes) = Table::new(&map(&[(c, "Ctrl+B")]), false);
            assert!(clashes.is_empty());
            assert_eq!(t.command(k), Some(c), "{c:?}");
        }
        for (c, _) in commands() {
            // Those that open a dialog of the system or go to the network do
            // not run in a test.
            if c.opens_dialog() || matches!(c, Cmd::CheckUpdates | Cmd::SendToUsb | Cmd::SendToUsbChoose) {
                continue;
            }
            if !standard(c).is_empty() || !matches!(c, Cmd::Tool(_) | Cmd::Align(_) | Cmd::Toggle(_) | Cmd::Offsets) {
                continue;
            }
            let mut h = Harness::new();
            with(&mut h, &[(c, "Ctrl+B")]);
            h.st.select_all();
            let can = h.st.why_not(c, &SelInfo::of(&h.st)).is_none();
            h.st.message.clear();
            h.st.last_cmd = None;
            h.frame(press(k));
            if can && !matches!(c, Cmd::Toggle(_)) {
                assert_eq!(h.st.last_cmd, Some(c));
            } else if !can {
                assert!(h.st.message.starts_with(c.meta().1), "{c:?}: {}", h.st.message);
            }
        }
    }

    /// A changed key works, and the key of before does nothing.
    #[test]
    fn a_new_key_replaces_the_key_of_before() {
        let mut h = Harness::new();
        with(&mut h, &[(Cmd::Duplicate, "Q"), (Cmd::Undo, "")]);
        h.st.select_all();
        let n = h.st.doc.design().objects().len();
        h.frame(press(ctrl(Key::D)));
        assert_eq!(h.st.doc.design().objects().len(), n);
        h.frame(press(plain(Key::Q)));
        assert_eq!(h.st.doc.design().objects().len(), 2 * n);
        h.frame(press(ctrl(Key::Z)));
        assert_eq!(h.st.doc.design().objects().len(), 2 * n, "Undo has no key");
        assert_eq!(text(Cmd::Undo), None);
        assert!(said(Cmd::Undo).ends_with("> Undo"), "{}", said(Cmd::Undo));
        assert_eq!(text(Cmd::Duplicate).as_deref(), Some("Q"));
    }

    /// A letter never runs a command while the user types, also not the one
    /// of Find a Command, which works in a field with Ctrl.
    #[test]
    fn a_letter_is_for_the_field_that_has_the_keyboard() {
        let mut h = Harness::new();
        with(&mut h, &[(Cmd::FindCommand, "F"), (Cmd::Duplicate, "D")]);
        h.st.select_all();
        let n = h.st.doc.design().objects().len();
        let field = egui::Id::new("some field");
        h.ctx.memory_mut(|m| m.request_focus(field));
        for k in [Key::F, Key::D] {
            h.ctx.memory_mut(|m| m.request_focus(field));
            h.frame(press(plain(k)));
        }
        assert!(h.st.palette.is_none());
        assert_eq!(h.st.doc.design().objects().len(), n);
        h.ctx.memory_mut(|m| m.surrender_focus(field));
        h.frame(vec![]);
        h.frame(press(plain(Key::F)));
        assert!(h.st.palette.is_some());
        // The letter of the key is not in the search field.
        assert_eq!(h.st.palette.as_ref().unwrap().query, "");
        h.st.palette = None;
        with(&mut h, &[(Cmd::FindCommand, "Ctrl+F")]);
        h.ctx.memory_mut(|m| m.request_focus(field));
        h.frame(press(ctrl(Key::F)));
        assert!(h.st.palette.is_some());
    }

    #[test]
    fn keys_that_the_system_and_the_fields_need_are_refused() {
        let alt = |k| Keys { alt: true, ..k };
        for k in [
            plain(Key::Escape),
            plain(Key::Enter),
            plain(Key::ArrowUp),
            plain(Key::Comma),
            plain(Key::F1),
            plain(Key::Tab),
            plain(Key::ShiftLeft),
            ctrl(Key::C),
            ctrl_shift(Key::V),
            ctrl(Key::Num0),
            ctrl(Key::Plus),
            alt(plain(Key::F4)),
            alt(ctrl(Key::Q)),
        ] {
            assert!(refused(k, false).is_some(), "{}", k.code());
        }
        for k in [
            plain(Key::A),
            plain(Key::Num7),
            plain(Key::F5),
            alt(plain(Key::A)),
            ctrl(Key::M),
            ctrl_shift(Key::P),
            plain(Key::IntlBackslash),
            plain(Key::Insert),
        ] {
            assert_eq!(refused(k, false), None, "{}", k.code());
        }
        assert!(refused(ctrl(Key::M), true).is_some(), "Cmd+M is of macOS");
        // The Ctrl key of a Mac is not Cmd.
        assert_eq!(
            Keys::of(Key::A, Modifiers::MAC_CMD.plus(Modifiers::CTRL)).map(|k| k.cmd),
            None
        );
    }

    /// A clash shows before the keys are saved, and the answer takes the key
    /// from the other command.
    #[test]
    fn the_window_asks_when_a_key_has_a_command() {
        let mut h = Harness::new();
        h.st.save_settings = false;
        h.st.toggle_shortcuts();
        h.st.shortcuts_window.waits = Some(Cmd::Group);
        h.frame(press(ctrl(Key::D)));
        assert_eq!(
            h.st.shortcuts_window.ask,
            Some((Cmd::Group, ctrl(Key::D), Cmd::Duplicate))
        );
        assert_eq!(h.st.shortcuts_window.draft, Some(KeyMap::new()), "no change yet");
        h.st.take_shortcut_from(false);
        assert_eq!(
            h.st.shortcuts_window.draft,
            Some(map(&[(Cmd::Group, "Ctrl+D"), (Cmd::Duplicate, "")]))
        );
        // The second key of Redo goes, and its first key stays.
        h.st.shortcuts_window.waits = Some(Cmd::Ungroup);
        h.frame(press(ctrl_shift(Key::Z)));
        h.st.take_shortcut_from(false);
        let draft = h.st.shortcuts_window.draft.clone().unwrap();
        let (t, clashes) = Table::new(&draft, false);
        assert_eq!(clashes, []);
        assert_eq!(t.command(ctrl_shift(Key::Z)), Some(Cmd::Ungroup));
        assert!(t.keys_of(Cmd::Redo).contains(&ctrl(Key::Y)));
        assert!(h.st.settings.shortcuts.is_standard(), "a draft");
        h.st.use_shortcuts();
        assert!(!h.st.settings.shortcuts.is_standard());
        assert!(h.st.shortcuts_window.draft.is_none());
    }

    /// While the window waits, a key does nothing else; Esc stops it, and a
    /// key that cannot be used says why.
    #[test]
    fn the_window_takes_all_keys_while_it_waits() {
        let mut h = Harness::new();
        h.st.select_all();
        let n = h.st.doc.design().objects().len();
        h.st.toggle_shortcuts();
        h.st.shortcuts_window.waits = Some(Cmd::Group);
        h.frame(press(plain(Key::Enter)));
        assert!(!h.st.shortcuts_window.note.is_empty());
        assert_eq!(h.st.shortcuts_window.waits, Some(Cmd::Group), "it still waits");
        h.frame(press(plain(Key::Delete)));
        assert_eq!(h.st.doc.design().objects().len(), n);
        assert!(h.st.shortcuts_window.ask.is_some(), "Delete has this key");
        h.st.shortcuts_window.waits = Some(Cmd::Group);
        h.frame(press(plain(Key::Escape)));
        assert_eq!(h.st.shortcuts_window.waits, None);
        assert!(h.st.shortcuts_window.draft.is_some());
        assert_eq!(h.st.selection.len(), n, "Esc was for the window");
    }

    /// A key that a hand put in the settings and that does not read, or that
    /// the system needs, gives the standard key.
    #[test]
    fn damaged_keys_give_the_standard_keys() {
        let m = map(&[
            (Cmd::Undo, "Ctrl+%"),
            (Cmd::Save, "Escape"),
            (Cmd::Open, "Ctrl+Alt+Q"),
            (Cmd::Join, "🧵"),
        ]);
        let mut m2 = m.clone();
        m2.insert("NoSuchCommand".into(), "Ctrl+S".into());
        let t = Table::new(&m2, false).0;
        assert_eq!(t, Table::new(&KeyMap::new(), false).0);
        // Two commands with one key: the first one gets it.
        let (t, clashes) = Table::new(&map(&[(Cmd::Group, "F5"), (Cmd::Ungroup, "F5")]), false);
        assert_eq!(clashes.len(), 1);
        assert_eq!(t.command(plain(Key::F5)), Some(Cmd::Group));
        assert!(t.keys_of(Cmd::Ungroup).is_empty());
    }

    #[test]
    fn a_set_goes_through_a_file() {
        let dir = std::env::temp_dir().join(format!("shokujodx-keys-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.embkeys");
        let set = KeySet {
            name: "Büro".into(),
            keys: map(&[(Cmd::Group, "Ctrl+G"), (Cmd::Tool(crate::draw::Tool::Line), "L")]),
        };
        write_file(&p, &set).unwrap();
        assert_eq!(read_file(&p), Ok(set.clone()));
        let mut h = Harness::new();
        h.st.save_settings = false;
        h.st.toggle_shortcuts();
        h.st.open_shortcut_file(&p);
        assert_eq!(h.st.shortcuts_window.draft.as_ref(), Some(&set.keys));
        h.st.save_shortcut_set();
        h.st.save_shortcut_set();
        assert_eq!(h.st.settings.shortcuts.sets, [set]);
        assert!(h.st.settings.shortcuts.keys.is_empty(), "the keys in use stay");
        // Files that are no set: nothing changes.
        let before = h.st.shortcuts_window.draft.clone();
        for bad in [
            "",
            "{",
            "[]",
            "{\"kind\":\"x\",\"version\":1,\"keys\":{}}",
            "{\"kind\":\"shokujodx-shortcuts\",\"version\":2,\"keys\":{}}",
            "{\"keys\":{\"Undo\":5}}",
        ] {
            std::fs::write(&p, bad).unwrap();
            h.st.open_shortcut_file(&p);
            assert_eq!(h.st.shortcuts_window.draft, before, "{bad}");
            assert!(!h.st.shortcuts_window.note.is_empty());
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A settings file of today keeps its contents.
    #[test]
    fn the_settings_file_has_no_shortcuts_of_a_new_user() {
        let s = crate::workspace::Settings::default();
        assert!(!serde_json::to_string(&s).unwrap().contains("shortcuts"));
        let t = r#"{"shortcuts":{"keys":{"Undo":"F7"}}}"#;
        let s: crate::workspace::Settings = serde_json::from_str(t).unwrap();
        assert_eq!(s.shortcuts.keys, map(&[(Cmd::Undo, "F7")]));
    }

    /// The kiosk of a shop has no commands: only the keys of before work.
    #[test]
    fn a_new_key_does_nothing_in_the_kiosk() {
        let mut h = Harness::new();
        with(
            &mut h,
            &[(Cmd::Toggle(crate::ribbon::Flag::Grid), "G"), (Cmd::Options, "O")],
        );
        h.st.open_kiosk();
        h.frame(press(plain(Key::O)));
        assert!(!h.st.show_options);
        h.st.kiosk = None;
        h.frame(press(plain(Key::O)));
        assert!(h.st.show_options);
    }

    /// The help shows the keys of now, and the links in the files have the
    /// standard key as each language writes it.
    #[test]
    fn the_help_shows_the_keys_of_now() {
        let ctx = crate::test_util::ready_context();
        ctx.set_os(egui::os::OperatingSystem::Windows);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/help");
        let mut links = 0;
        for code in ["en", "de", "es", "ja"] {
            crate::i18n::set_language(code);
            publish(&ctx, &ShortcutSettings::default());
            let dir = if code == "en" { dir.clone() } else { dir.join(code) };
            for f in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
                if f.extension().is_none_or(|e| e != "md") {
                    continue;
                }
                let s = std::fs::read_to_string(&f).unwrap();
                for part in s.split("](key:").collect::<Vec<_>>().windows(2) {
                    let shown = part[0].rsplit('[').next().unwrap();
                    let what = part[1].split(')').next().unwrap();
                    let c = commands().into_iter().find(|(c, _)| id(*c) == what);
                    let (c, _) = c.unwrap_or_else(|| panic!("{}: no command {what}", f.display()));
                    let del = c == Cmd::Delete && shown == "Delete";
                    assert!(
                        del || text(c).as_deref() == Some(shown),
                        "{}: {shown} of {what}",
                        f.display()
                    );
                    links += 1;
                }
                assert!(!in_help(&s).contains("](key:"), "{}", f.display());
            }
        }
        assert!(links > 80, "{links}");
        crate::i18n::set_language("en");
        let mine = ShortcutSettings {
            keys: map(&[(Cmd::Undo, "F7"), (Cmd::Save, "")]),
            ..Default::default()
        };
        publish(&ctx, &mine);
        assert_eq!(in_help("Push [Ctrl+Z](key:Undo) now."), "Push **F7** now.");
        assert!(in_help("[Ctrl+S](key:Save)").contains("> Save"));
        assert_eq!(in_help("[a](b) [x](key:"), "[a](b) [x](key:");
        let keys = crate::help::all_topics(&ctx);
        let body = &keys.iter().find(|t| t.id == crate::help::KEYBOARD_ID).unwrap().body;
        assert!(body.contains("- **F7**: Undo"));
        assert!(!body.contains("Ctrl+Z**"));
        publish(&ctx, &ShortcutSettings::default());
    }
}
