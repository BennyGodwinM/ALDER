# ALDER interface contracts (managed file)

Managed from the `BennyGodwinM/interface-contracts` repository (source of truth for the schemas). ALDER's own agent
implements the items below and marks them done. Do not edit schemas here; propose changes in interface-contracts.
Last updated 2026-12-17 by the Tool Contracts project. Refreshed nightly.

Status: `todo` / `doing` / `done` / `blocked (waiting on Benny)`. Priority P1 (next) to P3.

## Contracts ALDER reads or owns

| Contract | Version | Role for ALDER | ALDER state (main 3b7ec75) |
|---|---|---|---|
| `alder-contract` | 0.19.0 published 2026-12-17 (was 0.1.1); ALDER is at 0.19 | ALDER's native input model (owner) | built: `contract` module, `SCHEMA_VERSION` "0.19", vendored `contracts/alder-contract` 0.19, `alder validate`. Conflict C14 resolved: Benny confirmed publishing and interface-contracts PR 35 published 0.19.0. ALDER should now pin `alder-contract` 0.19 |
| `avides-to-alder` | 0.1.0 (proposed) | optional import from an AVIDES export | built: `alder import avides <export>`; AVIDES has no exporter yet |
| `orion-to-alder` | 0.1.0 (stable) | optional import of ORION sectional loads | built: `alder import orion`; ORION now has the exporter `orion export-alder` |
| `stokesfoam-to-alder` | 0.1.0 (deprecated alias) | old name of `orion-to-alder`, identical fields | built: `alder import stokesfoam`; keep working |

## Work items

| # | Pri | Status | Item | Reason |
|---|---|---|---|---|
| 1 | P1 | done | Rename the importer to `alder import orion <export> --into <contract> -o <out>`. Keep `alder import stokesfoam` as a deprecated alias that prints a one-line notice. Update `docs/src/importers.md`, CLI usage text, CHANGELOG. | Benny confirmed 2026-12-13: StokesFOAM was renamed ORION (repo BennyGodwinM/ORION). Contract renamed to `orion-to-alder` 0.1.0 (merged, interface-contracts PR 18). ALDER PR 38 merged 2026-12-13. |
| 2 | P1 | done | Importer accepts exports with `tool = "ORION"` (new) and `tool = "StokesFOAM"` (old); both use schema_version "0.1". Add a golden test for each. | The old contract stays published as a deprecated alias, so old exports must keep importing. |
| 3 | P2 | todo | Describe the sectional-loads source as ORION in docs and `aero.sectional` field description (wording only; propose the schema wording change in interface-contracts first). | Rename consistency. Needs an `alder-contract` patch release (next after 0.19.0). |
| 4 | P2 | todo | Schema-version rule decided by Benny 2026-12-13 (C7/C12): a reader of `M.n` accepts `M.k` with `k <= n`, rejects a newer minor with a message naming both versions, rejects any other major. Change `contract/validate.rs` and `import/*.rs` (today they compare only the major) and reword the schema comment. Add tests for k<n, k=n, k>n and other major. | The interface-contracts COMPATIBILITY.md rule is safer: schemas close `additionalProperties`, so unknown newer-minor data must not be dropped silently. |
| 5 | P2 | doing | Add a CI step that runs `tools/check_vendored.py` from interface-contracts against vendored copies of the schemas ALDER implements, and pin versions (`alder-contract` 0.19, `orion-to-alder` 0.1, `avides-to-alder` 0.1). | Detects drift between ALDER types and the published schemas (open question C6: whether `alder-contract` still matches ALDER's Rust types is UNVERIFIED). Seen 2026-12-14: ALDER's CI compares the vendored schema with the released tag and skips with a warning until `CONTRACTS_READ_TOKEN` exists. Pin note: ALDER is now at 0.6, so the pin follows C14. |
| 6 | P3 | todo | Define an output schema for V-n, wing root shear/moment/torque and the FEA export so a consumer contract can be written. | ALDER outputs exist only as prose; no consumer contract is possible yet. Tell interface-contracts when drafted. 2026-12-14: CLI outputs (`--json`, FEA files, reports) exist, but no JSON Schema for them. |

## Open cross-tool questions that touch ALDER (all need Benny)

- C1 frames: ORION x chord/downstream, y span, z up; ALDER x aft, y right, z up. The ORION export carries an explicit `frame`; the importer's handling of a mismatch is not documented (UNVERIFIED).
- C4 AVIDES component weights have no positions; ALDER `mass.items` needs `position_m` (today closed by `--supplement`).
- C5 two AVIDES import paths exist (project files plus solution.json, or an `avides-to-alder` export).

## Done

- Contract v0.1 module and `alder validate` (built before 2026-12-13).
- `alder import avides` and `alder import stokesfoam` (built before 2026-12-13).
- Importer rename: `alder import orion` with `stokesfoam` as a deprecated alias (PR 38).
- V-n, loads, tail, fuselage, flaps, roll, engine, ground, FEA export (Nastran, CalculiX, Abaqus, ANSYS) and reports (seen on main 2026-12-14).

## Note on item 4 (checked 2026-12-14)

`contract/validate.rs` still compares only the major of `schema_version` (`major()`); the decided `k <= n` rule is not implemented yet. With schema "0.19" a major-only check accepts any 0.x file (re-checked 2026-12-17, still major-only).

Note: the published `orion-to-alder` and `avides-to-alder` are unchanged at 0.1.0.

## Requests in ALDER's own list that need Benny first

- CR-06 (publish `alder-contract`) is done at 0.19.0, not the 0.10.0 named in ALDER's REQUIREMENTS.md; please update that row. CR-02: `avides-to-alder` 0.2.0 additions. Interface-contracts will not act on these until Benny confirms.
