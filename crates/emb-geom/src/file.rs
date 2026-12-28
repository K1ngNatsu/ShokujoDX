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

/// Writes `bytes` as the new file `path`, and never over a file: if there is
/// one, also one that another program just made, the error is
/// `AlreadyExists` and the file stays as it is (ADR 0328).
pub fn write_new(path: &Path, bytes: impl AsRef<[u8]>) -> Result<()> {
    let bytes = bytes.as_ref();
    let there = || Error::from(ErrorKind::AlreadyExists);
    if std::fs::symlink_metadata(path).is_ok() {
        return Err(there());
    }
    let tmp = temporary(path).ok_or_else(|| Error::from(ErrorKind::InvalidInput))?;
    // A second name for the full file: the system refuses it if the name is
    // in use. So there is no time between the check and the write.
    let put = fill(&tmp, bytes).and_then(|()| std::fs::hard_link(&tmp, path));
    let filled = tmp.is_file();
    std::fs::remove_file(&tmp).ok();
    match put {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(there()),
        // Some disks (a USB stick) have no second names.
        Err(_) if filled => fill_new(path, bytes),
        Err(e) => Err(e),
    }
}

/// Makes the file `path`, which must not be there, and writes `bytes`.
fn fill_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let new = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    // The file closes here, before it can go. (No `drop`: in a browser a
    // file has nothing to drop, and clippy refuses the call.)
    let done = {
        let mut f = new;
        f.write_all(bytes).and_then(|()| f.sync_all())
    };
    if done.is_err() {
        // This file is ours: a half file does not stay.
        std::fs::remove_file(path).ok();
    }
    done
}

/// Writes all of `files` or none of them: first each one goes to a temporary
/// file, then they take their places. If one cannot, the old files come back.
/// The error has the file that is at fault.
pub fn write_all(files: &[(&Path, &[u8])]) -> std::result::Result<(), (PathBuf, Error)> {
    struct Ready {
        target: PathBuf,
        tmp: PathBuf,
        /// The old file under another name.
        old: Option<PathBuf>,
        done: bool,
    }
    let clear = |ready: &[Ready]| {
        for r in ready {
            std::fs::remove_file(&r.tmp).ok();
            match &r.old {
                Some(old) if r.done => {
                    let back = std::fs::rename(old, &r.target).is_ok();
                    // A file that cannot be replaced takes its bytes back. If it
                    // was never written, the copy is not needed.
                    if !back && (std::fs::copy(old, &r.target).is_ok() || same(old, &r.target)) {
                        std::fs::remove_file(old).ok();
                    }
                }
                Some(old) => {
                    std::fs::remove_file(old).ok();
                }
                None if r.done => {
                    std::fs::remove_file(&r.target).ok();
                }
                None => {}
            }
        }
    };
    let mut ready: Vec<Ready> = Vec::new();
    for (path, bytes) in files {
        // A link stays a link: its target gets the bytes.
        let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let there = std::fs::metadata(&target).ok();
        let made = (|| -> Result<Ready> {
            let no = || Error::from(ErrorKind::PermissionDenied);
            if there.as_ref().is_some_and(|m| m.permissions().readonly() || m.is_dir()) {
                return Err(no());
            }
            let tmp = temporary(&target).ok_or_else(no)?;
            let mut r = Ready {
                target,
                tmp,
                old: None,
                done: false,
            };
            let filled = fill(&r.tmp, bytes).and_then(|()| {
                if there.is_some() {
                    let old = temporary(&r.target).ok_or_else(no)?;
                    // A copy, not a second name: a second name of a file that
                    // another program holds cannot go again.
                    let kept = std::fs::copy(&r.target, &old);
                    r.old = Some(old);
                    kept?;
                }
                Ok(())
            });
            if let Err(e) = filled {
                clear(std::slice::from_ref(&r));
                return Err(e);
            }
            if let Some(m) = &there {
                std::fs::set_permissions(&r.tmp, m.permissions()).ok();
            }
            Ok(r)
        })();
        match made {
            Ok(r) => ready.push(r),
            Err(e) => {
                clear(&ready);
                return Err((path.to_path_buf(), e));
            }
        }
    }
    for (i, (path, bytes)) in files.iter().enumerate() {
        let r = &ready[i];
        // Where the file cannot be replaced, the bytes go into it.
        let put = std::fs::rename(&r.tmp, &r.target).or_else(|_| std::fs::write(&r.target, bytes));
        let failed = put.err();
        ready[i].done = true;
        if let Some(e) = failed {
            // A write that failed can have left a part of the bytes.
            clear(&ready);
            return Err((path.to_path_buf(), e));
        }
    }
    for r in &ready {
        std::fs::remove_file(&r.tmp).ok();
        if let Some(old) = &r.old {
            std::fs::remove_file(old).ok();
        }
    }
    Ok(())
}

