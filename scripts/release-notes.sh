#!/bin/sh
# Print the body of the CHANGELOG.md section for a version: release-notes.sh 0.1.0 [CHANGELOG]
# Link reference definitions at the foot of the file are dropped.
set -eu
[ $# -ge 1 ] || { echo "usage: release-notes.sh VERSION [CHANGELOG]" >&2; exit 2; }
notes=$(awk -v head="## [$1]" '
    /^## / { on = (index($0, head) == 1); next }
    on && !/^\[[^]]*\]: /
' "${2:-CHANGELOG.md}")
[ -n "$(printf '%s' "$notes" | tr -d ' \t\r\n')" ] || { echo "no CHANGELOG section for $1" >&2; exit 1; }
printf '%s\n' "$notes" | sed '/./,$!d'
