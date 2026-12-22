# Plugin author guide

> **Status: partly implemented.** `alder plugin new` and `alder plugin validate` work today
> (schema, citations, ids, ranges, load case references, expression parsing and unit checks,
> golden tests evaluated, compatibility, content hash), and `alder vn` / `alder loads` use a
> plugin envelope (`cert_basis = "plugin"`). Reports carry a "Plugins used" table (id, version, hash, source documents, trust, licence)
> and the not-verified statement. `alder plugin test`, `pack` and `install` work. Plugin load cases and the `ultimate` factor take effect in runs. Every factor is available to checks as `factor_<id>`, and reports list each factor and check with what the run did with it. Signing and trust work. Compute modules (WebAssembly, section 10) work. See [the design](design.md).
> The worked example in `examples/plugins/example-spec/` passes the validator. The
> example is **fictional**: the standard "EX-STR-001" and its numbers do not exist.

You do not need to program to write a plugin. If your requirement is a table, a factor or an
inequality, it is a data file.

## 1. Start

    alder plugin new com.mycompany.str-001

This creates the folder layout. Use a reverse-DNS id you control. The id never changes; the
version does.

## 2. Say what the standard is

`data/standard.toml` names the document and lists its clauses. Every clause has an `id` and a
`cite` (document, revision, section, and page if you have it). The citation is what a reviewer
reads in the report, so write it as a reviewer would look it up.

## 3. Add parameters

A parameter is a named value with a unit, default, allowed range and clause. Users can override
it in their project (`[plugin_params."com.mycompany.str-001"]`) within the range, and the
override is recorded in the report.

## 4. Add factors, envelopes, load cases

* **Factors:** value, what they apply to (`all`, `fittings`, `castings`, ...), clause.
* **Envelopes:** limit load factors and gust velocities as numbers or expressions of parameters
  and aircraft inputs. Same shape as ALDER's built-in user-defined envelope.
* **Load cases:** a name, the envelope point or condition, and which outputs to compute
  (`wing_root`, `tail`, `fuselage`, `ground`, `engine`, `roll`, `flaps`). ALDER computes the
  loads; the plugin only chooses and labels the cases.

Two things take effect in a run today. A load case names an envelope point (`envelope.<id>:<point>`,
points A, D, G, F, E, C+, C-, D+, D-): that point is forced into the critical cases, with the case
name and citation. A factor with id `ultimate` becomes the ultimate factor on limit loads, unless
the contract sets its own `[structure].ultimate_factor` different from the 1.5 default (the
contract wins, with a warning). It must be 1.0 or more and apply to `all`.

