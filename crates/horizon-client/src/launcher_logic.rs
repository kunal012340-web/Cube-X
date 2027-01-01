//! Platform-independent state behind the Android launcher, kept here so it is
//! tested on the host: list pagination, the download queue, crash hints,
//! secret scrubbing and world/profile backups.

use std::collections::VecDeque;
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};

/// One page of a list. `total` is `None` when the source does not report it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pager {
    pub offset: usize,
    pub page_size: usize,
    /// Rows on the current page.
    pub shown: usize,
    pub total: Option<usize>,
}

impl Pager {
    pub fn has_previous(&self) -> bool {
        self.offset > 0
    }
    pub fn has_next(&self) -> bool {
        match self.total {
            Some(total) => self.offset + self.page_size < total,
            None => self.shown >= self.page_size,
        }
    }
    pub fn label(&self) -> String {
        let size = self.page_size.max(1);
        let page = self.offset / size + 1;
        let first = if self.shown == 0 { 0 } else { self.offset + 1 };
        let last = self.offset + self.shown;
        match self.total {
            Some(total) => {
                let pages = total.div_ceil(size).max(1);
                format!("Page {page} of {pages}  •  {first}–{last} of {total}")
            }
            None => format!("Page {page}  •  {first}–{last}"),
        }
    }
}

/// Waiting downloads, first in first out, one entry per key.
#[derive(Debug)]
pub struct DownloadQueue<K, T> {
    pending: VecDeque<(K, T)>,
}

impl<K, T> Default for DownloadQueue<K, T> {
    fn default() -> Self {
        Self {
            pending: VecDeque::new(),
        }
    }
}

impl<K: PartialEq, T> DownloadQueue<K, T> {
    /// False when the key is already waiting.
    pub fn push(&mut self, key: K, item: T) -> bool {
        if self.contains(&key) {
            return false;
        }
        self.pending.push_back((key, item));
        true
    }
    pub fn pop(&mut self) -> Option<T> {
        self.pending.pop_front().map(|(_, item)| item)
    }
    pub fn remove(&mut self, key: &K) -> bool {
        let before = self.pending.len();
        self.pending.retain(|(k, _)| k != key);
        before != self.pending.len()
    }
    pub fn contains(&self, key: &K) -> bool {
        self.pending.iter().any(|(k, _)| k == key)
    }
    pub fn len(&self) -> usize {
        self.pending.len()
    }
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}

/// Likely causes for the text of a crash or error log. Hints, not a diagnosis.
pub fn crash_hints(log: &str) -> Vec<&'static str> {
    let log = log.to_ascii_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| log.contains(n));
    let mut hints = Vec::new();
    if has(&[
        "out of memory",
        "outofmemory",
        "low_memory",
        "memory allocation of",
        "erroroutofdevicememory",
        "erroroutofhostmemory",
    ]) {
        hints.push("Out of memory: lower render distance and render scale, and close other apps.");
    }
    if has(&[
        "dlopen failed",
        "unsatisfiedlinkerror",
        "library \"lib",
        "cannot locate symbol",
    ]) {
        hints.push("A native library (.so) is missing or does not match: reinstall the APK.");
    }
    if has(&[
        "errordevicelost",
        "device lost",
        "surfacelost",
        "vulkan",
        "libgles",
        "adreno",
        "mali",
    ]) && has(&["error", "panic", "signal", "crash", "lost"])
    {
        hints.push("Graphics driver problem: switch the renderer in Settings.");
    }
    if has(&["no space left", "enospc", "storage full"]) {
        hints.push("Storage is full: free some space and retry.");
    }
    if has(&["checksum or size mismatch", "invalid zip", "corrupt"]) {
        hints.push("A file is corrupt: retry the download; bad cached files are fetched again.");
    }
    if has(&[
        "timed out",
        "failed to lookup",
        "connection reset",
        "network is unreachable",
    ]) {
        hints.push("Network problem: check the connection and retry.");
    }
    hints
}

