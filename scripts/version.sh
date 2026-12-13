#!/usr/bin/env bash
# Print the workspace version from Cargo.toml.
set -euo pipefail
awk -F'"' '/^\[workspace.package\]/{p=1;next} /^\[/{p=0} p && /^version *=/{print $2; exit}' "${1:-Cargo.toml}"
