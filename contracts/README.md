# Contracts ALDER reads and writes

| Folder | What | Source of truth |
|---|---|---|
| `alder-contract/` | ALDER's native input model | The Rust types in `crates/alder-core/src/contract`. The schema is generated (`ALDER_BLESS=1 cargo test -p alder-core --test schema`). A copy of the released version lives in the interface-contracts repository, which another session manages; CI compares the two. |
| `avides-to-alder/` | What the optional AVIDES importer reads | **ALDER's requested shape**, copied from interface-contracts 0.1.0. Not authoritative: the contracts session owns the released version. |
| `orion-to-alder/` | What the optional ORION importer reads (ORION was StokesFOAM) | **ALDER's requested shape** (`producer.tool` is `ORION`), copied from an unmerged interface-contracts proposal. Not authoritative. |

ALDER never fetches any of these at run time. The requirements behind them, with reasons and status,
are in [`docs/contracts/REQUIREMENTS.md`](../docs/contracts/REQUIREMENTS.md).
