//! Sharing game saves through the F1 menu (EXPORT SAVE, IMPORT SAVE).
//!
//! A save is the title's data folder's `saves` (the game's save containers)
//! and `storage` (its persistent local storage), under `<data>\<title id>`.
//! Export writes them into one zip file in `Saves` beside the game's
//! executable, to send as it is; another player puts that zip into their own
//! `Saves` and picks it in the menu's list. An import is staged
//! (`import-pending` in the data folder) and put in place at the next start,
//! before the title runs: the running game holds its saves and would write
//! over an import with its next autosave. The save it replaces is zipped into
//! `Saves` first ("backup before import ..."), so nothing is lost.
//!
//! A zip zipped again by hand (Windows' "Compress to ZIP file", with the
//! export's folder around it) imports too, and so does a save folder put in
//! `Saves` as it is (as the first test build exported them).
//!
//! A save file of the PS5 version put into `Saves` ([`crate::ps5save`]) is listed too.
//! It is staged the same way and put in at the next start, but into the first free
//! manual slot: it replaces nothing, and the saves as they are are zipped first all the
//! same.

use std::io;
use std::path::{Path, PathBuf};

/// The folders of `<data>\<title id>` that make a save.
pub const PARTS: [&str; 2] = ["saves", "storage"];
/// An import must have this part.
const NEEDED: &str = "saves";
/// Where an import waits for the next start, in `<data>\<title id>`.
const PENDING: &str = "import-pending";
/// Where a PS5 save file waits for the next start, in `<data>\<title id>` (the file itself).
const PENDING_PS5: &str = "import-pending-ps5";
/// Backups go here when the game folder cannot be written.
const BACKUPS: &str = "save-backups";
/// The game keeps its own settings (picture, controls, sound) in a save container of this name
/// (`SettingsProfileSettings~<id>`): never exported nor imported, and the player's own is kept
/// when an import replaces the save (an import overwrote the player's settings, 2026-11-28).
const SETTINGS: &str = "SettingsProfileSettings";

fn is_settings(name: &str) -> bool {
    name.starts_with(SETTINGS)
}

/// Inside `saves`: the folder of the one player (`{:016X}` of the HLE's XUID), then the
/// title's (`<scid>`), then the save containers (`<name>~<16 hex digits>`). Zips shared by
/// hand often start at one of these instead of at `saves` (one did, 2026-11-28).
const USER: &str = "0009000000000001";
const SCID: &str = "00000000-0000-0000-0000-00007952987a";

