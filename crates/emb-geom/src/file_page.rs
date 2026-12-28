//! `emb_geom::file` for the disk of a page (`crate::fs::page`, ADR 0390).
//! One write is one step there: a write that fails leaves the file of
//! before, so no temporary files are needed.

use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

use crate::fs;

/// Writes `bytes` as the file `path`.
pub fn write(path: &Path, bytes: impl AsRef<[u8]>) -> Result<()> {
    fs::write(path, bytes)
}

/// Writes `bytes` as the new file `path`, and never over a file (the error
/// is `AlreadyExists`).
pub fn write_new(path: &Path, bytes: impl AsRef<[u8]>) -> Result<()> {
    if fs::there(path) {
        return Err(Error::from(ErrorKind::AlreadyExists));
    }
    fs::write(path, bytes)
}

/// Makes the empty file `path`, and never over a file (the error is
/// `AlreadyExists`): the name is taken then, also for another program.
pub fn claim_new(path: &Path) -> Result<()> {
    write_new(path, [])
}

/// Writes all of `files` or none of them. The error has the file that is at
/// fault.
pub fn write_all(files: &[(&Path, &[u8])]) -> std::result::Result<(), (PathBuf, Error)> {
    let mut done: Vec<(&Path, Option<Vec<u8>>)> = Vec::new();
    for (path, bytes) in files {
        let old = fs::read(path).ok();
        if let Err(e) = fs::write(path, bytes) {
            for (p, old) in done.into_iter().rev() {
                match old {
                    Some(b) => fs::write(p, b).ok(),
                    None => fs::remove_file(p).ok(),
                };
            }
            return Err((path.to_path_buf(), e));
        }
        done.push((path, old));
    }
    Ok(())
}
