//! Files that come into the folders of the user (ADR 0328): each import of a
//! template, a font, a chart, clipart, a motif, a pattern, a stamp or a blend
//! goes through [`Shelf::add`].
//!
//! - An item of the user stays: the new one gets a number in its name
//!   (`Winter 2`), also if only the name in the file is in use. A design finds
//!   a font by the name in its file, and the program finds a chart in the
//!   same way.
//! - The same item again makes no second file.
//! - No file is written over, also with two programs at the same time
//!   ([`emb_geom::file::write_new`]).
//! - A newer font package of the program replaces the fonts of the package
//!   that the user did not change.

use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use emb_letter::EmbFont;
use emb_letter::embfont::EmbFontHeader;
use emb_model::{Blend, FontRef, Motif, SplitPattern, Stamp, ThreadChart};
use serde::Deserialize;

use crate::assets::AssetKind;
use crate::i18n::{fill, tr};
use crate::user_items::UserItem;

/// The start of the `README.txt` of a font package of the program
/// (`tools/make-embroidery-fonts.py`).
const PACKAGE_MARK: &[u8] = b"ShokujoDX font package:";

/// The folder in the folder of the fonts for the fonts that a newer package
/// replaced.
const EARLIER: &str = "earlier";

/// A name with a number has at most this many characters before the number (a
/// name of an item has 60).
const MAX_BASE: usize = 50;

/// What an import did with a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    New,
    /// The same item is there: nothing was written.
    There,
    /// A newer font of a font package took the place of the old one.
    Updated,
}

/// An item after its import.
#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    /// The name that the lists show.
    pub name: String,
    /// The name in the file, if it was in use.
    pub was: Option<String>,
    /// Its file (`None`: an item of the program).
    pub path: Option<PathBuf>,
    pub outcome: Outcome,
}

/// The result of an import of files of one kind.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Imported {
    pub items: Vec<Added>,
    /// New hoops (they have no files).
    pub hoops: usize,
    pub errors: Vec<String>,
}

impl Imported {
    pub fn take(&mut self, r: Result<Added, String>) {
        match r {
            Ok(a) => self.items.push(a),
            Err(e) => self.errors.push(e),
        }
    }

    fn names(&self, outcome: Outcome) -> Vec<&str> {
        let of = self.items.iter().filter(|a| a.outcome == outcome);
        of.map(|a| a.name.as_str()).collect()
    }

    /// What the import did, for the message: with the name that each item
    /// got.
    pub fn lines(&self, kind: AssetKind) -> Vec<String> {
        const MOST: usize = 8;
        let list = |names: &[&str]| {
            let more = if names.len() > MOST { ", …" } else { "" };
            format!("{}{more}", names[..names.len().min(MOST)].join(", "))
        };
        let mut out = Vec::new();
        let new = self.names(Outcome::New);
        let (there, updated) = (self.names(Outcome::There), self.names(Outcome::Updated));
        let n = new.len() + self.hoops;
        if n > 0 || (there.is_empty() && updated.is_empty() && self.errors.is_empty()) {
            let mut line = fill("{}: {} imported", &[&kind.label(), &n]);
            if !new.is_empty() {
                line.push_str(&format!(" ({})", list(&new)));
            }
            out.push(line);
        }
        let numbered = self.items.iter().filter(|a| a.outcome == Outcome::New);
        for (was, a) in numbered.filter_map(|a| Some((a.was.as_ref()?, a))).take(MOST) {
            out.push(fill(
                "The name \"{}\" is in use, so the new one is \"{}\"",
                &[was, &a.name],
            ));
        }
        if !updated.is_empty() {
            out.push(fill("Updated: {}", &[&list(&updated)]));
        }
        if !there.is_empty() {
            out.push(fill("There already: {}", &[&list(&there)]));
        }
        out.extend(self.errors.iter().cloned());
        out
    }
}

/// `true` if the files of a zip file are a font package of the program.
pub fn is_font_package(files: &[(String, Vec<u8>)]) -> bool {
    files
        .iter()
        .any(|(n, b)| n == "README.txt" && b.starts_with(PACKAGE_MARK))
}

/// What has a name already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    /// The same item.
    Same,
    Other,
}

/// `name`, or `name 2`, `name 3` and so on: the first one that is free, or the
/// one of the same item (then `true`). `n`: how many names are in use.
pub fn free_name(name: &str, n: usize, state: impl Fn(&str) -> Option<Taken>) -> (String, bool) {
    let base: String = name.chars().take(MAX_BASE).collect();
    let nth = |k: usize| match k {
        1 => name.to_string(),
        _ => format!("{} {k}", base.trim_end()),
    };
    let mut free = None;
    // Of n + 1 names, one is free.
    for k in 1..=n + 1 {
        let name = nth(k);
        match state(&name) {
            Some(Taken::Same) => return (name, true),
            Some(Taken::Other) => {}
            None => free = free.or(Some(name)),
        }
    }
    (free.unwrap_or_else(|| nth(n + 2)), false)
}

