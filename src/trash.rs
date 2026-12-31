//! What's in the trash, and removing it. Only touches entries inside trash folders, and never follows symlinks.

use crate::mounts;
use std::collections::HashSet;
use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One thing in the trash: the file or folder, and the note saying where it came from
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub file: PathBuf,
    info: PathBuf,
}

/// The home trash, plus the one each local drive keeps for files deleted from it.
fn cans() -> Vec<PathBuf> {
    let uid = rustix::process::getuid().as_raw();
    let real_dir = |p: &Path| p.symlink_metadata().is_ok_and(|m| m.is_dir());
    let mine = |p: &Path| p.symlink_metadata().is_ok_and(|m| m.is_dir() && m.uid() == uid);
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    let mut all: Vec<PathBuf> = data.map(|d| d.join("Trash")).into_iter().collect();
    for m in mounts::local() {
        let top = PathBuf::from(m.path);
        let own = top.join(format!(".Trash-{uid}"));
        if mine(&own) { all.push(own) }
        let shared = top.join(".Trash");
        if real_dir(&shared) && mine(&shared.join(uid.to_string())) { all.push(shared.join(uid.to_string())) }
    }
    // The same folder can be mounted in two places
    let mut seen = HashSet::new();
    all.retain(|p| p.canonicalize().is_ok_and(|c| seen.insert(c)));
    all
}

pub fn items() -> Vec<Item> {
    cans().iter().flat_map(|c| items_in(c)).collect()
}

fn items_in(can: &Path) -> Vec<Item> {
    let Ok(dir) = std::fs::read_dir(can.join("files")) else { return Vec::new() };
    dir.flatten()
        .map(|e| {
            let mut note: OsString = e.file_name();
            note.push(".trashinfo");
            Item { file: e.path(), info: can.join("info").join(note) }
        })
        .collect()
}

/// ZFS, btrfs and bcachefs write changes to a new place, so overwriting a file leaves the old data behind.
pub fn shred_is_weak(items: &[Item]) -> bool {
    const COPY_ON_WRITE: &[u64] = &[0x2fc1_2fc1, 0x9123_683e, 0xca45_1a4e];
    let dirs: HashSet<_> = items.iter().filter_map(|i| i.file.parent()).collect();
    dirs.into_iter().any(|d| rustix::fs::statfs(d).is_ok_and(|s| COPY_ON_WRITE.contains(&(s.f_type as u64 & 0xffff_ffff))))
}

/// Permanently removes exactly these items. Returns a line for each one that couldn't be removed.
pub fn remove(items: &[Item], shred: bool) -> Vec<String> {
    items.iter()
        .filter_map(|i| remove_one(i, shred).err().map(|e| {
            format!("{}: {e}", i.file.file_name().unwrap_or_default().to_string_lossy())
        }))
        .collect()
}

fn remove_one(item: &Item, shred: bool) -> io::Result<()> {
    let meta = match item.file.symlink_metadata() {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()), // already gone
        Err(e) => return Err(e),
    };
    let mut files = Vec::new();
    collect(&item.file, meta.dev(), &mut files)?;
    if shred {
        for some in files.chunks(200) {
            let out = Command::new("shred").args(["-f", "-z", "-n", "1", "--"]).args(some).output()?;
            if !out.status.success() {
                return Err(io::Error::other(String::from_utf8_lossy(&out.stderr).trim().to_string()));
            }
        }
    }
    if meta.is_dir() { std::fs::remove_dir_all(&item.file)? } else { std::fs::remove_file(&item.file)? }
    match std::fs::remove_file(&item.info) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Lists the ordinary files to overwrite. Skips symlinks, and files with another hard link, because
/// overwriting those would destroy the copy that isn't in the trash. Refuses if another drive is mounted inside.
fn collect(path: &Path, dev: u64, files: &mut Vec<PathBuf>) -> io::Result<()> {
    let m = path.symlink_metadata()?;
    if m.dev() != dev {
        return Err(io::Error::other("another drive is mounted inside it"));
    }
    if m.is_dir() {
        for e in std::fs::read_dir(path)? { collect(&e?.path(), dev, files)?; }
    } else if m.is_file() && m.nlink() == 1 {
        files.push(path.to_path_buf());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A trash with a file, a folder, a symlink to an outside folder and a hard link to an outside file
    fn setup(name: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("trashcan-test-{}-{name}", std::process::id()));
        let (can, keep) = (base.join("Trash"), base.join("keep"));
        for d in [can.join("files/dir/sub"), can.join("info"), keep.clone()] { fs::create_dir_all(d).unwrap(); }
        fs::write(keep.join("a"), "precious").unwrap();
        fs::write(can.join("files/-odd name"), "x").unwrap();
        fs::write(can.join("info/-odd name.trashinfo"), "x").unwrap();
        fs::write(can.join("files/dir/sub/f"), "x").unwrap();
        std::os::unix::fs::symlink(&keep, can.join("files/link")).unwrap();
        std::os::unix::fs::symlink(&keep, can.join("files/dir/link")).unwrap();
        fs::hard_link(keep.join("a"), can.join("files/hard")).unwrap();
        (base, can)
    }

    fn check(name: &str, shred: bool) {
        let (base, can) = setup(name);
        let list = items_in(&can);
        assert_eq!(list.len(), 4);
        fs::write(can.join("files/later"), "added after confirming").unwrap();
        assert_eq!(remove(&list, shred), Vec::<String>::new());
        let left: Vec<_> = items_in(&can).into_iter().map(|i| i.file).collect();
        assert_eq!(left, [can.join("files/later")]);
        assert_eq!(fs::read_dir(can.join("info")).unwrap().count(), 0);
        assert_eq!(fs::read_to_string(base.join("keep/a")).unwrap(), "precious");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn empty_removes_only_the_listed_items() { check("empty", false) }

    #[test]
    fn shred_leaves_outside_files_alone() { check("shred", true) }
}
