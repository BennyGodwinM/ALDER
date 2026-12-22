# Plugin system: design

> **Status: design approved; implementation in progress.** Decisions: unsigned plugins are
> allowed with a warning (an organisation policy can refuse them); plugins add alongside built-in
> factors and never override them; WebAssembly compute comes after Tiers 1 and 2 (now built).
> Done: PR 2 (`alder plugin new`, `alder plugin validate`), PR 3 (expression language with unit checking; golden tests are evaluated by `validate`), PR 4 (envelopes drive `alder vn` and `alder loads`, `[[plugins]]` pin, contract 0.11; the lock file is the pin in the contract), PR 5 (reports and the run manifest list the plugins used; plugin load cases and factors are still to do), PR 6 (`alder plugin test`, `pack`, `install`), PR 7 (plugin load cases force their envelope point into the critical set; the `ultimate` factor applies). PR 8 (ed25519 signing, `alder plugin keygen`, trust store with `require_signed` policy, trust shown in reports). PR 9 (every factor is a name `factor_<id>` in checks and golden tests; `ultimate` is range-checked; reports list factors and checks with their use in the run). Other factors never change loads; fitting, joint, attachment, bearing and company-wide factors raise the box margins (highest only, 25.619), the rest are recorded. PR 10 (Tier 3 WebAssembly `compute`: wasmi, approval per version and hash, `alder plugin approve`). PR 11 (the approval step in the plugin manager). The plan is complete.

## Why

ALDER ships a core built only on public regulations and standards (14 CFR Parts 23 and 25 today;
CS-23/25 and ASTM F3116 as sources arrive). Programs add requirements the core cannot and should
not contain: ASTM F44 tailoring, a company design manual, a customer's MIL tailoring, a safety
factor policy, a program-specific envelope. A **plugin** lets a company add these to ALDER
without forking it, without sending proprietary content anywhere, and with every plugin-derived
number marked as such in the report.

## Principles

1. **Core stays public and verified.** Plugin content is never presented as ALDER-verified.
   Reports say which plugin, which version and which content hash produced each number.
2. **Data first, code last.** Most company rules are tables, factors, limits and inequalities.
   Those need no code. Code is an escape hatch, sandboxed.
3. **Same behaviour on every platform.** Windows, Mac, iPad and web load the same package and get
   the same numbers. iPadOS forbids downloaded native code and JIT, so native plugins are out.
4. **Everything cited.** A plugin cannot add a clause, factor or check without a citation string.
   The validator refuses it.
5. **Offline and private.** Plugins live on the user's machine (or their organisation's share).
   ALDER never uploads one.
6. **Standalone.** A plugin needs only the ALDER contract, not AVIDES or ORION.

## What a plugin can declare

| Kind | What it adds | Example |
|---|---|---|
| `standard` | Identity of the document: id, title, issuer, revision, date, licence note | "EX-STR-001 rev C" |
| `clause` | A numbered requirement with citation text and an optional page reference | "§4.2.1 Limit manoeuvre factor" |
| `parameter` | A named, unit-typed value, with a default, range and clause | `n_pos_limit = 5.5` |
| `factor` | Safety/fitting/special factors, by load class | ultimate factor 1.5, fitting 1.15 |
| `envelope` | V-n limits (formula or table), as an alternative to the built-in Part 23/25 sets | maneuver and gust lines for a program |
| `loadcase` | A named case: condition, speed, n, flap/gear state, which component loads to compute | "Pull-up at VA, MTOW" |
| `check` | An inequality on a result, with a message and clause | `vc_eas >= 1.2 * vs1 * sqrt(n_pos)` |
| `compute` | (Tier 3) A sandboxed module for algorithms that cannot be written as an expression | company gust alleviation |

## Three tiers

**Tier 1, declarative (TOML).** Everything above except `compute`. Safe by construction. This
covers nearly all tailoring.

