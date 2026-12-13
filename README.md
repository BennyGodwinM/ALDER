<p align="center"><img src="docs/brand/alder-wordmark-light.svg" alt="ALDER" width="320"></p>

# ALDER

**Airframe Loads, Design Envelopes and Reporting.** A workflow tool that turns an aircraft
definition (hand-written, or imported from [AVIDES](https://github.com/BennyGodwinM/AVIDES)) and aerodynamics (hand-entered, from
[StokesFOAM](https://github.com/BennyGodwinM/StokesFOAM) or other open-source tools) into
consistent, traceable structural loads for primary airframe structure.

ALDER is standalone: its native input is a plain TOML or JSON contract file you can write by hand.
AVIDES and StokesFOAM are supported through optional importers, never required.

ALDER is not a solver. It wraps existing open-source tools, records every input, tool version and
regulation clause behind each result, and exports to FEA formats.

**Status: pre-alpha (M0, data contract).** Scope and roadmap: see `docs/` and the GitHub milestones.

Docs: <https://bennygodwinm.github.io/alder/> · Roadmap: <https://bennygodwinm.github.io/alder/roadmap/>

## Use

    cargo run -p alder-cli -- validate examples/light_twin_far23.toml

## Layout

    crates/alder-core   data contract, load cases, distribution, margins, run manifest
    crates/alder-cli    `alder` command line
    docs/               user guide and brand assets

MIT licensed. See [CHANGELOG.md](CHANGELOG.md) and [RELEASING.md](RELEASING.md).
