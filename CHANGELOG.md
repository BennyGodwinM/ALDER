# Changelog

All notable changes are recorded here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/) and map to the GitHub milestones in
[RELEASING.md](RELEASING.md). Every pull request that changes behaviour a user can see adds a line
under **Unreleased**.

## [Unreleased]

### Added
- Project scaffold: Rust workspace (`alder-core`, `alder-cli`), CI, docs gate, brand assets.
- Native input contract v0.1 (TOML/JSON) with validator, `alder validate`, and run manifest (input SHA-256, versions); synthetic example `examples/light_twin_far23.toml`. ALDER is standalone; AVIDES/StokesFOAM importers are optional adapters.