fn is_container(name: &str) -> bool {
    name.split_once('~').is_some_and(|(kind, id)| {
        !kind.is_empty() && id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

/// Where a zip that starts inside `saves` puts the entry `parts`, if it does.
fn inside_saves(parts: &[&str]) -> Option<PathBuf> {
    let found = |is: &dyn Fn(&str) -> bool| parts.iter().take(3).position(|p| is(p));
    let mut to = PathBuf::from(NEEDED);
    let at = if let Some(at) = found(&|p| p.eq_ignore_ascii_case(USER)) {
        at
    } else if let Some(at) = found(&|p| p.eq_ignore_ascii_case(SCID)) {
        to.push(USER);
        at
    } else {
        let at = found(&is_container)?;
        to.push(USER);
        to.push(SCID);
        at
    };
    Some(to.join(parts[at..].iter().collect::<PathBuf>()))
}

fn env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// `<data>\<title id>`: where the running title's saves are (`VICTORY_SAVE_DATA`, set by [`start`]).
pub fn data() -> Option<PathBuf> {
    env("VICTORY_SAVE_DATA")
}

/// `Saves` beside the game's executable (`VICTORY_SAVE_SHARE`, set by [`start`]).
pub fn share() -> Option<PathBuf> {
    env("VICTORY_SAVE_SHARE")
}

fn now() -> windows_sys::Win32::Foundation::SYSTEMTIME {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    // SAFETY: fills a plain structure of ours.
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    t
}

/// The local time as a file name can hold it: `2026-11-27 23-45-10`.
pub fn stamp() -> String {
    let t = now();
    format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

fn bad(text: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, text.into())
}

/// Zip files: written with deflate (stored where that is no smaller), read
/// stored or deflated. No zip64, no encryption: a save is a few megabytes.
mod zip {
    use super::bad;
    use std::io;

    /// The most a zip may unpack to (all its files together).
    pub const MOST: u64 = 1 << 30;
    const LOCAL: u32 = 0x0403_4b50;
    const CENTRAL: u32 = 0x0201_4b50;
    const END: u32 = 0x0605_4b50;

    /// `(name, bytes)`; a name ending in `/` is a folder.
    pub type Entry = (String, Vec<u8>);

    fn deflate(data: &[u8]) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; zlib_rs::compress_bound(data.len())];
        let config = zlib_rs::DeflateConfig { window_bits: -15, ..zlib_rs::DeflateConfig::new(6) };
        let (packed, rc) = zlib_rs::compress_slice(&mut buf, data, config);
        (rc == zlib_rs::ReturnCode::Ok && packed.len() < data.len()).then(|| packed.to_vec())
    }

    fn inflate(packed: &[u8], size: usize) -> Option<Vec<u8>> {
        if size == 0 {
            return Some(Vec::new());
        }
        let mut out = vec![0u8; size];
        let (got, rc) = zlib_rs::decompress_slice(&mut out, packed, zlib_rs::InflateConfig { window_bits: -15 });
        let n = got.len();
        (rc == zlib_rs::ReturnCode::Ok && n == size).then_some(out)
    }

    /// The zip of `entries`, dated `(time, date)` (MS-DOS form).
    pub fn write(entries: &[Entry], (time, date): (u16, u16)) -> io::Result<Vec<u8>> {
        if entries.len() >= 0xffff {
            return Err(bad("too many files for a zip"));
        }
        let (mut out, mut central) = (Vec::new(), Vec::new());
        for (name, data) in entries {
            let packed = if name.ends_with('/') { None } else { deflate(data) };
            let (method, body): (u16, &[u8]) = match &packed {
                Some(p) => (8, p),
                None => (0, data),
            };
            let offset = u32::try_from(out.len()).map_err(|_| bad("zip over 4 GB"))?;
            let crc = zlib_rs::crc32::crc32(0, data);
            let head = |sig: u32| {
                let mut h = Vec::with_capacity(46 + name.len());
                h.extend_from_slice(&sig.to_le_bytes());
                if sig == CENTRAL {
                    h.extend_from_slice(&20u16.to_le_bytes()); // made by: MS-DOS, 2.0
                }
                for v in [20u16, 0x0800, method, time, date] {
                    h.extend_from_slice(&v.to_le_bytes()); // 0x0800: the name is UTF-8
                }
                for v in [crc, body.len() as u32, data.len() as u32] {
                    h.extend_from_slice(&v.to_le_bytes());
                }
                h.extend_from_slice(&(name.len() as u16).to_le_bytes());
                h.extend_from_slice(&0u16.to_le_bytes()); // extra
                if sig == CENTRAL {
                    let attributes: u32 = if name.ends_with('/') { 0x10 } else { 0x20 };
                    for v in [0u16, 0, 0] {
                        h.extend_from_slice(&v.to_le_bytes()); // comment, disk, internal
                    }
                    h.extend_from_slice(&attributes.to_le_bytes());
                    h.extend_from_slice(&offset.to_le_bytes());
                }
                h.extend_from_slice(name.as_bytes());
                h
            };
            out.extend_from_slice(&head(LOCAL));
            out.extend_from_slice(body);
            central.extend_from_slice(&head(CENTRAL));
        }
        let at = u32::try_from(out.len()).map_err(|_| bad("zip over 4 GB"))?;
        out.extend_from_slice(&central);
        out.extend_from_slice(&END.to_le_bytes());
        for v in [0u16, 0, entries.len() as u16, entries.len() as u16] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&(central.len() as u32).to_le_bytes());
        out.extend_from_slice(&at.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        Ok(out)
    }

    fn u16_at(b: &[u8], at: usize) -> io::Result<u16> {
        b.get(at..at + 2).map(|s| u16::from_le_bytes([s[0], s[1]])).ok_or_else(|| bad("the zip is cut short"))
    }

    fn u32_at(b: &[u8], at: usize) -> io::Result<u32> {
        b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).ok_or_else(|| bad("the zip is cut short"))
    }

    /// The entries of the zip `b`, unpacked and checked.
    pub fn read(b: &[u8]) -> io::Result<Vec<Entry>> {
        let lowest = b.len().saturating_sub(22 + 0xffff);
        let end = (lowest..=b.len().saturating_sub(22))
            .rev()
            .find(|&i| u32_at(b, i).is_ok_and(|s| s == END))
            .ok_or_else(|| bad("not a zip file"))?;
        let count = u16_at(b, end + 10)? as usize;
        let mut at = u32_at(b, end + 16)? as usize;
        let (mut out, mut total) = (Vec::with_capacity(count), 0u64);
        for _ in 0..count {
            if u32_at(b, at)? != CENTRAL {
                return Err(bad("the zip's list of files is damaged"));
            }
            let (flags, method) = (u16_at(b, at + 8)?, u16_at(b, at + 10)?);
            let crc = u32_at(b, at + 16)?;
            let (packed, size) = (u32_at(b, at + 20)? as usize, u32_at(b, at + 24)? as usize);
            let (name_len, extra, comment) = (u16_at(b, at + 28)? as usize, u16_at(b, at + 30)? as usize, u16_at(b, at + 32)? as usize);
            let local = u32_at(b, at + 42)? as usize;
            let name = b.get(at + 46..at + 46 + name_len).ok_or_else(|| bad("the zip is cut short"))?;
            let name = String::from_utf8_lossy(name).replace('\\', "/");
            at += 46 + name_len + extra + comment;
            if flags & 1 != 0 {
                return Err(bad("the zip has a password"));
            }
            if packed == 0xffff_ffff || size == 0xffff_ffff {
                return Err(bad("zip64 files are not read"));
            }
            total += size as u64;
            if total > MOST {
                return Err(bad("the zip unpacks to more than a save can be"));
            }
            if u32_at(b, local)? != LOCAL {
                return Err(bad("the zip is damaged"));
            }
            let start = local + 30 + u16_at(b, local + 26)? as usize + u16_at(b, local + 28)? as usize;
            let body = b.get(start..start + packed).ok_or_else(|| bad("the zip is cut short"))?;
            let data = match method {
                0 if packed == size => body.to_vec(),
                8 => inflate(body, size).ok_or_else(|| bad(format!("{name}: damaged in the zip")))?,
                _ => return Err(bad(format!("{name}: packed in a way that is not read (method {method})"))),
            };
            if zlib_rs::crc32::crc32(0, &data) != crc {
                return Err(bad(format!("{name}: damaged in the zip")));
            }
            out.push((name, data));
        }
        Ok(out)
    }
}

