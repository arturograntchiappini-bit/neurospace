#!/bin/sh
# Install, upgrade or remove Neurospace for the current user (no root).
#   curl --proto '=https' --tlsv1.2 -fsSL https://github.com/arturograntchiappini-bit/neurospace/releases/latest/download/install.sh | sh
# Options: --version X.Y.Z   --uninstall   --purge   --prefix DIR (default ~/.local)
# Test-only: NEUROSPACE_BASE_URL overrides the download base; a file:// base is copied with cp.
set -eu

REPO_URL="https://github.com/arturograntchiappini-bit/neurospace/releases"
MIN_GLIBC="2.31"

die() { echo "install.sh: $*" >&2; exit 1; }

# fetch URL DEST
fetch() {
    case $1 in
        file://*) cp "${1#file://}" "$2" ;;
        *) if command -v curl >/dev/null 2>&1; then curl --proto '=https' --tlsv1.2 -fsSL -o "$2" "$1"
           elif command -v wget >/dev/null 2>&1; then wget -q -O "$2" "$1"
           else die "need curl or wget"; fi ;;
    esac || die "download failed: $1"
}

check_platform() {
    [ "$(uname -m)" = "x86_64" ] || die "unsupported CPU $(uname -m): Neurospace is built for x86_64 only"
    glibc=$(ldd --version 2>&1 | head -n 1 | awk '{print $NF}')
    case $glibc in
        [0-9]*.[0-9]*) ;;
        *) die "cannot detect glibc (musl-based systems such as Alpine are not supported)" ;;
    esac
    major=${glibc%%.*}; minor=${glibc#*.}; minor=${minor%%[!0-9]*}
    if [ "$major" -lt 2 ] || { [ "$major" -eq 2 ] && [ "$minor" -lt "${MIN_GLIBC#2.}" ]; }; then
        die "glibc $glibc is too old: Neurospace needs glibc $MIN_GLIBC or newer"
    fi
}

# verify DIR NAME: SHA-256 of DIR/NAME against its exact line in DIR/SHA256SUMS.
verify() {
    awk -v n="$2" 'length($1) == 64 && $1 ~ /^[0-9a-fA-F]+$/ && ($2 == n || $2 == "*" n) { print $1 "  " n }' \
        "$1/SHA256SUMS" > "$1/one.sum"
    [ -s "$1/one.sum" ] || die "$2 is not listed in SHA256SUMS"
    if command -v sha256sum >/dev/null 2>&1; then
        (cd "$1" && sha256sum -c one.sum >/dev/null 2>&1) || die "checksum mismatch for $2: nothing was installed"
    elif command -v shasum >/dev/null 2>&1; then
        (cd "$1" && shasum -a 256 -c one.sum >/dev/null 2>&1) || die "checksum mismatch for $2: nothing was installed"
    else die "need sha256sum or shasum"; fi
}

# refresh_icons PREFIX: only when the user already has an icon cache (creating one would hide system icons).
refresh_icons() {
    if [ -f "$1/share/icons/hicolor/icon-theme.cache" ]; then
        gtk-update-icon-cache -f -t "$1/share/icons/hicolor" >/dev/null 2>&1 || true
    fi
}

# put MODE SRC DEST: copy to a temporary name beside DEST, then rename over it.
put() {
    mkdir -p "$(dirname "$3")"
    if ! install -m "$1" "$2" "$3.new.$$" || ! mv -f "$3.new.$$" "$3"; then
        rm -f "$3.new.$$"; die "cannot write $3"
    fi
}

# write_desktop SRC DEST BINDIR: copy the desktop file with an absolute, quoted Exec.
write_desktop() {
    while IFS= read -r line || [ -n "$line" ]; do
        case $line in
            Exec=*) printf 'Exec="%s/neurospace" %%f\n' "$3" ;;
            *) printf '%s\n' "$line" ;;
        esac
    done < "$1" > "$1.abs"
    put 644 "$1.abs" "$2"
}

