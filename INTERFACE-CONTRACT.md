# ALDER interface contract (what ALDER must implement for sibling tools)

Maintained by the Tool Contracts project (repo `BennyGodwinM/interface-contracts`), regenerated nightly at 00:00
America/Los_Angeles. **Do not edit by hand**; it is overwritten. ALDER's own requirements file is separate and not touched.
Every item says why it exists, which contract and version it comes from, and its priority.

Priority: P0 blocks interoperation, P1 needed for the first end-to-end run, P2 improves it. Snapshot: 2026-12-13, main at d70746b.
ALDER already ships the contract module, `alder validate`, and AVIDES and StokesFOAM importers; items below are the remaining deltas against the contracts. Status is for ALDER's session to confirm.

| ID | Requirement | Why | Contract / version | Priority | Status |
|---|---|---|---|---|---|
| AL-1 | Keep the generated native schema identical to `contracts/alder-contract/schema.json` (CI check against the contracts repo) and bump contract version with any type change. | The contracts repo is the vendored source; drift breaks consumers. | alder-contract 0.1.0 | P0 | confirm |
| AL-2 | Enforce in code the constraints JSON Schema cannot express: `cert_amendment` required unless basis `none`; `delta_p_pa` required when pressurised; `eta` strictly increasing. | The schema only states them in prose. | alder-contract 0.1.0 | P1 | confirm |
| AL-3 | Reader rule: accept same major and minor <= own; reject a newer minor with a clear error. Align the schema doc comment with this wording. | COMPATIBILITY.md and ALDER's comment word the rule differently. | alder-contract 0.1.0 | P1 | open |
| AL-4 | AVIDES importer accepts an `avides-to-alder` export validated against its schema, rejects non-SI and unknown fields, and lists `gaps` in its output. | Contract is proposed; AVIDES has no exporter yet, so the importer is the first consumer. | avides-to-alder 0.1.0 | P1 | confirm |
| AL-5 | StokesFOAM importer rotates from the export's `frame` (lift/drag/pitch directions, centre of rotation) into ALDER axes (x aft, y right, z up), re-normalises directions, rejects a zero vector, and flags `converged: false`. | The contract carries an explicit frame; frames differ between tools. | stokesfoam-to-alder 0.1.0 | P1 | confirm |
| AL-6 | Define a versioned ALDER output schema (V-n envelope, root shear/moment/torque with clause citations, run manifest with input hash and tool versions, `schema_version`, `alder_version`). | No output contract exists, so no tool can consume ALDER results; nothing to write in this repo until defined. | none yet (to be created) | P1 | open |
| AL-7 | Supplement file format for gaps (positions, CG range, inertias, elastic axes) documented and validated. | Closes `gaps` from AVIDES; component positions are required by ALDER but absent from AVIDES. | avides-to-alder 0.1.0 | P2 | confirm |
| AL-8 | Category mapping AVIDES LoadCategory to ALDER category documented as a table. | Enums differ between the tools. | avides-to-alder 0.1.0 | P2 | **blocked: mapping awaiting Benny (conflict C3)** |
| AL-9 | Sectional loads from a StokesFOAM export must sum to the CFD total within the stated tolerance, else mark `estimated`. | Contract states the consistency check; ADV-27 is planned in StokesFOAM. | stokesfoam-to-alder 0.1.0 | P2 | confirm |

## Removed / not required (with reason)
- ALDER does not fetch contracts at run time; it vendors schemas. Reason: standalone requirement.
- AVL / VSPAERO importers are not required by any contract; `aero.sectional` only names them as sources.

Full evidence and open conflicts: `docs/requirements/` in interface-contracts.
