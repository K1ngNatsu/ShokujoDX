//! The files of the library items of the user (P31): split patterns,
//! carving stamps and blends. Each kind has its folder next to the settings
//! file, and one file for each item. A design keeps its own copy of the
//! items that it uses, so the files are only the shelf.
//!
//! A file can come from another person: a file that is too large, that is no
//! item, or whose numbers are not in their limits does not show.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;
use serde::{Serialize, de::DeserializeOwned};

use crate::i18n::tr;

/// A kind of item with files.
pub trait UserItem: Clone + Serialize + DeserializeOwned + Send + Sync + 'static {
    /// The folder next to the settings file (also in a package of assets).
    const FOLDER: &'static str;
    const EXTENSION: &'static str;
    fn name(&self) -> &str;
    fn set_name(&mut self, name: &str);
    /// The numbers and the counts are in their limits.
    fn is_sound(&self) -> bool;
    /// The names of the items of the program.
    fn builtin_names() -> Vec<String>;
}

impl UserItem for emb_model::SplitPattern {
    const FOLDER: &'static str = "patterns";
    const EXTENSION: &'static str = "embpattern";

    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.into();
    }

    fn is_sound(&self) -> bool {
        emb_model::SplitPattern::is_sound(self)
    }

    fn builtin_names() -> Vec<String> {
        emb_model::split::split_patterns().into_iter().map(|p| p.name).collect()
    }
}

impl UserItem for emb_model::Stamp {
    const FOLDER: &'static str = "stamps";
    const EXTENSION: &'static str = "embstamp";

    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.into();
    }

    fn is_sound(&self) -> bool {
        emb_model::Stamp::is_sound(self)
    }

    fn builtin_names() -> Vec<String> {
        emb_model::split::stamps().into_iter().map(|p| p.name).collect()
    }
}

impl UserItem for emb_model::Motif {
    const FOLDER: &'static str = "motifs";
    const EXTENSION: &'static str = emb_model::motif::FILE_EXTENSION;

    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.into();
    }

    fn is_sound(&self) -> bool {
        emb_model::Motif::is_sound(self)
    }

    fn builtin_names() -> Vec<String> {
        emb_model::motif::builtin().into_iter().map(|p| p.name).collect()
    }
}

impl UserItem for emb_model::Blend {
    const FOLDER: &'static str = "blends";
    const EXTENSION: &'static str = "embblend";

    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.into();
    }

    fn is_sound(&self) -> bool {
        emb_model::Blend::is_sound(self)
    }

    fn builtin_names() -> Vec<String> {
        emb_model::blend::blends().into_iter().map(|b| b.name).collect()
    }
}

/// The items of the user, each with its file.
pub type Items<T> = Vec<(T, PathBuf)>;

/// A larger file is no item, bytes.
const MAX_BYTES: u64 = 8_000_000;
/// The most files of a folder that show.
const MAX_FILES: usize = 1000;
/// The folder is read again after this time, in seconds.
const REREAD_S: f64 = 2.0;

/// The folder of the items. The tests do not read the folder of the user.
pub fn dir<T: UserItem>() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    crate::workspace::settings_path()?.parent().map(|d| d.join(T::FOLDER))
}

/// The item of a file, if it is one.
pub fn read<T: UserItem>(path: &Path) -> Option<T> {
    if emb_geom::fs::metadata(path).ok()?.len() > MAX_BYTES {
        return None;
    }
    parse(&emb_geom::fs::read(path).ok()?)
}

/// The item in the bytes of a file, if it is one.
pub fn parse<T: UserItem>(bytes: &[u8]) -> Option<T> {
    let small = bytes.len() as u64 <= MAX_BYTES;
    let item: T = small.then(|| serde_json::from_slice(bytes).ok())??;
    item.is_sound().then_some(item)
}

/// The files of the items in the folder `dir`.
fn files_in<T: UserItem>(dir: &Path) -> Vec<PathBuf> {
    let Ok(files) = emb_geom::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = files
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(T::EXTENSION))
        .collect();
    paths.sort();
    paths.truncate(MAX_FILES);
    paths
}

