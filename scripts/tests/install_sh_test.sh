#!/bin/sh
# Container-driven test for scripts/install.sh. Run from anywhere on a host with
# podman or docker: it starts debian:bookworm, ubuntu:22.04 and fedora:40 with the
# repository mounted read-only and runs the checks below inside each (`--inside`).
# The fake release is served through the test-only file:// base URL.
set -eu

IMAGES="docker.io/library/debian:bookworm docker.io/library/ubuntu:22.04 registry.fedoraproject.org/fedora:40"

run_all() {
    repo=$(cd "$(dirname "$0")/../.." && pwd)
    if command -v podman >/dev/null 2>&1; then engine=podman; else engine=docker; fi
    status=0
    for image in $IMAGES; do
        echo "=== $image"
        "$engine" run --rm --security-opt label=disable -v "$repo":/repo:ro "$image" \
            sh /repo/scripts/tests/install_sh_test.sh --inside || status=1
    done
    [ "$status" -eq 0 ] && echo "ALL PASS" || echo "SOME FAILED" >&2
    exit "$status"
}

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok - $*"; }

# mk_release VERSION DIR: a dummy tarball whose stub binaries print the version, plus SHA256SUMS.
mk_release() {
    ver=$1; dir=$2; top="neurospace-$ver-linux-x86_64"
    mkdir -p "$dir/stage/$top"
    for b in neurospace ns; do
        printf '#!/bin/sh\necho "ns %s"\n' "$ver" > "$dir/stage/$top/$b"
        chmod 755 "$dir/stage/$top/$b"
    done
    cp /repo/packaging/linux/neurospace.desktop "$dir/stage/$top/"
    printf 'X-Test=last' >> "$dir/stage/$top/neurospace.desktop"  # no trailing newline
    echo png > "$dir/stage/$top/neurospace.png"
    echo readme > "$dir/stage/$top/README.md"
    tar -czf "$dir/$top.tar.gz" -C "$dir/stage" "$top"
    rm -rf "$dir/stage"
    (cd "$dir" && sha256sum "$top.tar.gz" > SHA256SUMS)
}

# inst ARGS...: run the installer against $REL with HOME=$H.
inst() { HOME="$H" NEUROSPACE_BASE_URL="file://$REL" sh /repo/scripts/install.sh "$@" </dev/null; }

test_install() {
    inst >/dev/null || fail "install exited non-zero"
    [ "$("$H/.local/bin/ns" --version)" = "ns 9.9.9" ] || fail "ns --version"
    d="$H/.local/share/applications/neurospace.desktop"
    grep -Fqx "Exec=\"$H/.local/bin/neurospace\" %f" "$d" || fail "Exec not the quoted absolute path"
    grep -Fqx 'X-Test=last' "$d" || fail "unterminated last line of the desktop file was dropped"
    [ -f "$H/.local/share/icons/hicolor/256x256/apps/neurospace.png" ] || fail "icon missing"
    pass "install (HOME with spaces)"
}

test_upgrade() {
    ( REL=$W/rel2; inst ) >/dev/null || fail "upgrade exited non-zero"
    [ "$("$H/.local/bin/ns" --version)" = "ns 9.9.10" ] || fail "upgrade did not replace ns"
    [ "$(find "$H/.local/share/applications" -type f | wc -l)" -eq 1 ] || fail "more than one desktop file"
    pass "upgrade keeps one desktop file"
}

# Runs a failing install and checks the previous install (9.9.10) is untouched.
expect_fail_keeps_old() {
    before=$(cksum < "$H/.local/bin/ns")
    if ( REL=$1; inst ) >/dev/null 2>&1; then fail "$2: expected non-zero exit"; fi
    [ "$(cksum < "$H/.local/bin/ns")" = "$before" ] || fail "$2: binary changed"
    [ "$("$H/.local/bin/ns" --version)" = "ns 9.9.10" ] || fail "$2: old ns broken"
    pass "$2 leaves the old install working"
}

test_failures() {
    mk_release 9.9.11 "$W/bad"
    sed 's/^[0-9a-f]*/0000000000000000000000000000000000000000000000000000000000000000/' "$W/bad/SHA256SUMS" > "$W/bad/S" && mv "$W/bad/S" "$W/bad/SHA256SUMS"
    expect_fail_keeps_old "$W/bad" "tampered SHA256SUMS"
    expect_fail_keeps_old "$W/nothing" "missing download"
    mkdir -p "$W/mid" && cp "$W/rel2/SHA256SUMS" "$W/mid/SHA256SUMS"
    expect_fail_keeps_old "$W/mid" "valid SHA256SUMS but missing tarball"
}

