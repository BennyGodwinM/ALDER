# Importing from AVIDES and StokesFOAM

Both importers are optional. ALDER runs fully without them: you can write the
[contract file](concepts/data-contract.md) by hand. An importer only produces a contract file;
after that ALDER treats it exactly like one you wrote.

An importer never invents a value. What the source cannot supply is listed as a **gap**, and you
close the gaps in a **supplement** file. `alder validate` is the gate before anything runs.

## AVIDES (available)

AVIDES gives ALDER the sizing result (MTOW, wing area, installed power or thrust), masses, the
component weight buildup, the report-only V-n speeds and the aerodynamic polar. It does not give
positions, CG range, inertias, wing geometry beyond the area, elastic axes, engine layout, gear or
fuselage sections. Those are the gaps.

Two ways to feed the importer:

    # 1. From the files AVIDES writes today
    acd run project.toml --out report/            # writes report/solution.json
    acd loads project.toml --json report/vn.json  # optional: stall, manoeuvre and dive speeds
    alder import avides --project project.toml --solution report/solution.json \
          --vn report/vn.json -o contract.toml

    # 2. From an AVIDES export in the avides-to-alder format (when AVIDES gains an exporter)
    alder import avides export.toml -o contract.toml

The project needs a `[loads]` table with `category` (so ALDER knows the aircraft category), or pass
`--category`. Options: `--supplement file.toml`, `--cert-basis far23 --cert-amendment "Amdt 23-64"`,
`--avides-version 0.2.4`.

Without a supplement the command writes a **draft** and prints one `gap:` line per missing field.
It does not validate yet. Write the missing values in a supplement, which has the same shape as a
contract and is merged over the draft (entries of `surfaces`, `mass.items` and similar are matched by
`name`), then import again:

    alder import avides --project project.toml --solution report/solution.json \
          --supplement supplement.toml -o contract.toml
    alder validate contract.toml

A worked example is in `examples/avides/`: the real AVIDES `light_twin_far23` project and output,
`light_twin_far23.supplement.toml` (every value in it is an estimate or placeholder, labelled), and the
resulting `light_twin_far23.contract.toml`, which is tested against the importer output.

### Choices the importer makes

- **Category**: `ga_normal`, `ga_utility`, `ga_aerobatic`, `transport` and `fighter` map one to one. The
  two AVIDES bomber categories map to `other` and are flagged. These choices are recorded as
  `estimated` in provenance.
- **Certification basis**: not taken from AVIDES. It is `none` unless you pass `--cert-basis` with
  `--cert-amendment`.
- **Load factors**: AVIDES `n_max`/`n_min` are not copied (the contract has none); ALDER derives them
  from the basis. They are shown in a note so you can compare.
- **Masses**: component weights are converted from pounds to kilograms. A negative component (a credit
  in the AVIDES buildup, for example a nose-gear credit) is flagged: merge it
  in your supplement. With no buildup, the empty mass arrives as one lumped item. Fuel and payload are
  added as variable items.
- **Aerodynamics**: polar and CLmax come from AVIDES. If the project uses a drag buildup, the polar is
  not in `solution.json`, so it is left out.
- **Units**: AVIDES projects may be imperial; the files it writes (`solution.json`, V-n JSON) are SI
  already.

## StokesFOAM

Planned, after M1 (issue #16). It will import forces and coefficients, and sectional loads once
StokesFOAM can export them.
