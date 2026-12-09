#!/bin/sh
# Test scripts/release-notes.sh against the real CHANGELOG.md.
set -eu
cd "$(dirname "$0")/../.."

out=$(sh scripts/release-notes.sh 0.1.0)
case "$out" in "First release."*) ;; *) echo "FAIL: 0.1.0 body should start with 'First release.'" >&2; exit 1 ;; esac
case "$out" in *"## ["*) echo "FAIL: output includes a section heading" >&2; exit 1 ;; esac
case "$out" in *"Unreleased"*|*"README redesigned"*) echo "FAIL: output leaks the Unreleased section" >&2; exit 1 ;; esac
echo "$out" | grep -qF 'Sync engine' || { echo "FAIL: 0.1.0 body is cut short" >&2; exit 1; }

if sh scripts/release-notes.sh 9.9.9 >/dev/null 2>&1; then
    echo "FAIL: unknown version should exit non-zero" >&2; exit 1
fi
fix=$(mktemp)
trap 'rm -f "$fix"' EXIT
printf '%s\n' '# Changelog' '## [Unreleased]' 'u' '## [2.0.0] - x' 'two' '## [1.0.0] - x' 'one' '' '[Unreleased]: http://x/u' '[2.0.0]: http://x/2' '[1.0.0]: http://x/1' > "$fix"
[ "$(sh scripts/release-notes.sh 2.0.0 "$fix")" = "two" ] || { echo "FAIL: middle section not isolated" >&2; exit 1; }
[ "$(sh scripts/release-notes.sh 1.0.0 "$fix")" = "one" ] || { echo "FAIL: last section keeps footer links" >&2; exit 1; }
echo "release-notes: ok"
