#!/usr/bin/env bash
# Print the CHANGELOG section for a version: scripts/release-notes.sh 0.1.0 [CHANGELOG.md]
# Falls back to nothing (exit 1) if the section is missing or empty.
set -euo pipefail
version="${1:?usage: release-notes.sh <version> [changelog]}"
file="${2:-CHANGELOG.md}"
notes=$(awk -v v="$version" '
  /^## \[/ { if (on) exit; on = (index($0, "## [" v "]") == 1); next }
  on { print }
' "$file" | sed -e :a -e '/^\n*$/{$d;N;ba' -e '}' | sed '/./,$!d')
if [[ -z "${notes//[[:space:]]/}" ]]; then
  echo "No CHANGELOG notes for $version in $file" >&2
  exit 1
fi
printf '%s\n' "$notes"
