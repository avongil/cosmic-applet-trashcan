//! Local drives, read from /proc/self/mounts. Network shares are skipped, so a sleeping server can't hang the applet.

const LOCAL: &[&str] = &["zfs", "ext4", "ext3", "ext2", "btrfs", "xfs", "f2fs", "vfat", "exfat", "ntfs3", "fuseblk", "bcachefs"];

#[derive(Debug, Clone, PartialEq)]
pub struct Mount {
    /// Block device, or ZFS dataset such as `zdata/nextcloud`
    pub source: String,
    pub path: String,
    pub zfs: bool,
}

pub fn local() -> Vec<Mount> {
    parse(&std::fs::read_to_string("/proc/self/mounts").unwrap_or_default())
}

pub fn parse(text: &str) -> Vec<Mount> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split(' ');
            let (source, path, kind) = (f.next()?, f.next()?, f.next()?);
            LOCAL.contains(&kind).then(|| Mount {
                source: unescape(source),
                path: unescape(path),
                zfs: kind == "zfs",
            })
        })
        .collect()
}

/// The kernel writes spaces and a few other characters as octal: `\040`
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let code = (b[i] == b'\\')
            .then(|| b.get(i + 1..i + 4))
            .flatten()
            .and_then(|d| std::str::from_utf8(d).ok())
            .and_then(|d| u8::from_str_radix(d, 8).ok());
        match code {
            Some(c) => { out.push(c); i += 4; }
            None => { out.push(b[i]); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