/// The names of the files in the folder `dir` that do not show: they are no
/// item, or not in the limits.
pub fn unread_in<T: UserItem>(dir: &Path) -> Vec<String> {
    let bad = files_in::<T>(dir).into_iter().filter(|p| read::<T>(p).is_none());
    bad.map(|p| p.file_name().unwrap_or_default().to_string_lossy().into_owned())
        .collect()
}

/// The items of the folder `dir`, by name.
pub fn list_in<T: UserItem>(dir: &Path) -> Items<T> {
    let mut all: Items<T> = files_in::<T>(dir)
        .into_iter()
        .filter_map(|p| Some((read(&p)?, p)))
        .collect();
    all.sort_by_key(|(i, _)| i.name().to_lowercase());
    all
}

/// The items of the user: the folder is not read in each frame.
pub fn cached<T: UserItem>(ctx: &egui::Context) -> Arc<Items<T>> {
    let now = ctx.input(|i| i.time);
    let id = egui::Id::new(("user items", T::FOLDER));
    if let Some((at, l)) = ctx.data(|d| d.get_temp::<(f64, Arc<Items<T>>)>(id))
        && (0.0..REREAD_S).contains(&(now - at))
    {
        return l;
    }
    let l = Arc::new(dir::<T>().map(|d| list_in(&d)).unwrap_or_default());
    ctx.data_mut(|d| d.insert_temp(id, (now, l.clone())));
    l
}

/// The Delete button for the file `file`: the first click asks, the second
/// one deletes (`true`). Another file takes the question back.
pub fn delete_button(ui: &mut egui::Ui, asked: &mut Option<PathBuf>, file: Option<&Path>, help: &str) -> bool {
    if asked.is_some() && asked.as_deref() != file {
        *asked = None;
    }
    let sure = asked.is_some();
    let text = if sure {
        tr("Click again to delete")
    } else {
        tr("Delete")
    };
    let clicked = (ui.add_enabled(file.is_some(), egui::Button::new(text)))
        .on_hover_text(help)
        .clicked();
    if clicked {
        *asked = file.filter(|_| !sure).map(Path::to_path_buf);
    }
    clicked && sure
}

/// Reads the folder again in the next frame.
pub fn forget<T: UserItem>(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<(f64, Arc<Items<T>>)>(egui::Id::new(("user items", T::FOLDER))));
}

fn file_name<T: UserItem>(name: &str) -> String {
    let motif = crate::motifs::file_name(name);
    let stem = motif.rsplit_once('.').map_or(motif.as_str(), |(s, _)| s);
    format!("{stem}.{}", T::EXTENSION)
}

fn valid_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(tr("Type a name first.").into());
    }
    if name.chars().count() > emb_model::split::MAX_NAME {
        return Err(tr("The name is too long.").into());
    }
    Ok(name)
}

fn taken(name: &str) -> String {
    crate::i18n::fill("The name {} is in use. Type another name.", &[&name])
}

/// Writes a new item with the name `name` in the folder `dir`. It never
/// writes over a file.
pub fn save_in<T: UserItem>(dir: &Path, mut item: T, name: &str) -> Result<PathBuf, String> {
    let name = valid_name(name)?;
    let same = |n: &str| n.eq_ignore_ascii_case(name);
    if T::builtin_names().iter().any(|n| same(n)) || list_in::<T>(dir).iter().any(|(i, _)| same(i.name())) {
        return Err(taken(name));
    }
    item.set_name(name);
    let path = dir.join(file_name::<T>(name));
    emb_geom::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(&item).map_err(|e| e.to_string())?;
    emb_geom::file::write_new(&path, text).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => taken(name),
        _ => format!("{}: {e}", path.display()),
    })?;
    Ok(path)
}

