# Changelog

All notable changes are recorded here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/) and map to the GitHub milestones in
[RELEASING.md](RELEASING.md). Every pull request that changes behaviour a user can see adds a line
under **Unreleased**.

## [Unreleased]

### Fixed
- The technical report no longer cites Part 23 clauses and equations for a Part 25 contract: V-n equations and curve clauses follow the part the V-n engine used.
- Documentation site links use the case-sensitive Pages path `/ALDER/`.

### Added
- FEA export: CalculiX `.inp`, Abaqus `.inp` and ANSYS APDL writers, and `alder report --fea` writes the files next to the report with hashes in section 10 and manifest records. The CalculiX check deck was run in CalculiX 2.21 and matches the closed-form cantilever deflection within 1 %.
- `alder fea`: nodal-load model on the wing elastic axis (new crate `alder-fea`) and a Nastran bulk-data writer (large-field `GRID*`, `FORCE*`, `MOMENT*`, one load set per critical case, limit or ultimate, optional runnable reaction-check deck). `WingLoads` now carries the elastic-axis x and z.
- User guide shows page images of the technical report.
- `alder loads` accepts `cert_basis = "far25"`; gust cases carry a warning that they come from the preliminary rigid gust estimate.
- `docs/contracts/REQUIREMENTS.md`: what ALDER provides and needs from AVIDES and ORION, with a reason, priority and status for each item and a history of every change. Refreshed nightly. `contracts/avides-to-alder` and `contracts/orion-to-alder` hold ALDER's requested exchange shapes (not authoritative).
- `alder-core` generates the contract JSON Schema (schemars). A vendored copy of the schema, version and golden examples lives in `contracts/alder-contract/`; tests keep it equal to the types, and CI compares it with the released copy in the interface-contracts repository. ALDER never fetches the schema at run time.
- `alder vn` for 14 CFR Part 25 (`cert_basis = "far25"`, category `transport`): exact manoeuvre envelope (25.333, 25.335, 25.337) plus a preliminary rigid gust estimate clearly flagged as not a 25.341 compliance method. Example `examples/transport_far25.toml`.
- `alder report` includes the wing spanwise shear, bending moment and torsion (from `alder loads`) in the component-loads and critical-case sections: envelope figures, root load by case, root load by contributor for the critical cases, one manifest record per case, and `alder_report_results.json` with every distribution.
- `alder loads`: wing spanwise loads and root shear, bending moment and torsion (limit and ultimate) for every governing V-n point, with tail balance, Schrenk or user-supplied lift distribution, inertia relief, per-component breakdown, SVG plots and JSON. Contract schema 0.2 (additive): `spanwise` on mass items, `cm_ac` on surfaces.
- `alder report` also writes the run manifest (`alder_report_manifest.json`) next to the report and a LaTeX source (`--format tex`, figures via the `svg` package; not compiled in CI).
- `alder vn`: V-n diagram (manoeuvre and gust envelope) per 14 CFR Part 23 (23.333, 23.335, 23.337, 23.341) for every loading condition built from the mass items, with clause citations, governing points, SVG plots and JSON output. ISA atmosphere and unit conversions.
- Comprehensive README with badges and a project status and schedule section that a workflow regenerates hourly from the GitHub milestones, issues and `docs/roadmap.toml` (`scripts/readme_status.py`).
- Optional StokesFOAM importer: `alder import stokesfoam <export> --into <contract> -o <out>` adds sectional loads from a `stokesfoam-to-alder` export to `aero.sectional`, with self-consistency notes and `estimated` provenance for unconverged cases.
- Optional AVIDES importer: `alder import avides` reads AVIDES `solution.json` plus the project (and V-n JSON), or an `avides-to-alder` export, and writes a draft contract; missing fields are listed as gaps and closed with a `--supplement` file. Worked example and golden tests for `light_twin_far23` in `examples/avides/`.
- Technical report export: `alder report` writes a NASA-style technical report (introduction, governing equations with verification status, assumptions and limitations, inputs, certification basis, load cases, V-n, component shear/bending/torque, critical cases, FEA export references, traceability, open items) as PDF, HTML, Markdown, XLSX, CSV and JSON. New `alder-report` crate. `alder report` includes the V-n envelope (computed by `alder vn`) automatically; sections still without results say they are not computed, and an optional results file overrides.
- User guide (mdBook) and Gantt roadmap built from GitHub milestones and issues, deployed to GitHub Pages on every merge to main and refreshed hourly. ALDER is documented as standalone, with AVIDES and StokesFOAM imports optional.
- Project scaffold: Rust workspace (`alder-core`, `alder-cli`), CI, docs gate, brand assets.
- Native input contract v0.1 (TOML/JSON; an omitted `[frame]` defaults to the fixed axes) with validator, `alder validate`, and run manifest (input SHA-256, versions); synthetic example `examples/light_twin_far23.toml`. ALDER is standalone; AVIDES/StokesFOAM importers are optional adapters.
- Release workflow: bumping the version on `main` tags `vX.Y.Z` and publishes a GitHub release with Windows, macOS (Apple silicon and Intel) and Linux assets, checksums, and the CHANGELOG section as notes.
- Update check groundwork: `alder-core::update` (version comparison, release parsing, asset selection, WASM-safe) and `alder --check-update`.
- `alder new <file>` writes a commented starter contract; `alder schema` prints the contract's JSON Schema, generated from the Rust types.
- `alder tail` (14 CFR Part 23): horizontal tail balancing (23.421), checked manoeuvre (23.423(b)), gust (23.425) and unsymmetrical (23.427) loads, and vertical tail gust (23.443), per loading condition, with clauses from the printed pages. Lift slopes, downwash and inertias are estimated and flagged; 23.423(a), 23.441 and 23.445 are not modelled.
- `alder ground` (14 CFR Part 23): landing and ground loads per gear leg: level, tail-down, one-wheel, side load, braked roll and nose wheel conditions (23.473-23.499, Appendix C), read from the printed pages. The inertia load factor is an energy estimate (flagged) unless `--n-inertia` gives the drop-test value. Example `examples/light_twin_gear_far23.toml`.
- `alder engine` (14 CFR Part 23): engine mount torque cases (23.361, torque factors of 23.361(c)) and side load (23.363) per engine; gyroscopic (23.371), turbine malfunction and engine failure loads are listed as not modelled.
- Page-check records (`alder_core::verification`): the V-n equations in the report now name the document, pages and date they were checked against the printed regulation instead of printing "NOT verified"; equations without a recorded check still say so.
- `alder roll` (14 CFR 23.349(a)): unsymmetrical wing loads for condition A (100% airload on one side, 75% on the other; acrobatic 100%/60% in A and F), with each side's root loads and the net rolling moment and shear the fuselage must react.
- `alder flaps` (14 CFR 23.345): flaps-extended conditions per loading condition: VF minimum (1.4 VS, 1.8 VSF), n = 2.0 manoeuvre points and 25 ft/s gust points at VF.
- User-defined envelope (`cert_basis = "none"`): `alder vn` and `alder loads` take `--n-pos`, `--n-neg`, `--n-vd-neg`, `--ude-vc` and `--ude-vd` for requirements whose limits come from the airplane specification (for example military specifications), label every point `user-defined`, and cite no regulation. No contract change.
- README feature table and quickstart list the load commands (`vn`, `loads`, `tail`, `ground`, `engine`, `roll`, `flaps`).
- `alder import orion` replaces `alder import stokesfoam` (ORION was called StokesFOAM). The old word stays as a deprecated alias that prints a one-line notice. Exports with `producer.tool` `ORION` or `StokesFOAM` both import; golden examples for each in `examples/orion/` and `examples/stokesfoam/`. The Rust module is `import::orion` (`import::stokesfoam` is an alias).
- `alder fuselage`: fuselage shear, bending and torsion by station for the flight cases (wing reaction, tail load, mass-item inertia, with force and moment closure), the vertical-tail lateral cases (sway, yaw, roll free body), 23.365(d) pressure loads and 23.561(b) emergency-landing inertia loads per item, each with a per-component breakdown. 23.365 and 23.561 are page-checked in `alder_core::verification`. Part 25 gets the flight cases only. `examples/light_twin_gear_far23.toml` gains a `[fuselage]` section.
