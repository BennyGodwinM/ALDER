# Traceability screen

The Traceability tab of `alder ui` shows where every number came from. It is built from the same
run manifest that `alder report` writes next to a report, computed from the open project when you
open the tab. Nothing is stored; reload to recompute.

![Traceability screen](../images/ui-trace.png)

## What you see

- **Result lineage.** Pick a result in the table. The card shows its value, then what it was derived
  from: the project contract (schema version and SHA-256), each provenance entry (tool, version, file
  hash, basis computed, measured, estimated or digitised) and the regulation clause or textbook
  equation the result implements. A warning appears when any input is estimated or digitised.
- **Verification note.** Each record says how it was checked. Most say that the result is computed by
  ALDER and has not been compared with an independent tool. The screen shows that note as written.
- **All results.** One row per manifest record (V-n governing points and wing root loads). The
  `record sha256` is the hash of the record's id, source, estimated flag, verification note and the
  value shown. It lets you see that a result did not change between two runs. It is not a hash of a
  file on disk.
- **Manifest.** Tool version, schema version, contract SHA-256, counts, plugins used (with their
  declared standard, content hash and trust) and notes when a result group could not be computed.
- **Export manifest** downloads the manifest as `alder_manifest.json`.

## States

The screen shows loading, empty (no project open), error (the project file cannot be read or is not a
valid contract, with the next step), no results, and populated.

## Keyboard

Rows are focusable. Press Enter or Space to select one.

## Not included yet

Output file hashes (FEA files, report files) are not listed because the screen does not run an
export. Parameter overrides from the mockup are not shown. Only the V-n and wing root results are
traced here.
