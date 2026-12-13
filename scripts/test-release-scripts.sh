#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp); trap 'rm -f "$tmp"' EXIT
cat > "$tmp" <<'C'
# Changelog

## [Unreleased]

### Added
- next thing

## [0.2.0] - 2026-01-02

### Added
- two

### Fixed
- two fix

## [0.1.0] - 2026-01-01

### Added
- one
C
[[ "$(scripts/release-notes.sh 0.1.0 "$tmp")" == $'### Added\n- one' ]]
[[ "$(scripts/release-notes.sh 0.2.0 "$tmp" | wc -l)" -eq 5 ]]
[[ "$(scripts/release-notes.sh Unreleased "$tmp")" == $'### Added\n- next thing' ]]
if scripts/release-notes.sh 9.9.9 "$tmp" 2>/dev/null; then echo "expected failure"; exit 1; fi
[[ "$(scripts/version.sh)" =~ ^[0-9]+\.[0-9]+\.[0-9]+ ]]
echo "release scripts ok"
