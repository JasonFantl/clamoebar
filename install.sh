#!/usr/bin/env bash
# Installs clamoebar for you only (no root):
#   ~/.local/bin/clamoebar            the program
#   ~/.local/share/clamoebar/         the script that adds and removes the hooks
#   ~/.config/autostart/              starts it when you log in
#   ~/.claude/settings.json           gets the hooks (backed up first)
#
# It was called critters until 0.2. Installing replaces that, and uninstalling
# removes it too. Your CRITTERS_ settings still work.
#
#   install.sh              download the latest release and install it
#   install.sh --build      build it from this folder instead (needs Rust)
#   install.sh --no-start   do not start it now
#   install.sh --uninstall  remove all of the above
set -euo pipefail

RELEASE="${CLAMOEBAR_RELEASE:-https://github.com/JasonFantl/clamoebar/releases/latest/download}"
BIN="$HOME/.local/bin/clamoebar"
SHARE="$HOME/.local/share/clamoebar"
AUTOSTART="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/clamoebar.desktop"
OLD_BIN="$HOME/.local/bin/critters"
OLD_SHARE="$HOME/.local/share/critters"
OLD_AUTOSTART="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/critters.desktop"
TMP=""

die() { echo "clamoebar: $*" >&2; exit 1; }
need() { command -v "$1" >/dev/null || die "this needs $1. Please install it, then try again."; }

# Both names: only one of them can have the port.
stop() {
    local name
    for name in clamoebar critters; do
        systemctl --user stop "$name.service" 2>/dev/null || true
        pkill -x -u "$(id -u)" "$name" 2>/dev/null || true
    done
    for _ in 1 2 3 4 5 6 7 8 9 10; do
        pgrep -x -u "$(id -u)" 'clamoebar|critters' >/dev/null || return 0
        sleep 0.2
    done
}

remove_old() {
    rm -f -- "$OLD_BIN" "$OLD_AUTOSTART" "$OLD_SHARE/install-hooks.py"
    rmdir -- "$OLD_SHARE" 2>/dev/null || true
}

start() {
    if [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
        echo "No desktop here, so not starting it. It will start when you log in."
    elif systemd-run --user --unit=clamoebar --collect --quiet "$BIN" 2>/dev/null; then
        echo "clamoebar is running."
    else
        nohup "$BIN" >/dev/null 2>&1 &
        echo "clamoebar is running."
    fi
}

uninstall() {
    need python3
    if [ -f "$SHARE/install-hooks.py" ]; then
        python3 "$SHARE/install-hooks.py" --remove
    elif [ -f "$OLD_SHARE/install-hooks.py" ]; then
        python3 "$OLD_SHARE/install-hooks.py" --remove
    elif [ -f "$HOME/.claude/settings.json" ] && grep -q '127.0.0.1:7357/hook' "$HOME/.claude/settings.json"; then
        die "cannot find $SHARE/install-hooks.py, which removes the hooks. Run install-hooks.py --remove from the repo first."
    fi
    stop
    rm -f -- "$BIN" "$AUTOSTART" "$SHARE/install-hooks.py"
    rmdir -- "$SHARE" 2>/dev/null || true
    remove_old
    echo "clamoebar is removed."
}

# Puts the program, install-hooks.py and clamoebar.desktop in $TMP/clamoebar.
download() {
    local arch name
    case "$(uname -m)" in
        x86_64 | amd64) arch=x86_64 ;;
        aarch64 | arm64) arch=aarch64 ;;
        *) die "there is no download for $(uname -m). Clone the repo and run ./install.sh --build." ;;
    esac
    need curl; need tar; need sha256sum
    name="clamoebar-$arch-linux.tar.gz"
    echo "Downloading $name"
    curl -fsSL --retry 3 -o "$TMP/$name" "$RELEASE/$name" || die "could not download $RELEASE/$name"
    curl -fsSL --retry 3 -o "$TMP/$name.sha256" "$RELEASE/$name.sha256" || die "could not download its checksum"
    (cd "$TMP" && sha256sum --check --quiet "$name.sha256") || die "the download is damaged. Nothing was installed."
    tar -xzf "$TMP/$name" -C "$TMP"
}

build() {
    local here
    here="$(cd "$(dirname "${BASH_SOURCE[0]:-.}")" && pwd)"
    [ -f "$here/Cargo.toml" ] || die "--build only works from a copy of the repo."
    need cargo
    (cd "$here" && cargo build --release --locked)
    mkdir "$TMP/clamoebar"
    cp "$here/target/release/clamoebar" "$here/install-hooks.py" "$here/clamoebar.desktop" "$TMP/clamoebar/"
}

main() {
    local from=download run=yes arg
    for arg in "$@"; do
        case "$arg" in
            --build) from=build ;;
            --no-start) run=no ;;
            --uninstall) uninstall; return ;;
            *) die "unknown option $arg. Options: --build, --no-start, --uninstall" ;;
        esac
    done
    [ "$(uname -s)" = Linux ] || die "clamoebar only runs on Linux."
    [ "$(id -u)" != 0 ] || die "run this as yourself, not as root."
    # The hooks use curl, whichever way clamoebar is installed.
    need python3; need curl
    TMP="$(mktemp -d)"
    trap 'rm -rf -- "$TMP"' EXIT
    "$from"
    [ -s "$TMP/clamoebar/clamoebar" ] || die "the program is missing. Nothing was installed."

    # Hooks first: if your settings cannot be read, stop before changing anything else.
    python3 "$TMP/clamoebar/install-hooks.py"
    [ "$run" = no ] || stop
    install -Dm755 "$TMP/clamoebar/clamoebar" "$BIN"
    install -Dm644 "$TMP/clamoebar/install-hooks.py" "$SHARE/install-hooks.py"
    mkdir -p "$(dirname "$AUTOSTART")"
    while IFS= read -r line; do
        case "$line" in
            Exec=*) printf 'Exec="%s"\n' "$BIN" ;;
            *) printf '%s\n' "$line" ;;
        esac
    done < "$TMP/clamoebar/clamoebar.desktop" > "$AUTOSTART"
    # Last, so that if anything above fails, the old one is still there.
    remove_old
    echo "Installed $BIN"
    [ "$run" = no ] || start
    echo "Restart your open Claude Code sessions (in VS Code, reload the window) to see them."
}

# At the very end, so that half a download does nothing.
main "$@"