/// `(time, date)` now, as a zip holds them.
fn dos_now() -> (u16, u16) {
    let t = now();
    let time = (t.wHour << 11) | (t.wMinute << 5) | (t.wSecond / 2);
    let date = (t.wYear.saturating_sub(1980) << 9) | (t.wMonth << 5) | t.wDay;
    (time, date)
}

/// Every folder and file in `dir`, named `prefix/...` with `/` between parts.
fn gather(dir: &Path, prefix: &str, out: &mut Vec<zip::Entry>) -> io::Result<()> {
    out.push((format!("{prefix}/"), Vec::new()));
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<io::Result<_>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = format!("{prefix}/{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() && is_settings(&entry.file_name().to_string_lossy()) {
            continue;
        }
        if entry.file_type()?.is_dir() {
            gather(&entry.path(), &name, out)?;
        } else {
            out.push((name, std::fs::read(entry.path())?));
        }
    }
    Ok(())
}

/// Where an entry of a zip goes in `<data>\<title id>`: `saves/...` or
/// `storage/...`, with at most one folder around them. `None`: not part of
/// a save (a readme, say). A name that could reach out of the folder is refused.
fn place(name: &str) -> io::Result<Option<PathBuf>> {
    let parts: Vec<&str> = name.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    for p in &parts {
        if *p == ".." || p.chars().any(|c| c.is_control() || r#"<>:"|?*"#.contains(c)) || p.ends_with([' ', '.']) {
            return Err(bad(format!("{name}: not a name a save has")));
        }
    }
    // (The game's settings, in zips made before they were left out: the player keeps theirs.)
    if parts.iter().any(|p| is_settings(p)) {
        return Ok(None);
    }
    match parts.iter().take(2).position(|p| PARTS.iter().any(|k| p.eq_ignore_ascii_case(k))) {
        Some(at) => Ok(Some(parts[at..].iter().collect::<PathBuf>())),
        None => Ok(inside_saves(&parts)),
    }
}

/// Writes the save in `data` into a new zip `<name>.zip` in `share`. The zip.
pub fn export(data: &Path, share: &Path, name: &str) -> io::Result<PathBuf> {
    if !data.join(NEEDED).is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no save yet"));
    }
    let to = share.join(format!("{name}.zip"));
    if to.exists() {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} exists", to.display())));
    }
    let mut entries = Vec::new();
    for part in PARTS {
        let from = data.join(part);
        if from.is_dir() {
            gather(&from, part, &mut entries)?;
        }
    }
    let bytes = zip::write(&entries, dos_now())?;
    std::fs::create_dir_all(share)?;
    // Written whole under another name first: a zip is never seen half written.
    let part = share.join(format!("{name}.zip.part"));
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, &to).inspect_err(|_| drop(std::fs::remove_file(&part)))?;
    Ok(to)
}