/// `path`, then `path` with a number after the name: `leaf`, `leaf-2`, …
pub fn numbered(path: &Path) -> impl Iterator<Item = PathBuf> {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let ext = path.extension().unwrap_or_default().to_string_lossy().into_owned();
    let path = path.to_path_buf();
    (1..10_000).map(move |k| match k {
        1 => path.clone(),
        _ => path.with_file_name(format!("{stem}-{k}.{ext}")),
    })
}

/// Writes `bytes` as the new file `path`, or with a number after the name if
/// there is another file. Returns the file, and `false` if a file with these
/// bytes was there.
pub fn add_file(path: &Path, bytes: &[u8]) -> Result<(PathBuf, bool), String> {
    for p in numbered(path) {
        match emb_geom::file::write_new(&p, bytes) {
            Ok(()) => return Ok((p, true)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                let len = emb_geom::fs::metadata(&p).map(|m| m.len()).ok();
                if len == Some(bytes.len() as u64) && emb_geom::fs::read(&p).is_ok_and(|old| old == bytes) {
                    return Ok((p, false));
                }
            }
            Err(e) => return Err(format!("{}: {e}", p.display())),
        }
    }
    Err(format!(
        "{}: {}",
        path.display(),
        std::io::Error::from(ErrorKind::AlreadyExists)
    ))
}

/// The name in a file, and the style of a font.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Name {
    name: String,
    style: String,
}

impl Name {
    fn new(name: &str) -> Name {
        Name {
            name: name.to_string(),
            style: String::new(),
        }
    }

    /// Two names that differ only in their case are one name.
    fn key(&self) -> (String, String) {
        (self.name.to_lowercase(), self.style.to_lowercase())
    }