**Special factors** (14 CFR 23.619 and 25.619) with `applies_to` of `fittings`, `joints`,
`attachments`, `bearings` or `all` raise the box margins (`alder box` for the wing, tail boxes and
fuselage, the report's margin sections and the Margins screen):

* `fittings`, `joints` and `attachments` apply to every check of the joints in a wing or tail box, in
  place of the built-in 1.15 fitting factor when higher;
* `bearings` applies to the bearing checks of those joints;
* `all` applies to every check of every box, the fuselage included.

As the regulations require, a check takes the **highest** factor that applies to it, not the
product, and a factor never lowers a built-in one. Loads are not changed, only the stresses the
margins compare with the allowables, and the output names the plugin and clause.

`castings`, `control_systems`, `pressurised_structure` and a class of your own are **recorded, not
applied**: ALDER does not know which of your parts they belong to. Every factor appears in the
report's "Plugin factors" table with its clause, citation and what the run did with it, and is a
name in expressions, so a check can enforce it. Inside an expression a factor is `factor_<id>` and
is a plain number. Factor ids therefore use lower-case letters, digits and `_`. A `fitting` factor
is `factor_fitting`.

`applies_to` is one of `all`, `fittings`, `castings`, `bearings`, `joints`, `attachments`,
`control_systems`, `pressurised_structure`. A class of your own is allowed and gives a warning.

## 5. Add checks

A check is an expression that must be true, with a message that names the problem and the fix:

```toml
[[check]]
id = "vc-margin"
clause = "4.3"
cite = "EX-STR-001 rev A, section 4.3"
expr = "vc_eas_ms >= 1.25 * vs1_eas_ms * sqrt(n_pos)"
message = "VC must be at least 1.25 times ... Raise VC or lower n_pos."
```

A check can use a factor, for example `factor_fitting >= 1.15`. The report lists every check with
its result (pass, fail or not evaluated). A failed check is an error in the run; a check that needs an
input the contract lacks is a warning, never a silent pass.

## 6. Expressions

Numbers, optionally with a unit in brackets (`50[ft/s]`), `+ - * / ^`, `< <= > >= == !=`,
`and or not`, `min(a,b) max(a,b) abs sqrt`, `if(cond, a, b)` and
`interp(x, x0, y0, x1, y1, ...)` (piecewise linear, flat outside the table, x increasing).
Names are the plugin's parameters and these aircraft inputs: `mtow_kg`, `wing_area_m2`,
`wing_span_m`, `vc_eas_ms`, `vd_eas_ms`, `vs1_eas_ms` (at maximum take-off mass, from the
clean maximum lift coefficient), `cl_max_clean`, `cl_alpha_per_rad`. An input the contract cannot
supply (for example `vs1_eas_ms` without `[aero]`) is reported when an expression needs it. Units known: `m km ft in kg lb slug s N lbf Pa psf kt deg rad 1`
and products such as `m/s`, `kg*m/s^2`, `m^2`.

Every name has a unit and the validator checks it: you cannot add kilograms to metres per
second, compare a speed with a bare number (write `70[m/s]`), or give an envelope velocity as a
plain number. A value with a unit can only be raised to a whole number written in the
expression (`a^2`), or square-rooted when the exponents allow it. Division by zero, a negative
square root and results that are not finite are errors, never silent. No loops, no files, no
network. An expression is at most 2000 characters and 32 levels deep.

## 7. Test

Every check needs one passing and one failing case in `tests/` (see the example). Each test gives input values in the unit of the name (aircraft inputs, parameters and factors written `factor_<id>`; parameters and factors left out take their declared value), and the validator evaluates the check and fails if the result differs from `expect`. Run:

    alder plugin validate .
    alder plugin test .          # prints every golden test: ok / FAIL

## 8. Package and share

    alder plugin pack . --out dist    # dist/com.mycompany.str-001-1.0.0.alderplugin

`pack` refuses a plugin that does not validate, writes the same bytes every time, and prints the
content sha256 to pin in projects. Share the file inside your company.

**Signing (optional).** Create a key pair once, then sign when you pack:

    alder plugin keygen mycompany          # mycompany.key (SECRET, keep private) and mycompany.pub
    alder plugin pack . --out dist --key mycompany.key --signer "My Company structures"

The signature covers the plugin id, version and content hash, so changing any file afterwards
invalidates it. A colleague (or the organisation) says which keys they trust in
`~/.alder/trusted_keys.toml` (or the file named by `ALDER_TRUSTED_KEYS`):

```toml
require_signed = false        # true: refuse plugins not signed by a trusted key
[[key]]
name = "My Company"
public_key = "<contents of mycompany.pub>"
```

Reports and `alder plugin validate` show one of: `unsigned`, `signed by X (key not trusted)`,
`signed by X (trusted)`. An invalid signature is always refused. Unsigned and untrusted plugins run
with a warning unless `require_signed = true`. A signature shows who made the plugin and that it
is unchanged; it does not make its content correct.

A colleague installs the package:

    alder plugin install com.mycompany.str-001-1.0.0.alderplugin   # into ~/.alder/plugins
    alder plugin install file.alderplugin --to <folder>             # or a project/organisation folder

`install` treats the package as untrusted: it limits size and file count, rejects paths that
leave the folder and links, validates the plugin before putting it in place, and never replaces
an installed version. The plugin manager on desktop, iPad and web will do the same. 
## 8b. Use it in a project

In the contract, set `cert_basis = "plugin"` and pin the plugin:

```toml
[[plugins]]
id = "com.mycompany.str-001"
version = "1.0.0"
sha256 = "..."          # optional, printed by 'alder plugin validate'
envelope = "manoeuvre-gust"
[plugins.params]
n_pos = 6.0              # override within the plugin's allowed range
```

`alder vn` and `alder loads` then use the plugin's envelope. See
`examples/plugin_light_twin.toml`. ALDER looks for the plugin in `<contract folder>/plugins`,
then in the folders of `ALDER_PLUGIN_PATH`, then `~/.alder/plugins`. A plugin that does not
validate, or whose hash differs from the pin, is refused. Plugin checks that fail are errors.

## 9. Versioning

Bump the **patch** for a wording fix, the **minor** for a changed or added value, the **major**
for a removed or renamed id. Projects pin the exact version and hash, so an update never changes
an existing report silently; users upgrade on purpose and see a diff.

## 10. When expressions are not enough

A `compute` module is a WebAssembly function: JSON in, JSON out, no I/O. Declare it in
`plugin.toml`:

```toml
[[compute]]
id = "vc_floor"                      # lower-case letters, digits, _
module = "compute/vc_min.wasm"       # at most 1 MB
source = "compute/vc_min.wat"        # kept in the package so it can be audited (warning if absent)
clause = "4.3"
cite = "EX-STR-002 rev A, section 4.3"
inputs = ["mtow_kg", "wing_area_m2"] # aircraft inputs or your parameters
outputs = [{ id = "vc_min_ms", unit = "m/s" }]
fuel = 5000000                       # optional instruction budget per call (default 5 million, max 100 million)
memory_kib = 4096                    # optional memory cap (default 4096, max 65536)
```

**ABI.** The module imports nothing (a module with an import is refused) and exports:

* `memory`
* `alloc(len: i32) -> i32`, which returns where ALDER may write `len` bytes
* `compute(ptr: i32, len: i32) -> i64`, which returns `(out_ptr << 32) | out_len`

ALDER writes UTF-8 JSON `{"inputs": {"mtow_kg": 2000.0, ...}}` (SI base units: kg, m, s, Pa, rad)
and reads back `{"outputs": {"vc_min_ms": 60.0}}`. Every declared output must be a finite number
in SI base units; ALDER attaches the declared unit, so the unit check still works. Each call
starts a fresh instance, so the answer depends only on the inputs. Build for
`wasm32-unknown-unknown` from Rust, C or AssemblyScript, or write WAT; keep the source.

The outputs are the names `compute_<id>_<output>` (for example `compute_vc_floor_vc_min_ms`) in
checks and golden tests. Golden tests run your module without any approval, because the sandbox
can do nothing but compute.

**Approval.** A run refuses a plugin with compute modules until the user has approved that exact
plugin id, version and content hash: `alder plugin approve <folder>` shows the module, source
file, inputs, outputs and limits, and approves with `--yes`; `alder plugin revoke <folder>`
withdraws it. Approvals are kept in `~/.alder/approved_compute.toml` (or the file named by
`ALDER_APPROVALS`). Changing anything in the plugin, the module included, needs a new approval.
Signing does not replace approval.

**Writing a module in Rust.** `examples/plugins/example-rust` is a complete fictional plugin whose
module is one Rust file with no dependencies, `compute/gust.rs`: it integrates the response of the
aircraft to a one-minus-cosine gust, a loop that no expression can do, and a check compares the
result with the limit load factor. Build it with:

```text
rustup target add wasm32-unknown-unknown
rustc --edition 2021 --target wasm32-unknown-unknown --crate-type cdylib \
    -C opt-level=z -C lto -C panic=abort -C strip=symbols -o gust.wasm gust.rs
```

The standard library works (the file is about 70 KB, under the 1 MB limit), and the default fuel
and memory limits are enough. Do not use anything that needs the host (files, clock, random
numbers): the module may not import anything. Rebuild and re-run `alder plugin test` after every
source change; ALDER runs the `.wasm`, not the source. Try it on the example contract, which is a
light twin imported from AVIDES:

```text
alder plugin approve examples/plugins/example-rust --yes
alder loads examples/plugin_company_light_twin.toml
```

`examples/plugins/example-compute` is a smaller one in WebAssembly text whose answer is fixed.

## What your plugin cannot do

* Mark itself as verified or add a page check. Reports always say plugin content is declared by
  its author.
* Replace a built-in clause. It adds alongside, and its checks can fail a project.
* Read files, use the network or run native code.

## Worked example

`examples/plugins/example-spec/` contains a complete fictional plugin: standard and clauses,
three parameters, two factors (`ultimate`, and `fitting`, which a check uses), a manoeuvre and gust envelope, one load case, two checks and their
golden tests.
