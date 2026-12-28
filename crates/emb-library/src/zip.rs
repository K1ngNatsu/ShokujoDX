//! The designs in zip files (P28 Milestone 4, ADR 0274). The library shows
//! a design in `pack.zip` with the path `pack.zip/flowers/rose.dst`. The
//! program reads the file from the archive into memory: it writes nothing,
//! so a name in an archive cannot put a file in another folder.
//!
//! An archive comes from another person, so there are limits: the number
//! of files, the size of each design and the sum of the sizes. Files with
//! a password and zip64 archives are not read.

use emb_geom::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use emb_geom::text;

/// The most files of an archive.
const MAX_FILES: usize = 10_000;
/// The largest list of files (the central directory), in bytes.
const MAX_LIST: u64 = 16 << 20;
/// The largest design in an archive, in bytes.
const MAX_FILE: u64 = 64 << 20;
/// The largest sum of the designs in an archive, in bytes.
const MAX_TOTAL: u64 = 1 << 30;

/// A design in an archive.
#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    /// The path in the archive, with `/`.
    pub name: String,
    /// The size of the file when it is unpacked.
    pub size: u64,
    packed: u64,
    crc: u32,
    method: u16,
    local: u64,
}

fn bad() -> String {
    text::tr("Not a zip file, or a damaged one").to_string()
}

/// A number in little-endian order at `at`.
fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// The extension of the archives.
pub fn is_zip(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

/// The archive and the path in it, for the path of a design in an archive.
/// `None` for a usual path.
pub fn split(path: &Path) -> Option<(PathBuf, String)> {
    let zip = path
        .ancestors()
        .skip(1)
        .find(|a| is_zip(a) && emb_geom::fs::is_file(a))?;
    let inner = path.strip_prefix(zip).ok()?;
    let name = inner
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    Some((zip.to_path_buf(), name))
}

/// A name of the archive as a path below it. `None`: the library does not
/// show it (a folder, a hidden file, or a name that leaves the archive).
fn clean(raw: &[u8]) -> Option<String> {
    // Old programs write other letters than UTF-8: each byte is a
    // character then, so two names stay different.
    let name = match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        Err(_) => raw.iter().map(|b| char::from(*b)).collect(),
    };
    let name = name.replace('\\', "/");
    let ok = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && part != "__MACOSX"
            && !part.contains(':')
            && !part.chars().any(char::is_control)
    };
    name.split('/').all(ok).then_some(name)
}

/// The designs in the archive at `path`, and their thread color files.
pub fn list(path: &Path) -> Result<Vec<Member>, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    list_of(&mut f)
}

/// The list of the last archive, with its path, size and time: a scan
/// reads each design of an archive one after the other.
type LastList = (PathBuf, u64, Option<SystemTime>, Arc<Vec<Member>>);
static LAST: Mutex<Option<LastList>> = Mutex::new(None);

fn list_again(path: &Path, f: &mut File) -> Result<Arc<Vec<Member>>, String> {
    let meta = f.metadata().map_err(|e| e.to_string())?;
    let (len, time) = (meta.len(), meta.modified().ok());
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, _, _, m)) = last
        .as_ref()
        .filter(|(p, l, t, _)| p == path && *l == len && *t == time && time.is_some())
    {
        return Ok(m.clone());
    }
    let m = Arc::new(list_of(f)?);
    *last = Some((path.to_path_buf(), len, time, m.clone()));
    Ok(m)
}