    /// The name in the lists.
    fn label(&self, kind: AssetKind) -> String {
        match kind {
            AssetKind::Fonts => FontRef::embroidery(&self.name, &self.style).label(),
            _ => self.name.clone(),
        }
    }
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
struct NamedProject {
    design: Named,
}

fn stem(file: &str) -> String {
    let p = Path::new(file);
    p.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// Reads a chart with the name `file`.
fn chart_of(file: &str, bytes: &[u8]) -> Option<ThreadChart> {
    let text = String::from_utf8_lossy(bytes);
    let csv = Path::new(file)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"));
    if csv {
        ThreadChart::parse_csv(&text, &stem(file)).ok()
    } else {
        ThreadChart::parse_gpl(&text, &stem(file)).ok()
    }
}

/// The name by which the program and the user know the item in `bytes`.
/// `None`: the program cannot read the file.
fn name_in(kind: AssetKind, file: &str, bytes: &[u8]) -> Option<Name> {
    let name = match kind {
        AssetKind::Hoops => return None,
        AssetKind::Fonts => {
            let h: EmbFontHeader = serde_json::from_slice(bytes).ok()?;
            Name {
                name: h.family,
                style: h.style,
            }
        }
        // The lists show the name of the file.
        AssetKind::Templates => Name::new(&stem(file)),
        AssetKind::Charts => Name::new(&chart_of(file, bytes)?.name),
        // A drawing with no name shows the name of its file.
        AssetKind::Clipart => {
            let p: NamedProject = serde_json::from_slice(bytes).ok()?;
            if p.design.name.trim().is_empty() {
                Name::new(&stem(file))
            } else {
                Name::new(&p.design.name)
            }
        }
        AssetKind::Motifs | AssetKind::Patterns | AssetKind::Stamps | AssetKind::Blends => {
            Name::new(&serde_json::from_slice::<Named>(bytes).ok()?.name)
        }
        AssetKind::Lessons => Name::new(&crate::lesson::shared::title(bytes)?),
    };
    (!name.name.trim().is_empty()).then_some(name)
}

/// Reads all of the item in `bytes`: a file that would not show in the
/// program does not come into the folder.
fn check(kind: AssetKind, file: &str, bytes: &[u8]) -> Result<(), String> {
    let wrong = || format!("{file}: {}", tr("cannot be read"));
    let text = || std::str::from_utf8(bytes).map_err(|_| wrong());
    fn item<T: UserItem>(bytes: &[u8]) -> bool {
        crate::user_items::parse::<T>(bytes).is_some()
    }
    let sound = match kind {
        AssetKind::Hoops => true,
        AssetKind::Fonts => {
            EmbFont::from_json(text()?).map_err(|e| format!("{file}: {e}"))?;
            true
        }
        AssetKind::Templates | AssetKind::Clipart => {
            emb_model::project::from_str(text()?).map_err(|e| format!("{file}: {e}"))?;
            true
        }
        AssetKind::Charts => chart_of(file, bytes).is_some(),
        AssetKind::Motifs => item::<Motif>(bytes),
        AssetKind::Patterns => item::<SplitPattern>(bytes),
        AssetKind::Stamps => item::<Stamp>(bytes),
        AssetKind::Blends => item::<Blend>(bytes),
        AssetKind::Lessons => {
            crate::lesson::shared::read(bytes).map_err(|e| format!("{file}: {e}"))?;
            true
        }
    };
    if sound { Ok(()) } else { Err(wrong()) }
}

/// The item in `bytes` with the name `name`.
fn with_name(kind: AssetKind, file: &str, bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let json = |path: &[&str]| {
        let mut root: serde_json::Value = serde_json::from_slice(bytes).ok()?;
        let mut at = &mut root;
        for key in path {
            at = at.get_mut(*key)?;
        }
        *at = name.into();
        serde_json::to_vec_pretty(&root).ok()
    };
    match kind {
        AssetKind::Hoops => None,
        AssetKind::Fonts => {
            let mut f = EmbFont::from_json(std::str::from_utf8(bytes).ok()?).ok()?;
            f.family = name.into();
            Some(f.to_json().into_bytes())
        }
        AssetKind::Charts => {
            let mut c = chart_of(file, bytes)?;
            c.name = name.into();
            Some(c.to_csv().into_bytes())
        }
        AssetKind::Templates | AssetKind::Clipart => json(&["design", "name"]),
        AssetKind::Motifs | AssetKind::Patterns | AssetKind::Stamps | AssetKind::Blends => json(&["name"]),
        AssetKind::Lessons => crate::lesson::shared::with_title(bytes, name),
    }
}

/// The font that a font was converted from, by its notes.
fn origin(notes: &str) -> Option<&str> {
    let from = notes.split_once("Converted from ")?.1;
    Some(from.split_once(". ").map_or(from, |(a, _)| a))
}

/// The files of a kind, also in the folders of the clipart.
fn files_of(kind: AssetKind, dir: &Path, depth: usize) -> Vec<PathBuf> {
    let mut all = crate::assets::files_in(kind, dir);
    if kind == AssetKind::Clipart && depth > 0 {
        let inner = emb_geom::fs::read_dir(dir).into_iter().flatten().flatten();
        for d in inner.map(|e| e.path()).filter(|p| emb_geom::fs::is_dir(p)) {
            all.extend(files_of(kind, &d, depth - 1));
        }
    }
    all
}

/// The names that the program itself has.
fn builtin_names(kind: AssetKind) -> Vec<String> {
    match kind {
        AssetKind::Fonts => emb_letter::bundled::EMBROIDERY
            .iter()
            .map(|(f, _)| (*f).to_string())
            .collect(),
        AssetKind::Motifs => Motif::builtin_names(),
        AssetKind::Patterns => SplitPattern::builtin_names(),
        AssetKind::Stamps => Stamp::builtin_names(),
        AssetKind::Blends => Blend::builtin_names(),
        AssetKind::Templates | AssetKind::Clipart | AssetKind::Charts | AssetKind::Hoops | AssetKind::Lessons => {
            Vec::new()
        }
    }
}

/// A folder of the user, open for new items. Another program that adds items
/// to the folder waits until this one is done.
pub struct Shelf {
    kind: AssetKind,
    dir: PathBuf,
    /// The items by name, each with its files (`None`: an item of the
    /// program).
    names: HashMap<(String, String), Vec<Option<PathBuf>>>,
    /// The charts that the program shows.
    charts: Vec<ThreadChart>,
    /// The system opens the lock when the program ends, also after an error.
    _lock: Option<emb_geom::fs::File>,
}

impl Shelf {
    /// Opens the folder `dir`. `charts`: the charts that the program shows
    /// (for the other kinds: none).
    pub fn open(kind: AssetKind, dir: &Path, charts: &[ThreadChart]) -> Result<Shelf, String> {
        emb_geom::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        // A disk with no locks: the files are still never written over.
        let lock = emb_geom::fs::File::create(dir.join(".import.lock"))
            .ok()
            .filter(|f| f.lock().is_ok());
        let mut s = Shelf {
            kind,
            dir: dir.to_path_buf(),
            names: HashMap::new(),
            charts: charts.to_vec(),
            _lock: lock,
        };
        for n in builtin_names(kind) {
            s.names.entry(Name::new(&n).key()).or_default().push(None);
        }
        for c in charts {
            s.names.entry(Name::new(&c.name).key()).or_default().push(None);
        }
        if kind == AssetKind::Charts {
            // The threads in stock are a chart with this name.
            let stock = Name::new(emb_model::stock::STOCK_CHART);
            s.names.entry(stock.key()).or_default();
        }
        for p in files_of(kind, dir, 3) {
            let file = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let name = match kind {
                // Only the name of the file counts.
                AssetKind::Templates => Some(Name::new(&stem(&file))),
                _ => emb_geom::fs::read(&p).ok().and_then(|b| name_in(kind, &file, &b)),
            };
            if let Some(n) = name {
                s.names.entry(n.key()).or_default().push(Some(p));
            }
        }
        Ok(s)
    }

    /// What has the name `name`, for the item in `bytes`. The path is the file
    /// of the same item.
    fn state(&self, name: &Name, file: &str, bytes: &[u8]) -> Option<(Taken, Option<PathBuf>)> {
        let all = self.names.get(&name.key())?;
        if self.kind == AssetKind::Charts {
            // A chart in another format can be the same chart.
            let new = chart_of(file, bytes)?;
            let same = |c: &ThreadChart| Name::new(&c.name).key() == name.key() && c.threads == new.threads;
            let on_disk = all
                .iter()
                .flatten()
                .find(|p| ThreadChart::load(p).is_ok_and(|c| same(&c)));
            return Some(match on_disk {
                Some(p) => (Taken::Same, Some(p.clone())),
                None if self.charts.iter().any(same) => (Taken::Same, None),
                None => (Taken::Other, None),
            });
        }
        for p in all {
            match p {
                Some(p) => {
                    if emb_geom::fs::read(p).is_ok_and(|old| self.is_same(p, &old, file, bytes)) {
                        return Some((Taken::Same, Some(p.clone())));
                    }
                }
                None if self.kind == AssetKind::Fonts && name.style.is_empty() => {
                    let own = emb_letter::bundled::embroidery(&name.name);
                    let mine = with_name(self.kind, file, bytes, &name.name);
                    if own.is_some_and(|f| Some(f.to_json().into_bytes()) == mine) {
                        return Some((Taken::Same, None));
                    }
                }
                None => {}
            }
        }
        Some((Taken::Other, None))
    }

    /// The item in `bytes` is the one in the file `path` of the folder, whose
    /// bytes are `old`: only its number, or the case of its name, can differ.
    /// (Two names that differ only in their case are one name on all systems,
    /// so a folder has the same items on each of them.)
    fn is_same(&self, path: &Path, old: &[u8], file: &str, bytes: &[u8]) -> bool {
        if old == bytes {
            return true;
        }
        let its_file = path.file_name().unwrap_or_default().to_string_lossy();
        let Some(name) = name_in(self.kind, &its_file, old).map(|n| n.name) else {
            return false;
        };
        let new = with_name(self.kind, file, bytes, &name);
        match self.kind {
            // The name in a template is not the name in the list: two
            // templates that differ in it are two templates.
            AssetKind::Templates => new.as_deref() == Some(old),
            _ => new.is_some() && new == with_name(self.kind, &its_file, old, &name),
        }
    }

    /// Adds the item in `bytes` (a file with the name `file`) to the folder.
    /// `package`: it comes from a font package of the program.
    pub fn add(&mut self, file: &str, bytes: &[u8], package: bool) -> Result<Added, String> {
        // Only the file name: never a path out of the folder.
        let file = Path::new(file)
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .ok_or_else(|| file.to_string())?;
        check(self.kind, &file, bytes)?;
        let name = name_in(self.kind, &file, bytes).ok_or_else(|| format!("{file}: {}", tr("cannot be read")))?;
        if self.kind == AssetKind::Fonts
            && let Some(done) = self.font_of_package(&name, bytes, package)?
        {
            return Ok(done);
        }
        let n: usize = self.names.values().map(|v| v.len().max(1)).sum();
        let with = |text: &str| Name {
            name: text.to_string(),
            style: name.style.clone(),
        };
        let (free, same) = free_name(&name.name, n, |text| {
            self.state(&with(text), &file, bytes).map(|(t, _)| t)
        });
        let got = with(&free);
        let mut done = Added {
            name: got.label(self.kind),
            was: (free != name.name).then(|| name.label(self.kind)),
            path: None,
            outcome: Outcome::There,
        };
        if same {
            done.path = self.state(&got, &file, bytes).and_then(|(_, p)| p);
            // The name as the lists show it.
            if let Some(p) = &done.path
                && let Ok(b) = emb_geom::fs::read(p)
                && let Some(n) = name_in(self.kind, &p.file_name().unwrap_or_default().to_string_lossy(), &b)
            {
                done.name = n.label(self.kind);
            }
            return Ok(done);
        }
        let ext = Path::new(&file).extension().unwrap_or_default().to_string_lossy();
        let mut target = match self.kind {
            AssetKind::Templates => format!("{free}.{ext}"),
            _ => file.clone(),
        };
        // A chart with no name in its file has the name of the file: the name
        // goes into the file before the file gets a number.
        let as_csv = self.kind == AssetKind::Charts && emb_geom::fs::there(self.dir.join(&file));
        let renamed = if free != name.name || as_csv {
            let new = with_name(self.kind, &file, bytes, &free);
            Some(new.ok_or_else(|| format!("{file}: {}", tr("cannot be read")))?)
        } else {
            None
        };
        if self.kind == AssetKind::Charts && renamed.is_some() {
            target = format!("{}.csv", emb_model::order::file_text(&free));
        }
        let (path, new) = add_file(&self.dir.join(target), renamed.as_deref().unwrap_or(bytes))?;
        if new {
            done.outcome = Outcome::New;
        }
        self.names.entry(got.key()).or_default().push(Some(path.clone()));
        done.path = Some(path);
        Ok(done)
    }

    /// A font of a font package of the program: a newer one takes the place of
    /// the old one, and a copy of a font that is in the program now is not
    /// needed. `None`: the font is as any other font.
    fn font_of_package(&self, name: &Name, bytes: &[u8], package: bool) -> Result<Option<Added>, String> {
        let head = |b: &[u8]| serde_json::from_slice::<EmbFontHeader>(b).ok();
        let Some(new) = head(bytes) else { return Ok(None) };
        let done = |path: Option<PathBuf>, outcome| {
            Ok(Some(Added {
                name: name.label(self.kind),
                was: None,
                path,
                outcome,
            }))
        };
        // The same rule as in `FontLibrary::add_user_font` (ADR 0185).
        if !new.own
            && name.style.is_empty()
            && new.notes.starts_with("Converted from")
            && emb_letter::bundled::was_in_package(&name.name)
        {
            return done(None, Outcome::There);
        }
        if !package || origin(&new.notes).is_none() {
            return Ok(None);
        }
        for p in self.names.get(&name.key()).into_iter().flatten().flatten() {
            let Ok(old) = emb_geom::fs::read(p) else { continue };
            if old == bytes {
                return done(Some(p.clone()), Outcome::There);
            }
            let of_package = head(&old).is_some_and(|h| !h.own && origin(&h.notes) == origin(&new.notes));
            if !of_package {
                continue;
            }
            // In version 0.9.0 and before, a font did not say that the user changed
            // it. So the first font that a package replaces stays as a copy.
            let keep = self.dir.join(EARLIER).join(p.file_name().unwrap_or_default());
            emb_geom::fs::create_dir_all(self.dir.join(EARLIER))
                .and_then(|()| match emb_geom::file::write_new(&keep, &old) {
                    Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(()),
                    r => r,
                })
                .map_err(|e| format!("{}: {e}", keep.display()))?;
            emb_geom::file::write(p, bytes).map_err(|e| format!("{}: {e}", p.display()))?;
            return done(Some(p.clone()), Outcome::Updated);
        }
        Ok(None)
    }
}

/// Puts the font `f`, which a conversion made, in the folder `dir` of the
/// fonts.
pub fn add_font(dir: &Path, mut f: EmbFont) -> Result<Added, String> {
    f.validate()?;
    f.own = true;
    let file = format!(
        "{}.{}",
        crate::fonts::file_name(&f.family),
        emb_letter::embfont::FILE_EXTENSION
    );
    Shelf::open(AssetKind::Fonts, dir, &[])?.add(&file, f.to_json().as_bytes(), false)
}

#[cfg(test)]
mod tests {
    use emb_letter::Font;
    use emb_model::{Design, LetterStitch, Rgb};

    use super::*;
    use crate::test_util::Harness;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("emb-incoming-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn source() -> Font {
        emb_letter::bundled::font("Pacifico", "Regular").unwrap()
    }

    /// A font with the letters `chars`.
    fn font(family: &str, chars: &[char]) -> EmbFont {
        emb_letter::embfont::convert(&source(), family, "", LetterStitch::Satin, chars)
    }

    /// Two different items of a kind with the name "Mine", and the name of
    /// their file.
    fn items(kind: AssetKind) -> Option<(&'static str, [Vec<u8>; 2])> {
        let design = |note: &str| {
            let mut d = Design::new("Mine");
            d.notes = note.into();
            emb_model::project::to_string(&d).into_bytes()
        };
        fn json<T: UserItem>(all: Vec<T>) -> [Vec<u8>; 2] {
            let mut all = all.into_iter();
            [(); 2].map(|()| {
                let mut i = all.next().unwrap();
                i.set_name("Mine");
                serde_json::to_vec(&i).unwrap()
            })
        }
        Some(match kind {
            AssetKind::Templates => ("Mine.embtemplate", ["one", "two"].map(design)),
            AssetKind::Clipart => ("mine.embproj", ["one", "two"].map(design)),
            AssetKind::Fonts => (
                "mine.embfont",
                [&['A'][..], &['A', 'b']].map(|c| font("Mine", c).to_json().into_bytes()),
            ),
            AssetKind::Charts => (
                "mine.gpl",
                ["10 20 30 Coal", "200 0 0 Red"].map(|c| format!("GIMP Palette\nName: Mine\n{c}\n").into_bytes()),
            ),
            AssetKind::Motifs => ("mine.embmotif", json(emb_model::motif::builtin())),
            AssetKind::Patterns => ("mine.embpattern", json(emb_model::split::split_patterns())),
            AssetKind::Stamps => ("mine.embstamp", json(emb_model::split::stamps())),
            AssetKind::Blends => ("mine.embblend", json(emb_model::blend::blends())),
            AssetKind::Hoops | AssetKind::Lessons => return None,
        })
    }

    fn files(dir: &Path) -> usize {
        let all = std::fs::read_dir(dir).unwrap().flatten();
        all.filter(|e| e.file_name() != ".import.lock").count()
    }

    /// An item of another person with the name of an item of the user: both
    /// are there and the lists show two names. The same item again makes no
    /// file. This holds for a file with the same name, and for another file
    /// name with the same name inside.
    #[test]
    fn an_import_keeps_the_item_of_the_user() {
        for kind in AssetKind::ALL {
            let Some((file, [mine, other])) = items(kind) else {
                continue;
            };
            assert!(file.ends_with(kind.extensions()[0]), "{file}");
            for own in [file.to_string(), format!("own.{}", kind.extensions()[0])] {
                if kind == AssetKind::Templates && own != file {
                    // A template is known by the name of its file.
                    continue;
                }
                let dir = folder("keep");
                std::fs::write(dir.join(&own), &mine).unwrap();
                let mut h = Harness::empty();
                h.st.save_settings = false;
                h.st.charts_window.test_dir = Some(dir.clone());
                if kind == AssetKind::Charts {
                    h.st.charts = crate::threads::load_charts_of(Some(&dir)).0;
                }
                let add = |st: &mut crate::app::AppState, bytes: &[u8]| {
                    let mut r = st.import_assets_into(kind, &dir, &[(file.to_string(), bytes.to_vec())], false);
                    assert_eq!(r.errors, Vec::<String>::new());
                    r.items.remove(0)
                };
                let new = add(&mut h.st, &other);
                assert_eq!(
                    (new.outcome, new.name.as_str(), new.was.as_deref()),
                    (Outcome::New, "Mine 2", Some("Mine")),
                    "{kind:?} {own}"
                );
                let path = new.path.clone().unwrap();
                let bytes = std::fs::read(&path).unwrap();
                let there = path.file_name().unwrap().to_string_lossy().into_owned();
                assert_eq!(name_in(kind, &there, &bytes).unwrap().name, "Mine 2", "{kind:?}");
                // The same two again.
                for (item, name) in [(&other, "Mine 2"), (&mine, "Mine")] {
                    let again = add(&mut h.st, item);
                    assert_eq!((again.outcome, again.name.as_str()), (Outcome::There, name), "{kind:?}");
                }
                assert_eq!(std::fs::read(dir.join(&own)).unwrap(), mine, "{kind:?}");
                assert_eq!(files(&dir), 2, "{kind:?}");
                // And the message says it.
                let r =
                    h.st.import_assets_into(kind, &dir, &[(file.to_string(), other.clone())], false);
                assert!(r.lines(kind)[0].contains("Mine 2"), "{:?}", r.lines(kind));
                std::fs::remove_dir_all(&dir).ok();
            }
        }
    }

    /// Two different clipart files, motifs and so on whose names are free, but
    /// with one file name: the names stay.
    #[test]
    fn a_free_name_stays() {
        let dir = folder("free");
        let mut b = emb_model::blend::blends();
        let mut shelf = Shelf::open(AssetKind::Blends, &dir, &[]).unwrap();
        for (i, name) in ["One", "Two"].into_iter().enumerate() {
            b[i].name = name.into();
            let a = shelf
                .add("x.embblend", &serde_json::to_vec(&b[i]).unwrap(), false)
                .unwrap();
            assert_eq!((a.name.as_str(), a.was), (name, None));
        }
        drop(shelf);
        assert_eq!(crate::user_items::list_in::<Blend>(&dir).len(), 2);
        // A chart with no name in its file has the name of the file, also
        // when the file gets another name.
        std::fs::write(
            dir.join("shop.csv"),
            "code,name,color,brand,kind,weight,chart\n1,Snow,#fafafa,,,,Winter\n",
        )
        .unwrap();
        let mut shelf = Shelf::open(AssetKind::Charts, &dir, &[]).unwrap();
        let a = shelf.add("shop.csv", b"9,Coal,#101010\n", false).unwrap();
        assert_eq!(a.name, "shop");
        assert_eq!(ThreadChart::load(&a.path.unwrap()).unwrap().name, "shop");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Lettering of an old design goes on with the font of the user, and the
    /// new font can be chosen next to it. A font with the name of a font of
    /// the program does not take its place.
    #[test]
    fn an_old_design_keeps_its_font() {
        let dir = folder("font");
        let mut h = Harness::empty();
        font("Mine", &['A']).save(&dir.join("own.embfont")).unwrap();
        h.st.fonts.add_user_fonts(&dir);
        let block = h.st.fonts.get(&FontRef::embroidery("Block Sans", "")).unwrap();
        let import = |st: &mut crate::app::AppState, f: &EmbFont| {
            let file = ("mine.embfont".to_string(), f.to_json().into_bytes());
            st.import_assets_into(AssetKind::Fonts, &dir, &[file], false)
        };
        import(&mut h.st, &font("mine", &['A', 'b']));
        import(&mut h.st, &font("Block Sans", &['b']));
        let mut letters = |family: &str| {
            let f = h.st.fonts.get(&FontRef::embroidery(family, "")).unwrap();
            let has = |c| f.source().letter(c).is_some();
            (has('A'), has('b'))
        };
        assert_eq!(letters("Mine"), (true, false), "the font of the user");
        assert_eq!(letters("mine 2"), (true, true));
        assert_eq!(letters("Block Sans 2"), (false, true));
        assert_eq!(letters("Block Sans"), (true, true));
        assert_eq!(
            h.st.fonts
                .get(&FontRef::embroidery("Block Sans", ""))
                .unwrap()
                .source()
                .letter('Q')
                .is_some(),
            block.source().letter('Q').is_some()
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A chart with the name of the chart that shows: the threads of the open
    /// design stay, the chart of the user shows, and the new one is in the
    /// list.
    #[test]
    fn a_chart_does_not_change_the_open_design() {
        let dir = folder("chart");
        let (file, [mine, other]) = items(AssetKind::Charts).unwrap();
        std::fs::write(dir.join(file), mine).unwrap();
        let mut h = Harness::new();
        h.st.save_settings = false;
        h.st.charts = crate::threads::load_charts_of(Some(&dir)).0;
        let shown = |st: &crate::app::AppState| st.chart().unwrap().clone();
        h.st.chart_index = h.st.charts.iter().position(|c| c.name == "Mine").unwrap();
        let before = (shown(&h.st), h.st.doc.design().threads.clone());
        h.st.import_assets_into(AssetKind::Charts, &dir, &[(file.to_string(), other)], false);
        assert!((shown(&h.st), h.st.doc.design().threads.clone()) == before);
        let new = h.st.charts.iter().find(|c| c.name == "Mine 2").unwrap();
        assert_eq!(new.threads[0].color, Rgb(200, 0, 0));
        // The import of the Threads panel finds it too.
        let p = dir.join("again.gpl");
        std::fs::write(&p, "GIMP Palette\nName: Mine\n200 0 0 Red\n").unwrap();
        let n = h.st.charts.len();
        h.st.import_chart_file(&p);
        assert_eq!((h.st.charts.len(), h.st.chart().unwrap().name.as_str()), (n, "Mine 2"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Many programs at once import items with one name in files with
    /// different names: each one gets a name of its own.
    #[test]
    fn many_programs_at_once() {
        let dir = folder("many");
        let start = std::sync::Barrier::new(8);
        let mut names: Vec<String> = std::thread::scope(|s| {
            let all: Vec<_> = (0..8)
                .map(|i| {
                    let (dir, start) = (&dir, &start);
                    s.spawn(move || {
                        let mut b = emb_model::blend::blends().swap_remove(i);
                        b.name = "Mine".into();
                        let bytes = serde_json::to_vec(&b).unwrap();
                        start.wait();
                        let mut shelf = Shelf::open(AssetKind::Blends, dir, &[]).unwrap();
                        shelf.add(&format!("{i}.embblend"), &bytes, false).unwrap().name
                    })
                })
                .collect();
            all.into_iter().map(|t| t.join().unwrap()).collect()
        });
        names.sort();
        let want: Vec<String> = (1..=8)
            .map(|k| if k == 1 { "Mine".into() } else { format!("Mine {k}") })
            .collect();
        assert_eq!(names, want);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A newer font package takes the place of its older fonts, but not of a
    /// font that the user changed or made. Without the mark of a package, the
    /// font of the user stays.
    #[test]
    fn a_font_package_replaces_only_its_own_fonts() {
        let dir = folder("package");
        let dirs = [(AssetKind::Fonts, dir.clone())];
        let zip = |f: &EmbFont, mark: bool| {
            let mut v = vec![("fonts/x.embfont".to_string(), f.to_json().into_bytes())];
            if mark {
                v.push(("README.txt".into(), b"ShokujoDX font package: Test\n".to_vec()));
            }
            crate::share::zip(&v)
        };
        let mut h = Harness::empty();
        h.st.save_settings = false;
        let (old, new) = (font("Pack", &['A']), font("Pack", &['A', 'b']));
        let path = dir.join("x.embfont");
        let read = |p: &Path| EmbFont::load(p).unwrap().letters.contains_key(&'b');
        h.st.import_package(&zip(&old, true), &dirs).unwrap();
        // Another person sends a font with this name.
        h.st.import_package(&zip(&new, false), &dirs).unwrap();
        assert_eq!((read(&path), read(&dir.join("x-2.embfont"))), (false, true));
        std::fs::remove_file(dir.join("x-2.embfont")).unwrap();
        // The newer package.
        let lines = h.st.import_package(&zip(&new, true), &dirs).unwrap();
        assert!(lines[0].contains("Pack") && lines.len() == 1, "{lines:?}");
        assert_eq!((read(&path), read(&dir.join("earlier/x.embfont"))), (true, false));
        let has_b = |st: &mut crate::app::AppState| {
            let f = st.fonts.get(&FontRef::embroidery("Pack", "")).unwrap();
            f.source().letter('b').is_some()
        };
        assert!(has_b(&mut h.st), "the font in use is the new one");
        // The user takes a letter away: the font is of the user now.
        h.st.alphabets_dir_override = Some(dir.clone());
        h.st.alphabet_remove_letter(&path, 'b').unwrap();
        h.st.import_package(&zip(&new, true), &dirs).unwrap();
        assert_eq!((read(&path), read(&dir.join("x-2.embfont"))), (false, true));
        assert!(!has_b(&mut h.st));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The import of the Alphabets window keeps the font of the user too.
    #[test]
    fn the_import_of_an_alphabet_keeps_the_font_of_the_user() {
        let dir = folder("alphabet");
        let from = folder("alphabet-from").join("x.embfont");
        let mut h = Harness::empty();
        h.st.alphabets_dir_override = Some(dir.clone());
        font("Mine", &['A']).save(&dir.join("own.embfont")).unwrap();
        font("Mine", &['A', 'b']).save(&from).unwrap();
        let names: Vec<_> = (0..2)
            .map(|_| h.st.alphabet_import(&from, LetterStitch::Satin).unwrap())
            .map(|a| (a.name, a.outcome))
            .collect();
        assert_eq!(
            names,
            [
                ("Mine 2".to_string(), Outcome::New),
                ("Mine 2".to_string(), Outcome::There)
            ]
        );
        assert_eq!(files(&dir), 2);
        let own = EmbFont::load(&dir.join("own.embfont")).unwrap();
        assert!(!own.letters.contains_key(&'b'));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::remove_dir_all(from.parent().unwrap()).ok();
    }

    /// A damaged file of each kind: a message says it, and no file stays.
    #[test]
    fn a_damaged_file_does_not_come_in() {
        let dir = folder("damaged");
        let mut h = Harness::empty();
        h.st.save_settings = false;
        for kind in AssetKind::ALL.into_iter().filter(|k| *k != AssetKind::Hoops) {
            let name = format!("bad.{}", kind.extensions()[0]);
            for bytes in [&b"not json"[..], b"{\"name\":\"x\"}", b"{\"design\":{\"name\":\"x\"}}"] {
                let r =
                    h.st.import_assets_into(kind, &dir, &[(name.clone(), bytes.to_vec())], false);
                assert_eq!((r.items.len(), r.errors.len()), (0, 1), "{kind:?}");
                let lines = r.lines(kind);
                assert!(lines.len() == 1 && lines[0].contains(&name), "{lines:?}");
            }
            assert_eq!(files(&dir), 0, "{kind:?}");
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn names_with_a_number() {
        let taken = |n: &str| ["a", "a 2", "a 4"].contains(&n).then_some(Taken::Other);
        assert_eq!(free_name("a", 3, taken), ("a 3".to_string(), false));
        assert_eq!(free_name("b", 3, taken), ("b".to_string(), false));
        let same = |n: &str| (n == "a 4").then_some(Taken::Same).or_else(|| taken(n));
        assert_eq!(free_name("a", 3, same), ("a 4".to_string(), true), "after a gap");
        // The new name of an item is not too long for it.
        let long = "é".repeat(60);
        let (n, _) = free_name(&long, 1, |n| (n == long).then_some(Taken::Other));
        assert!(n.ends_with(" 2") && n.chars().count() <= emb_model::split::MAX_NAME);
    }

    /// Two names that differ only in their case are one name on each system:
    /// the same item is **There already**, and another item gets a number.
    #[test]
    fn the_case_of_a_name_makes_no_second_item() {
        for kind in AssetKind::ALL {
            let Some((file, [mine, other])) = items(kind) else {
                continue;
            };
            let dir = folder("case");
            std::fs::write(dir.join(file), &mine).unwrap();
            let charts = match kind {
                AssetKind::Charts => crate::threads::load_charts_of(Some(&dir)).0,
                _ => Vec::new(),
            };
            let mut shelf = Shelf::open(kind, &dir, &charts).unwrap();
            let upper = file.replace("ine.", "INE.").replace('m', "M");
            // The same item, with its name in capitals.
            let same = match kind {
                AssetKind::Templates => mine.clone(),
                _ => with_name(kind, file, &mine, "MINE").unwrap(),
            };
            let ext = if kind == AssetKind::Charts {
                "csv"
            } else {
                kind.extensions()[0]
            };
            let its_file = if kind == AssetKind::Templates { "MINE" } else { "q" };
            let a = shelf.add(&format!("{its_file}.{ext}"), &same, false).unwrap();
            assert_eq!((a.outcome, a.name.as_str()), (Outcome::There, "Mine"), "{kind:?}");
            // Another item with the name in capitals, two times.
            let new = match kind {
                AssetKind::Templates => other.clone(),
                _ => with_name(kind, file, &other, "MINE").unwrap(),
            };
            let upper = match kind {
                AssetKind::Charts => "MINE.csv".to_string(),
                _ => upper,
            };
            for outcome in [Outcome::New, Outcome::There] {
                let a = shelf.add(&upper, &new, false).unwrap();
                assert_eq!((a.outcome, a.name.as_str()), (outcome, "MINE 2"), "{kind:?}");
            }
            assert_eq!(files(&dir), 2, "{kind:?}");
            assert_eq!(std::fs::read(dir.join(file)).unwrap(), mine, "{kind:?}");
            std::fs::remove_dir_all(&dir).ok();
        }
    }
}
