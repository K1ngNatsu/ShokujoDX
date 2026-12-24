//! Writes files so that a write that fails does not lose the file that is
//! there.

use std::io::{Error, ErrorKind, Result, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Makes the name of each temporary file different in this process.
static COUNT: AtomicU64 = AtomicU64::new(0);

/// Writes `bytes` as the file `path`. The bytes go to a temporary file in
/// the same folder, and then that file takes the place of `path`: a full
/// disk, a USB stick that is pulled out or a power cut leaves the old file
/// or the new one, and not an empty or half file (the review of 2026-12-21).
///
/// Where the folder takes no new file, or the file cannot be replaced (some
/// network drives, a file that another program holds open), the bytes go
/// into the file itself.
pub fn write(path: &Path, bytes: impl AsRef<[u8]>) -> Result<()> {
    let bytes = bytes.as_ref();
    // A browser has no files and no process number: this gives an error,
    // where the number would stop the program.
    if cfg!(target_arch = "wasm32") {
        return std::fs::write(path, bytes);
    }
    // A link stays a link: its target gets the bytes.
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let old = std::fs::metadata(&target).ok();
    if old.as_ref().is_some_and(|m| m.permissions().readonly()) {
        return Err(Error::from(ErrorKind::PermissionDenied));
    }
    let Some(tmp) = temporary(&target) else {
        return std::fs::write(path, bytes);
    };
    match fill(&tmp, bytes) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::PermissionDenied => return std::fs::write(&target, bytes),
        Err(e) => {
            std::fs::remove_file(&tmp).ok();
            return Err(e);
        }
    }
    if let Some(m) = old {
        std::fs::set_permissions(&tmp, m.permissions()).ok();
    }
    if std::fs::rename(&tmp, &target).is_ok() {
        return Ok(());
    }
    let r = std::fs::write(&target, bytes);
    std::fs::remove_file(&tmp).ok();
    r
}

/// The temporary file for `path`, in the same folder.
fn temporary(path: &Path) -> Option<PathBuf> {
    path.file_name()?;
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    // Not with the name of the file: a long name has no space for more.
    Some(path.with_file_name(format!(".shokujodx-{}-{n}.tmp", std::process::id())))
}

/// Writes `bytes` to the new file `path`, down to the disk.
fn fill(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut f = std::fs::File::create(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_replaces_the_file_and_leaves_no_other_file() {
        let dir = std::env::temp_dir().join(format!("emb-geom-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.txt");
        write(&p, "one").unwrap();
        write(&p, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "two");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        // The longest name of a file.
        let long = dir.join(format!("{}.txt", "n".repeat(251)));
        write(&long, "long").unwrap();
        assert_eq!(std::fs::read_to_string(&long).unwrap(), "long");
        std::fs::remove_file(&long).unwrap();
        // A folder with the name cannot be replaced: an error, and no file
        // stays.
        let d = dir.join("folder");
        std::fs::create_dir_all(d.join("in")).unwrap();
        assert!(write(&d, "x").is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        assert!(write(&dir.join("no").join("b.txt"), "x").is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