fn list_of<F: Read + Seek>(f: &mut F) -> Result<Vec<Member>, String> {
    let len = f.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
    // The end record is in the last 64 kB (after it, only a comment).
    let tail_at = len.saturating_sub(22 + 65_535);
    f.seek(SeekFrom::Start(tail_at)).map_err(|e| e.to_string())?;
    let mut tail = Vec::new();
    f.take(22 + 65_535).read_to_end(&mut tail).map_err(|e| e.to_string())?;
    let end = (0..=tail.len().checked_sub(22).ok_or_else(bad)?)
        .rev()
        .find(|&p| u32_at(&tail, p) == Some(0x0605_4b50))
        .ok_or_else(bad)?;
    let count = u16_at(&tail, end + 10).ok_or_else(bad)?;
    let size = u32_at(&tail, end + 12).ok_or_else(bad)?;
    let start = u32_at(&tail, end + 16).ok_or_else(bad)?;
    if count == u16::MAX || size == u32::MAX || start == u32::MAX {
        return Err(text::tr("This kind of zip file (zip64) is not read").into());
    }
    if usize::from(count) > MAX_FILES || u64::from(size) > MAX_LIST {
        return Err(text::tr("The zip file has too many files").into());
    }
    // An archive after another file (an installer): all places move.
    let list_at = (tail_at + end as u64).checked_sub(u64::from(size)).ok_or_else(bad)?;
    let base = list_at.checked_sub(u64::from(start)).ok_or_else(bad)?;
    f.seek(SeekFrom::Start(list_at)).map_err(|e| e.to_string())?;
    let mut dir = Vec::new();
    f.take(u64::from(size))
        .read_to_end(&mut dir)
        .map_err(|e| e.to_string())?;
    let mut out: Vec<Member> = Vec::new();
    let mut names = std::collections::HashSet::new();
    let mut total = 0u64;
    let mut p = 0usize;
    for _ in 0..count {
        let read = || -> Option<(u16, Member, &[u8], usize)> {
            if u32_at(&dir, p)? != 0x0201_4b50 {
                return None;
            }
            let lens = [u16_at(&dir, p + 28)?, u16_at(&dir, p + 30)?, u16_at(&dir, p + 32)?].map(usize::from);
            let m = Member {
                name: String::new(),
                method: u16_at(&dir, p + 10)?,
                crc: u32_at(&dir, p + 16)?,
                packed: u64::from(u32_at(&dir, p + 20)?),
                size: u64::from(u32_at(&dir, p + 24)?),
                local: base + u64::from(u32_at(&dir, p + 42)?),
            };
            let name = dir.get(p + 46..p + 46 + lens[0])?;
            Some((u16_at(&dir, p + 8)?, m, name, p + 46 + lens.iter().sum::<usize>()))
        };
        let (flags, mut m, name, next) = read().ok_or_else(bad)?;
        p = next;
        // Bit 0: the file has a password.
        let Some(name) = clean(name).filter(|_| flags & 1 == 0 && matches!(m.method, 0 | 8)) else {
            continue;
        };
        let ext = Path::new(&name).extension().map(|e| e.to_string_lossy().to_lowercase());
        let wanted = |e: String| crate::is_design_file(&e) || emb_formats::colors::EXTENSIONS.contains(&e.as_str());
        if !ext.is_some_and(wanted) || m.size > MAX_FILE || !names.insert(name.clone()) {
            continue;
        }
        total += m.size;
        if total > MAX_TOTAL {
            return Err(text::tr("The designs in the zip file are too large").into());
        }
        m.name = name;
        out.push(m);
    }
    Ok(out)
}

fn read_member<F: Read + Seek>(f: &mut F, m: &Member) -> Result<Vec<u8>, String> {
    let io = |e: std::io::Error| e.to_string();
    f.seek(SeekFrom::Start(m.local)).map_err(io)?;
    let mut head = [0u8; 30];
    f.read_exact(&mut head).map_err(|_| bad())?;
    if u32_at(&head, 0) != Some(0x0403_4b50) {
        return Err(bad());
    }
    let skip = i64::from(u16_at(&head, 26).ok_or_else(bad)?) + i64::from(u16_at(&head, 28).ok_or_else(bad)?);
    f.seek(SeekFrom::Current(skip)).map_err(io)?;
    // The list says the size: a file that unpacks to more is damaged, or
    // made to fill the memory.
    let mut out = Vec::new();
    let raw = f.take(m.packed);
    let limit = m.size.min(MAX_FILE) + 1;
    match m.method {
        0 => raw.take(limit).read_to_end(&mut out),
        _ => flate2::read::DeflateDecoder::new(raw).take(limit).read_to_end(&mut out),
    }
    .map_err(|_| bad())?;
    let mut crc = flate2::Crc::new();
    crc.update(&out);
    if out.len() as u64 != m.size || crc.sum() != m.crc {
        return Err(bad());
    }
    Ok(out)
}

/// The bytes of a design file: a usual file, or a file in an archive.
pub fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    let Some((zip, name)) = split(path) else {
        return emb_geom::fs::read(path).map_err(|e| e.to_string());
    };
    let mut f = File::open(&zip).map_err(|e| e.to_string())?;
    let members = list_again(&zip, &mut f)?;
    let m = members
        .iter()
        .find(|m| m.name == name)
        .ok_or_else(|| text::fill("The zip file has no {}", &[&name]))?;
    read_member(&mut f, m)
}

