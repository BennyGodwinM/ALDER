# Getting started

There are three ways to use ALDER:

- **In the browser**, with nothing to install: <https://bennygodwinm.github.io/ALDER/app/>. See
  [ALDER in the browser](web.md).
- **A release binary** for Windows, macOS or Linux from the
  [releases page](https://github.com/BennyGodwinM/ALDER/releases). On Windows, double-click
  `alder.exe` to open [the app](ui.md), or run it in a terminal for the commands.
- **From source**, which also has any work merged since the last release.

## Build and run

You need a stable [Rust toolchain](https://rustup.rs), 1.89 or newer.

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
[FEA export](fea.md); for the report, see [Technical report export](reports.md). To work in the app
instead, run `cargo run -p alder-cli -- ui examples/light_twin_far23.toml --open`
(see [The ALDER app](ui.md)).

## Releases

Each release is tagged, with binaries and notes on the
[releases page](https://github.com/BennyGodwinM/ALDER/releases). The app checks for new releases,
shows their notes and updates on accept (see [Update dialog](ui/update.md)); from the command line,
`alder --check-update` does the check.

## Reading this guide offline

The guide is an [mdBook](https://rust-lang.github.io/mdBook/) in `docs/`:

```sh
cargo install mdbook
mdbook serve docs --open
```