/// What `share` holds to import, newest first: its zip files, save
/// folders (with a `saves` folder) put there as they are, and save files
/// of the PS5 version ([`crate::ps5save::offered`]).
pub fn exports(share: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(share) else { return Vec::new() };
    let mut found: Vec<(std::time::SystemTime, String)> = entries
        .flatten()
        .filter(|e| {
            let path = e.path();
            if path.is_dir() {
                path.join(NEEDED).is_dir()
            } else {
                path.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")) || crate::ps5save::offered(&path)
            }
        })
        .filter_map(|e| {
            let when = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            Some((when, e.file_name().into_string().ok()?))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().map(|(_, name)| name).collect()
}

/// Copies the folder `from` into `to` (made), with everything in it (`settings`: also the
/// game's settings containers).
fn copy_dir(from: &Path, to: &Path, settings: bool) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            if !settings && is_settings(&entry.file_name().to_string_lossy()) {
                continue;
            }
            copy_dir(&entry.path(), &target, settings)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Unpacks the save in the zip `bytes` into `to`. Nothing is written unless the whole zip reads.
fn unzip(bytes: &[u8], to: &Path) -> io::Result<()> {
    let mut placed = Vec::new();
    for (name, data) in zip::read(bytes)? {
        if let Some(at) = place(&name)? {
            placed.push((name.ends_with('/'), at, data));
        }
    }
    if !placed.iter().any(|(_, at, _)| at.starts_with(NEEDED)) {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no save in that zip (no saves folder)"));
    }
    for (folder, at, data) in placed {
        let path = to.join(at);
        if folder {
            std::fs::create_dir_all(&path)?;
        } else {
            if let Some(up) = path.parent() {
                std::fs::create_dir_all(up)?;
            }
            std::fs::write(&path, data)?;
        }
    }
    Ok(())
}

/// Stages the save `name` of `share` (a zip, or a save folder) to be put in
/// place at the next start ([`start`]).
pub fn stage(data: &Path, share: &Path, name: &str) -> io::Result<()> {
    let from = share.join(name);
    if from.is_file() && crate::ps5save::offered(&from) {
        return stage_ps5(data, &from);
    }
    // One import at a time: this one takes the place of a PS5 save that waited.
    let _ = std::fs::remove_file(data.join(PENDING_PS5));
    let pending = data.join(PENDING);
    if pending.exists() {
        std::fs::remove_dir_all(&pending)?;
    }
    let done = if from.is_file() {
        std::fs::read(&from).and_then(|bytes| unzip(&bytes, &pending))
    } else if from.join(NEEDED).is_dir() {
        PARTS.iter().filter(|p| from.join(p).is_dir()).try_for_each(|p| copy_dir(&from.join(p), &pending.join(p), false))
    } else {
        Err(io::Error::new(io::ErrorKind::NotFound, format!("{} has no save", from.display())))
    };
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&pending);
    }
    done
}

/// Stages a save file of the PS5 version to be put into a free slot at the next start
/// ([`apply_ps5`]). It is checked now, so that the menu says why not before the game restarts
/// ([`crate::ps5save::refused`] of the error).
fn stage_ps5(data: &Path, from: &Path) -> io::Result<()> {
    use crate::ps5save::{self, Refused};
    let bytes = ps5save::read(from)?;
    ps5save::check(&bytes)?;
    let dir = ps5save::containers_dir(&data.join(NEEDED)).ok_or(Refused::NoSaves)?;
    ps5save::free_slot(&dir).ok_or(Refused::Full)?;
    // One import at a time: this one takes the place of a zip that waited.
    let pending = data.join(PENDING);
    if pending.exists() {
        std::fs::remove_dir_all(&pending)?;
    }
    let part = data.join(format!("{PENDING_PS5}.part"));
    std::fs::write(&part, &bytes)?;
    std::fs::rename(&part, data.join(PENDING_PS5)).inspect_err(|_| drop(std::fs::remove_file(&part)))
}

