# Trash Can

A panel or dock applet for the COSMIC desktop, like the one in XFCE.

- The icon shows whether the trash is **empty or full**
- **Hover** for the number of items
- **Click** to open the trash in COSMIC Files

It never deletes anything: you empty the trash in the file manager. It counts your home trash plus the hidden `.Trash-1000` folder each local drive keeps for its own deleted files, and checks every 3 seconds. There are no settings.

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

`src/mounts.rs` finds the local drives and `src/main.rs` does the rest. `Cargo.lock` pins the toolkit commit used by COSMIC 1.12.0.

It doesn't use the network or write any files. The only program it runs is `cosmic-files --trash`.

License: GPL-3.0, same as System76's own applets. Written with Claude Code, December 2026.
