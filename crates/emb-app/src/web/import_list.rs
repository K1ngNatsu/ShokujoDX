//! What Import All takes from its file (File > Data in This Browser). The
//! file can be damaged, or come from another person. This part has no page in
//! it, so the tests of the desktop have it too.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use crate::i18n::fill;

/// A file with its bytes, or a folder (`None`).
pub type Entry = (PathBuf, Option<Vec<u8>>);

/// The files `files` (name, bytes) of the zip file at their places on the disk
/// of the page, with their folders (`None`) in front of them. Only files in the
/// folders `roots` come in: a name that leads to another place is left out.
/// `there` says what is at a path now: `Some(true)` for a folder. A file at the
/// place of a folder, or a folder at the place of a file, is an error.
pub fn places(
    files: Vec<(String, Vec<u8>)>,
    roots: &[PathBuf],
    there: impl Fn(&Path) -> Option<bool>,
) -> Result<Vec<Entry>, String> {
    let mut out: BTreeMap<PathBuf, Option<Vec<u8>>> = BTreeMap::new();
    for (name, bytes) in files {
        let mut to = PathBuf::from("/");
        let mut good = !name.starts_with('/');
        for c in Path::new(&name).components() {
            match c {
                Component::Normal(part) => to.push(part),
                Component::CurDir => {}
                _ => good = false,
            }
        }
        if !good || !roots.iter().any(|r| to != *r && to.starts_with(r)) {
            continue;
        }
        let clash = || fill("{}: a file and a folder have this name", &[&name]);
        let folders: Vec<PathBuf> = to
            .ancestors()
            .skip(1)
            .filter(|p| p.parent().is_some())
            .map(PathBuf::from)
            .collect();
        for folder in folders {
            if there(&folder) == Some(false) || out.get(&folder).is_some_and(Option::is_some) {
                return Err(clash());
            }
            if there(&folder).is_none() {
                out.insert(folder, None);
            }
        }
        if there(&to) == Some(true) || out.get(&to).is_some_and(Option::is_none) {
            return Err(clash());
        }
        out.insert(to, Some(bytes));
    }
    Ok(out.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(files: &[&str], there: &[(&str, bool)]) -> Result<Vec<String>, String> {
        let files = files.iter().map(|n| (n.to_string(), b"x".to_vec())).collect();
        let roots = [PathBuf::from("/Designs"), PathBuf::from("/ShokujoDX")];
        let there = |p: &Path| there.iter().find(|(n, _)| Path::new(n) == p).map(|(_, folder)| *folder);
        let all = places(files, &roots, there)?;
        let name = |p: &Path| p.to_string_lossy().replace('\\', "/");
        Ok(all
            .iter()
            .map(|(p, b)| format!("{}{}", name(p), if b.is_none() { "/" } else { "" }))
            .collect())
    }

    #[test]
    fn an_import_stays_in_its_folders() {
        let folder = [("/Designs", true), ("/ShokujoDX", true)];
        let bad = [
            "../evil",
            "Designs/../evil",
            "Designs/../ShokujoDX/x",
            "/etc/x",
            "/Designs/x",
            "Designs",
            "ShokujoDX/",
            "DesignsX/x",
            "Other/x",
            "",
        ];
        assert_eq!(names(&bad, &folder).unwrap(), Vec::<String>::new());
        assert_eq!(
            names(
                &["Designs//a.dst", "ShokujoDX/fonts/f.embfont", "Designs/./b.dst"],
                &folder
            )
            .unwrap(),
            [
                "/Designs/a.dst",
                "/Designs/b.dst",
                "/ShokujoDX/fonts/",
                "/ShokujoDX/fonts/f.embfont"
            ]
        );
        // The folders come before their files.
        assert_eq!(
            names(&["Designs/2/a"], &[]).unwrap(),
            ["/Designs/", "/Designs/2/", "/Designs/2/a"]
        );
    }

    #[test]
    fn a_file_does_not_take_the_place_of_a_folder() {
        let here = [("/Designs", true), ("/Designs/a", false), ("/Designs/2", true)];
        assert!(names(&["Designs/a/b"], &here).is_err());
        assert!(names(&["Designs/2"], &here).is_err());
        assert!(names(&["Designs/new", "Designs/new/b"], &here).is_err());
        assert!(names(&["Designs/new/b", "Designs/new"], &here).is_err());
        assert_eq!(
            names(&["Designs/a", "Designs/2/c"], &here).unwrap(),
            ["/Designs/2/c", "/Designs/a"]
        );
    }
}