fn same(a: &Path, b: &Path) -> bool {
    matches!((std::fs::read(a), std::fs::read(b)), (Ok(a), Ok(b)) if a == b)
}

/// The temporary file for `path`, in the same folder.
fn temporary(path: &Path) -> Option<PathBuf> {
    path.file_name()?;
    // A browser has no files, and no process number (`id` stops the program
    // there): the write gives an error (the browser trial of P15).
    if cfg!(target_arch = "wasm32") {
        return None;
    }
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
    fn all_files_or_none() {
        let dir = std::env::temp_dir().join(format!("emb-geom-files-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let p = |n: &str| dir.join(n);
        let text = |n: &str| std::fs::read_to_string(p(n)).ok();
        std::fs::write(p("a"), "old a").unwrap();
        std::fs::write(p("c"), "old c").unwrap();
        // A folder is in the way of the last one.
        std::fs::create_dir_all(p("d").join("in")).unwrap();
        let (a, b, c, d) = (p("a"), p("b"), p("c"), p("d"));
        let all: Vec<(&Path, &[u8])> = vec![(&a, b"new a"), (&b, b"new b"), (&c, b"new c"), (&d, b"new d")];
        assert_eq!(write_all(&all).unwrap_err().0, d);
        assert_eq!(
            (text("a"), text("b"), text("c")),
            (Some("old a".into()), None, Some("old c".into()))
        );
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3, "no other file stays");
        write_all(&all[..3]).unwrap();
        assert_eq!(
            (text("a"), text("b"), text("c")),
            (Some("new a".into()), Some("new b".into()), Some("new c".into()))
        );
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 4);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A file that another program holds open cannot be replaced: the files
    /// before it come back.
    #[cfg(windows)]
    #[test]
    fn a_locked_file_gives_the_old_files_back() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("emb-geom-locked-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a"), dir.join("b"));
        std::fs::write(&a, "old a").unwrap();
        std::fs::write(&b, "old b").unwrap();
        // Others can read it, and not write or delete it.
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&b).unwrap();
        for _ in 0..20 {
            let r = write_all(&[(&a, b"new a"), (&b, b"new b")]);
            assert_eq!(r.unwrap_err().0, b);
        }
        drop(held);
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "old a");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "old b");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Many programs at once make a file with one name: one of them gets it,
    /// and no write goes over it.
    #[test]
    fn a_new_file_never_goes_over_another_one() {
        let dir = std::env::temp_dir().join(format!("emb-geom-new-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        type Make = fn(&Path, &[u8]) -> Result<()>;
        let ways: [Make; 2] = [|p, b| write_new(p, b), fill_new];
        for (w, make) in ways.into_iter().enumerate() {
            for round in 0..20 {
                let p = dir.join(format!("{w}-{round}"));
                let start = std::sync::Barrier::new(8);
                let won: Vec<u8> = std::thread::scope(|s| {
                    let all: Vec<_> = (0..8u8)
                        .map(|i| {
                            let (p, start) = (&p, &start);
                            s.spawn(move || {
                                start.wait();
                                match make(p, &[i; 1000]) {
                                    Ok(()) => Some(i),
                                    Err(e) => {
                                        assert_eq!(e.kind(), ErrorKind::AlreadyExists);
                                        None
                                    }
                                }
                            })
                        })
                        .collect();
                    all.into_iter().filter_map(|t| t.join().unwrap()).collect()
                });
                assert_eq!(won.len(), 1, "one of them made the file");
                assert_eq!(std::fs::read(&p).unwrap(), [won[0]; 1000]);
            }
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 40, "no other file stays");
        std::fs::remove_dir_all(&dir).ok();
    }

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
