<p align="center"><img src="docs/brand/alder-wordmark-light.svg" alt="ALDER" width="320"></p>

<p align="center">
<a href="https://github.com/BennyGodwinM/ALDER/actions/workflows/ci.yml"><img src="https://github.com/BennyGodwinM/ALDER/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
<a href="https://github.com/BennyGodwinM/ALDER/actions/workflows/pages.yml"><img src="https://github.com/BennyGodwinM/ALDER/actions/workflows/pages.yml/badge.svg?branch=main" alt="Docs"></a>
<a href="https://github.com/BennyGodwinM/ALDER/releases"><img src="https://img.shields.io/github/v/release/BennyGodwinM/ALDER?include_prereleases&label=release" alt="Release"></a>
<a href="LICENSE"><img src="https://img.shields.io/github/license/BennyGodwinM/ALDER" alt="License"></a>
<img src="https://img.shields.io/badge/rust-1.89%2B-orange" alt="MSRV 1.89">
</p>

# ALDER

**Airframe Loads, Design Envelopes and Reporting.** A workflow tool that turns an aircraft
definition and its aerodynamics into consistent, traceable structural loads for primary airframe
structure, and carries those loads on to FEA models and reports.

ALDER is **not a solver**. It wraps existing open-source tools. Its job is consistency and
traceability: every result records the inputs, tool versions and regulation clauses behind it.

- Guide: <https://bennygodwinm.github.io/ALDER/book/>
- Roadmap (Gantt, refreshed hourly): <https://bennygodwinm.github.io/ALDER/roadmap/>

## Project status and schedule

ALDER's latest release is **v0.2.0** (22 Dec 2026). It validates the input contract,
imports from AVIDES and ORION (and Nastran and MYSTRAN normal modes), computes the V-n envelope and
the wing, tail, fuselage, ground, engine, roll, flap, control surface and gust loads for 14 CFR Part
23 and Part 25, adds MIL-A-8861B/8863C/8866C/8870C and JSSG-2006 cases on a labelled user-defined
basis, estimates wing box margins, exports FEA load files (Nastran, OptiStruct, CalculiX, Abaqus,
ANSYS, CSV) and writes the technical report. Since 0.1.0 it also runs in the browser, has a gust
screen, more gust, ground, water and MIL cases and the EASA CS-23 and CS-25 bases. Several 0.1.0
results were wrong and are fixed in 0.2.0, so rerun earlier projects (see the
[CHANGELOG](CHANGELOG.md)).

**Not yet released:** `main` has further corrections and features that 0.2.0 does not have. Several of
them change results, some upwards: Mach-corrected lift slopes, extra wing, tail and MIL pitch and yaw
cases, flap design weight, and structural margin fixes. Check **Unreleased** in the
[CHANGELOG](CHANGELOG.md) before relying on 0.2.0 numbers. Version numbers follow releases, not milestones one for one: some later
milestone work is already in 0.2.0, and the M2 checks of the FEA files in commercial solvers are still
open. The chart below is built from the GitHub milestones and issues; the table under
"Features and load cases" says what is implemented, verified or planned.

<p align="center"><a href="https://bennygodwinm.github.io/ALDER/roadmap/"><img src="https://bennygodwinm.github.io/ALDER/roadmap/status.svg" alt="ALDER progress by milestone, with planned end dates. The roadmap page has the details." width="840"></a></p>

