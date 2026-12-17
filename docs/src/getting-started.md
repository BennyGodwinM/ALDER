# Getting started

ALDER is pre-alpha. Today the repository contains the Rust workspace and the `alder` command line,
which prints its version and nothing else yet.

## Build and run

You need a recent stable [Rust toolchain](https://rustup.rs).

```sh
git clone https://github.com/BennyGodwinM/ALDER
cd ALDER
cargo run -p alder-cli -- --version
```

## First run

The examples are synthetic aircraft. Run them from the repository root:

```sh
cargo run -p alder-cli -- validate examples/light_twin_far23.toml
cargo run -p alder-cli -- vn examples/light_twin_far23.toml --svg out/
cargo run -p alder-cli -- loads examples/light_twin_far23.toml
cargo run -p alder-cli -- report examples/light_twin_far23.toml --out report/
```

`alder --help` lists every command. Write your own aircraft with `alder new my_aircraft.toml`; see
[Data contract](concepts/data-contract.md). To turn the loads into FEA input, see
[FEA export](fea.md); for the report, see [Technical report export](reports.md).

## Releases

Each milestone ships a tagged release with binaries and notes on the
[releases page](https://github.com/BennyGodwinM/ALDER/releases). The app will check for new releases,
show their notes and update on accept (the check logic exists as `alder --check-update`; the in-app flow is planned).

## Reading this guide offline

The guide is an [mdBook](https://rust-lang.github.io/mdBook/) in `docs/`:

```sh
cargo install mdbook
mdbook serve docs --open
```
