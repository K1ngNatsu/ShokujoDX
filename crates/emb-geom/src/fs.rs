//! The files of the program: use this module in place of `std::fs` (ADR
//! 0390). On the desktop it is `std::fs`. A browser has no files: there the
//! page has a disk of its own ([`page`]), and the same calls work on it, so
//! the code of the program is one code. `Path::exists`, `is_file` and
//! `is_dir` ask the file system of the computer and are always `false` in a
//! browser: use [`there`], [`is_file`] and [`is_dir`].
//!
//! A test (`the_program_uses_its_own_files`) finds the calls that a browser
//! cannot do.

use std::path::Path;

#[cfg(not(target_arch = "wasm32"))]
pub use std::fs::*;

#[cfg(target_arch = "wasm32")]
pub use page::*;

/// A number that is not the same in two programs that run (for the names of
/// files that are not ready). A page has its own disk: always 0 there.
pub fn program_id() -> u32 {
    #[cfg(not(target_arch = "wasm32"))]
    return std::process::id();
    #[cfg(target_arch = "wasm32")]
    return 0;
}

/// `true` if there is a file or a folder at `path`.
pub fn there(path: impl AsRef<Path>) -> bool {
    metadata(path).is_ok()
}

/// `true` if `path` is a file.
pub fn is_file(path: impl AsRef<Path>) -> bool {
    metadata(path).is_ok_and(|m| m.is_file())
}

/// `true` if `path` is a folder.
pub fn is_dir(path: impl AsRef<Path>) -> bool {
    metadata(path).is_ok_and(|m| m.is_dir())
}