**Tier 2, expressions.** Values, limits and checks may be an expression in a small pure language:
numbers with units, `+ - * / ^`, comparison, `min max abs sqrt interp(table, x) if(cond,a,b)`,
and named inputs. No loops, no recursion, no I/O, no strings beyond messages. Evaluation is
total (it always terminates) and unit-checked, so a plugin cannot silently mix pounds and
kilograms. Inputs are a fixed list (`mtow_kg`, `wing_area_m2`, `vs1_eas_ms`, `cl_alpha_per_rad`,
`n_pos`, ...) documented in the author guide and generated from the contract.

**Tier 3, WebAssembly `compute`.** A pure function, JSON in, JSON out, no host calls, a fuel
(instruction) limit and a memory cap. Runs with an interpreter (wasmi) on desktop and iPad,
natively in the browser on web. Optional, needs `[compute]` in the manifest, shows a stronger
trust prompt. Authors compile from Rust, C, AssemblyScript or anything that targets
`wasm32-unknown-unknown`.

## Package format

A plugin is a folder or a single `.alderplugin` file (a zip of the folder, no executables).

```text
example-spec/
  plugin.toml        manifest (identity, version, compatibility, content list)
  data/              standards, clauses, parameters, factors, envelopes, loadcases, checks (TOML)
  tests/             golden cases: input contract fragment + expected values (required to publish)
  compute/           optional .wasm modules plus their source reference
  README.md          what it covers, what it does not
  LICENSE            terms; proprietary is fine, ALDER never copies the content
```

Manifest sketch (full schema in the author guide):

```toml
[plugin]
id = "com.example.str-001"          # reverse-DNS, globally unique
name = "Example Aerospace structural requirements"
version = "1.2.0"                    # semver of the plugin content
alder_plugin_api = "1"               # plugin API major version it was written for
requires_contract = ">=0.10"         # contract versions it understands
license = "proprietary"

[provenance]
author = "Example Aerospace structures group"
source_documents = ["EX-STR-001 rev C"]
```

## How it fits the existing ALDER modules

| Existing module | Plugin touch point |
|---|---|
| `contract` | `cert_basis` gains a `plugin` variant plus `plugin_id` and `plugin_version`; project lists `[[plugins]]`. One additive contract bump, requested through the contracts session. |
| `vn`, `vn25`, `vn_user` | `vn_user` already takes user-defined limits and labels them. A plugin `envelope` is the same shape, with clause text and parameters supplied by the plugin instead of CLI flags. Built-in sets are unchanged. |
| `loading` / load cases | `loadcase` entries feed the same condition list that `wing`, `tail`, `fuselage`, `ground`, `engine`, `roll`, `flaps` already consume. Plugin cases are tagged `source = plugin:<id>`. |
| `verification` | The registry maps clauses to printed-page checks. Plugin clauses return `Verification::plugin(id, version, hash)`, never a page check; reports print "declared by plugin, not verified by ALDER". |
| `manifest` | The run manifest records every plugin id, version and sha256, so a result is reproducible and an altered plugin is detected. `alder.lock` pins them per project. |
| `alder-report` | `adapt` already attaches clauses to cases. Plugin clauses appear in the same tables, with a "Plugins used" section (id, version, hash, issuer, licence) and a note on every plugin-derived table. |
| `alder-fea` | Load cases exported to FEA keep their plugin source in the case comment/title. |
| `alder-cli` | New `alder plugin` subcommands (below). |

## Lifecycle

**Authoring:** `alder plugin new <id>` scaffolds the folder. `alder plugin validate <dir>` checks
schema, citations, units, expression types, name collisions and that every `check` and `parameter`
has a test. `alder plugin test <dir>` runs `tests/` and prints pass/fail with the values.
`alder plugin pack <dir>` produces the `.alderplugin` with a content hash (and a detached ed25519
signature if the author supplies a key).

**Installing:** `alder plugin install <file|dir>`, or import in the UI. Search path, first match
wins: project `plugins/`, user plugin folder, organisation folder (set in a policy file).
iPad: Files app and iCloud import (stored in the app container). Web: upload into the browser
store (IndexedDB), never sent to a server.