/// Removes sign-in tokens, account ids and the given player names.
pub fn scrub_secrets(text: &str, names: &[&str]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        let trimmed = word.trim_end_matches('.');
        if is_secret(trimmed) {
            out.push_str("[secret removed]");
            out.push_str(&word[trimmed.len()..]);
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.') {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    for name in names.iter().map(|n| n.trim()).filter(|n| n.len() >= 3) {
        out = out.replace(name, "[player]");
    }
    out
}

/// A JSON web token, or a UUID with or without dashes.
fn is_secret(word: &str) -> bool {
    if word.starts_with("eyJ") && word.len() > 16 && word.contains('.') {
        return true;
    }
    let hex = |s: &str| s.bytes().all(|b| b.is_ascii_hexdigit());
    let parts: Vec<&str> = word.split('-').collect();
    (word.len() == 32 && hex(word))
        || (parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12]) && parts.iter().all(|p| hex(p)))
}

/// The profile folders a backup holds.
pub const BACKUP_FOLDERS: [&str; 5] = ["saves", "config", "mods", "horizon-mods", "shaderpacks"];

/// Writes the backup folders of `profile` into a zip at `target`. The zip
/// appears only when complete. Returns the number of files.
pub fn backup_profile(profile: &Path, target: &Path) -> Result<usize, String> {
    let parent = target.parent().ok_or("Backup has no folder")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let partial = target.with_extension("partial");
    let result = (|| -> Result<usize, Box<dyn std::error::Error>> {
        let mut zip = zip::ZipWriter::new(File::create(&partial)?);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(true);
        let mut count = 0;
        let mut folders: Vec<PathBuf> = BACKUP_FOLDERS.iter().map(PathBuf::from).collect();
        while let Some(folder) = folders.pop() {
            let entries = match fs::read_dir(profile.join(&folder)) {
                Ok(entries) => entries,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            for entry in entries {
                let entry = entry?;
                let path = folder.join(entry.file_name());
                let kind = entry.file_type()?;
                if kind.is_dir() {
                    folders.push(path);
                } else if kind.is_file() {
                    zip.start_file(path.to_string_lossy(), options)?;
                    io::copy(&mut File::open(entry.path())?, &mut zip)?;
                    count += 1;
                }
            }
        }
        if count == 0 {
            return Err("Nothing to back up yet".into());
        }
        zip.finish()?;
        fs::rename(&partial, target)?;
        Ok(count)
    })();
    result.map_err(|e| {
        let _ = fs::remove_file(&partial);
        e.to_string()
    })
}

/// Restores a backup into `profile`. Every entry is checked before anything is
/// written, and a folder being replaced is kept beside it as
/// `<name>.before-restore-<stamp>`.
pub fn restore_profile(archive: &Path, profile: &Path, stamp: u64) -> Result<usize, String> {
    let stage = profile.join(format!(".restore-{stamp}"));
    let result = (|| -> Result<usize, Box<dyn std::error::Error>> {
        let mut zip = zip::ZipArchive::new(File::open(archive)?)?;
        for i in 0..zip.len() {
            let entry = zip.by_index(i)?;
            let name = entry.name()?;
            if !safe_entry(&name) || entry.is_symlink() {
                return Err(format!("Blocked unsafe path in backup: {name}").into());
            }
        }
        let mut count = 0;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            if entry.is_dir() {
                continue;
            }
            let path = stage.join(&*entry.name()?);
            fs::create_dir_all(path.parent().ok_or("Bad entry")?)?;
            io::copy(&mut entry, &mut File::create(path)?)?;
            count += 1;
        }
        if count == 0 {
            return Err("The backup is empty".into());
        }
        for folder in BACKUP_FOLDERS {
            let new = stage.join(folder);
            if !new.is_dir() {
                continue;
            }
            let current = profile.join(folder);
            if current.exists() {
                fs::rename(
                    &current,
                    profile.join(format!("{folder}.before-restore-{stamp}")),
                )?;
            }
            fs::rename(new, current)?;
        }
        Ok(count)
    })();
    let _ = fs::remove_dir_all(&stage);
    result.map_err(|e| e.to_string())
}