/// Puts a staged PS5 save into the first free manual slot. The saves as they are are zipped
/// first, as [`apply`] does (into `share`, else `<data>\save-backups`), and nothing is
/// replaced. The slot (from 0), what the save is called, and the backup; `None` when none was
/// staged. The staged file goes either way: one that cannot be imported is not tried again at
/// every start (the file the player put into `Saves` stays there).
pub fn apply_ps5(data: &Path, share: &Path, stamp: &str) -> io::Result<Option<(u32, String, PathBuf)>> {
    use crate::ps5save::{self, Refused};
    let pending = data.join(PENDING_PS5);
    if !pending.is_file() {
        return Ok(None);
    }
    let done = (|| -> io::Result<(u32, String, PathBuf)> {
        let bytes = ps5save::read(&pending)?;
        let dir = ps5save::containers_dir(&data.join(NEEDED)).ok_or(Refused::NoSaves)?;
        ps5save::free_slot(&dir).ok_or(Refused::Full)?;
        let name = format!("backup before PS5 import {stamp}");
        let backup = match export(data, share, &name) {
            Ok(to) => to,
            Err(_) => export(data, &data.join(BACKUPS), &name)?,
        };
        let (slot, called) = ps5save::import_into(&bytes, &dir)?;
        Ok((slot, called, backup))
    })();
    let _ = std::fs::remove_file(&pending);
    done.map(Some)
}

/// The `import-ps5-save` command, for a game that is not running: `file` into the first free
/// manual slot of the title that saved last under `data_root` (the data folder). The saves as
/// they are are zipped into `<data>\<title id>\save-backups` first. What to tell the player.
pub fn import_ps5_now(data_root: &Path, file: &Path, stamp: &str) -> Result<String, crate::ps5save::Refused> {
    use crate::ps5save::{self, Refused};
    let bytes = ps5save::read(file)?;
    ps5save::check(&bytes)?;
    let data = ps5save::title_dir(data_root).ok_or(Refused::NoSaves)?;
    let dir = ps5save::containers_dir(&data.join(NEEDED)).ok_or(Refused::NoSaves)?;
    ps5save::free_slot(&dir).ok_or(Refused::Full)?;
    let backup = export(&data, &data.join(BACKUPS), &format!("backup before PS5 import {stamp}"))?;
    let (slot, called) = ps5save::import_into(&bytes, &dir)?;
    Ok(format!(
        "Imported \"{called}\" into slot {} (in {}). Find it in the game's Load menu. The saves as they were are zipped to {}.",
        slot + 1,
        dir.display(),
        backup.display()
    ))
}

