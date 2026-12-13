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

## Releases

Each milestone ships a tagged release with binaries and notes on the
[releases page](https://github.com/BennyGodwinM/ALDER/releases). The app will check for new releases,
show their notes and update on accept (from M1).

## Reading this guide offline

The guide is an [mdBook](https://rust-lang.github.io/mdBook/) in `docs/`:

```sh
cargo install mdbook
mdbook serve docs --open
```
