# Traceability screen

The Traceability tab of `alder ui` shows where every number came from. It is built from the same
run manifest that `alder report` writes next to a report, computed from the open project when you
open the tab. Nothing is stored; reload to recompute.

![Traceability screen](../images/ui-trace.png)

## What you see

- **Result lineage.** Pick a result in the table. The card shows its value, then what it was derived
  from: the project contract (SHA-256), each provenance entry (tool, version, file
  hash, basis computed, measured, estimated or digitised) and the regulation clause or textbook
  equation the result implements. A warning appears when any input is estimated or digitised.
- **Verification note.** Each record says how it was checked. Most say that the result is computed by
  ALDER and has not been compared with an independent tool. The screen shows that note as written.
- **All results.** One row per manifest record (V-n governing points and wing root loads). The
  `record sha256` is the hash of the record's id, source, estimated flag, verification note and the
  value shown. It lets you see that a result did not change between two runs. It is not a hash of a
  file on disk.
- **Manifest.** Tool version, the contract schema version this ALDER supports, contract SHA-256, counts, plugins used (with their
  declared standard, content hash and trust) and notes when a result group could not be computed.
- **Overrides.** Plugin parameter overrides set in the contract, beside the plugin's default and
  allowed range. A value outside the range is marked. The contract has no field for a reason, so none
  is shown.
- **Output files.** The files written by the last export on the Report & FEA tab, with the SHA-256 of
  each file as it is on disk now. Files that were deleted since are marked missing. The list is empty
  until you export in this session.
- **Export manifest** downloads the manifest as `alder_manifest.json`.

## States

The screen shows loading, empty (no project open), error (the project file cannot be read or is not a
valid contract, with the next step), no results, and populated.

## Keyboard

Rows are focusable. Press Enter or Space to select one.

## Not included yet

Only the V-n and wing root results are traced here. Output hashes cover the last export only.
