# Changelog

All notable changes are recorded here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/) and map to the GitHub milestones in
[RELEASING.md](RELEASING.md). Every pull request that changes behaviour a user can see adds a line
under **Unreleased**.

## [Unreleased]

### Added
- `alder-core` generates the contract JSON Schema (schemars). A vendored copy of the schema, version and golden examples lives in `contracts/alder-contract/`; tests keep it equal to the types, and CI compares it with the released copy in the interface-contracts repository. ALDER never fetches the schema at run time.
- User guide (mdBook) and Gantt roadmap built from GitHub milestones and issues, deployed to GitHub Pages on every merge to main and refreshed hourly. ALDER is documented as standalone, with AVIDES and StokesFOAM imports optional.
- Project scaffold: Rust workspace (`alder-core`, `alder-cli`), CI, docs gate, brand assets.
- Native input contract v0.1 (TOML/JSON; an omitted `[frame]` defaults to the fixed axes) with validator, `alder validate`, and run manifest (input SHA-256, versions); synthetic example `examples/light_twin_far23.toml`. ALDER is standalone; AVIDES/StokesFOAM importers are optional adapters.
- Release workflow: bumping the version on `main` tags `vX.Y.Z` and publishes a GitHub release with Windows, macOS (Apple silicon and Intel) and Linux assets, checksums, and the CHANGELOG section as notes.
- Update check groundwork: `alder-core::update` (version comparison, release parsing, asset selection, WASM-safe) and `alder --check-update`.