/// The project at `path`: a usual file, or a file in an archive.
pub fn load_project(path: &Path) -> Result<emb_model::Design, String> {
    if split(path).is_none() {
        return emb_model::project::load(path).map_err(|e| e.to_string());
    }
    let bytes = read_file(path)?;
    let s = String::from_utf8(bytes).map_err(|e| e.to_string())?;
    emb_model::project::from_str(&s).map_err(|e| e.to_string())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::index::tests::{square, tmp};
    use std::io::Write;

    /// A zip file with the files `files`; `pack`: deflated, else stored.
    pub(crate) fn make(files: &[(&str, &[u8])], pack: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let mut dir = Vec::new();
        for (name, data) in files {
            let packed = if pack {
                let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                e.write_all(data).unwrap();
                e.finish().unwrap()
            } else {
                data.to_vec()
            };
            let mut crc = flate2::Crc::new();
            crc.update(data);
            let mut common = Vec::new();
            common.extend([20u8, 0, 0, 0, if pack { 8 } else { 0 }, 0, 0, 0, 0, 0]);
            common.extend(crc.sum().to_le_bytes());
            common.extend((packed.len() as u32).to_le_bytes());
            common.extend((data.len() as u32).to_le_bytes());
            common.extend((name.len() as u16).to_le_bytes());
            common.extend([0u8, 0]);
            let at = out.len() as u32;
            out.extend(0x0403_4b50u32.to_le_bytes());
            out.extend(&common);
            out.extend(name.as_bytes());
            out.extend(&packed);
            dir.extend(0x0201_4b50u32.to_le_bytes());
            dir.extend([20u8, 0]);
            dir.extend(&common);
            dir.extend([0u8; 10]);
            dir.extend(at.to_le_bytes());
            dir.extend(name.as_bytes());
        }
        let at = out.len() as u32;
        out.extend(&dir);
        out.extend(0x0605_4b50u32.to_le_bytes());
        out.extend([0u8; 4]);
        for _ in 0..2 {
            out.extend((files.len() as u16).to_le_bytes());
        }
        out.extend((dir.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        out.extend([0u8, 0]);
        out
    }

    fn dst() -> Vec<u8> {
        emb_formats::write_machine("dst", &square(20.0, 2), "t", "20260101000000").unwrap()
    }

    #[test]
    fn a_design_in_an_archive_reads_as_a_file() {
        let root = tmp("zip");
        let zip = root.join("Pack.ZIP");
        let mut d = emb_model::Design::new("In the pack");
        d.notes = "n".into();
        let project = emb_model::project::to_string(&d);
        let files: [(&str, &[u8]); 9] = [
            ("flowers/rose.dst", &dst()),
            ("patch.embproj", project.as_bytes()),
            ("readme.txt", b"text"),
            ("flowers/", b""),
            ("../out.dst", b"x"),
            ("/abs.dst", b"x"),
            ("C:\\win.dst", b"x"),
            ("__MACOSX/rose.dst", b"x"),
            (".hidden/rose.dst", b"x"),
        ];
        for pack in [true, false] {
            std::fs::write(&zip, make(&files, pack)).unwrap();
            let names: Vec<String> = list(&zip).unwrap().into_iter().map(|m| m.name).collect();
            assert_eq!(names, ["flowers/rose.dst", "patch.embproj"]);
            let rose = zip.join("flowers").join("rose.dst");
            assert_eq!(split(&rose), Some((zip.clone(), "flowers/rose.dst".into())));
            assert_eq!(read_file(&rose).unwrap(), dst());
            assert!(crate::read_machine_file(&rose).unwrap().stitch_count() > 0);
            assert_eq!(load_project(&zip.join("patch.embproj")).unwrap().notes, "n");
            assert!(read_file(&zip.join("none.dst")).is_err());
            assert!(read_file(&zip.join("../out.dst")).is_err());
        }
        // A folder with the name of an archive is a folder.
        let folder = root.join("real.zip");
        std::fs::create_dir_all(&folder).unwrap();
        assert!(split(&folder.join("a.dst")).is_none());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn damaged_and_huge_archives_give_an_error() {
        let root = tmp("zip-bad");
        let zip = root.join("p.zip");
        let good = make(&[("a.dst", &dst()), ("b.dst", &dst())], true);
        // Each cut and each changed byte: no panic, no wrong data.
        for cut in 0..good.len() {
            std::fs::write(&zip, &good[..cut]).unwrap();
            assert!(list(&zip).is_err(), "{cut}");
        }
        for k in 0..good.len() {
            let mut b = good.clone();
            b[k] ^= 0xff;
            std::fs::write(&zip, &b).unwrap();
            for m in list(&zip).unwrap_or_default() {
                if let Ok(data) = read_file(&zip.join(&m.name)) {
                    assert_eq!(data, dst(), "{k}");
                }
            }
        }
        // A file that says it is small and unpacks to 50 MB.
        let zeros = vec![0u8; 50 << 20];
        let mut bomb = make(&[("a.dst", &zeros)], true);
        let dir = bomb
            .windows(4)
            .rposition(|w| w == 0x0201_4b50u32.to_le_bytes())
            .unwrap();
        bomb[dir + 24..dir + 28].copy_from_slice(&1000u32.to_le_bytes());
        std::fs::write(&zip, &bomb).unwrap();
        assert!(read_file(&zip.join("a.dst")).is_err());
        // Designs that are too large together.
        let names: Vec<String> = (0..20).map(|k| format!("{k}.dst")).collect();
        let files: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b"x"[..])).collect();
        let mut many = make(&files, false);
        let mut at = 0;
        while let Some(p) = many[at..].windows(4).position(|w| w == 0x0201_4b50u32.to_le_bytes()) {
            at += p;
            many[at + 24..at + 28].copy_from_slice(&(60u32 << 20).to_le_bytes());
            at += 4;
        }
        std::fs::write(&zip, &many).unwrap();
        assert!(list(&zip).unwrap_err().contains("too large"));
        // Not an archive, and an empty file.
        for b in [&b"hello"[..], &b""[..]] {
            std::fs::write(&zip, b).unwrap();
            assert!(list(&zip).is_err());
        }
        std::fs::remove_dir_all(&root).ok();
    }
}