/// Moves the game's settings containers in `old` (the save being replaced) to the same places
/// in `new` (the import, which has none), so the player's settings outlast the import.
fn keep_settings(old: &Path, new: &Path) -> io::Result<()> {
    for entry in std::fs::read_dir(old)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let target = new.join(entry.file_name());
        if is_settings(&entry.file_name().to_string_lossy()) {
            if !target.exists() {
                std::fs::create_dir_all(new)?;
                if std::fs::rename(entry.path(), &target).is_err() {
                    copy_dir(&entry.path(), &target, true)?;
                }
            }
        } else {
            keep_settings(&entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Whether an import waits for the next start.
pub fn staged(data: &Path) -> bool {
    data.join(PENDING).join(NEEDED).is_dir()
}

/// Puts a staged import in place: the save there now is zipped first (into
/// `share`, else `<data>\save-backups`), then each part of the import takes
/// the place of the one it replaces (a part the import lacks is kept). The
/// backup, or `None` when nothing was staged.
pub fn apply(data: &Path, share: &Path, stamp: &str) -> io::Result<Option<PathBuf>> {
    let pending = data.join(PENDING);
    if !staged(data) {
        return Ok(None);
    }
    let name = format!("backup before import {stamp}");
    let backup = if data.join(NEEDED).is_dir() {
        match export(data, share, &name) {
            Ok(to) => Some(to),
            // (A game folder that cannot be written, such as one under Program Files.)
            Err(_) => Some(export(data, &data.join(BACKUPS), &name)?),
        }
    } else {
        None
    };
    for part in PARTS {
        let new = pending.join(part);
        if !new.is_dir() {
            continue;
        }
        let old = data.join(part);
        if old.is_dir() {
            keep_settings(&old, &new)?;
        }
        if old.exists() {
            std::fs::remove_dir_all(&old)?;
        }
        if std::fs::rename(&new, &old).is_err() {
            copy_dir(&new, &old, true)?;
        }
    }
    std::fs::remove_dir_all(&pending)?;
    Ok(Some(backup.unwrap_or_else(|| data.join(PARTS[0]))))
}

/// At start, before the title runs: the folders the menu uses (`data`,
/// `<data>\<title id>`; `Saves` in `game`, the executable's folder), and a
/// staged import put in place. A line for the console, if one was.
pub fn start(data: &Path, game: &Path) -> Option<String> {
    let share = game.join("Saves");
    // SAFETY: set once at start, before the title's and our threads read them.
    unsafe {
        std::env::set_var("VICTORY_SAVE_DATA", data);
        std::env::set_var("VICTORY_SAVE_SHARE", &share);
    }
    let mut said = Vec::new();
    match apply(data, &share, &stamp()) {
        Ok(None) => {}
        Ok(Some(backup)) => {
            tracing::info!(backup = %backup.display(), "save import: put in place; the save it replaced was zipped first");
            said.push(format!("save imported (the save it replaced was zipped to {})", backup.display()));
        }
        Err(e) => {
            tracing::warn!(error = %e, "save import: not put in place; the save is as it was");
            said.push(format!("the save import failed ({e}); the save is as it was"));
        }
    }
    match apply_ps5(data, &share, &stamp()) {
        Ok(None) => {}
        Ok(Some((slot, called, backup))) => {
            tracing::info!(slot = slot + 1, called, backup = %backup.display(), "PS5 save import: put into a free slot; the saves as they were zipped first");
            said.push(format!(
                "PS5 save \"{called}\" imported into slot {}: find it in the game's Load menu (the saves as they were are zipped to {})",
                slot + 1,
                backup.display()
            ));
        }
        Err(e) => {
            tracing::warn!(error = %e, "PS5 save import: not imported; the saves are as they were");
            said.push(format!("the PS5 save import failed ({e}); the saves are as they were"));
        }
    }
    (!said.is_empty()).then(|| said.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("victory-save-share-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }

    const SLOT: &str = "saves/0009000000000001/00000000-0000-0000-0000-00007952987a/Player~333dc56ddffd8ea0/v34/0";

    #[test]
    fn an_exported_zip_imports_on_another_pc_and_the_old_save_is_kept() {
        let (mine, theirs, share, third) = (folder("mine"), folder("theirs"), folder("share"), folder("third"));
        let big = "progress ".repeat(10_000); // packs small: deflated
        put(&mine.join(SLOT), &big);
        put(&mine.join("storage/settings/a"), "my storage");
        std::fs::create_dir_all(mine.join("saves/empty folder")).unwrap();
        put(&theirs.join(SLOT), "their progress");
        // Export: one zip, the save left as it was.
        let out = export(&mine, &share, "save 1").unwrap();
        assert_eq!(out, share.join("save 1.zip"));
        assert!(std::fs::metadata(&out).unwrap().len() < 10_000, "deflated");
        assert_eq!(read(&mine.join(SLOT)), big);
        assert!(export(&mine, &share, "save 1").is_err(), "an export never writes over another");
        assert_eq!(exports(&share), ["save 1.zip"]);
        // Import on the other PC: staged, put in place at the next start.
        stage(&theirs, &share, "save 1.zip").unwrap();
        assert!(staged(&theirs));
        assert_eq!(read(&theirs.join(SLOT)), "their progress", "nothing changes while the game runs");
        let backup = apply(&theirs, &share, "t1").unwrap().unwrap();
        assert_eq!(read(&theirs.join(SLOT)), big);
        assert_eq!(read(&theirs.join("storage/settings/a")), "my storage");
        assert!(theirs.join("saves/empty folder").is_dir());
        assert!(!staged(&theirs));
        assert_eq!(apply(&theirs, &share, "t2").unwrap(), None, "applied once");
        // The backup is a zip of the save it replaced.
        assert_eq!(backup, share.join("backup before import t1.zip"));
        stage(&third, &share, "backup before import t1.zip").unwrap();
        apply(&third, &share, "t3").unwrap();
        assert_eq!(read(&third.join(SLOT)), "their progress");
        for f in [mine, theirs, share, third] {
            let _ = std::fs::remove_dir_all(f);
        }
    }

    #[test]
    fn a_zip_zipped_again_by_hand_imports_and_one_reaching_out_is_refused() {
        let (data, share) = (folder("byhand"), folder("share-byhand"));
        let t = (0, 0);
        // As Windows' "Compress to ZIP file" makes it: the export's folder around it.
        let wrapped = zip::write(
            &[
                ("save 1/".to_owned(), Vec::new()),
                (format!("save 1\\{}", SLOT.replace('/', "\\")), b"progress".to_vec()),
                ("save 1/readme.txt".to_owned(), b"hi".to_vec()),
            ],
            t,
        )
        .unwrap();
        std::fs::write(share.join("wrapped.zip"), wrapped).unwrap();
        stage(&data, &share, "wrapped.zip").unwrap();
        apply(&data, &share, "t").unwrap();
        assert_eq!(read(&data.join(SLOT)), "progress");
        assert!(!data.join("readme.txt").exists());
        // Names that would land outside the save are refused, and nothing is staged.
        for name in ["saves/../../evil.dll", "saves/C:/evil", "../saves/x"] {
            let zipped = zip::write(&[("saves/ok".to_owned(), b"1".to_vec()), (name.to_owned(), b"x".to_vec())], t).unwrap();
            std::fs::write(share.join("evil.zip"), zipped).unwrap();
            assert!(stage(&data, &share, "evil.zip").is_err(), "{name}");
            assert!(!staged(&data), "{name}");
        }
        // A damaged zip, and one with no save in it.
        let mut damaged = zip::write(&[("saves/a".to_owned(), b"some bytes here".to_vec())], t).unwrap();
        damaged[30 + "saves/a".len() + 2] ^= 0xff; // in the file's bytes, after its local header
        std::fs::write(share.join("damaged.zip"), damaged).unwrap();
        assert!(stage(&data, &share, "damaged.zip").is_err());
        std::fs::write(share.join("other.zip"), zip::write(&[("photo.png".to_owned(), vec![1])], t).unwrap()).unwrap();
        assert_eq!(stage(&data, &share, "other.zip").unwrap_err().kind(), io::ErrorKind::NotFound);
        std::fs::write(share.join("not a zip.zip"), b"hello").unwrap();
        assert!(stage(&data, &share, "not a zip.zip").is_err());
        assert!(!staged(&data));
        for f in [data, share] {
            let _ = std::fs::remove_dir_all(f);
        }
    }

    #[test]
    fn a_zip_of_what_is_inside_the_saves_folder_imports() {
        let (data, share) = (folder("inside"), folder("share-inside"));
        let t = (0, 0);
        let slot = SLOT.strip_prefix("saves/").unwrap();
        let from_scid = slot.strip_prefix("0009000000000001/").unwrap();
        let from_container = from_scid.strip_prefix("00000000-0000-0000-0000-00007952987a/").unwrap();
        // Zipped from the player's folder (as one shared save was), from the title's, from the
        // containers themselves, and inside another folder of the zip's own.
        for (n, name) in [slot.to_owned(), from_scid.to_owned(), from_container.to_owned(), format!("mine/{slot}")].iter().enumerate() {
            let text = format!("progress {n}");
            let mut dirs: Vec<(String, Vec<u8>)> = Vec::new();
            let mut at = 0;
            while let Some(i) = name[at..].find('/') {
                at += i + 1;
                dirs.push((name[..at].to_owned(), Vec::new()));
            }
            dirs.push((name.clone(), text.clone().into_bytes()));
            dirs.push(("readme.txt".to_owned(), b"hi".to_vec()));
            std::fs::write(share.join("inside.zip"), zip::write(&dirs, t).unwrap()).unwrap();
            stage(&data, &share, "inside.zip").unwrap();
            apply(&data, &share, &format!("t{n}")).unwrap();
            assert_eq!(read(&data.join(SLOT)), text, "{name}");
            assert!(!data.join("readme.txt").exists() && !data.join("saves").join("readme.txt").exists());
        }
        for f in [data, share] {
            let _ = std::fs::remove_dir_all(f);
        }
    }

    #[test]
    fn the_game_settings_are_never_shared_and_the_players_own_are_kept() {
        let (mine, theirs, share) = (folder("set-mine"), folder("set-theirs"), folder("set-share"));
        let user = "saves/0009000000000001/00000000-0000-0000-0000-00007952987a";
        let settings = format!("{user}/SettingsProfileSettings~0b4e25fca06268d0/v5/0");
        put(&mine.join(SLOT), "my progress");
        put(&mine.join(&settings), "my settings");
        put(&theirs.join(SLOT), "their progress");
        put(&theirs.join(&settings), "their settings");
        // Export: no settings in the zip.
        let out = export(&mine, &share, "save").unwrap();
        let names: Vec<String> = zip::read(&std::fs::read(&out).unwrap()).unwrap().into_iter().map(|e| e.0).collect();
        assert!(names.iter().any(|n| n == SLOT), "{names:?}");
        assert!(!names.iter().any(|n| n.contains("SettingsProfileSettings")), "{names:?}");
        // Import: their progress replaced, their settings kept.
        stage(&theirs, &share, "save.zip").unwrap();
        apply(&theirs, &share, "t").unwrap();
        assert_eq!(read(&theirs.join(SLOT)), "my progress");
        assert_eq!(read(&theirs.join(&settings)), "their settings");
        // A zip made before settings were left out: they are passed over on import.
        let older = zip::write(&[(SLOT.to_owned(), b"old progress".to_vec()), (settings.clone(), b"old settings".to_vec())], (0, 0)).unwrap();
        std::fs::write(share.join("older.zip"), older).unwrap();
        stage(&theirs, &share, "older.zip").unwrap();
        apply(&theirs, &share, "t2").unwrap();
        assert_eq!(read(&theirs.join(SLOT)), "old progress");
        assert_eq!(read(&theirs.join(&settings)), "their settings");
        for f in [mine, theirs, share] {
            let _ = std::fs::remove_dir_all(f);
        }
    }

    #[test]
    fn nothing_to_export_or_import_is_refused() {
        let (data, share) = (folder("empty"), folder("share-empty"));
        assert!(export(&data, &share, "x").is_err());
        std::fs::create_dir_all(share.join("not a save")).unwrap();
        std::fs::write(share.join("notes.txt"), "x").unwrap();
        assert!(exports(&share).is_empty());
        assert!(stage(&data, &share, "not a save").is_err());
        assert!(!staged(&data));
        // A save folder put in Saves as it is (the first test build's exports) still imports.
        put(&share.join("old export").join(SLOT), "old");
        assert_eq!(exports(&share), ["old export"]);
        stage(&data, &share, "old export").unwrap();
        apply(&data, &share, "t").unwrap();
        assert_eq!(read(&data.join(SLOT)), "old");
        for f in [data, share] {
            let _ = std::fs::remove_dir_all(f);
        }
    }

    #[test]
    fn a_ps5_save_file_goes_into_a_free_slot_and_replaces_nothing() {
        use crate::ps5save::{Refused, refused};
        let (data, share, fresh) = (folder("ps5"), folder("share-ps5"), folder("ps5-fresh"));
        let dir = "saves/0009000000000001/00000000-0000-0000-0000-00007952987a";
        let first = data.join(dir).join("SARC0000~f3a9b4e1a0576c96/v1/0");
        put(&data.join(SLOT), "my profile");
        put(&first, "my first slot");
        std::fs::write(share.join("SARC0003"), crate::ps5save::save_file()).unwrap();
        std::fs::write(share.join("sdimg_SARC0003"), vec![7u8; 4096]).unwrap();
        std::fs::write(share.join("notes.txt"), b"not a save").unwrap();
        let mut listed = exports(&share);
        listed.sort();
        assert_eq!(listed, ["SARC0003", "sdimg_SARC0003"]);
        // The console's encrypted image: refused when picked, with the reason, and nothing waits.
        let e = stage(&data, &share, "sdimg_SARC0003").unwrap_err();
        assert!(matches!(refused(&e), Some(Refused::NotASave)), "{e}");
        assert_eq!(apply_ps5(&data, &share, "t0").unwrap(), None);
        // Where the game has not saved yet there is no folder to put it in.
        let e = stage(&fresh, &share, "SARC0003").unwrap_err();
        assert!(matches!(refused(&e), Some(Refused::NoSaves)), "{e}");
        // Staged, then put in at the next start: into slot 2, the first one free.
        stage(&data, &share, "SARC0003").unwrap();
        assert_eq!(read(&first), "my first slot", "nothing changes while the game runs");
        assert!(!staged(&data), "no zip waits");
        let (slot, called, backup) = apply_ps5(&data, &share, "t1").unwrap().unwrap();
        assert_eq!((slot, called.as_str()), (1, "Gear Up"));
        assert_eq!(backup, share.join("backup before PS5 import t1.zip"));
        let v1 = data.join(dir).join("SARC0001~f3a9b5e1a0576e49/v1");
        assert_eq!(std::fs::read(v1.join("0")).unwrap(), crate::ps5save::save_file(), "the file as it is");
        assert_eq!(std::fs::read(v1.join("1")).unwrap().len(), 296);
        assert!(v1.join("manifest").is_file());
        assert_eq!(read(&data.join(SLOT)), "my profile");
        assert_eq!(read(&first), "my first slot");
        assert_eq!(apply_ps5(&data, &share, "t2").unwrap(), None, "applied once");
        assert!(share.join("SARC0003").is_file(), "the file put into Saves stays");
        // One import at a time: a zip picked after a PS5 file takes its place, and the other way.
        stage(&data, &share, "SARC0003").unwrap();
        stage(&data, &share, "backup before PS5 import t1.zip").unwrap();
        assert!(staged(&data));
        assert_eq!(apply_ps5(&data, &share, "t3").unwrap(), None);
        stage(&data, &share, "SARC0003").unwrap();
        assert!(!staged(&data));
        assert_eq!(apply_ps5(&data, &share, "t4").unwrap().unwrap().0, 2);
        for f in [data, share, fresh] {
            let _ = std::fs::remove_dir_all(f);
        }
    }
}