# The icon cache is refreshed only when the user already has one (install and uninstall).
test_icon_cache() {
    gp="$W/gtk:$PATH"; mkdir -p "$W/gtk"; log="$W/gtk.log"; I="$W/ic prefix"
    printf '#!/bin/sh\necho "$*" >> "%s"\n' "$log" > "$W/gtk/gtk-update-icon-cache"
    chmod +x "$W/gtk/gtk-update-icon-cache"
    ( PATH=$gp; inst --prefix "$I" ) >/dev/null || fail "install with gtk shim failed"
    [ ! -e "$log" ] || fail "icon cache refreshed although none existed"
    : > "$I/share/icons/hicolor/icon-theme.cache"
    ( PATH=$gp; inst --prefix "$I" ) >/dev/null || fail "reinstall with gtk shim failed"
    grep -Fq "$I/share/icons/hicolor" "$log" || fail "existing icon cache not refreshed on install"
    rm -f "$log"
    ( PATH=$gp; inst --prefix "$I" --uninstall ) >/dev/null || fail "uninstall with gtk shim failed"
    grep -Fq "$I/share/icons/hicolor" "$log" || fail "existing icon cache not refreshed on uninstall"
    pass "icon cache refreshed only when it exists"
}

test_refusals() {
    mkdir -p "$W/shim"; shimpath="$W/shim:$PATH"
    printf '#!/bin/sh\necho aarch64\n' > "$W/shim/uname"
    printf '#!/bin/sh\necho "ldd (GNU libc) 2.17"\n' > "$W/shim/ldd"
    chmod +x "$W/shim/uname" "$W/shim/ldd"
    if ( PATH=$shimpath; inst ) >/dev/null 2>"$W/err"; then fail "non-x86_64 accepted"; fi
    grep -qi 'x86_64' "$W/err" || fail "no arch message"
    printf '#!/bin/sh\necho x86_64\n' > "$W/shim/uname"
    if ( PATH=$shimpath; inst ) >/dev/null 2>"$W/err"; then fail "old glibc accepted"; fi
    grep -q '2.31' "$W/err" || fail "no glibc message"
    pass "refuses non-x86_64 and glibc < 2.31"
}

test_version_and_prefix() {
    P="$W/pfx dir"
    inst --prefix "$P" --version 9.9.9 >/dev/null || fail "--prefix/--version install failed"
    [ "$("$P/bin/ns" --version)" = "ns 9.9.9" ] || fail "--version ignored"
    grep -Fqx "Exec=\"$P/bin/neurospace\" %f" "$P/share/applications/neurospace.desktop" || fail "prefix Exec"
    if inst --prefix relative >/dev/null 2>&1; then fail "relative --prefix accepted"; fi
    inst --prefix "$P" --uninstall >/dev/null || fail "prefix uninstall failed"
    [ -z "$(find "$P" -type f)" ] || fail "files left under the prefix"
    pass "--version and --prefix"
}

test_purge_no_tty() {
    mkdir -p "$H/.local/share/neurospace" && echo keep > "$H/.local/share/neurospace/keep.txt"
    if inst --purge >/dev/null 2>"$W/err"; then fail "purge without tty succeeded"; fi
    grep -qi 'terminal' "$W/err" || fail "purge refusal does not say how"
    [ -f "$H/.local/share/neurospace/keep.txt" ] || fail "state dir removed"
    [ -x "$H/.local/bin/ns" ] || fail "purge refusal changed the install"
    pass "--purge without a TTY refuses"
}

test_uninstall() {
    inst --uninstall >/dev/null || fail "uninstall exited non-zero"
    left=$(find "$H" -type f)
    [ "$left" = "$H/.local/share/neurospace/keep.txt" ] || fail "files left: $left"
    pass "--uninstall leaves only the state dir"
}

run_inside() {
    command -v tar >/dev/null 2>&1 || dnf install -y -q tar gzip >/dev/null
    W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
    H="$W/home dir"; mkdir -p "$H"
    mk_release 9.9.9 "$W/rel"; mk_release 9.9.10 "$W/rel2"
    REL=$W/rel
    test_install; test_upgrade; test_icon_cache; test_failures; test_version_and_prefix; test_refusals; test_purge_no_tty; test_uninstall
    echo "PASS"
}

if [ "${1:-}" = "--inside" ]; then run_inside; else run_all; fi
