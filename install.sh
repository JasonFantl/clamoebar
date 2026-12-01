#!/usr/bin/env bash
# Installs critters for you only (no root):
#   ~/.local/bin/critters             the program
#   ~/.local/share/critters/          the script that adds and removes the hooks
#   ~/.config/autostart/              starts it when you log in
#   ~/.claude/settings.json           gets the hooks (backed up first)
#
#   install.sh              download the latest release and install it
#   install.sh --build      build it from this folder instead (needs Rust)
#   install.sh --no-start   do not start it now
#   install.sh --uninstall  remove all of the above
set -euo pipefail

RELEASE="${CRITTERS_RELEASE:-https://github.com/JasonFantl/critters/releases/latest/download}"
BIN="$HOME/.local/bin/critters"
SHARE="$HOME/.local/share/critters"
AUTOSTART="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/critters.desktop"
TMP=""

die() { echo "critters: $*" >&2; exit 1; }
need() { command -v "$1" >/dev/null || die "this needs $1. Please install it, then try again."; }

stop() {
    systemctl --user stop critters.service 2>/dev/null || true
    pkill -x -u "$(id -u)" critters 2>/dev/null || true
    for _ in 1 2 3 4 5 6 7 8 9 10; do
        pgrep -x -u "$(id -u)" critters >/dev/null || return 0
        sleep 0.2
    done
}

start() {
    if [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
        echo "No desktop here, so not starting it. It will start when you log in."
    elif systemd-run --user --unit=critters --collect --quiet "$BIN" 2>/dev/null; then
        echo "critters is running."
    else
        nohup "$BIN" >/dev/null 2>&1 &
        echo "critters is running."
    fi
}

uninstall() {
    need python3
    if [ -f "$SHARE/install-hooks.py" ]; then
        python3 "$SHARE/install-hooks.py" --remove
    elif [ -f "$HOME/.claude/settings.json" ] && grep -q '127.0.0.1:7357/hook' "$HOME/.claude/settings.json"; then
        die "cannot find $SHARE/install-hooks.py, which removes the hooks. Run install-hooks.py --remove from the repo first."
    fi
    stop
    rm -f -- "$BIN" "$AUTOSTART" "$SHARE/install-hooks.py"
    rmdir -- "$SHARE" 2>/dev/null || true
    echo "critters is removed."
}

# Puts the program, install-hooks.py and critters.desktop in $TMP/critters.
download() {
    local arch name
    case "$(uname -m)" in
        x86_64 | amd64) arch=x86_64 ;;
        aarch64 | arm64) arch=aarch64 ;;
        *) die "there is no download for $(uname -m). Clone the repo and run ./install.sh --build." ;;
    esac
    need curl; need tar; need sha256sum
    name="critters-$arch-linux.tar.gz"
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
    mkdir "$TMP/critters"
    cp "$here/target/release/critters" "$here/install-hooks.py" "$here/critters.desktop" "$TMP/critters/"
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
    [ "$(uname -s)" = Linux ] || die "critters only runs on Linux."
    [ "$(id -u)" != 0 ] || die "run this as yourself, not as root."
    # The hooks use curl, whichever way critters is installed.
    need python3; need curl
    TMP="$(mktemp -d)"
    trap 'rm -rf -- "$TMP"' EXIT
    "$from"
    [ -s "$TMP/critters/critters" ] || die "the program is missing. Nothing was installed."

    # Hooks first: if your settings cannot be read, stop before changing anything else.
    python3 "$TMP/critters/install-hooks.py"
    [ "$run" = no ] || stop
    install -Dm755 "$TMP/critters/critters" "$BIN"
    install -Dm644 "$TMP/critters/install-hooks.py" "$SHARE/install-hooks.py"
    mkdir -p "$(dirname "$AUTOSTART")"
    while IFS= read -r line; do
        case "$line" in
            Exec=*) printf 'Exec="%s"\n' "$BIN" ;;
            *) printf '%s\n' "$line" ;;
        esac
    done < "$TMP/critters/critters.desktop" > "$AUTOSTART"
    echo "Installed $BIN"
    [ "$run" = no ] || start
    echo "Restart your open Claude Code sessions (in VS Code, reload the window) to see them."
}

# At the very end, so that half a download does nothing.
main "$@"
