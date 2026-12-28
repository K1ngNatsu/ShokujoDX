//! The settings and the lock of the lettering kiosk (P32, ADR 0347).
//!
//! The file `kiosk.json` next to the settings of the program has the settings
//! of the kiosk. The password is not in it: only a salted hash that is slow to
//! make (PBKDF2 with HMAC-SHA-256). The lock keeps a visitor of the shop in the
//! kiosk. It is no protection from a person who can change the files of the
//! computer: without this file the kiosk has no password, and this is the way
//! back when the password is lost.

use crate::clock::{Duration, Instant};
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::app::AppState;
use crate::i18n::{fill, tr};

/// The rounds of a new password (the tests: few, they run with no
/// optimization), and the most that the program does for a file.
const ROUNDS: u32 = if cfg!(test) { 1_000 } else { 300_000 };
const MAX_ROUNDS: u32 = 5_000_000;
/// The shortest password.
pub const MIN_PASSWORD: usize = 4;
/// After this many wrong passwords, the next one must wait.
const TRIES: u32 = 5;
const WAIT: Duration = Duration::from_secs(30);
/// The most letters that the limit of the kiosk can be.
pub const MAX_LETTERS: u32 = 200;
/// The longest banner.
pub const MAX_BANNER: usize = 80;
/// The largest file of the settings.
const MAX_FILE_BYTES: u64 = 1_000_000;

/// A password as the file keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Password {
    salt: String,
    rounds: u32,
    hash: String,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// PBKDF2 with HMAC-SHA-256 (RFC 8018), one block: 32 bytes.
fn slow_hash(password: &str, salt: &[u8], rounds: u32) -> [u8; 32] {
    let mut key = [0u8; 64];
    if password.len() > key.len() {
        key[..32].copy_from_slice(&Sha256::digest(password.as_bytes()));
    } else {
        key[..password.len()].copy_from_slice(password.as_bytes());
    }
    // The two halves of the HMAC with the key in them.
    let start = |pad: u8| Sha256::new().chain_update(key.map(|b| b ^ pad));
    let (inner, outer) = (start(0x36), start(0x5c));
    let hmac = |text: &[&[u8]]| -> [u8; 32] {
        let first = text.iter().fold(inner.clone(), |h, t| h.chain_update(t)).finalize();
        outer.clone().chain_update(first).finalize().into()
    };
    let mut u = hmac(&[salt, &1u32.to_be_bytes()]);
    let mut out = u;
    for _ in 1..rounds.max(1) {
        u = hmac(&[&u]);
        for (o, x) in out.iter_mut().zip(u) {
            *o ^= x;
        }
    }
    out
}

