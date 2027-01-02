#!/usr/bin/env bash
# Download MSC Nastran punch, F06 and OP2 mode files from public projects into an empty directory, to check
# ALDER's readers against them (crates/alder-core/tests/import_modes_external.rs). ALDER does not
# redistribute them: su2code/Tutorials is LGPL-2.1, the other two projects carry no licence, so keep the
# files for your own test runs only.
set -euo pipefail
out=${1:?usage: fetch_nastran_modes.sh <empty directory>}
mkdir -p "$out"
[ -z "$(ls -A "$out")" ] || { echo "$out is not empty" >&2; exit 2; }
out=$(cd "$out" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# fetch <owner/repo> <commit>: a clone without file contents; git show downloads the files it is asked for
fetch() {
  git init -q "$work/${1#*/}"
  git -C "$work/${1#*/}" remote add origin "https://github.com/$1"
  git -C "$work/${1#*/}" fetch -q --depth 1 --filter=blob:none origin "$2"
}
get() { git -C "$work/$1" show "FETCH_HEAD:$2" >"$out/$3"; }

fetch su2code/Tutorials 310ae180a7789803df0bba1bf53bbe73ec2e6e1e
for m in Ma01 Ma02 Ma03 Ma0357 Ma0364; do
  for x in pch f06; do get Tutorials "multiphysics/unsteady_fsi_python/$m/modal.$x" "su2_$m.$x"; done
done

fetch Nicola-Fonzi/SU2_util a690c76daf64a14cfa3f76a0c735cab58fd2cb08
for m in dryStructuralRun dynamic_BSCW dynamic_NACA0012 forced_BSCW forced_NACA0012; do
  for x in pch f06; do get SU2_util "regressionTest/$m/modal.$x" "fonzi_$m.$x"; done
done

fetch kuhoon/DoubletLatticeMethod 44d1c8d3d0ea478df9e62457b0c940e2442e9984
for s in 000 025 050 100; do
  for c in "kopplung coupled" "ungekoppelt uncoupled"; do
    read -r dir name <<<"$c"
    for x in pch f06 op2; do
      get DoubletLatticeMethod "MA_final/referenz/sol103/$dir/sol103_${s}_$name.$x" "kuhoon_${s}_$name.$x"
    done
  done
done
echo "$(find "$out" -type f | wc -l) files in $out"