/// Gives the item in `path` another name; the file follows the name.
pub fn rename<T: UserItem>(path: &Path, name: &str) -> Result<PathBuf, String> {
    let name = valid_name(name)?;
    let mut item: T = read(path).ok_or(tr("The file cannot be read."))?;
    let same = |n: &str| n.eq_ignore_ascii_case(name);
    let others = path.parent().map(list_in::<T>).unwrap_or_default();
    if T::builtin_names().iter().any(|n| same(n)) || others.iter().any(|(i, p)| p != path && same(i.name())) {
        return Err(taken(name));
    }
    item.set_name(name);
    let new = path.with_file_name(file_name::<T>(name));
    let text = serde_json::to_string_pretty(&item).map_err(|e| e.to_string())?;
    if !crate::motifs::rename_file(path, &new).map_err(|e| e.to_string())? {
        return Err(taken(name));
    }
    emb_geom::file::write(&new, text).map_err(|e| e.to_string())?;
    Ok(new)
}

#[cfg(test)]
mod tests {
    use emb_model::SplitPattern;

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("emb-items-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        d
    }

    #[test]
    fn an_item_is_saved_read_and_renamed_and_never_written_over() {
        let dir = folder("names");
        let p = SplitPattern::builtin("Diamond").unwrap();
        assert!(save_in(&dir, p.clone(), "Diamond").is_err(), "a name of the program");
        assert!(save_in(&dir, p.clone(), "  ").is_err());
        let a = save_in(&dir, p.clone(), "a/b").unwrap();
        assert_eq!(a.parent(), Some(dir.as_path()));
        // "a_b" has the file of "a/b".
        assert!(save_in(&dir, p.clone(), "a_b").is_err());
        assert!(save_in(&dir, p.clone(), "A/B").is_err());
        let mut want = p.clone();
        want.name = "a/b".into();
        assert_eq!(list_in::<SplitPattern>(&dir), vec![(want, a.clone())]);
        let b = save_in(&dir, p, "Other").unwrap();
        assert!(rename::<SplitPattern>(&a, "other").is_err());
        let c = rename::<SplitPattern>(&a, "Mine").unwrap();
        assert!(!a.exists() && b.exists() && c.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Files from another person: what is no pattern does not show.
    #[test]
    fn a_wrong_file_does_not_show() {
        let dir = folder("bad");
        std::fs::create_dir_all(&dir).unwrap();
        let good = serde_json::to_string(&emb_model::split::split_patterns().pop().unwrap()).unwrap();
        let write = |n: &str, t: &str| std::fs::write(dir.join(format!("{n}.embpattern")), t).unwrap();
        write("good", &good);
        write("cut", &good[..good.len() / 2]);
        write("deep", &format!("{{\"rows\":{}", "[".repeat(200_000)));
        write("wide", &good.replacen("\"width_mm\":", "\"width_mm\":1e300,\"x\":", 1));
        write("height", &good.replacen("\"height_mm\":", "\"height_mm\":-3,\"x\":", 1));
        write("empty", "");
        write("large", &format!("{good}{}", " ".repeat(MAX_BYTES as usize)));
        std::fs::write(dir.join("other.txt"), &good).unwrap();
        assert_eq!(list_in::<SplitPattern>(&dir).len(), 1);
        let names = unread_in::<SplitPattern>(&dir).join(" ");
        assert_eq!(
            names,
            "cut.embpattern deep.embpattern empty.embpattern height.embpattern large.embpattern wide.embpattern"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A motif from a large selection (version 0.9.0 had no limit) shows.
    #[test]
    fn a_motif_with_many_points_shows() {
        let dir = folder("many");
        std::fs::create_dir_all(&dir).unwrap();
        let mut m = emb_model::motif::builtin().remove(0);
        m.name = "Large".into();
        m.points = (0..20_000)
            .map(|i| emb_geom::Point::new(f64::from(i) / 20_000.0, f64::from(i % 7) * 0.123_456_789))
            .collect();
        std::fs::write(dir.join("Large.embmotif"), serde_json::to_string_pretty(&m).unwrap()).unwrap();
        assert_eq!(list_in::<emb_model::Motif>(&dir).len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }
}