fn safe_entry(name: &str) -> bool {
    let path = Path::new(name);
    !name.contains('\\')
        && path.components().all(|c| matches!(c, Component::Normal(_)))
        && path
            .components()
            .next()
            .is_some_and(|c| BACKUP_FOLDERS.iter().any(|f| c.as_os_str() == *f))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cubex-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn pager_disables_buttons_at_both_ends() {
        let mut p = Pager {
            offset: 0,
            page_size: 10,
            shown: 10,
            total: Some(20),
        };
        assert!(!p.has_previous() && p.has_next());
        assert_eq!(p.label(), "Page 1 of 2  •  1–10 of 20");
        p.offset = 10;
        assert!(p.has_previous() && !p.has_next());
        p = Pager {
            offset: 0,
            page_size: 10,
            shown: 0,
            total: Some(0),
        };
        assert!(!p.has_next());
        assert_eq!(p.label(), "Page 1 of 1  •  0–0 of 0");
        p = Pager {
            offset: 0,
            page_size: 10,
            shown: 9,
            total: None,
        };
        assert!(!p.has_next());
    }

    #[test]
    fn queue_keeps_order_without_duplicates() {
        let mut q = DownloadQueue::default();
        assert!(q.push(1, "a"));
        assert!(q.push(2, "b"));
        assert!(!q.push(1, "again"));
        assert!(q.push(3, "c"));
        assert!(q.remove(&2));
        assert!(!q.remove(&2));
        assert_eq!((q.pop(), q.pop(), q.pop()), (Some("a"), Some("c"), None));
    }

    #[test]
    fn hints_name_the_cause() {
        assert!(crash_hints("dlopen failed: library \"libfoo.so\" not found")[0].contains(".so"));
        assert!(crash_hints("memory allocation of 64 bytes failed")[0].contains("memory"));
        assert!(crash_hints("clean exit").is_empty());
    }

    #[test]
    fn secrets_and_names_are_scrubbed() {
        let out = scrub_secrets(
            "Steve_7 eyJhbGciOiJIUzI1.payload.sig id 069a79f4-44e9-4726-a5be-fca90e38aaf5",
            &["Steve_7", ""],
        );
        assert_eq!(out, "[player] [secret removed] id [secret removed]");
    }

    #[test]
    fn backup_round_trips_and_keeps_the_replaced_world() {
        let dir = scratch("backup");
        let profile = dir.join("p");
        fs::create_dir_all(profile.join("saves/w")).unwrap();
        fs::write(profile.join("saves/w/level.dat"), "old").unwrap();
        let zip = dir.join("out/b.zip");
        assert_eq!(backup_profile(&profile, &zip), Ok(1));
        fs::write(profile.join("saves/w/level.dat"), "new").unwrap();
        assert_eq!(restore_profile(&zip, &profile, 7), Ok(1));
        assert_eq!(fs::read(profile.join("saves/w/level.dat")).unwrap(), b"old");
        assert_eq!(
            fs::read(profile.join("saves.before-restore-7/w/level.dat")).unwrap(),
            b"new"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn zip_slip_and_corrupt_archives_change_nothing() {
        let dir = scratch("slip");
        let profile = dir.join("p");
        fs::create_dir_all(profile.join("saves")).unwrap();
        for (n, bad) in ["../evil", "saves/../../evil", "/etc/evil", "accounts/x"]
            .iter()
            .enumerate()
        {
            let archive = dir.join(format!("{n}.zip"));
            let mut zip = zip::ZipWriter::new(File::create(&archive).unwrap());
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("saves/good", options).unwrap();
            zip.write_all(b"x").unwrap();
            zip.start_file(*bad, options).unwrap();
            zip.finish().unwrap();
            assert!(restore_profile(&archive, &profile, 1).is_err(), "{bad}");
            assert!(!profile.join("saves/good").exists());
            assert!(!dir.join("evil").exists());
        }
        fs::write(dir.join("junk.zip"), "not a zip").unwrap();
        assert!(restore_profile(&dir.join("junk.zip"), &profile, 2).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