# download DIR VERSION: fetch and verify the tarball into DIR; prints the version used.
download() {
    ver=$2; base=${NEUROSPACE_BASE_URL:-}
    if [ -z "$base" ]; then
        if [ -n "$ver" ]; then base=$REPO_URL/download/v$ver; else base=$REPO_URL/latest/download; fi
    fi
    fetch "$base/SHA256SUMS" "$1/SHA256SUMS.raw"
    tr -d '\r' < "$1/SHA256SUMS.raw" > "$1/SHA256SUMS"
    [ -n "$ver" ] || ver=$(sed -n -E 's/^[0-9a-fA-F]{64} [ *]neurospace-([0-9A-Za-z._+-]+)-linux-x86_64\.tar\.gz$/\1/p' "$1/SHA256SUMS" | head -n 1)
    [ -n "$ver" ] || die "SHA256SUMS lists no Linux tarball"
    case $ver in *[!0-9A-Za-z._+-]*) die "invalid version $ver" ;; esac
    # Pin to the resolved version so a release published meanwhile cannot mix assets.
    [ -n "${NEUROSPACE_BASE_URL:-}" ] || base=$REPO_URL/download/v$ver
    fetch "$base/neurospace-$ver-linux-x86_64.tar.gz" "$1/neurospace-$ver-linux-x86_64.tar.gz"
    verify "$1" "neurospace-$ver-linux-x86_64.tar.gz"
    echo "$ver"
}

do_install() {
    check_platform
    tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
    trap 'exit 130' INT; trap 'exit 143' TERM; trap 'exit 129' HUP
    ver=$(download "$tmp" "$1")
    top="neurospace-$ver-linux-x86_64"
    tar -xzf "$tmp/$top.tar.gz" -C "$tmp" || die "cannot unpack the tarball"
    src="$tmp/$top"
    for f in neurospace ns neurospace.desktop neurospace.png; do
        [ -f "$src/$f" ] || die "tarball is missing $f"
    done
    put 755 "$src/neurospace" "$2/bin/neurospace"
    put 755 "$src/ns" "$2/bin/ns"
    write_desktop "$src/neurospace.desktop" "$2/share/applications/neurospace.desktop" "$2/bin"
    put 644 "$src/neurospace.png" "$2/share/icons/hicolor/256x256/apps/neurospace.png"
    update-desktop-database "$2/share/applications" >/dev/null 2>&1 || true
    refresh_icons "$2"
    echo "Installed Neurospace $ver in $2/bin (run: neurospace, or ns --help)"
    case ":${PATH:-}:" in *":$2/bin:"*) ;; *) echo "Add $2/bin to your PATH to run ns from any folder." ;; esac
}

do_uninstall() {
    rm -f "$1/bin/neurospace" "$1/bin/ns" "$1/share/applications/neurospace.desktop" \
        "$1/share/icons/hicolor/256x256/apps/neurospace.png"
    update-desktop-database "$1/share/applications" >/dev/null 2>&1 || true
    refresh_icons "$1"
    echo "Removed Neurospace from $1."
}

# confirm_purge: ask on the terminal; refuse without one.
confirm_purge() {
    ( : </dev/tty ) 2>/dev/null || die "--purge needs an interactive confirmation: run it from a terminal"
    printf 'Delete the sync state folder %s (sync state and recovered unsaved text) ? Type yes to confirm: ' "$STATE_DIR" >/dev/tty
    read -r answer </dev/tty || answer=""
    [ "$answer" = "yes" ] || die "not confirmed: nothing was removed"
}

main() {
    : "${HOME:?HOME is not set}"
    STATE_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/neurospace"
    prefix="$HOME/.local"; version=""; action=install
    while [ $# -gt 0 ]; do
        case $1 in
            --version) [ $# -ge 2 ] || die "--version needs a value"; version=$2; shift ;;
            --prefix) [ $# -ge 2 ] || die "--prefix needs a value"; prefix=$2; shift ;;
            --uninstall) [ "$action" = purge ] || action=uninstall ;;
            --purge) action=purge ;;
            *) die "unknown option $1 (use --version, --uninstall, --purge, --prefix)" ;;
        esac
        shift
    done
    case $prefix in /*) ;; *) die "--prefix must be an absolute path" ;; esac
    case $action in
        install) do_install "$version" "$prefix" ;;
        uninstall) do_uninstall "$prefix"; echo "Your vaults and $STATE_DIR were left alone." ;;
        purge) confirm_purge; do_uninstall "$prefix"; rm -rf "$STATE_DIR"; echo "Removed $STATE_DIR" ;;
    esac
}

main "$@"
