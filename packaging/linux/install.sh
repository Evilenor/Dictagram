#!/bin/sh
# Installs Dictagram for this user, without root. It is what Dictagram-Linux-x86_64-Setup.run runs.
#   (no option)  install
#   --autostart  install, and start it at login
#   --uninstall  remove it; settings and models are kept
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
bin="$HOME/.local/bin"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
apps="$data/applications"
icons="$data/icons/hicolor/256x256/apps"
login="${XDG_CONFIG_HOME:-$HOME/.config}/autostart"
doc="$data/doc/dictagram"

refresh() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$apps" 2>/dev/null || true
    fi
}

autostart=
case "${1:-}" in
"") ;;
--autostart) autostart=yes ;;
--uninstall)
    pkill -x dictagram 2>/dev/null || true
    rm -f "$bin/dictagram" "$bin/dictagram-cli" "$apps/dictagram.desktop" "$icons/dictagram.png" "$login/dictagram.desktop"
    rm -rf "$doc"
    refresh
    echo "Dictagram is removed. Your settings and models in $data/Dictagram are kept."
    exit 0
    ;;
*)
    echo "options: --autostart | --uninstall" >&2
    exit 2
    ;;
esac

mkdir -p "$bin" "$apps" "$icons" "$doc"
install -m 644 "$here"/LICENSE*.txt "$here/NOTICE.txt" "$doc/"
install -m 755 "$here/dictagram" "$here/dictagram-cli" "$bin/"
install -m 644 "$here/dictagram.png" "$icons/dictagram.png"
sed "s|^Exec=dictagram\$|Exec=\"$bin/dictagram\"|" "$here/dictagram.desktop" >"$apps/dictagram.desktop"
if [ -n "$autostart" ]; then
    mkdir -p "$login"
    cp "$apps/dictagram.desktop" "$login/dictagram.desktop"
fi
refresh

echo "Installed. Open Dictagram from the menu, then tap or hold Right Ctrl."
echo "To stop it: pkill -x dictagram"
command -v parec >/dev/null 2>&1 || echo "Missing: 'parec' for the microphone. Install pulseaudio-utils (on Arch: libpulse)."
if [ "${XDG_SESSION_TYPE:-}" = wayland ]; then
    echo "Note: this preview needs an X11 session; on Wayland the Right Ctrl key does not reach it."
fi
case ":$PATH:" in
*":$bin:"*) ;;
*) echo "To use dictagram-cli in a terminal, add $bin to your PATH (or log in again)." ;;
esac