**Using:** the project names plugins; `alder.lock` pins exact version and hash. Opening a project
whose pinned plugin is missing or has a different hash gives an error naming the plugin and the
fix. Upgrading is explicit (`alder plugin update`), shows a diff of clauses and values, and
re-runs the plugin's tests.

**Trust:** three levels shown in the UI and the report.
* *Built-in*: shipped with ALDER, page-checked where the registry says so.
* *Signed by a key the user or organisation trusts*: author identified.
* *Unsigned*: allowed, with a visible banner. Tier 3 `compute` always asks for explicit approval
  once per plugin version and hash.

**Versioning:** plugin content uses semver (a changed number or clause is at least minor, a
removed or renamed id is major). ALDER's plugin API has its own major version; a plugin written for
API 1 keeps loading in every 1.x ALDER. An ALDER that cannot satisfy `requires_contract` refuses
the plugin and says what to upgrade.

## Validation rules (the validator enforces these)

1. Every clause, parameter, factor, check and loadcase has a non-empty `cite`.
2. Ids unique within the plugin, and namespaced as `plugin-id/local-id` when referenced.
3. Every value has a unit, and every expression type-checks to the unit it must produce.
4. No parameter default outside its declared range.
5. Every `check` has at least one golden test where it passes and one where it fails.
6. A plugin may not redefine a built-in clause id (it may add alongside it). It cannot mark itself
   as verified.
7. Manifest compatibility fields present and parseable. Package contains no executables except
   declared `.wasm`.
8. Size caps (package, expression depth, wasm memory and fuel) so a bad plugin cannot freeze the app.

## Traceability in reports

* Each plugin-derived load case row shows `plugin com.example.str-001 1.2.0 §4.2.1`.
* A "Plugins used" table: id, version, sha256, issuer, source documents, trust level, licence.
* A fixed statement: "Requirements from plugins are declared by their author and have not been
  verified by ALDER."
* Checks that fail are listed with the plugin's own message and clause, never softened.
* The manifest carries the same facts in machine-readable form, so a reviewer can re-run the exact
  combination.

## Platform notes

| Platform | Plugin location | Tier 3 runtime | Notes |
|---|---|---|---|
| Windows, Mac | project, user, organisation folders | wasmi (in core) | Full CLI and UI |
| iPad | app container, Files and iCloud import | wasmi (interpreter, no JIT) | Same results as desktop; UI per mockup |
| Web | browser store (IndexedDB), uploaded locally | browser WebAssembly | Nothing leaves the browser |

All tiers use the same evaluator in `alder-core`, so results are bit-identical across platforms
for Tier 1 and 2. Tier 3 uses deterministic WebAssembly (no floating-point nondeterminism
beyond what the spec allows; NaN canonicalisation checked in tests).

## Security

Plugins are untrusted input. Tier 1 and 2 are parsed and evaluated with hard limits (expression
nodes, table sizes, string lengths). Tier 3 has no imports, so it cannot read files or the
network, and has fuel and memory caps. Package extraction rejects path traversal and symlinks.
Hashes are SHA-256 over a canonical content listing. ALDER never executes anything from a plugin
other than the declared wasm.

## Delivery plan (small PRs)

| PR | Content |
|---|---|
| 1 | This design, author guide and example plugin files (docs and examples only) |
| 2 | `alder-plugin` crate: manifest and data schema, loader, `alder plugin validate / new` |
| 3 | Expression language: parser, unit check, evaluator, tests |
| 4 | Envelope and loadcase plugins wired into `vn` and `loads`; `[[plugins]]` and lock file; contract bump |
| 5 | Factors and checks; report "Plugins used" section; manifest hashes |
| 6 | `alder plugin test / pack / install / update`; signing |
| 7 | Tier 3 wasm `compute` |
| 8 | UI plugin manager (after mockup approval), iPad and web storage |

## Open questions for Benny

1. Is unsigned allowed by default, or should organisations be able to set a policy that refuses it?
2. Should plugin content be allowed to override a built-in factor (for example a stricter limit
   factor), or only add alongside? The design says add alongside, with a check that can fail.
3. Is Tier 3 (wasm) wanted in the first release, or after Tiers 1 and 2 have been used on a real
   program?
