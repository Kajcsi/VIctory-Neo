//! Bringing a save over from the PS5 version of the game.
//!
//! Ported from ScarlettPort (github.com/ZigZagBoi1/ScarlettPort, `launcher/src/ps5save.rs`,
//! GPL-3.0-or-later), whose authors worked the format out; fitted here to the F1 menu's IMPORT
//! SAVE ([`crate::save_share`]) and the `import-ps5-save` command. One thing is done otherwise:
//! the file is not rewritten for its new slot ([`convert`]).
//!
//! Both consoles write the same save file (it starts with `ASAV`). The Xbox version keeps it in
//! a container of two blobs: `Save Game Data`, the file itself, and `Save Game Header`, 296 bytes
//! that repeat a few of the file's fields and carry two check values. The game lists a slot only
//! when both check values are right, so the header is built here the way the game builds it.
//!
//! The file has to be the readable one, copied out of the console while the game has the save
//! mounted (docs/ps5-save-import.md). The `sdimg_*` files in the console's save folder are
//! encrypted images and cannot be used.
use std::path::{Path, PathBuf};

/// What a save file starts with.
const MAGIC: &[u8; 4] = b"ASAV";
/// Size of the file's own header; the packed save follows it.
const FILE_HEADER: usize = 0x170;
/// Size of the `Save Game Header` blob.
const HEADER: usize = 0x128;
/// The header's first field.
const HEADER_KIND: u32 = 6;
/// Manual slots are `SARC0000` to `SARC0014`; `SARC0015` is the autosave.
const MANUAL_SLOTS: u32 = 15;
const BLOBS: [&str; 2] = ["Save Game Data", "Save Game Header"];
/// Largest file taken for a save (the runtime's own limit for one container update).
const MAX_SAVE: u64 = 16 << 20;

/// Why a file was not imported.
#[derive(Debug)]
pub enum Refused {
    /// It does not start with `ASAV`, or is too small or too large to be a save.
    NotASave,
    /// Its own length field disagrees with its length.
    Incomplete,
    /// The game's settings or profile file.
    NotASlot,
    /// All fifteen manual slots hold something.
    Full,
    /// The game has not saved here yet, so there is no folder to import into.
    NoSaves,
    /// The slot's container got something in it between the look and the write.
    Taken(u32),
    Io(std::io::Error),
}

