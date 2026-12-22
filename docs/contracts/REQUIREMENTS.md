# Contracts and requirements

Maintained in ALDER only. ALDER does not write to AVIDES, ORION or the interface-contracts
repository: the session that manages contracts and requirements reads this file. Refreshed every
night at midnight (America/Los_Angeles) and whenever a requirement changes.

**Rules for this file**
- Every requirement says *why* it exists. Every addition or removal is logged in the History at the
  end with its reason. Nothing is deleted silently: removed items move to "Removed".
- **Status**: `complete` (delivered and checked), `in progress` (work or review under way), `open`
  (nobody has delivered it), `proposed` (written down for the other tool's owner to decide).
- **ALDER priority** follows ALDER's own progress, not the other tool's, and is re-ordered by the
  current milestone: **P1** = the current milestone, **P2** = the next, **P3** = later. M1 (0.1.0) closed
  with v0.1.0 on 2026-12-20, so since the 2026-12-21 refresh **P1 = M2** (0.2.0, to 2027-01-17, FEA
  export and margins), **P2 = M3** (0.3.0, to 2027-02-14), **P3 = later**. Rows that are complete keep
  the priority they had when delivered. The "source priority" is what the requirement's author gave it
  and is kept where it differs.
- Reasons are ALDER's. Where a number or equation comes from a source page, the source is named
  where it is used, not here.

`contracts/interface-contracts.md` is a different file: the contracts session manages it and lists work
items for ALDER's agent. This file is ALDER's own statement of what it provides and needs. Where an item
appears in both, the status here follows the evidence (merged code), and the managed file's own status
column is updated by ALDER's agent when its pull request merges.

Last refreshed: 2026-12-22 (America/Los_Angeles; nightly task; ALDER main at PR 249, merged 2026-12-21 23:49, contract 0.23, v0.1.0 the only release). Verified in this pass against: ALDER main (git log, CHANGELOG diff since the 2026-12-21 refresh, PRs 181 to 261), `contracts/alder-contract/VERSION` (0.23.0), `contract/validate.rs` (still compares only the major), GitHub releases and milestones (M0 to M10; the Part 23 and 25 gap issues #192 to #204 sit in a milestone named M11 that the milestone list does not show), open issues and the 14 open pull requests (241, 244, 245, 248, 251 to 254, 256 to 259, 262 to 264, all non-draft, CI state not checked), and `loadsdev/specs/` (same five PDFs; its README was edited 2026-12-22 and records MIL-A-8862 cancelled in favour of 8863 and 8864 cancelled with no replacement). The AVIDES and ORION requirement lists (unchanged since 2026-12-13) and `loadsdev/contracts/` have not changed. Not verified: interface-contracts and the AVIDES and ORION repositories (read-only, not opened this pass), so publication of `alder-contract` 0.20 to 0.23 is unknown; the managed file `contracts/interface-contracts.md` still says 0.19.0; no feature was run again, statuses rest on merged pull requests and their CHANGELOG lines.

## 1. What ALDER provides

| ID | ALDER provides | Why | Priority | Status |
|---|---|---|---|---|
| AL-01 | Native input contract (TOML or JSON), `alder validate`, fixed SI units and axes, every error names a field and the next step | ALDER must work standalone and be robust enough for industry use; a hand-written file is the primary input | P1 | complete (M0) |
| AL-02 | Run manifest: SHA-256 of the exact input, ALDER and schema versions | A result must trace to its exact input | P1 | complete (M0) |
| AL-03 | JSON Schema generated from the Rust types by one generator (`alder schema`, `Contract::json_schema_string`), a vendored copy (schema, VERSION, golden examples) in `contracts/alder-contract/`, tests that keep copy and types equal | The schema and the code that reads files cannot drift; other tools can validate before sending | P1 | complete (PR 21, schema 0.2.0 vendored) |
| AL-04 | CI check that the vendored schema and VERSION equal the released copy in interface-contracts (tag `alder-contract-v<VERSION>`) | Detects drift between ALDER and the contracts session's copy | P2 | in progress. It skips with a warning until the secret `CONTRACTS_READ_TOKEN` exists, the managed file says the 0.19.0 tag is published, so the check can run once the secret is set (not checked) |
| AL-05 | AVIDES importer (`alder import avides`): reads today's files or an `avides-to-alder` export, writes a draft contract and lists gaps; never invents a value | ALDER reuses sizing and mass data without making AVIDES a dependency | P1 | complete |
| AL-06 | ORION importer for sectional loads, `alder import orion` (alias `alder import stokesfoam` kept, prints a notice); accepts `producer.tool` `ORION` and `StokesFOAM` | Spanwise loads for wing root shear and bending; the tool was renamed | P2 | complete (ALDER PR 38 merged 2026-12-13; not run against a real ORION export, none exists) |
| AL-07 | V-n envelope (`alder vn`) and wing spanwise loads with root shear, bending and torque per critical case (`alder loads`), with clause citations | First milestone | P1 | complete on main for Part 23 and Part 25 as of 2026-12-13; later PRs added Part 25 roll 25.349(a) and (b), engine torque and failure 25.361 to 25.363, 25.371 and 23.371 gyroscopic loads, APU torque, discrete gust 25.341(a), control surface loads, flaps (see AL-12 to AL-15), so none of the former "not modelled" cases remains except those listed in the CHANGELOG as not modelled; checking against hand calculations and real aircraft data is not part of this file |
| AL-08 | Per-component load breakdown | A project requirement: loads are reported by component | P2 | complete. Wing (`alder loads`) and fuselage (`alder fuselage`) list each aerodynamic and inertia component and the components sum to the section total (tested). Tail, gear and engine results are one component each. A single cross-component summary was judged unnecessary |
| AL-09 | FEA load export to all targets | Project requirement; later milestones | P1 | in progress. Nastran, CalculiX, Abaqus and ANSYS writers exist (`alder fea`, `alder report --fea`) for wing loads; CalculiX checked within 1 % of the closed form, the others not run in their solvers. The fuselage symmetric-flight cases export too (`--part fuselage`, PR 54); horizontal-tail cases export on a stick (`--part htail`); lateral cases and ground loads are not exported. OptiStruct (PR 123) and CSV nodal-load (PR 131) exporters are merged, OptiStruct not run in its solver. The Abaqus check deck now also runs in CalculiX and matches the closed form (PR 142), which checks loads, signs and keywords, not that Abaqus accepts the file. PR 240 (merged 2026-12-21) reads the ANSYS deck with PyMAPDL, solves the Abaqus wing, tail and fuselage decks in CalculiX and writes root reactions so a licensed user can compare; Abaqus and ANSYS themselves are still not run. Issue #85 is open; Benny allowed open-source solvers only, so ANSYS stays unverified. MYSTRAN F06 and OP2 mode import is a separate input path (AL-13) |
| AL-10 | Contract 0.2.0 (additive): `spanwise = { surface, eta_start, eta_end }` on mass items; `cm_ac` on surfaces | Wing root bending and torsion need the mass distribution along the span (wing structure and fuel relieve the root bending moment) and the section pitching moment, which neither AVIDES nor ORION carries | P1 | complete (ALDER PR 26, schema 0.2). The contracts session must publish `alder-contract` 0.2.0; older ALDER readers (0.1) reject 0.2 files by the reading rule |
| AL-11 | Company specification plugins (`alder-plugin`, `alder plugin new/validate/test/pack/keygen`, `cert_basis = "plugin"`, `[[plugins]]`, contract 0.11): data envelopes, load cases, ultimate factor, expression language, hash pin, optional ed25519 signing, "Plugins used" report table | Benny decided (2026-12-17) to ship the core on public regulations and let companies add program-specific specifications (ASTM F44, company, MIL tailoring) without forking ALDER; plugin content is never marked verified | P2 | in progress. Tiers 1 and 2, signing and report integration merged (PRs 73 to 84); the plugin manager screen (`alder ui`, PR 107, mockups 18 and 19 approved by Benny 2026-12-17) and its update and remove flow (PR 140) are merged; PRs 144 (fixes from a headless click-through) and 147 (edit JSON contracts) are merged, and issue #87 is closed; Tier 3 sandboxed WebAssembly compute modules (PR 152) and the approval step for them in the plugin manager (PR 153) are merged and were not run here; an example plugin with a Rust-built compute module on a real contract is merged (PR 255); issue #228 (apply other factors, record compute use) is open |
| AL-12 | Flexible discrete gust and continuous turbulence (`alder gust`, `alder turbulence`, contract 0.13, issue #89) | 25.341 requires a dynamic analysis; the quasi-static gust points of `alder vn` are only preliminary | P2 | complete as a preliminary method (PRs 94 to 96, report section PR 135; gust penetration delay along a swept wing PR 156, time-correlated loads PR 158 and report table PR 160, 25.341(c) nacelle loads PR 161): modal strip model, indicial lift, correlated loads. Not a compliance method; modes are user supplied or read from MYSTRAN output (see AL-13). Gust arrival at the leading edges and one clock for round-the-clock merged 2026-12-21 (PR 239); the vertical gust and turbulence response was checked against NACA TN 2964 and Report 1272 (PR 249, heave only). #89 is still open for the items in AL-13 |
| AL-13 | Lateral and antisymmetric gust, pitch and horizontal tail coupling (`alder gust --lateral`, `--multi-axis`, contracts 0.17 to 0.19) | 25.341(a) names vertical and lateral gusts; AC 25.341-1 6.2.4.2 gives the multi-axis combination | P2 | complete as a preliminary method (PRs 102 to 104; lateral continuous turbulence `alder turbulence --lateral`, PR 141; downwash lag PR 162; fuselage pitch moment, contract 0.22, PR 171; `alder import modes` reads MYSTRAN F06 and OP2, checked on a real MYSTRAN 18.0 run, PR 162; punch files and symmetric/antisymmetric splitting, PR 187; lateral lift-curve slope fix, PR 249). Open: MSC/NX Nastran OP2 (unverified), validation of the downwash lag against a published case |
| AL-14 | Wing box margins of safety (`alder box`, contracts 0.15, 0.16, issue #86) | The critical-case root loads are only useful to a stress engineer as margins on a section | P2 | complete (issue #86 closed); preliminary sizing, not a substantiation |
| AL-15 | Control surface and system loads (`alder controls`, contract 0.14, issue #88) | 23.391 to 23.415 and 25.391 to 25.415 are part of the primary loads set | P2 | complete (issue #88 closed); flight-condition hinge moments, tabs and tie-down are listed as not modelled |
| AL-16 | MIL-A-8860 series and JSSG-2006 requirements; ASTM F3116 and F3114 (issue #90) | Benny wants military and light-sport bases; they arrive as plugins or data once the documents are available | P1 | in progress. Five PDFs are in `loadsdev/specs/` (MIL-A-8861B(AS), 8863C(AS), 8866C(AS), 8870C(AS), JSSG-2006) and merged: `--mil-class` Table I preset and 3.5.1 gusts (PR 130), constant n.W rule (132), 66 ft/s gust at VG, contract 0.20 (133), 8863C design sinking speed `alder mil-landing` (134), pull-out point and JSSG-2006 input map (136), `alder mil-check` for 8870C and 8866C (137), 3.3.1 rolling cases (138), 3.3.3 sideslip and rudder kick `alder yaw` (139), 3.3.2 landing-approach roll (143). Merged since: 3.2.2 accelerated pitch, contract 0.21 (145), 3.2.2d recovery (149), 3.3.3.5 and 3.3.3.6 engine-out `alder oei` (150), 3.4 spins `alder spin` (151). Merged on 2026-12-20: `alder mil-ground` (157), `alder mil-gear` (159, 169), `alder jssg` (163), `alder mil-spectrum` (164), `alder mil-flutter` and `mil-balance` (167), `alder mil-field` (168), `alder mil-supplement` (170). Merged 2026-12-21: MIL-A-8866C crack growth and 8861B vertical translation (PR 242), 8870C vibroacoustics, divergence and store carriage (PR 261); the remaining 8863C clauses are in open PR 262. Still missing: MIL-A-8860, 8865, 8867 (DLA ASSIST rejected the PDF download for Claude and Benny; no source yet); 8862 is cancelled in favour of 8863 and 8864 cancelled with no replacement (per `loadsdev/specs/README.md`) and the ASTM standards (copyrighted; company plugins) |
| AL-17 | First tagged release 0.1.0 (issue #83) | Version bump on main auto-tags and publishes the release | P1 | complete: v0.1.0 released 2026-12-20 (PR 155) |
| AL-18 | `alder ui`: local web app (crate `alder-ui`, loopback, per-run token) with the screens of the approved mockups: welcome, overview, project editor, import, V-n, load cases, spanwise, report and FEA export, traceability, plugin manager, in-app update with checksum check | Benny wants a desktop and iPad app, not only a command line; the screens read the same `alder-core` results, so numbers match the CLI | P1 | in progress. All listed screens are on main (PRs 107 to 128) plus a gust and turbulence screen (PR 177, worker PR 178), a Margins screen (PR 181) and a MIL screen (PR 247); PR 246 fixed Stop and hung page loads and added signing hooks (certificates not yet in place, issue #237). Manoeuvre views (PR 263) and the Weight screen (PR 245) are open. A CI job runs `alder ui` and the in-app update on the Windows runner (PR 166); the macOS runner part and the iPad layouts are not verified by this file, and Mac and iPad are deferred by Benny (2026-12-20: Windows and web only). A native Mac and iPad packaging path is not started |
| AL-19 | Schema-version reading rule: a reader of `M.n` accepts `M.k` with `k <= n`, rejects a newer minor with a message naming both versions, rejects another major (managed item 4, decided by Benny 2026-12-13) | Schemas close `additionalProperties`, so unknown newer-minor data must not be dropped silently | P2 | open. `contract/validate.rs` still compares only the major (checked 2026-12-18 and again 2026-12-21); the managed file confirms the same |
| AL-20 | ALDER in the browser (`alder-web`, WebAssembly engine, service worker, `/app/` on the project site): same screens as `alder ui`, files kept in the browser, works offline after the first visit | Benny chose Windows and web as the platforms to focus on (2026-12-20) and wants no server for the web | P1 | in progress. PRs 172 to 178 and 250 (downloads and Undo fixes) merged; save to disk and wasm-opt are in open PR 259: file-based AVIDES and ORION import, save contract, plugin install, gust worker. Desktop only: folder import and the in-app update. Browser timings and the CI plugin-module run are in the docs; not re-run here |
| AL-21 | Remaining Part 23 and 25 Subpart C cases (issues #192 to #204; engine mounts, ground handling, tail yaw manoeuvres, pitch time histories, cabin pressure and emergency landing, water loads) | Benny asked for every case of the primary loads set; a gap list was opened on 2026-12-21 | P2 | in progress. Merged: control surfaces and systems, contract 0.23, Appendix A Table 2 fix (PR 243, #192, #198). Open pull requests: 241, 244, 248, 252, 254, 256, 257; #192 to #204 stay open until they merge |
| AL-22 | CS-23 and CS-25 certification bases (issue #221) | EASA bases were not implemented; the contract allows only the bases built so far | P2 | in progress. Open PR 258 |
| AL-23 | Detailed weight and balance (`alder wb`, Weight screen, issue #235, contract 0.24) | Project rule: basic W&B in AVIDES, detailed here | P3 | in progress. Open PR 245; contract 0.24 is not yet on main |
| AL-24 | Wing box column buckling and fastened joints; fuselage and tail boxes (issue #220) | Preliminary margins (AL-14) stop short of stringer column buckling and joints | P2 | in progress. Open PR 253 |
| AL-25 | Technical report covers tail, gear, engine, roll, flap, control surface, ground, gust and MIL results (issue #224) | The report held only wing and V-n results | P2 | in progress. Open PR 251 |
| AL-26 | Validation of ALDER models against published data (issues #231, #232) | Industry use needs a stated agreement with published results and a list of what is not validated | P2 | in progress. Gust, turbulence, pitch, oei and downwash lag checked (PRs 249, 264 open for the gaps); equations still marked NOT verified are listed in #232 |

## 2. What ALDER needs from AVIDES (exchange `avides-to-alder`)

Source: AVIDES requirement list AV-01 to AV-14 (2026-12-13). AVIDES's purpose is sizing, so every item is
a report of data it already computes; ALDER asks for no new solver features. Component positions, CG
envelope, inertias, engine installation and gear are **not** requested: a sizing tool does not hold
them, so they belong in ALDER's native input (these are the importer's gaps).

| ID | Requirement | Why | Source priority | ALDER priority | Status |
|---|---|---|---|---|---|
| AV-01 | `acd export alder <project>` writes the exchange file (TOML or JSON), SI only | Today ALDER takes `solution.json`, the project TOML and V-n JSON by hand; one versioned export is traceable | P1 | P2 | proposed. ALDER already reads today's files, so M1 does not wait for it |
| AV-02 | Export converts imperial and display units to SI, component weights lb to kg | The contract is SI only; mixed units are the commonest loads error | P1 | P2 | proposed. ALDER's importer converts lb to kg itself meanwhile |
| AV-03 | Record `project_file_sha256` and AVIDES version | A loads result must trace to the exact sizing input | P1 | P2 | proposed |
| AV-04 | Fail with a named next step when `[loads]` is absent or the design point is infeasible | The category cannot be guessed; ALDER never invents values. ALDER's importer needs `[loads].category` or `--category` today | P1 | P2 | proposed |
| AV-05 | `gaps` lists only ALDER contract paths AVIDES cannot supply | Users must know what to fill in; AVIDES must not guess | P1 | P2 | proposed. ALDER's importer builds the list itself today |
| AV-06 | Export V-n results: n_max, n_min, Vs1, VA, VB, VC, VD, gust profile and altitude (0.2 adds `vb_eas_ms`) | M1 is V-n; ALDER needs VB for gust and cross-checks its own envelope against AVIDES's | P1 | P2 | proposed |
| AV-07 | Export wing geometry (span, AR, taper, quarter-chord sweep, dihedral, MAC), tail areas and arm, fuselage length and diameter as a new `geometry` object (0.2), flagging a defaulted fuselage size, marked `estimated` | Wing span and planform are the biggest import gaps and are needed for root loads | P1 | P2 | proposed |
| AV-08 | Export design CG, neutral point and aft CG limit as fractions of MAC in a new `balance` object (0.2) | Coarse weight and balance stays in AVIDES; ALDER uses it only as a seed for its own detailed W&B | P2 | P2 | proposed |
| AV-09 | Export whole-aircraft CL-alpha as `aero.cl_alpha_per_rad` (0.2) from `[loads]` if set, else the `[stability]` estimate, with the source named | Gust loads need it | P1 | P2 | proposed |
| AV-10 | Export Tier 2 component weights with method and equation reference per line, negative credits kept and flagged | Per-component load breakdown is a project requirement; positions come from ALDER | P1 | P2 | proposed |
| AV-11 | Export the aero source (`constraint_inputs`, `aero_buildup`, `aero_cfd`); leave out the buildup polar because it is not a stored input | Avoids passing a polar the exporter cannot reproduce | P2 | P3 | proposed |
| AV-12 | Provenance entries (computed or estimated) per section | Industry traceability; ALDER carries them into reports | P1 | P2 | proposed |
| AV-13 | Example project and a CLI test that checks the output against the contract schema | Keeps AVIDES and the contract in step | P2 | P3 | proposed |
| AV-14 | CHANGELOG line, docs page and `acd export` reference entry | AVIDES's own docs and changelog gates | P2 | P3 | proposed |

Open point from the AVIDES list: the two bomber categories have no ALDER equivalent. The importer maps
them to `other` and flags it (complete on ALDER's side).

## 3. What ALDER needs from ORION (exchange `orion-to-alder`)

Source: ORION requirement list ORN-1 to ORN-11 (2026-12-13). ORION keeps parsing raw OpenFOAM files;
ALDER reads only the exchange file. Nothing about `writeFields` output on OpenFOAM v2406 or 11 has been
observed, so ORN-3's preferred source is a plan, not a fact. Dropped on purpose: any structural
calculation in ORION (shear and bending are ALDER's purpose).

| ID | Source pri | Requirement | Why | ALDER priority | Status |
|---|---|---|---|---|---|
| ORN-1 | P0 | ORION writes the ALDER exchange file from a solved case (per-patch pressure and viscous force and moment, coefficients, reference values, frame, provenance with source hashes), e.g. `orion export alder <case> --out <file>` | ALDER cannot read raw `forces.dat` layouts reliably; ORION already does | P2 | in progress. ORION `develop` has `orion export-alder` (commit 9a25678, ORN-C-008); not yet released, not run here, and not tried with `alder import orion` |
| ORN-2 | P0 | The same export carries `sectional_loads` per surface (normal force and moment per metre of span at stations eta, `axis_frac_chord`, `integrated_normal_force_n`, `integration_tolerance`); this is ORION's ADV-27 | Root shear, bending and torque from CFD need the spanwise distribution. M1 uses ALDER's own lift distribution, so this is M2 | P2 | in progress. ORION `develop` has `sectional_loads` in `case_loads.rs` (ADV-27 / MIL-11); the 0.5 percent check (ORN-4) and ALDER's reading of the file were not verified |
| ORN-3 | P0 | Sections integrated from per-face forces (the `forces` function object with `writeFields yes`); fallback boundary `p` only, marked pressure-only and `estimated` | Agrees with `forces.dat` by construction, which makes the 0.5 percent target reachable; a p-only rebuild misses viscous drag | P2 | proposed |
| ORN-4 | P0 | Exported integral is checked against the `forces.dat` total of the same patch and time; relative error written as `integration_tolerance`; export fails above 0.5 percent with a named next action | ADV-27.1 acceptance, and ALDER cross-checks the same number | P2 | proposed |
| ORN-5 | P1 | User chooses per surface: patch group matching the ALDER surface name, span axis, root plane, chord and normal directions, station count, half or full model. Defaults: span = pitch axis, chord = drag direction, normal = lift direction, 20 stations, full model; half model mirrors and says so | Wrong for twisted, swept or half-model wings without them; a defaulted guess must be visible | P2 | proposed |
| ORN-6 | P1 | Moment per span about `axis_frac_chord` of the local chord about the pitch axis, nose-up positive | ALDER does not map the moment distribution yet; a stated convention lets it do so without guessing | P2 | proposed |
| ORN-7 | P1 | `case.converged` from ORION's numerical-trust checks; unconverged cases are exported but flagged | ALDER marks loads from an unconverged case as estimated (done on ALDER's side) | P2 | proposed |
| ORN-8 | P1 | Reading solver output while OpenFOAM is still writing must not corrupt the export | Export is likely to run during a live solve | P3 | proposed |
| ORN-9 | P1 | Verification on a real OpenFOAM v2406 case and an OpenFOAM 11 case, plus stub-backend tests; say which flavour was verified | `forces.dat` layouts differ; only one flavour has been tried | P2 | proposed |
| ORN-10 | P2 | `producer.tool` is `ORION` (the old contract fixed it to `StokesFOAM`). **This is a contract requirement for the contracts session**, see CR-01 | The tool was renamed; a producer field that says otherwise is wrong in the file | P1 for the rename in ALDER | in progress (ALDER accepts both) |
| ORN-11 | P2 | Exchange file is plain JSON, SI, written atomically (temp file then rename) | Crash-safe, matches ORION conventions | P3 | proposed |

## 4. Requirements for the contracts session

ALDER does not edit interface-contracts. These are what ALDER needs the contracts session to decide.

| ID | Requirement | Why | ALDER priority | Status |
|---|---|---|---|---|
| CR-01 | Rename `stokesfoam-to-alder` to `orion-to-alder`; `producer.tool` is the constant `ORION`. ALDER accepts both `ORION` and `StokesFOAM` until the contracts session retires the old value (ORN-10 suggested one minor version of overlap) | StokesFOAM was renamed ORION. The contracts session lists `orion-to-alder` 0.1.0 as stable. interface-contracts PR 14 (opened by this thread at about 07:55 UTC, before Benny's rule against writing to other repositories) is left untouched for the contracts session to merge, reuse or close | P1 | in progress. ALDER side is PR 38 |
| CR-02 | `avides-to-alder` 0.2.0, additive: optional `geometry`, `balance`, `aero.cl_alpha_per_rad`, `loads.vb_eas_ms` | AV-06, AV-07, AV-08, AV-09 need somewhere to go | P2 | proposed |
| CR-03 | `alder-contract` 0.1.1 released (the omitted `[frame]` default fix) | The generated schema must match the merged types | P1 | complete |
| CR-06 | Publish `alder-contract` 0.19.0 (done; later minors repeat this) (0.2 added `spanwise`, `cm_ac`; 0.3 `speeds.max_operating_altitude_m` and `[rudder]`; 0.4 `gear.legs[].unsprung_mass_kg`; 0.5 `fin_above_m2`, `fin_below_m2` on the horizontal tail and `gear.legs[].wheels`; 0.6 `propulsion[].flap_area_in_slipstream_m2`, `aero.cn_flap`; 0.7 `propulsion[].prop_polar_inertia_kgm2`, `max_continuous_rpm`, `rotation_sense`; 0.8 `[aileron]`; 0.9 turbine engine torques and rotor data; 0.10 landing and zero fuel masses; 0.11 `cert_basis = "plugin"` and `[[plugins]]`; 0.12 APU kind and `[[angular_conditions]]`; 0.13 `[[flexible]]`; 0.14 `[[control_surfaces]]`; 0.15 `[wing_box]`; 0.16 stiffener sections; 0.17 `[directional]`; 0.18 `ixx_kgm2`, `wing_effective_dihedral_deg`, `flexible[].symmetry`; 0.19 `[longitudinal]`; 0.20 `speeds.vg_eas_ms`; 0.21 `[pitch_control]`; 0.22 `longitudinal.fuselage_normal_force_slope_per_rad`, `fuselage_ac_x_m`) matching `contracts/alder-contract/schema.json` here | ALDER 0.2 reads and writes these fields; CI compares against the released tag | P1 | complete for 0.19.0. The managed file (2026-12-17) says `alder-contract` 0.19.0 was published (interface-contracts PR 35); not checked in that repository. Contracts 0.20 to 0.23 are on main (VERSION 0.23.0; 0.23 is the additive control surface and systems fields, PR 243); the managed file does not mention them, so all four need publishing (issue #233); 0.24 (detailed weight and balance) is in open PR 245; 0.24 to 0.31 are on main or in this change (0.31 adds `propulsion[].propeller_blades`) |
| CR-07 | AVIDES could supply `speeds.max_operating_altitude_m` and the `[rudder]` data (stop and pilot-force-limited deflection, side-force slope per deflection, static sideslip per deflection, damping ratio) in a later `avides-to-alder` minor | ALDER added these to its own contract at 0.3 (25.365(d) altitude choice, 25.351 yaw manoeuvre) and the user fills them in directly; no change is required of AVIDES or ORION | P3 | open (optional) |
| CR-04 | Keep the exchange contracts free of anything ALDER would have to infer: every default is stated, every gap is listed | ALDER never invents a value | P1 | complete (as of 0.1.x) |
| CR-05 | A contract version registry ALDER can pin: ALDER pins `alder-contract` 0.1, `orion-to-alder` 0.1 | A reader accepts the same major with an equal or older minor | P2 | complete (registry exists) |

## 5. ALDER-side importer gaps (not for other tools)

From the importer documentation. These close inside ALDER or in the user's own supplement file.

| ID | Item | Why | Priority | Status |
|---|---|---|---|---|
| IM-01 | Pitching-moment distribution from ORION is not mapped (needs the local chord) | Wing torque needs it; waits for ORN-6's convention | P2 | open |
| IM-02 | An export with only coefficients is refused | The contract holds lift-curve slope and drag polar, not single-point CL and CD | P3 | complete (by design) |
| IM-03 | Certification basis is not taken from AVIDES | AVIDES does not hold it; guessing a basis would be a certification error | P1 | complete (by design) |
| IM-04 | AVIDES `n_max` and `n_min` are shown in a note, not copied | ALDER derives load factors from the basis | P1 | complete |
| IM-05 | Positions, CG range, inertias, elastic axes, engines, gear, fuselage sections are gaps the user supplies | Data a sizing tool does not hold | P1 | complete (gap list printed) |
| IM-06 | Read the `avides-to-alder` 0.2 fields (`geometry`, `balance`, `cl_alpha_per_rad`, `vb_eas_ms`) when they exist | Closes the wing span and planform gap automatically | P2 | open (waits for CR-02) |

## 6. Removed

Nothing removed yet.

## 7. History (every addition and removal, with its reason)

| Date | Change | Reason |
|---|---|---|
| 2026-12-13 | File created with sections 1 to 5 | The project rule is that ALDER keeps its own contracts and requirements file and the contracts session reads it |
| 2026-12-13 | AV-01 to AV-14 added as received | The AVIDES exporter proposal needs ALDER's priorities and status; reasons kept as the author wrote them |
| 2026-12-13 | ORN-1 to ORN-11 added as received | Same, for ORION |
| 2026-12-13 | AV-01, AV-10, AV-11, AV-13, AV-14 set to ALDER priority P2 or P3 | ALDER already reads today's AVIDES files, so M1 (V-n and root loads) does not wait on an exporter |
| 2026-12-13 | ORN-1 to ORN-9 set to ALDER priority P2 or P3 | M1 uses ALDER's own lift distribution; CFD sectional loads arrive with M2 |
| 2026-12-13 | CR-01 added from ORN-10 | The tool was renamed; the contract field is the contracts session's to change |
| 2026-12-13 | CR-03 marked complete | `alder-contract` 0.1.1 was released after the Frame default fix |
| 2026-12-13 | `stokesfoam-to-alder` renamed `orion-to-alder` throughout; old importer name kept as an alias | The tool was renamed ORION |
| 2026-12-13 | AL-10 and CR-06 added (schema 0.2: `spanwise`, `cm_ac`) | Wing root bending and torsion need the span-wise mass distribution and the section pitching moment (ALDER PR 26) |
| 2026-12-13 | AL-03 set to complete; AL-07 set to complete | PR 21 merged with one generator; `alder vn` and `alder loads` are on main |
| 2026-12-13 | CR-07 added, then reduced to an optional AVIDES hint; schema 0.3 | Part 25 pressure (25.365(d)) and yaw (25.351) need a maximum operating altitude and rudder data. ALDER owns its native contract, so ALDER added them itself (additive, backward compatible) |
| 2026-12-13 | Schema 0.4 (`unsprung_mass_kg`) recorded under CR-06 | 25.487 rebound is 20 g on the unsprung weights, which only the designer knows; ALDER added the optional field to its own contract |
| 2026-12-14 | AL-06 complete; AL-08 and AL-09 set to in progress | PR 38 merged; per-component breakdown and FEA writers exist on main, with the gaps named in each row |
| 2026-12-14 | AL-08 complete; AL-09 notes the fuselage export | The component tables already sum to the section totals; PR 54 added the fuselage FEA export |
| 2026-12-14 | Schema 0.5 recorded under CR-06 | 25.445(b) outboard fins need the fin areas above and below the horizontal tail; ALDER added the optional fields to its own contract |
| 2026-12-16 | Schema 0.9 recorded under CR-06 | 25.361 turbine torque, 25.362 engine failure and 25.371 gyroscopic loads need engine manufacturer torques and rotor inertia and speed, which only the engine maker knows |
| 2026-12-16 | Schema 0.7 recorded under CR-06 | 23.371 gyroscopic loads need the propeller polar inertia, maximum continuous rpm and rotation sense, which only the designer knows |
| 2026-12-16 | Schema 0.8 recorded under CR-06 | 25.349(a) rolling manoeuvres need the aileron span, stop deflection, rolling-moment effectiveness and roll damping, which only the designer knows |
| 2026-12-16 | Schema 0.10 recorded under CR-06 | 25.341 discrete gust needs the maximum landing mass and maximum zero fuel mass for the flight profile alleviation factor, which only the designer knows |
| 2026-12-17 | Schema 0.12 recorded under CR-06 | 25.361(b) APU torque cases need an `apu` propulsor kind, and the 25.371 / 23.371 gyroscopic loads of yaw, roll, gust and landing manoeuvres need the angular velocities, which no regulation prints and only the designer's simulation gives |
| 2026-12-14 | Schema 0.6 recorded under CR-06 | 23.345(d) local flap loads need the flap area in the slipstream and the flap normal-force coefficient, which only the designer knows |
| 2026-12-15 | AL-07 note: Part 25 roll, engine torque and engine side load | PRs 62, 63 and 64 merged on 2026-12-14; the remaining Part 25 cases are listed so the status is not read as complete for every case |
| 2026-12-15 | ORN-1 and ORN-2 set from proposed to in progress | ORION `develop` now has `orion export-alder` and sectional loads (commit 9a25678); read in source only, so not complete |
| 2026-12-13 | CR-01 note: interface-contracts PR 14 left for the contracts session | Benny's rule: ALDER is the only repository this work writes to |
| 2026-12-17 | Schema 0.14 recorded under CR-06 | Ground-gust hinge moments (23.415, 25.415) and the loads parallel to the hinge line (23.393, 25.393) need the area, mean chord and mass of each movable surface aft of its hinge line, which only the designer knows |
| 2026-12-17 | Schema 0.9 and 0.10 wording merged into CR-06; CR-06 retitled "publish 0.19.0" | Eight further additive minors landed since 0.10 and the contracts session must publish the current version, not 0.10 |
| 2026-12-17 | Schema 0.11 recorded under CR-06 (AL-11 added) | Company specification plugins need `cert_basis = "plugin"` and `[[plugins]]` so a result names the plugin, version and hash it used |
| 2026-12-17 | Schema 0.13 recorded under CR-06 (AL-12 added) | The 25.341 dynamic gust needs the elastic modes (frequency, damping, generalised mass, shape) per loading condition, which only the structural analysis gives |
| 2026-12-17 | Schema 0.15 and 0.16 recorded under CR-06 (AL-14 added) | `alder box` needs the box section (spars, skins, stiffeners) and material allowables, which only the designer knows |
| 2026-12-17 | Schema 0.17 to 0.19 recorded under CR-06 (AL-13 added) | The lateral gust and the pitch and tail coupling need yaw, roll and pitch inertia, fin and tail dynamic pressure ratios, sidewash, downwash and the antisymmetric mode symmetry flag, none of which AVIDES or ORION carry |
| 2026-12-17 | AL-15 added as complete | Control surface loads (issue #88, contract 0.14) were delivered but absent from this file |
| 2026-12-17 | AL-16 added as open (P3) | Issue #90 tracks MIL and ASTM bases; blocked on the specification PDFs |
| 2026-12-17 | AL-17 added as open (P1) | Issue #83: 0.1.0 is the M1 release; ALDER is feature-complete for M1 on main but untagged |
| 2026-12-17 | AL-07 note rewritten; AL-09 note adds #85 | The cases once listed as not modelled (25.349(a), 25.341 dynamic gust, 25.362, 25.371) are now on main; Abaqus and ANSYS still unverified |
| 2026-12-19 | Schema 0.20 (`speeds.vg_eas_ms`) recorded under CR-06; 0.20 needs publishing | MIL-A-8861B(AS) 3.5.1a gives a 66 ft/s gust at VG, a speed no existing field holds |
| 2026-12-18 | CR-06 set from open to complete; AL-04 note updated | The contracts session's managed file (changed 2026-12-17) says 0.19.0 was published and asks this row to be updated; rests on that file, not on the contracts repository |
| 2026-12-18 | AL-18 added (`alder ui`) | PRs 107 to 128 delivered the app shell and every mockup screen; the file did not list it |
| 2026-12-18 | AL-19 added as open | Managed item 4 (the `k <= n` reading rule) is decided but `validate.rs` still checks only the major |
| 2026-12-18 | AL-11 note: plugin manager screen merged; AL-09 note: OptiStruct exporter in open PR 123 | PR 107 merged and Benny approved mockups 18 and 19 on 2026-12-17; PR 123 is open, so nothing is complete yet |
| 2026-12-19 | AL-16 set from open to in progress and from P3 to P2 | Five of the specification PDFs arrived in `loadsdev/specs/` and ten MIL-A-8861B, 8863C, 8866C, 8870C and JSSG-2006 pull requests merged (130 to 134, 136 to 139, 143); the work belongs to M2 (2026-12-20 to 2027-01-17), so P2. MIL-A-8860, 8862, 8864, 8865, 8867 and ASTM are still missing |
| 2026-12-19 | AL-09 note: OptiStruct and CSV exporters merged, Abaqus deck run in CalculiX | PRs 123, 131 and 142 merged; PR 123 was open in the previous refresh |
| 2026-12-19 | AL-11 note: plugin update and remove merged; PRs 144 and 147 open | PR 140 merged; issue #87 stays open until the open PRs land |
| 2026-12-19 | AL-12 and AL-13 notes: report section and lateral continuous turbulence merged; round-the-clock gust in open PR 146 | PRs 135 and 141 merged; the open item "lateral continuous turbulence" is removed from AL-13 because it is delivered |
| 2026-12-19 | CR-06 note: 0.20 needs publishing, 0.21 in open PR 145 | The managed file still names 0.19.0 as the latest published contract |
| 2026-12-19 | AL-11, AL-13, AL-16 and CR-06 notes brought up to date with main (PRs 144 to 153 merged; #87 closed) | The refresh branch was behind main when CI finished; round-the-clock gust (146) is merged, so it leaves the AL-13 open list; Tier 3 WebAssembly (152, 153) is delivered |
| 2026-12-19 | AL-17 and AL-19 re-checked, unchanged | No tag exists (Cargo.toml 0.0.1) and `validate.rs` still compares only the major; M1 ends 2026-12-20, so AL-17 stays P1 |
| 2026-12-20 | AL-17 set from open to complete | v0.1.0 was released on 2026-12-20 (PR 155, tag v0.1.0); the earlier claim that nothing is tagged is no longer true |
| 2026-12-20 | Section 8 note added: the nightly refresh of 2026-12-20 posted nothing | The refresh is a session scheduled task, not a repository workflow, so nothing in the repository can fail or retry it; a paused or ended session skips it. The docs thread refreshed AL-17 by hand |
| 2026-12-21 | Priority definition changed: P1 = current milestone (now M2), P2 = next (M3), P3 = later | The nightly task re-orders priorities by the current milestone; M1 closed with v0.1.0 on 2026-12-20 and the old definition (P1 = M1) no longer ranked open work |
| 2026-12-21 | AL-09, AL-16, AL-18 set from P3 or P2 to P1 | They are open or in progress work of M2 (0.2.0, FEA export and margins, to 2027-01-17) |
| 2026-12-21 | AV-02 to AV-07, AV-09, AV-12 and CR-02 set from ALDER priority P1 to P2 | They were P1 only because M1 needed them; M1 is released, ALDER's importer reads today's AVIDES files, and none is delivered by AVIDES yet |
| 2026-12-21 | AL-20 added (browser build) | PRs 172 to 178 delivered a WebAssembly build of the app after Benny focused on Windows and web (2026-12-20); the file did not list it |
| 2026-12-21 | AL-12 and AL-13 notes: PRs 156, 158, 160, 161, 162, 171; AL-13 open list shortened | Gust penetration delay, time-correlated loads, nacelle loads, downwash lag, MYSTRAN F06 and OP2 mode import and the fuselage pitch moment merged on 2026-12-20; "downwash lag" and "real FE mode import" are removed from the open items (MYSTRAN only; punch and Nastran OP2 stay open) |
| 2026-12-21 | AL-16 note: PRs 157, 159, 163, 164, 167 to 170 | New MIL commands merged on 2026-12-20 from the five PDFs already in `loadsdev/specs/`; MIL-A-8860, 8862, 8864, 8865, 8867 and ASTM are still missing, so the row stays in progress |
| 2026-12-21 | AL-18 note: gust screen and Windows CI verification; Mac and iPad deferred | PRs 166, 177 and 178 merged; Benny deferred Mac and iPad on 2026-12-20 |
| 2026-12-21 | CR-06 note: contract 0.22 on main, 0.20 to 0.22 need publishing; 0.21 and 0.22 fields listed | PR 145 and PR 171 added minors; the managed file still names 0.19.0 |
| 2026-12-21 | AL-19, AL-04, AL-17 re-checked, unchanged | `validate.rs` still compares only the major; CI drift check still waits on the secret; v0.1.0 is the only release |
| 2026-12-21 | Section 8 gap note: the 2026-12-20 night produced no pull request, this refresh ran on 2026-12-21 | The previous header said the 2026-12-20 full refresh did not run; the known gap is unchanged |
| 2026-12-22 | AL-09, AL-11, AL-12, AL-13, AL-16, AL-18, AL-20 notes updated; AL-13 open list drops punch-file mode import | PRs 181, 187, 239, 240, 242, 246, 247, 249, 250, 255, 261 merged on 2026-12-21; PR 187 delivered punch files |
| 2026-12-22 | AL-16 note: 8862 and 8864 recorded as cancelled; remaining PDFs have no source | `loadsdev/specs/README.md` (edited 2026-12-22) says so; DLA ASSIST rejects the download for everyone |
| 2026-12-22 | AL-21 to AL-26 added | Open work with its own issues and pull requests (#192 to #204, #221, #224, #235, #220, #231 and #232) was not listed in this file; each says why it exists |
| 2026-12-22 | CR-06 note: contract 0.23 on main, 0.20 to 0.23 need publishing, 0.24 in PR 245 | PR 243 added 0.23 |
| 2026-12-22 | AL-04, AL-17, AL-19 re-checked, unchanged | The drift check still waits on the secret (issue #233); v0.1.0 is the only release; `validate.rs` still compares only the major |

## 8. How this file is refreshed

Every night at midnight America/Los_Angeles a scheduled task re-reads ALDER main (code, CHANGELOG,
issues and the milestone plan), the two requirement lists, and the importer documentation, then:
updates statuses, re-orders ALDER priorities by the current milestone, adds a History row for every
addition or removal with the reason, and opens a small pull request against ALDER main. It never
writes to any other repository.

**Known gap (2026-12-20):** the refresh runs from a scheduled task in a Claude session, not from a GitHub workflow. If that session is paused, ended or blocked from pushing (the rules on main refuse direct pushes), no pull request appears and nothing in the repository records the miss. Check the `Last refreshed` date above; if it is more than a day old, the refresh did not run.
