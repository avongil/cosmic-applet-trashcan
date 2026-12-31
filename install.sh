#!/bin/bash
# Builds the applet and installs it for the current user. No sudo needed.   Remove: ./install.sh remove
set -e
cd "$(dirname "$0")"
bin=$HOME/.local/bin/cosmic-applet-trashcan
app=$HOME/.local/share/applications/com.alvarogil.CosmicAppletTrashcan.desktop
if [ "$1" = remove ]; then rm -f "$bin" "$app"; echo "Removed."; exit; fi
cargo build --release --locked
install -Dm755 "${CARGO_TARGET_DIR:-target}"/release/cosmic-applet-trashcan "$bin"
mkdir -p "$(dirname "$app")"
sed "s#^Exec=.*#Exec=$bin#" data/com.alvarogil.CosmicAppletTrashcan.desktop > "$app"
echo "Installed. Add it in COSMIC Settings, Desktop, Panel or Dock, Configure applets."