impl Refused {
    /// For the F1 menu's one line, in the letters it has.
    pub fn note(&self) -> &'static str {
        match self {
            Refused::NotASave => "IMPORT FAILED: NOT A READABLE PS5 SAVE (SDIMG IS ENCRYPTED)",
            Refused::Incomplete => "IMPORT FAILED: THAT SAVE FILE IS CUT SHORT. COPY IT AGAIN",
            Refused::NotASlot => "IMPORT FAILED: THAT IS THE SETTINGS FILE, NOT A SAVE SLOT",
            Refused::Full => "IMPORT FAILED: ALL 15 SLOTS ARE TAKEN. DELETE ONE IN GAME",
            Refused::NoSaves => "IMPORT FAILED: LET THE GAME SAVE ONCE FIRST, THEN IMPORT",
            Refused::Taken(_) | Refused::Io(_) => "IMPORT FAILED: THE SAVE FOLDER COULD NOT BE WRITTEN",
        }
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::NotASave => f.write_str(
                "this is not a readable save file (it does not start with ASAV). The sdimg_ files from the console are \
                 encrypted; copy the save out while the game has it mounted (docs/ps5-save-import.md)",
            ),
            Refused::Incomplete => f.write_str(
                "this save file is incomplete (it was copied while the game was still writing it). Copy it again while \
                 loading the save",
            ),
            Refused::NotASlot => f.write_str(
                "this is the game's settings or profile file, not a save slot. Pick the file named SARC and four digits",
            ),
            Refused::Full => f.write_str("all fifteen manual slots are taken; delete one in the game first"),
            Refused::NoSaves => f.write_str("no saves yet: start the game once and let it save, then import"),
            Refused::Taken(slot) => write!(f, "slot {} is already in use; start the game once, then import again", slot + 1),
            Refused::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Refused {}

impl From<std::io::Error> for Refused {
    fn from(e: std::io::Error) -> Self {
        Refused::Io(e)
    }
}

impl From<Refused> for std::io::Error {
    fn from(r: Refused) -> Self {
        match r {
            Refused::Io(e) => e,
            other => std::io::Error::new(std::io::ErrorKind::InvalidInput, other),
        }
    }
}

/// The [`Refused`] an error of [`crate::save_share::stage`] carries, if it is one.
pub fn refused(e: &std::io::Error) -> Option<&Refused> {
    e.get_ref()?.downcast_ref()
}

/// The game's hash for these values: Jenkins one-at-a-time over the bytes taken as signed, seeded
/// with `seed`.
pub fn hash(bytes: &[u8], seed: u32) -> u32 {
    let mut h = seed;
    for &b in bytes {
        h = h.wrapping_add(b as i8 as i32 as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_mul(9);
    h ^= h >> 11;
    h.wrapping_mul(0x8001)
}

/// The header's own check value (its bytes 12..16), over its fields in the game's order.
pub fn header_check(header: &[u8; HEADER]) -> u32 {
    [(0x10, 8), (0x24, 0x100), (0x18, 4), (0x1c, 4), (0x20, 4), (8, 4)]
        .iter()
        .fold(0, |seed, &(at, len)| hash(&header[at..at + len], seed))
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// Whether the bytes are a save slot's file, whole.
pub fn check(file: &[u8]) -> Result<(), Refused> {
    if file.len() < FILE_HEADER || &file[..4] != MAGIC {
        return Err(Refused::NotASave);
    }
    if u32_at(file, 0x168) as usize != file.len() {
        return Err(Refused::Incomplete);
    }
    if u32_at(file, 8) != 1 {
        return Err(Refused::NotASlot);
    }
    Ok(())
}

/// What the save calls itself (its mission or place).
pub fn title(file: &[u8]) -> String {
    let Some(name) = file.get(0x28..0x128) else { return String::new() };
    let units: Vec<u16> = name.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
    String::from_utf16_lossy(&units)
}

/// The two blobs of a slot from a save file: the file as it is, and its header.
///
/// The file is left byte for byte, also where it names another slot than the one it goes into
/// (`SARC0003` and 3 at 0x128 and 0x15c). The importer this is ported from writes the new slot's
/// name and number there; the game then lists the save and answers "Couldn't load" when it is
/// picked (tried here, 1 December 2026: an autosave's file put into manual slot 1 with either of
/// the two rewritten). Untouched, the same file loads from that slot. A value inside the file at
/// 0x160, which is none of the hashes tried, may be what covers them.
pub fn convert(file: &[u8]) -> Result<(Vec<u8>, Vec<u8>), Refused> {
    check(file)?;
    let data = file.to_vec();
    let mut h = [0u8; HEADER];
    h[0..4].copy_from_slice(&HEADER_KIND.to_le_bytes());
    h[4..8].copy_from_slice(&(data.len() as u32).to_le_bytes());
    h[8..12].copy_from_slice(&hash(&data, 0).to_le_bytes());
    // when it was saved
    h[0x10..0x18].copy_from_slice(&data[0x20..0x28]);
    h[0x18..0x1c].copy_from_slice(&data[0x154..0x158]);
    // packed and unpacked sizes
    h[0x1c..0x24].copy_from_slice(&data[0x18..0x20]);
    h[0x24..0x124].copy_from_slice(&data[0x28..0x128]);
    let check = header_check(&h);
    h[12..16].copy_from_slice(&check.to_le_bytes());
    Ok((data, h.to_vec()))
}

fn slot_name(slot: u32) -> String {
    format!("SARC{slot:04}")
}

/// The container's folder name, as the runtime names it: the name, `~`, and the 64-bit FNV-1a of
/// the name.
fn container_folder(name: &str) -> String {
    let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{name}~{hash:016x}")
}

/// The runtime's manifest of a container version: length-prefixed strings.
fn manifest(name: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for s in [name, name].into_iter().chain(BLOBS) {
        out.extend_from_slice(&(s.len() as u32).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    out
}

fn dirs(p: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()
}

/// The folder the game's containers are in: under `saves` (of `<data>\<title id>`), the
/// `<user>\<config>` one written to last (the user who played last).
pub fn containers_dir(saves: &Path) -> Option<PathBuf> {
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for user in dirs(saves) {
        for config in dirs(&user) {
            let newest = dirs(&config).iter().filter_map(|c| c.metadata().ok()?.modified().ok()).max();
            if let Some(t) = newest {
                found.push((t, config));
            }
        }
    }
    found.into_iter().max_by_key(|(t, _)| *t).map(|(_, p)| p)
}

/// `<data>\<title id>` of the title whose saves were written last, for the command (the menu
/// knows its own).
pub fn title_dir(data: &Path) -> Option<PathBuf> {
    let newest = |title: &PathBuf| {
        let dir = containers_dir(&title.join("saves"))?;
        dirs(&dir).iter().filter_map(|c| c.metadata().ok()?.modified().ok()).max()
    };
    dirs(data).into_iter().filter_map(|t| Some((newest(&t)?, t))).max_by_key(|(t, _)| *t).map(|(_, p)| p)
}

/// True when a container folder holds nothing the game would list or still needs: it is absent
/// or empty, or holds only unfinished versions (`*.new`, which the runtime removes on sight). A
/// failed import leaves at most that behind, and the slot can be used again.
fn unused(container: &Path) -> bool {
    match std::fs::read_dir(container) {
        Ok(entries) => entries.into_iter().all(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().ends_with(".new"))),
        Err(_) => !container.exists(),
    }
}

/// The first manual slot nothing in `dir` uses. A slot is taken by its container with anything
/// finished in it, by a container in the runtime's older layout (a folder named just `SARC0000`,
/// which the runtime converts, and then deletes, when the game next opens the saves) and by any
/// other entry of that slot's name (`SARC0000~<hash>.gone` and the like).
pub fn free_slot(dir: &Path) -> Option<u32> {
    let names: Vec<String> =
        std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    (0..MANUAL_SLOTS).find(|&s| {
        let name = slot_name(s);
        let ours = container_folder(&name);
        let prefix = format!("{name}~");
        let taken = names.iter().any(|f| {
            if f.eq_ignore_ascii_case(&ours) {
                !unused(&dir.join(f))
            } else {
                f.eq_ignore_ascii_case(&name) || f.get(..prefix.len()).is_some_and(|p| p.eq_ignore_ascii_case(&prefix))
            }
        });
        !taken
    })
}

/// Writes `bytes` to `path` and has them on the disk before returning, as the runtime does.
fn write_synced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// The bytes of `file` if it can be a save by its size (an encrypted image from the console can
/// be gigabytes, and nothing that large is read).
pub fn read(file: &Path) -> Result<Vec<u8>, Refused> {
    let len = std::fs::metadata(file)?.len();
    if len < FILE_HEADER as u64 || len > MAX_SAVE {
        return Err(Refused::NotASave);
    }
    Ok(std::fs::read(file)?)
}

/// Whether a file in `Saves` is offered as a PS5 save: one that starts as a save does, or is
/// named as the console names them (`SARC0003`, `sdimg_SARC0003`: picked, the second is refused
/// with the reason, where leaving it out of the list would say nothing).
pub fn offered(file: &Path) -> bool {
    let name = file.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if name.ends_with(".zip") || name.ends_with(".part") {
        return false;
    }
    if name.starts_with("sarc") || name.starts_with("sdimg") {
        return true;
    }
    let mut start = [0u8; 4];
    std::fs::File::open(file).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut start)).is_ok() && &start == MAGIC
}

/// Writes the save `bytes` into the first free manual slot of `dir`. The slot (counted from 0)
/// and what the save is called. Nothing that is there is overwritten, and a write that fails
/// leaves the slot free.
pub fn import_into(bytes: &[u8], dir: &Path) -> Result<(u32, String), Refused> {
    check(bytes)?;
    let slot = free_slot(dir).ok_or(Refused::Full)?;
    let (data, header) = convert(bytes)?;
    let name = slot_name(slot);
    let container = dir.join(container_folder(&name));
    if !unused(&container) {
        return Err(Refused::Taken(slot));
    }
    // A version the runtime only reads once it is whole: written as `.new`, then renamed.
    let staged = container.join("v1.new");
    if staged.exists() {
        // Left by an import that failed.
        std::fs::remove_dir_all(&staged)?;
    }
    let written = std::fs::create_dir_all(&staged)
        .and_then(|_| write_synced(&staged.join("0"), &data))
        .and_then(|_| write_synced(&staged.join("1"), &header))
        .and_then(|_| write_synced(&staged.join("manifest"), &manifest(&name)))
        .and_then(|_| std::fs::rename(&staged, container.join("v1")));
    if let Err(e) = written {
        // Only what this import made goes: `remove_dir` takes the container only when it is empty.
        let _ = std::fs::remove_dir_all(&staged);
        let _ = std::fs::remove_dir(&container);
        return Err(Refused::Io(e));
    }
    Ok((slot, title(bytes)))
}

/// A small save file as the consoles write them (the tests' own: no game data).
#[cfg(test)]
pub(crate) fn save_file() -> Vec<u8> {
    let mut f = vec![0u8; FILE_HEADER + 64];
    f[..4].copy_from_slice(MAGIC);
    f[4..8].copy_from_slice(&1u32.to_le_bytes());
    f[8..12].copy_from_slice(&1u32.to_le_bytes());
    f[0x18..0x1c].copy_from_slice(&64u32.to_le_bytes());
    f[0x1c..0x20].copy_from_slice(&4096u32.to_le_bytes());
    f[0x20..0x24].copy_from_slice(&0x6b0c_e72fu32.to_le_bytes());
    for (i, c) in "Gear Up".encode_utf16().enumerate() {
        f[0x28 + i * 2..0x2a + i * 2].copy_from_slice(&c.to_le_bytes());
    }
    f[0x128..0x130].copy_from_slice(b"SARC0001");
    f[0x15c] = 1;
    let len = f.len() as u32;
    f[0x168..0x16c].copy_from_slice(&len.to_le_bytes());
    f[FILE_HEADER..].iter_mut().enumerate().for_each(|(i, b)| *b = (i * 37) as u8);
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A header the Xbox version wrote for its `Player` container: the fields that are set, and
    /// the two check values it carried.
    fn player_header() -> ([u8; HEADER], u32) {
        let mut h = [0u8; HEADER];
        h[0..4].copy_from_slice(&6u32.to_le_bytes());
        h[4..8].copy_from_slice(&0x7dcu32.to_le_bytes());
        h[8..12].copy_from_slice(&[0xc4, 0xab, 0x47, 0x90]);
        h[0x10..0x14].copy_from_slice(&[0xac, 0x71, 0x0c, 0x6b]);
        h[0x20..0x24].copy_from_slice(&0x7dcu32.to_le_bytes());
        for (i, c) in "Player".encode_utf16().enumerate() {
            h[0x24 + i * 2..0x26 + i * 2].copy_from_slice(&c.to_le_bytes());
        }
        (h, u32::from_le_bytes([0xc8, 0xe3, 0xfd, 0xda]))
    }

    #[test]
    fn header_check_matches_the_games() {
        let (h, want) = player_header();
        assert_eq!(header_check(&h), want);
    }

    #[test]
    fn bytes_count_as_signed() {
        // 0xff adds -1, not 255.
        assert_ne!(hash(&[0xff], 0), hash(&[0x7f], 0));
        let mut h: u32 = 0u32.wrapping_sub(1);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
        h = h.wrapping_mul(9);
        h ^= h >> 11;
        assert_eq!(hash(&[0xff], 0), h.wrapping_mul(0x8001));
    }

    #[test]
    fn a_converted_save_passes_the_games_checks() {
        let (data, header) = convert(&save_file()).unwrap();
        assert_eq!(data, save_file(), "the file is left byte for byte: the game refuses one with its slot rewritten");
        let h: [u8; HEADER] = header.clone().try_into().unwrap();
        assert_eq!(u32_at(&header, 0), 6);
        assert_eq!(u32_at(&header, 4) as usize, data.len());
        assert_eq!(u32_at(&header, 8), hash(&data, 0));
        assert_eq!(u32_at(&header, 12), header_check(&h));
        assert_eq!(&header[0x10..0x18], &data[0x20..0x28]);
        assert_eq!(title(&data), "Gear Up");
    }

    #[test]
    fn other_files_are_refused_with_a_reason() {
        assert!(matches!(check(&[0u8; 4096]), Err(Refused::NotASave)));
        assert!(Refused::NotASave.to_string().contains("encrypted"));
        let mut cut = save_file();
        cut.truncate(FILE_HEADER + 10);
        assert!(matches!(check(&cut), Err(Refused::Incomplete)));
        let mut settings = save_file();
        settings[8] = 2;
        assert!(matches!(check(&settings), Err(Refused::NotASlot)));
        // What the menu shows of each fits its line (60 letters).
        for r in [Refused::NotASave, Refused::Incomplete, Refused::NotASlot, Refused::Full, Refused::NoSaves, Refused::Taken(0)] {
            assert!(r.note().len() <= 60, "{}", r.note());
        }
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("victory-ps5save-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn import_takes_the_first_free_slot() {
        let root = tmp("first-free");
        let title = root.join("7952987A");
        let dir = title.join("saves").join("0009000000000001").join("config");
        std::fs::create_dir_all(dir.join(container_folder("SARC0000")).join("v1")).unwrap();
        assert_eq!(containers_dir(&title.join("saves")), Some(dir.clone()));
        assert_eq!(title_dir(&root), Some(title.clone()));
        let (slot, called) = import_into(&save_file(), &dir).unwrap();
        assert_eq!((slot, called.as_str()), (1, "Gear Up"));
        // The folder name the runtime gives SARC0001.
        let v1 = dir.join("SARC0001~f3a9b5e1a0576e49").join("v1");
        assert_eq!(std::fs::read(v1.join("manifest")).unwrap(), manifest("SARC0001"));
        assert_eq!(std::fs::read(v1.join("1")).unwrap().len(), HEADER);
        assert!(!dir.join("SARC0001~f3a9b5e1a0576e49").join("v1.new").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_save_in_the_older_layout_keeps_its_slot() {
        let root = tmp("old-layout");
        let dir = root.join("config");
        // Slot 1 as an earlier runtime kept it: a folder of the bare name with its blobs.
        let old = dir.join("SARC0000");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join(".display"), b"Chapter 1").unwrap();
        std::fs::write(old.join("Save%20Game%20Data"), b"mine").unwrap();
        // Slot 2 was deleted in the game and its folder is still there.
        std::fs::create_dir_all(dir.join(format!("{}.gone", container_folder("SARC0001")))).unwrap();
        assert_eq!(free_slot(&dir), Some(2));
        let (slot, _) = import_into(&save_file(), &dir).unwrap();
        assert_eq!(slot, 2);
        let v1 = dir.join(container_folder("SARC0002")).join("v1");
        assert!(v1.join("manifest").is_file());
        // The file calls itself SARC0001 and goes into SARC0002 as it is.
        assert_eq!(std::fs::read(v1.join("0")).unwrap(), save_file());
        assert!(!dir.join(container_folder("SARC0000")).exists(), "nothing is written beside the older save");
        assert_eq!(std::fs::read(old.join("Save%20Game%20Data")).unwrap(), b"mine");
        assert_eq!(std::fs::read(old.join(".display")).unwrap(), b"Chapter 1");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_failed_import_does_not_take_the_slot() {
        let root = tmp("leftover");
        let dir = root.join("config");
        // What a failed import left: a container with only an unfinished version, and an empty one.
        let left = dir.join(container_folder("SARC0000"));
        std::fs::create_dir_all(left.join("v1.new")).unwrap();
        std::fs::write(left.join("v1.new").join("0"), b"half").unwrap();
        std::fs::create_dir_all(dir.join(container_folder("SARC0001"))).unwrap();
        assert_eq!(free_slot(&dir), Some(0));
        let (slot, _) = import_into(&save_file(), &dir).unwrap();
        assert_eq!(slot, 0);
        assert_eq!(std::fs::read(left.join("v1").join("1")).unwrap().len(), HEADER);
        assert!(!left.join("v1.new").exists());
        // A container with a finished version, or with anything else in it, is taken.
        assert_eq!(free_slot(&dir), Some(1));
        std::fs::write(dir.join(container_folder("SARC0001")).join("note.txt"), b"x").unwrap();
        assert_eq!(free_slot(&dir), Some(2));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_full_list_and_a_file_too_large_are_refused_with_nothing_written() {
        let root = tmp("large");
        let dir = root.join("config");
        std::fs::create_dir_all(&dir).unwrap();
        let file = root.join("sdimg_SARC0000");
        // Starts like a save, and is far too long to be one.
        let f = std::fs::File::create(&file).unwrap();
        std::io::Write::write_all(&mut &f, &save_file()).unwrap();
        f.set_len(MAX_SAVE + 1).unwrap();
        drop(f);
        assert!(matches!(read(&file), Err(Refused::NotASave)));
        assert!(offered(&file), "listed by its name, so that picking it says why it cannot be used");
        let small = root.join("small");
        std::fs::write(&small, b"ASAV").unwrap();
        assert!(matches!(read(&small), Err(Refused::NotASave)));
        assert!(offered(&small));
        std::fs::write(root.join("notes.txt"), b"hello").unwrap();
        assert!(!offered(&root.join("notes.txt")));
        assert!(!offered(&root.join("save 1.zip")));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "nothing is written");
        // All fifteen manual slots taken: refused, and the autosave's slot is never used.
        for s in 0..MANUAL_SLOTS {
            std::fs::create_dir_all(dir.join(container_folder(&slot_name(s))).join("v1")).unwrap();
        }
        assert!(matches!(import_into(&save_file(), &dir), Err(Refused::Full)));
        assert!(!dir.join(container_folder("SARC0015")).exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