/// 16 bytes that are different each time (the hash maps of the standard
/// library get their keys from the system).
fn new_salt() -> String {
    let part = |n: u64| {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(n);
        h.write_u128(
            crate::clock::SystemTime::now()
                .duration_since(crate::clock::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        h.finish().to_be_bytes()
    };
    hex(&[part(1), part(2)].concat())
}

impl Password {
    pub fn new(password: &str) -> Password {
        let salt = new_salt();
        Password {
            hash: hex(&slow_hash(password, salt.as_bytes(), ROUNDS)),
            rounds: ROUNDS,
            salt,
        }
    }

    pub fn is(&self, password: &str) -> bool {
        if self.rounds > MAX_ROUNDS {
            return false;
        }
        let now = hex(&slow_hash(password, self.salt.as_bytes(), self.rounds));
        // All characters are compared, so the time says nothing.
        now.len() == self.hash.len() && now.bytes().zip(self.hash.bytes()).fold(0, |a, (x, y)| a | (x ^ y)) == 0
    }
}

/// The settings of the kiosk.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KioskConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<Password>,
    /// The kiosk is locked: the program starts in it again, also after the
    /// computer went off, and also a second program.
    pub locked: bool,
    /// The most letters of a text; 0: no limit.
    pub max_letters: u32,
    /// The text over the screen, for example the name of the shop.
    pub banner: String,
    pub two_lines: bool,
    pub monograms: bool,
    /// The font families that visitors see. `None`: the embroidery fonts of
    /// the program and of its packages, not the fonts of the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fonts: Option<Vec<String>>,
    /// The folder of the orders of a locked kiosk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<PathBuf>,
}

/// The file of the settings of the kiosk.
pub fn config_file() -> Option<PathBuf> {
    crate::workspace::settings_path()?
        .parent()
        .map(|d| d.join("kiosk.json"))
}

impl KioskConfig {
    /// The settings in `path`. No file, or a file that is not right: a kiosk
    /// with no password.
    pub fn load(path: &Path) -> KioskConfig {
        KioskConfig::read(path).unwrap_or_default()
    }

    /// The settings in `path`, if they are right.
    fn read(path: &Path) -> Option<KioskConfig> {
        if emb_geom::fs::metadata(path).ok()?.len() > MAX_FILE_BYTES {
            return None;
        }
        let mut c: KioskConfig = serde_json::from_str(&emb_geom::fs::read_to_string(path).ok()?).ok()?;
        c.max_letters = c.max_letters.min(MAX_LETTERS);
        c.banner = c.banner.chars().take(MAX_BANNER).collect();
        Some(c)
    }

    /// Takes each setting of `disk` that is the same here as in `old`: the
    /// user did not change it here.
    fn take_unchanged(&mut self, old: &KioskConfig, disk: KioskConfig) {
        fn take<T: PartialEq>(now: &mut T, old: &T, disk: T) {
            if now == old {
                *now = disk;
            }
        }
        take(&mut self.password, &old.password, disk.password);
        take(&mut self.locked, &old.locked, disk.locked);
        take(&mut self.max_letters, &old.max_letters, disk.max_letters);
        take(&mut self.banner, &old.banner, disk.banner);
        take(&mut self.two_lines, &old.two_lines, disk.two_lines);
        take(&mut self.monograms, &old.monograms, disk.monograms);
        take(&mut self.fonts, &old.fonts, disk.fonts);
        take(&mut self.folder, &old.folder, disk.folder);
    }

    /// The program must start in the locked kiosk.
    pub fn holds(&self) -> bool {
        self.locked && self.password.is_some()
    }
}

/// `true` if a program that starts now must show the locked kiosk.
pub fn held() -> bool {
    config_file().is_some_and(|p| KioskConfig::load(&p).holds())
}

/// The question for the password.
#[derive(Debug, Clone, Default)]
pub struct Ask {
    pub text: String,
    pub said: String,
    /// The visitor chose Cancel: the question does not show.
    pub hidden: bool,
    wrong: u32,
    wait: Option<Instant>,
}

impl AppState {
    /// `true` while a visitor uses the kiosk: only the kiosk shows, and the
    /// password ends it.
    pub fn kiosk_locked(&self) -> bool {
        self.kiosk.as_ref().is_some_and(|k| k.locked)
    }

    /// Changes the settings of the kiosk and writes their file.
    pub fn set_kiosk_config(&mut self, c: KioskConfig) {
        if self.kiosk_config == c {
            return;
        }
        // A second program can have changed other settings since.
        let disk = (self.kiosk_file.as_ref().filter(|p| emb_geom::fs::there(p))).and_then(|p| KioskConfig::read(p));
        let old = std::mem::replace(&mut self.kiosk_config, c);
        if let Some(disk) = disk {
            self.kiosk_config.take_unchanged(&old, disk);
        }
        if let Some(p) = &self.kiosk_file {
            if let Some(dir) = p.parent() {
                emb_geom::fs::create_dir_all(dir).ok();
            }
            let text = serde_json::to_string_pretty(&self.kiosk_config).unwrap_or_default();
            if let Err(e) = emb_geom::file::write(p, text) {
                self.message = format!("{}: {e}", p.display());
            }
        }
    }

    /// The settings of the file, if another program changed them. A file that
    /// is not there or not right changes nothing: it opens no locked kiosk.
    fn read_kiosk_config(&mut self) {
        if let Some(p) = &self.kiosk_file {
            let c = KioskConfig::load(p);
            if c.password.is_some() {
                self.kiosk_config = c;
            }
        }
    }

    /// Locks the kiosk, if it has a password.
    pub fn lock_kiosk(&mut self) {
        self.read_kiosk_config();
        if self.kiosk_config.password.is_none() {
            return;
        }
        if let Some(k) = &mut self.kiosk {
            k.locked = true;
            k.ask = None;
            k.settings = false;
        }
        self.set_kiosk_config(KioskConfig {
            locked: true,
            ..self.kiosk_config.clone()
        });
    }

    /// Unlocks the kiosk with `password`. After some wrong ones, it takes the
    /// next only after a time.
    pub fn unlock_kiosk(&mut self, password: &str, now: Instant) -> bool {
        self.read_kiosk_config();
        let config = self.kiosk_config.clone();
        let Some(k) = &mut self.kiosk else { return false };
        let ask = k.ask.get_or_insert_default();
        if let Some(t) = ask.wait.filter(|t| *t > now) {
            ask.said = fill(
                "Too many wrong passwords. Try again in {} seconds.",
                &[&(t - now).as_secs().max(1)],
            );
            return false;
        }
        if config.password.as_ref().is_some_and(|p| !p.is(password)) {
            ask.wrong += 1;
            ask.text.clear();
            ask.said = tr("The password is wrong.").into();
            if ask.wrong >= TRIES {
                ask.wrong = 0;
                ask.wait = Some(now + WAIT);
            }
            return false;
        }
        k.ask = None;
        k.locked = false;
        self.set_kiosk_config(KioskConfig {
            locked: false,
            ..config
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    /// The test vector of RFC 7914, section 11 (its first 32 bytes), and a
    /// second one with more rounds.
    #[test]
    fn the_slow_hash_is_the_standard_one() {
        assert_eq!(
            hex(&slow_hash("passwd", b"salt", 1)),
            "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc"
        );
        assert_eq!(
            hex(&slow_hash("password", b"salt", 4096)),
            "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a"
        );
    }

    #[test]
    fn the_file_does_not_have_the_password() {
        let (a, b) = (Password::new("Rose garden 7"), Password::new("Rose garden 7"));
        assert!(a.is("Rose garden 7") && b.is("Rose garden 7") && !a.is("rose garden 7") && !a.is(""));
        assert!(a.salt != b.salt && a.hash != b.hash);
        let text = serde_json::to_string(&a).unwrap();
        assert!(!text.contains("Rose") && !text.contains(&hex(b"Rose")), "{text}");
        // A file with a very large number of rounds does not stop the program.
        assert!(!Password { rounds: u32::MAX, ..a }.is("x"));
    }

    #[test]
    fn a_locked_kiosk_opens_only_with_the_password() {
        let dir = std::env::temp_dir().join(format!("emb-kiosk-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("kiosk.json");
        let mut h = Harness::empty();
        h.st.kiosk_file = Some(file.clone());
        // No password: the kiosk does not lock.
        h.st.open_kiosk();
        h.st.lock_kiosk();
        assert!(!h.st.kiosk_locked() && !file.exists());
        h.st.set_kiosk_config(KioskConfig {
            password: Some(Password::new("1234")),
            ..Default::default()
        });
        h.st.open_kiosk();
        assert!(h.st.kiosk_locked(), "it opens locked");
        assert!(
            KioskConfig::load(&file).holds(),
            "a program that starts now is in the kiosk"
        );
        let t = Instant::now();
        for _ in 0..TRIES {
            assert!(!h.st.unlock_kiosk("4321", t));
        }
        assert!(!h.st.unlock_kiosk("1234", t), "it waits after the wrong ones");
        assert!(h.st.kiosk_locked());
        assert!(h.st.unlock_kiosk("1234", t + WAIT));
        assert!(!h.st.kiosk_locked() && !KioskConfig::load(&file).holds());
        // The way back: with no file, or a file that is not right, there is no
        // password.
        h.st.lock_kiosk();
        assert!(KioskConfig::load(&file).holds());
        std::fs::write(&file, "{").unwrap();
        assert!(!KioskConfig::load(&file).holds());
        std::fs::remove_file(&file).unwrap();
        assert_eq!(KioskConfig::load(&file), KioskConfig::default());
        std::fs::remove_dir_all(dir).ok();
    }

    /// A second program changed the file: a change here keeps its settings.
    /// And a file with any content does no harm (the review of P32).
    #[test]
    fn a_second_program_and_a_strange_file() {
        let dir = std::env::temp_dir().join(format!("emb-kiosk-two-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("kiosk.json");
        let mut h = Harness::empty();
        h.st.kiosk_file = Some(file.clone());
        let set = |st: &mut AppState, change: &dyn Fn(&mut KioskConfig)| {
            let mut c = st.kiosk_config.clone();
            change(&mut c);
            st.set_kiosk_config(c);
        };
        set(&mut h.st, &|c| c.max_letters = 12);
        // The second program.
        let mut other = KioskConfig::load(&file);
        other.banner = "Rose".into();
        other.password = Some(Password::new("1234"));
        emb_geom::file::write(&file, serde_json::to_string(&other).unwrap()).unwrap();
        set(&mut h.st, &|c| c.max_letters = 14);
        let now = KioskConfig::load(&file);
        assert_eq!((now.max_letters, now.banner.as_str()), (14, "Rose"));
        assert!(now.password.is_some());
        assert_eq!(h.st.kiosk_config, now);
        let nested = format!("{{\"fonts\":{}{}}}", "[".repeat(200_000), "]".repeat(200_000));
        for text in [
            nested,
            format!("{{\"other\":{}1{}}}", "{\"a\":".repeat(100_000), "}".repeat(100_000)),
            " ".repeat(2_000_000),
        ] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(KioskConfig::load(&file), KioskConfig::default());
        }
        std::fs::write(
            &file,
            format!("{{\"max_letters\":4000000,\"banner\":\"{}\"}}", "é".repeat(5000)),
        )
        .unwrap();
        let c = KioskConfig::load(&file);
        assert_eq!((c.max_letters, c.banner.chars().count()), (MAX_LETTERS, MAX_BANNER));
        std::fs::remove_dir_all(dir).ok();
    }
}