/// The disk of a page: the calls of `std::fs` that the program uses, on a
/// [`Disk`] that the page gives. It is also in the tests of the desktop.
#[cfg(any(target_arch = "wasm32", test))]
pub mod page {
    use std::cell::RefCell;
    use std::ffi::OsString;
    use std::io::{Cursor, Error, ErrorKind, Read, Result, Seek, SeekFrom, Write};
    use std::path::{Component, Path, PathBuf};
    use std::rc::Rc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    /// What the disk of the page knows of a file or a folder.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Stat {
        pub folder: bool,
        pub len: u64,
        /// The time of the last change, ms since 1970.
        pub modified_ms: f64,
    }

    /// The disk of the page. The paths are absolute, with `/` between the
    /// parts and no `/` at the end; the disk keeps them as they are.
    pub trait Disk {
        fn stat(&self, path: &str) -> Option<Stat>;
        /// The names of the files and the folders in the folder `path`.
        fn list(&self, path: &str) -> Vec<String>;
        fn read(&self, path: &str) -> Option<Vec<u8>>;
        /// Puts the file `path`, or a folder (`None`). The error is a text
        /// for the user (the disk is full).
        fn put(&self, path: &str, bytes: Option<&[u8]>) -> std::result::Result<(), String>;
        fn remove(&self, path: &str);
    }

    thread_local! {
        static DISK: RefCell<Option<Rc<dyn Disk>>> = const { RefCell::new(None) };
    }

    /// Sets the disk of this page (at the start of the program).
    pub fn set_disk(disk: Rc<dyn Disk>) {
        DISK.with(|d| *d.borrow_mut() = Some(disk));
    }

    fn disk() -> Result<Rc<dyn Disk>> {
        DISK.with(|d| d.borrow().clone())
            .ok_or_else(|| Error::other("the browser keeps no files for this page"))
    }

    /// The path as a key of the disk. A path with no root is not a file of
    /// the page.
    fn key(path: &Path) -> Result<String> {
        let mut parts: Vec<String> = Vec::new();
        let mut root = false;
        for c in path.components() {
            match c {
                Component::RootDir => root = true,
                Component::ParentDir => {
                    parts.pop();
                }
                Component::Normal(n) => parts.push(n.to_string_lossy().into_owned()),
                Component::CurDir | Component::Prefix(_) => {}
            }
        }
        if !root {
            return Err(Error::from(ErrorKind::NotFound));
        }
        Ok(format!("/{}", parts.join("/")))
    }

    fn parent_of(key: &str) -> &str {
        match key.rfind('/') {
            Some(0) | None => "/",
            Some(i) => &key[..i],
        }
    }

    fn stat_of(d: &Rc<dyn Disk>, key: &str) -> Option<Stat> {
        if key == "/" {
            return Some(Stat {
                folder: true,
                len: 0,
                modified_ms: 0.0,
            });
        }
        d.stat(key)
    }

    fn missing() -> Error {
        Error::from(ErrorKind::NotFound)
    }

    #[derive(Debug, Clone, Copy)]
    pub struct Metadata(Stat);

    impl Metadata {
        pub fn is_dir(&self) -> bool {
            self.0.folder
        }
        pub fn is_file(&self) -> bool {
            !self.0.folder
        }
        #[allow(clippy::len_without_is_empty)]
        pub fn len(&self) -> u64 {
            self.0.len
        }
        pub fn modified(&self) -> Result<SystemTime> {
            Ok(UNIX_EPOCH + Duration::from_secs_f64(self.0.modified_ms.max(0.0) / 1000.0))
        }
    }

    pub fn metadata(path: impl AsRef<Path>) -> Result<Metadata> {
        let (d, k) = (disk()?, key(path.as_ref())?);
        stat_of(&d, &k).map(Metadata).ok_or_else(missing)
    }

    pub fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
        let (d, k) = (disk()?, key(path.as_ref())?);
        d.read(&k).ok_or_else(missing)
    }

    pub fn read_to_string(path: impl AsRef<Path>) -> Result<String> {
        String::from_utf8(read(path)?).map_err(|e| Error::new(ErrorKind::InvalidData, e))
    }

    pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> Result<()> {
        let (d, k) = (disk()?, key(path.as_ref())?);
        if !stat_of(&d, parent_of(&k)).is_some_and(|s| s.folder) {
            return Err(missing());
        }
        if stat_of(&d, &k).is_some_and(|s| s.folder) {
            return Err(Error::from(ErrorKind::IsADirectory));
        }
        d.put(&k, Some(bytes.as_ref())).map_err(Error::other)
    }

    pub fn create_dir(path: impl AsRef<Path>) -> Result<()> {
        let (d, k) = (disk()?, key(path.as_ref())?);
        if stat_of(&d, &k).is_some() {
            return Err(Error::from(ErrorKind::AlreadyExists));
        }
        if !stat_of(&d, parent_of(&k)).is_some_and(|s| s.folder) {
            return Err(missing());
        }
        d.put(&k, None).map_err(Error::other)
    }

    pub fn create_dir_all(path: impl AsRef<Path>) -> Result<()> {
        let (d, k) = (disk()?, key(path.as_ref())?);
        let ends = k.char_indices().skip(1).filter(|(_, c)| *c == '/').map(|(i, _)| i);
        for end in ends.chain([k.len()]) {
            match stat_of(&d, &k[..end]) {
                Some(s) if s.folder => {}
                Some(_) => return Err(Error::from(ErrorKind::AlreadyExists)),
                None => d.put(&k[..end], None).map_err(Error::other)?,
            }
        }
        Ok(())
    }

    pub fn remove_file(path: impl AsRef<Path>) -> Result<()> {
        let (d, k) = (disk()?, key(path.as_ref())?);
        match stat_of(&d, &k) {
            Some(s) if !s.folder => {
                d.remove(&k);
                Ok(())
            }
            Some(_) => Err(Error::from(ErrorKind::IsADirectory)),
            None => Err(missing()),
        }
    }

    pub fn remove_dir(path: impl AsRef<Path>) -> Result<()> {
        let (d, k) = (disk()?, key(path.as_ref())?);
        if !stat_of(&d, &k).ok_or_else(missing)?.folder {
            return Err(Error::from(ErrorKind::NotADirectory));
        }
        if !d.list(&k).is_empty() {
            return Err(Error::from(ErrorKind::DirectoryNotEmpty));
        }
        d.remove(&k);
        Ok(())
    }

    pub fn remove_dir_all(path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        if !metadata(path)?.is_dir() {
            return Err(Error::from(ErrorKind::NotADirectory));
        }
        for e in read_dir(path)? {
            let p = e?.path();
            if metadata(&p)?.is_dir() {
                remove_dir_all(&p)?;
            } else {
                remove_file(&p)?;
            }
        }
        remove_dir(path)
    }

    pub fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<u64> {
        let bytes = read(from)?;
        write(to, &bytes)?;
        Ok(bytes.len() as u64)
    }

    /// A file takes the place of the file `to`; a folder needs a free name.
    pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<()> {
        let (from, to) = (from.as_ref(), to.as_ref());
        if key(from)? == key(to)? {
            return Ok(());
        }
        if metadata(from)?.is_file() {
            copy(from, to)?;
            return remove_file(from);
        }
        if key(to)?.starts_with(&format!("{}/", key(from)?)) {
            return Err(Error::from(ErrorKind::InvalidInput));
        }
        create_dir(to)?;
        for e in read_dir(from)? {
            let e = e?;
            rename(e.path(), to.join(e.file_name()))?;
        }
        remove_dir(from)
    }

    pub fn canonicalize(path: impl AsRef<Path>) -> Result<PathBuf> {
        metadata(path.as_ref())?;
        Ok(PathBuf::from(key(path.as_ref())?))
    }

    #[derive(Debug, Clone)]
    pub struct DirEntry {
        folder: PathBuf,
        name: String,
    }

    impl DirEntry {
        pub fn path(&self) -> PathBuf {
            self.folder.join(&self.name)
        }
        pub fn file_name(&self) -> OsString {
            OsString::from(&self.name)
        }
        pub fn metadata(&self) -> Result<Metadata> {
            metadata(self.path())
        }
        /// The kind of the entry (`is_dir`, `is_file`).
        pub fn file_type(&self) -> Result<Metadata> {
            self.metadata()
        }
    }

    pub fn read_dir(path: impl AsRef<Path>) -> Result<std::vec::IntoIter<Result<DirEntry>>> {
        let (d, k) = (disk()?, key(path.as_ref())?);
        if !stat_of(&d, &k).ok_or_else(missing)?.folder {
            return Err(Error::from(ErrorKind::NotADirectory));
        }
        let mut names = d.list(&k);
        names.sort();
        let folder = path.as_ref().to_path_buf();
        let all: Vec<_> = names
            .into_iter()
            .map(|name| {
                Ok(DirEntry {
                    folder: folder.clone(),
                    name,
                })
            })
            .collect();
        Ok(all.into_iter())
    }

    /// An open file: a file to read has its bytes; a file to write goes to
    /// the disk of the page with `flush`, `sync_all` or when it closes.
    #[derive(Debug)]
    pub struct File {
        path: PathBuf,
        bytes: Cursor<Vec<u8>>,
        changed: bool,
    }

    impl File {
        pub fn open(path: impl AsRef<Path>) -> Result<File> {
            Ok(File {
                path: path.as_ref().to_path_buf(),
                bytes: Cursor::new(read(path)?),
                changed: false,
            })
        }

        pub fn create(path: impl AsRef<Path>) -> Result<File> {
            write(path.as_ref(), [])?;
            Ok(File {
                path: path.as_ref().to_path_buf(),
                bytes: Cursor::new(Vec::new()),
                changed: false,
            })
        }

        pub fn metadata(&self) -> Result<Metadata> {
            metadata(&self.path)
        }

        /// The other tabs of a browser do not wait for a file.
        pub fn lock(&self) -> Result<()> {
            Ok(())
        }

        pub fn sync_all(&self) -> Result<()> {
            if self.changed {
                write(&self.path, self.bytes.get_ref())?;
            }
            Ok(())
        }
    }

    impl Read for File {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            self.bytes.read(buf)
        }
    }

    impl Seek for File {
        fn seek(&mut self, to: SeekFrom) -> Result<u64> {
            self.bytes.seek(to)
        }
    }

    impl Write for File {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            self.changed = true;
            self.bytes.write(buf)
        }
        fn flush(&mut self) -> Result<()> {
            self.sync_all()?;
            self.changed = false;
            Ok(())
        }
    }

    impl Drop for File {
        fn drop(&mut self) {
            self.flush().ok();
        }
    }

    #[cfg(test)]
    mod tests {
        use std::collections::BTreeMap;

        use super::*;

        /// A disk in memory with room for `room` bytes.
        #[derive(Default)]
        struct Memory {
            files: RefCell<BTreeMap<String, Option<Vec<u8>>>>,
            room: usize,
        }

        impl Disk for Memory {
            fn stat(&self, path: &str) -> Option<Stat> {
                self.files.borrow().get(path).map(|f| Stat {
                    folder: f.is_none(),
                    len: f.as_ref().map_or(0, |b| b.len() as u64),
                    modified_ms: 1500.0,
                })
            }
            fn list(&self, path: &str) -> Vec<String> {
                let at = format!("{}/", path.trim_end_matches('/'));
                let files = self.files.borrow();
                files
                    .keys()
                    .filter_map(|k| k.strip_prefix(&at).filter(|n| !n.contains('/')).map(str::to_string))
                    .collect()
            }
            fn read(&self, path: &str) -> Option<Vec<u8>> {
                self.files.borrow().get(path).cloned().flatten()
            }
            fn put(&self, path: &str, bytes: Option<&[u8]>) -> std::result::Result<(), String> {
                if bytes.is_some_and(|b| b.len() > self.room) {
                    return Err("full".into());
                }
                self.files.borrow_mut().insert(path.into(), bytes.map(<[u8]>::to_vec));
                Ok(())
            }
            fn remove(&self, path: &str) {
                self.files.borrow_mut().remove(path);
            }
        }

        fn start(room: usize) {
            set_disk(Rc::new(Memory {
                room,
                ..Memory::default()
            }));
        }

        fn kind<T: std::fmt::Debug>(r: Result<T>) -> ErrorKind {
            r.unwrap_err().kind()
        }

        #[test]
        fn the_calls_do_what_the_calls_of_std_do() {
            start(1000);
            assert_eq!(kind(write("/a/b.txt", "x")), ErrorKind::NotFound, "no folder");
            create_dir_all("/a/in/deep").unwrap();
            create_dir_all("/a/in").unwrap();
            assert_eq!(kind(create_dir("/a")), ErrorKind::AlreadyExists);
            write("/a/b.txt", "one").unwrap();
            write("/a/../a/./b.txt", "two").unwrap();
            assert_eq!(read_to_string("/a/b.txt").unwrap(), "two");
            assert_eq!(kind(read("/a/c.txt")), ErrorKind::NotFound);
            assert_eq!(kind(read("b.txt")), ErrorKind::NotFound, "no root");
            assert_eq!(kind(write("/a/in", "x")), ErrorKind::IsADirectory);
            assert_eq!(kind(create_dir_all("/a/b.txt/c")), ErrorKind::AlreadyExists);
            let names: Vec<_> = read_dir("/a").unwrap().map(|e| e.unwrap().file_name()).collect();
            assert_eq!(names, ["b.txt", "in"]);
            assert_eq!(kind(remove_dir("/a")), ErrorKind::DirectoryNotEmpty);
            assert_eq!(kind(remove_file("/a/in")), ErrorKind::IsADirectory);
            let m = metadata("/a/b.txt").unwrap();
            assert!(m.is_file() && !m.is_dir() && m.len() == 3);
            assert_eq!(m.modified().unwrap(), UNIX_EPOCH + Duration::from_millis(1500));
            write("/a/in/deep/z", "z").unwrap();
            rename("/a/in", "/a/out").unwrap();
            assert_eq!(read_to_string("/a/out/deep/z").unwrap(), "z");
            assert!(metadata("/a/in").is_err());
            rename("/a/out/deep/z", "/a/b.txt").unwrap();
            assert_eq!(read_to_string("/a/b.txt").unwrap(), "z");
            assert_eq!(kind(rename("/a/out", "/a/out/deep/x")), ErrorKind::InvalidInput);
            remove_dir_all("/a").unwrap();
            assert!(metadata("/a").is_err());
            assert_eq!(read_dir("/").unwrap().count(), 0);
        }

        #[test]
        fn a_file_can_be_read_and_written_in_parts() {
            start(10);
            create_dir_all("/d").unwrap();
            {
                let mut f = File::create("/d/f").unwrap();
                f.write_all(b"01234").unwrap();
                f.write_all(b"56789").unwrap();
            }
            let mut f = File::open("/d/f").unwrap();
            f.seek(SeekFrom::End(-3)).unwrap();
            let mut s = String::new();
            f.read_to_string(&mut s).unwrap();
            assert_eq!(s, "789");
            // No room: the error has the words of the disk, and the file of
            // before stays.
            assert_eq!(write("/d/f", [0; 11]).unwrap_err().to_string(), "full");
            assert_eq!(read("/d/f").unwrap().len(), 10);
        }
    }
}