[Gantt roadmap](https://bennygodwinm.github.io/ALDER/roadmap/) · [Milestones](https://github.com/BennyGodwinM/ALDER/milestones) · [Open issues](https://github.com/BennyGodwinM/ALDER/issues) · [Releases](https://github.com/BennyGodwinM/ALDER/releases)

## What ALDER is, and is not

ALDER is **standalone**. Its native input is a plain TOML or JSON contract file that you can write
by hand, with `alder new` as a template. Nothing else is required.

Two sibling tools can feed it through **optional importers**:

| Tool | What it provides | Importer |
|---|---|---|
| [AVIDES](https://github.com/BennyGodwinM/AVIDES) (Aircraft Constraint Design) | sizing, configuration, masses and CG | `alder import avides` (available) |
| ORION (aerodynamics; formerly StokesFOAM) | forces, coefficients, sectional loads | `alder import orion` (available; `alder import stokesfoam` is a deprecated alias) |

An importer never invents a value. What the source cannot supply is reported as a gap, which you
close with a supplement file. After import, ALDER treats the result like a contract you wrote.

The data contract is also published separately in
[interface-contracts](https://github.com/BennyGodwinM/interface-contracts), with versioned
schemas and compatibility rules shared by ALDER, AVIDES and ORION.

## Features and load cases

Scope is **primary structure only** (secondary structure is downstream). Every aircraft category
that AVIDES covers is in scope. Work proceeds feature by feature, not category by category, and
loads are reported **per component**, not only as a total.

| Area | State |
|---|---|
| Input contract, validator, JSON/TOML, `alder new`, run manifest | Implemented (contract schema 0.43) |
| AVIDES and ORION importers | Implemented |
| V-n envelope (manoeuvre and gust): 14 CFR Part 23 and Part 25, and CS-23 and CS-25 (Part 25 gust is a preliminary rigid estimate, not 25.341), user-defined limits for military and special requirements, with clause citations | Implemented (`alder vn`) |
| Wing spanwise loads and root shear, bending moment and torque per critical case, including Part 25 cases | Implemented (`alder loads`) |
| Tail loads (Part 23: 23.421-23.445; Part 25: 25.331(a), (c), 25.351, 25.353, 25.427(b)), landing and ground loads (23.473-23.499, 25.473-25.499), engine mounts (23.361, 23.363), rolling conditions (23.349(a), aileron torsion 23.349(b)), flaps (23.345), asymmetric wing masses | Implemented (`alder tail`, `ground`, `engine`, `roll`, `flaps`; Part 25 discrete gust 25.341(a) and continuous turbulence 25.341(b) on a rigid airplane or with wing elastic modes, with indicial unsteady lift: `gust`, `turbulence`; lateral gust on the vertical tail: `gust --lateral`; the same analyses with speed brakes or spoilers extended, 25.373(a)) |
| Fuselage shear, bending and torsion by station with per-component breakdown, cabin pressure (23.365(d), 25.365(d)), emergency landing (23.561(b), 25.561) | Implemented (`alder fuselage`) |
| FEA export (`alder fea`): neutral nodal-load model for wing, horizontal tail and fuselage; Nastran BDF, CalculiX, Abaqus, ANSYS APDL | Implemented. Checked in open-source solvers (MYSTRAN, CalculiX within 1 %, Code_Aster). Not run in Abaqus or ANSYS: the Abaqus file is solved by CalculiX and the ANSYS file is read by Ansys's PyMAPDL library |
| Wing box section stresses and margins of safety from the critical-case loads, for a user-defined two-spar box and your allowables, clearly preliminary sizing | Implemented (`alder box`, contract 0.16) |
| Part 23 Appendix A simplified route (`alder appendix-a`, n3/n4 digitised from the charts); canard, tandem wing and flick manoeuvre loads from your data (`alder special`) | Implemented; spanwise distribution of the forward surface not computed |
| Control surface and system loads (`alder controls`) | Implemented, including flight-condition hinge moments from your derivatives, control system loads, secondary controls and tabs; tie-down point loads not modelled |
| Part 25 dynamic gust: flexible modes, continuous turbulence, lateral, round-the-clock, and mode import from Nastran F06 (`alder import modes`) | Implemented, including gust penetration delay, time-correlated loads, nacelle loads in six degrees of freedom with gyroscopic moments (`alder gust --nacelle`), downwash lag, fuselage pitch moment, and punch and OP2 mode import with a symmetric/antisymmetric split. Preliminary methods, not validated against published cases; MSC/NX Nastran files are unverified |
| MIL requirements as user-defined, labelled cases: MIL-A-8861B(AS) (`--mil-class`, `pitch`, `mil-translate`, `yaw`, `oei`, `spin`), MIL-A-8863C(AS) (`mil-ground`, `mil-gear`, `mil-landing`), MIL-A-8870C(AS) and MIL-A-8866C(AS) records (`mil-check`) and the MIL-A-8866C fatigue usage spectrum (`mil-spectrum`) and damage tolerance crack growth (`mil-crack`), further clauses (`mil-deck`, `mil-ski`, `mil-barricade`, `mil-drop`, `mil-retract`, `mil-hook`, `mil-bumper`, `mil-exposure`, `mil-sonic`, `mil-divergence`, `mil-stores`), MIL-A-8860B(AS) design weights and strength rules (`mil-general`), MIL-A-8865B(AS) miscellaneous loads (`mil-misc`), JSSG-2006 blanks (`jssg`), MIL-A-8867C(AS) with Amendment 1 ground test programme and result checks (`mil-test`) | Implemented, Navy versions, partly estimates; each command states what it does not model. ASTM F3116/F3114 are not started (program-specific; companies add them as plugins) |
| Seaplane and amphibian water loads (`alder water`): 23.521-23.537 with Appendix I, 25.521-25.537 with Appendix B, from your hull and float geometry | Implemented |
| Local app (`alder ui`): project editor, import (AVIDES, ORION, mass item list, Nastran normal modes), V-n, load cases, analyses (every load command), MIL tab (every MIL-A-886x and JSSG command), margins, spanwise, gust, report and FEA export, traceability, plugins, in-app update | Implemented |
| The same app in the browser (WebAssembly, no server): <https://bennygodwinm.github.io/ALDER/app/> | Implemented. Not verified on real iPad or Safari hardware |
| Detailed weight and balance (`alder wb`): loadings, weight and CG envelope with limit load cases, inertias, mass distributions | Implemented; it has a Weight screen in the app; lateral CG limits and tank geometry are not covered |
| Technical report export (`alder report`): PDF, HTML, Markdown, XLSX, CSV, JSON, LaTeX | Implemented |
| Company and program design-spec plugins (`alder plugin`) | Implemented: signing, trust store, load cases, factors, checks, WebAssembly compute with an approval step, and the plugin manager in `alder ui` |

Staging and dates are on the [roadmap](https://bennygodwinm.github.io/ALDER/roadmap/).

## Install

Tagged releases carry binaries for Windows, macOS (Apple silicon and Intel) and Linux, with
checksums, on the [releases page](https://github.com/BennyGodwinM/ALDER/releases). The latest
release is 0.2.0. The binaries are not code signed, so Windows and macOS warn on first run. To build from source with a stable
[Rust toolchain](https://rustup.rs) (1.89 or newer):

```sh
git clone https://github.com/BennyGodwinM/ALDER
cd ALDER
cargo install --path crates/alder-cli     # installs `alder`
alder --version
```

The app checks for new releases (`alder --check-update`), shows the release notes and updates when
you accept. See [docs/releases-and-updates.md](docs/releases-and-updates.md).

### Platforms

Windows, macOS and Linux (CI-tested on all three) and the browser (WebAssembly). Windows and web are
the current focus; iPad and macOS app checks are tracked for later.

## Quickstart

```sh
# 1. Check a contract. Errors name the field and the action to take; exit code 1 if invalid.
alder validate examples/light_twin_far23.toml --manifest manifest.json

# 2. Or import from AVIDES, then close the reported gaps with a supplement
alder import avides --project examples/avides/light_twin_far23.project.toml \
      --solution examples/avides/light_twin_far23.solution.json \
      --vn examples/avides/light_twin_far23.vn.json \
      --supplement examples/avides/light_twin_far23.supplement.toml -o contract.toml
alder validate contract.toml

# 3. Add ORION sectional loads to an existing contract
alder import stokesfoam <export.toml|.json> --into contract.toml -o contract_with_aero.toml

# 4. Loads (Part 23 examples; transport_far25.toml for Part 25)
alder vn examples/light_twin_far23.toml --svg out/
alder loads examples/light_twin_far23.toml
alder box examples/light_twin_wing_box.toml   # preliminary wing box margins
alder tail examples/light_twin_far23.toml
alder ground examples/light_twin_gear_far23.toml
alder roll examples/light_twin_far23.toml --aileron 0.6:0.95:15
alder fuselage examples/light_twin_gear_far23.toml
alder ground examples/transport_far25.toml   # Part 25 gear
```

```sh
# 5. FEA load files, the technical report and the local app
alder ui examples/light_twin_far23.toml --open
alder fea examples/light_twin_far23.toml --out fea/ --format all --check-model
alder report examples/light_twin_far23.toml --out report/
```

The commands above also run from a source build. The [open issues](https://github.com/BennyGodwinM/ALDER/issues) track what remains.

Exit codes: 0 success, 1 operational failure or invalid contract, 2 invalid invocation. Output meant
for parsing goes to stdout; diagnostics go to stderr. The example aircraft are synthetic.

## Export formats

`alder fea` writes Nastran BDF, CalculiX `.inp`, Abaqus `.inp` and ANSYS APDL from the neutral
nodal-load model. `alder report` writes PDF, HTML, Markdown, XLSX, CSV, JSON and LaTeX. See the
[FEA export](https://bennygodwinm.github.io/ALDER/book/fea.html) page for what has and has not been run
in a solver.

## Architecture

```
crates/alder-core   data contract, validation, importers, run manifest, update check (WASM-safe)
crates/alder-fea    nodal-load model and FEA writers (Nastran, CalculiX, Abaqus, ANSYS) with structural checks
crates/alder-report technical report model and PDF, HTML, XLSX and Markdown renderers
crates/alder-plugin company design-spec plugins (envelopes, factors, signing)
crates/alder-ui     the app behind `alder ui` (screens, plugin manager, in-app update)
crates/alder-web    the app compiled to WebAssembly for the browser build
crates/alder-cli    the `alder` command line
docs/               user guide (mdBook), roadmap data, brand assets
examples/           synthetic aircraft and importer fixtures with golden tests
scripts/            site build, roadmap and status image, release notes
```

The same `alder-core` library backs the command line, the desktop app and the browser build, so they
produce the same numbers.

## Quality and traceability

- **Run manifest.** Each run records the SHA-256 of the input, the schema version and the tool
  versions, so a result can be reproduced and audited.
- **Clause citations.** Every load case and result carries the regulation clause it comes from.
- **Named, actionable errors.** The validator says which field is wrong and what to do.
- **Never invent data.** Importers list gaps rather than guess. Digitised or estimated values are labelled.
- **Tests.** Unit and golden tests run on Windows, macOS and Linux; rustfmt, clippy (warnings as
  errors), an MSRV build, a docs gate and a CHANGELOG gate must all pass before merging to `main`.
- **Verification.** Equations are checked against the source regulation pages, not OCR text.

## Contributing

Work is tracked as GitHub issues under milestones. Pull requests are small, target `main`, and are merged
with a merge commit once CI is green. Every behaviour change adds a line under **Unreleased** in
[CHANGELOG.md](CHANGELOG.md), and every code change updates `docs/` (or carries the `docs-none`
label). Before pushing, run:

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

## Releases

Versions follow [Semantic Versioning](https://semver.org/) and started from the milestones (M1 shipped
0.1.0). Bumping the version on `main` tags the release and publishes binaries and notes
taken from the CHANGELOG. See [RELEASING.md](RELEASING.md).

## Keeping this README current

The status chart near the top is `status.svg`, written by `scripts/roadmap.py` each time the Pages
workflow runs (on every merge to `main` and hourly; GitHub may delay scheduled runs). It uses the same
milestone dates (`docs/roadmap.toml`) and GitHub issues as the Gantt roadmap, so no commit is needed to
keep it current. Edit the rest of this file by hand in pull requests.

## License

MIT. See [LICENSE](LICENSE).
