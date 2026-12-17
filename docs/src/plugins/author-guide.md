# Plugin author guide

> **Status: partly implemented.** `alder plugin new` and `alder plugin validate` work today
> (schema, citations, ids, ranges, load case references, test coverage, compatibility, content
> hash). Not yet: expression evaluation and unit checks, `test`, `pack`, `install`, signing,
> compute modules, and using plugins in a project run. See [the design](design.md).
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

## 6. Expressions

Numbers with units, `+ - * / ^`, `< <= > >= ==`, `and or not`, `min max abs sqrt`,
`interp(table, x)`, `if(cond, a, b)`. Names are parameters, factors, and the aircraft inputs
listed by `alder plugin inputs`. No loops, no files, no network. A unit mismatch is a validation
error, not a wrong number.

## 7. Test

Every check needs one passing and one failing case in `tests/` (see the example). Run:

    alder plugin validate .
    alder plugin test .

## 8. Package and share

    alder plugin pack .       # produces com.mycompany.str-001-1.0.0.alderplugin and its sha256

Share the file inside your company. To install: `alder plugin install <file>`, or import it in
the plugin manager on desktop, iPad, or web. Sign it with `--key` so colleagues see who made it.

## 9. Versioning

Bump the **patch** for a wording fix, the **minor** for a changed or added value, the **major**
for a removed or renamed id. Projects pin the exact version and hash, so an update never changes
an existing report silently; users upgrade on purpose and see a diff.

## 10. When expressions are not enough

A `compute` module is a WebAssembly function: JSON in, JSON out, no I/O. Declare it under
`[compute]` in `plugin.toml`; ALDER asks the user to approve it once per version. Keep the
source in the package so it can be audited.

## What your plugin cannot do

* Mark itself as verified or add a page check. Reports always say plugin content is declared by
  its author.
* Replace a built-in clause. It adds alongside, and its checks can fail a project.
* Read files, use the network or run native code.

## Worked example

`examples/plugins/example-spec/` contains a complete fictional plugin: standard and clauses,
three parameters, two factors, a manoeuvre and gust envelope, one load case, one check and its
golden tests.
