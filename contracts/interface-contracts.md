# ALDER interface contracts (managed file)

Managed from the `BennyGodwinM/interface-contracts` repository (source of truth for the schemas). ALDER's own agent
implements the items below and marks them done. Do not edit schemas here; propose changes in interface-contracts.
Last updated 2026-12-13 by the Tool Contracts project. Refreshed nightly.

Status: `todo` / `doing` / `done` / `blocked (waiting on Benny)`. Priority P1 (next) to P3.

## Contracts ALDER reads or owns

| Contract | Version | Role for ALDER | ALDER state (main e4351fa) |
|---|---|---|---|
| `alder-contract` | 0.1.1 | ALDER's native input model (owner) | built: `contract` module, `SCHEMA_VERSION` "0.1", `alder validate` |
| `avides-to-alder` | 0.1.0 (proposed) | optional import from an AVIDES export | built: `alder import avides <export>`; AVIDES has no exporter yet |
| `orion-to-alder` | 0.1.0 (stable) | optional import of ORION sectional loads | built under the old name, see item 1 |
| `stokesfoam-to-alder` | 0.1.0 (deprecated alias) | old name of `orion-to-alder`, identical fields | built: `alder import stokesfoam`; keep working |

## Work items

| # | Pri | Status | Item | Reason |
|---|---|---|---|---|
| 1 | P1 | done (PR pending) | Rename the importer to `alder import orion <export> --into <contract> -o <out>`. Keep `alder import stokesfoam` as a deprecated alias that prints a one-line notice. Update `docs/src/importers.md`, CLI usage text, CHANGELOG. | Benny confirmed 2026-12-13: StokesFOAM was renamed ORION (repo BennyGodwinM/ORION). Contract renamed to `orion-to-alder` 0.1.0 (merged, interface-contracts PR 18). |
| 2 | P1 | done (PR pending) | Importer accepts exports with `tool = "ORION"` (new) and `tool = "StokesFOAM"` (old); both use schema_version "0.1". Add a golden test for each. | The old contract stays published as a deprecated alias, so old exports must keep importing. |
| 3 | P2 | todo | Describe the sectional-loads source as ORION in docs and `aero.sectional` field description (wording only; propose the schema wording change in interface-contracts first). | Rename consistency. Needs an `alder-contract` patch release. |
| 4 | P2 | todo | Schema-version rule decided by Benny 2026-12-13 (C7/C12): a reader of `M.n` accepts `M.k` with `k <= n`, rejects a newer minor with a message naming both versions, rejects any other major. Change `contract/validate.rs` and `import/*.rs` (today they compare only the major) and reword the schema comment. Add tests for k<n, k=n, k>n and other major. | The interface-contracts COMPATIBILITY.md rule is safer: schemas close `additionalProperties`, so unknown newer-minor data must not be dropped silently. |
| 5 | P2 | todo | Add a CI step that runs `tools/check_vendored.py` from interface-contracts against vendored copies of the schemas ALDER implements, and pin versions (`alder-contract` 0.1, `orion-to-alder` 0.1, `avides-to-alder` 0.1). | Detects drift between ALDER types and the published schemas (open question C6: whether `alder-contract` still matches ALDER's Rust types is UNVERIFIED). |
| 6 | P3 | todo | Define an output schema for V-n, wing root shear/moment/torque and the FEA export so a consumer contract can be written. | ALDER outputs exist only as prose; no consumer contract is possible yet. Tell interface-contracts when drafted. |

## Open cross-tool questions that touch ALDER (all need Benny)

- C1 frames: ORION x chord/downstream, y span, z up; ALDER x aft, y right, z up. The ORION export carries an explicit `frame`; the importer's handling of a mismatch is not documented (UNVERIFIED).
- C4 AVIDES component weights have no positions; ALDER `mass.items` needs `position_m` (today closed by `--supplement`).
- C5 two AVIDES import paths exist (project files plus solution.json, or an `avides-to-alder` export).

## Done

- Contract v0.1 module and `alder validate` (built before 2026-12-13).
- `alder import avides` and `alder import stokesfoam` (built before 2026-12-13).
