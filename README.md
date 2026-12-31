# Trash Can

A panel or dock applet for the COSMIC desktop, like the one in XFCE.

- The icon shows whether the trash is **empty or full**
- **Hover** for the number of items
- **Click** to open the trash in COSMIC Files
- **Right-click** for **Empty trash** and **Shred files**; both ask first

It counts your home trash plus the hidden `.Trash-1000` folder each local drive keeps for its own deleted files, and checks every 3 seconds. There are no settings.

## Emptying and shredding

Both are permanent. They remove exactly what was in the trash when the question appeared; anything added after that stays.

**Shred** overwrites each file with random data, then zeros, before deleting it (`shred -f -z -n 1`). It only means something on drives that overwrite in place, such as a hard disk with ext4.

- **ZFS, btrfs and bcachefs** write changes to a new place, so the old data can stay on the drive. The applet says so before shredding.
- **SSDs and USB sticks** can also keep old copies internally.
- Snapshots, backups and synced copies (such as Nextcloud) aren't touched.

For real secrecy, use an encrypted drive.

Symlinks are removed, never followed. A file that has another hard link outside the trash is deleted but not overwritten, because overwriting would destroy the other copy too.

## Install

Needs COSMIC and, on Arch: `sudo pacman -S --needed rust git`

    ./install.sh

That builds it (a few minutes the first time) and installs it for your user only:

- `~/.local/bin/cosmic-applet-trashcan`
- `~/.local/share/applications/com.alvarogil.CosmicAppletTrashcan.desktop`

Then add **Trash Can** in COSMIC Settings, Desktop, Panel or Dock, Configure applets.
To remove it, take it off the panel and run `./install.sh remove`.

## If something's wrong

- `cosmic-applet-trashcan --list` prints what it sees.
- `journalctl --user -b | grep -i trashcan` shows its messages.

## How it works

`src/mounts.rs` finds the local drives, `src/trash.rs` lists and removes items, and `src/main.rs` draws the icon and menu. Run the tests with `cargo test --locked`. `Cargo.lock` pins the toolkit commit used by COSMIC 1.12.0.

It doesn't use the network. The only programs it runs are `cosmic-files --trash` and `shred`.

License: GPL-3.0, same as System76's own applets. Written with Claude Code, December 2026.
