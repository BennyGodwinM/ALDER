# Input contract (v0.2)

ALDER reads one file, the **contract**, in TOML or JSON. You can write it by hand; AVIDES and
StokesFOAM importers are optional and produce the same file. See `examples/light_twin_far23.toml`
(a synthetic example: every value is a labelled estimate).

## Conventions

- SI units. Angles in degrees, field names say `_deg`. Speeds are equivalent airspeeds in m/s.
- Axes: x aft, y right, z up. The origin is named in `[frame]`. The contract fixes this; files that
  declare another axes string are rejected.
- Unknown fields are errors, so a typo never drops data silently.
- Anything estimated or digitised is declared in `[[provenance]]` with `basis = "estimated"` or
  `"digitised"`; results that use it are flagged.

## Sections

| Section | Content |
|---|---|
| `[aircraft]` | name, category, certification basis and amendment, MTOW |
| `[frame]` | origin and axes |
| `[[surfaces]]` | wing, tails, canard: area, span, taper, sweep, position, elastic axis |
| `[fuselage]` | length, width, height, pressurisation, stations |
| `[speeds]` | Vs1, Vs0, VA, VB, VC, VD, VF, design altitude |
| `[aero]` | CLmax, lift slope, Cm, drag, optional sectional distributions |
| `[[mass.items]]`, `[[mass.conditions]]` | item masses with positions and inertias; loading conditions |
| `[[propulsion]]` | engines, rotors: position, mass, power, thrust |
| `[gear]` | type and legs |
| `[structure]` | ultimate factor, materials with sourced allowables |
| `[[provenance]]` | which tool or person produced which section |

## Validate

    alder validate examples/light_twin_far23.toml --manifest out/manifest.json

Every error names the field path and what to do next. The optional manifest records the SHA-256 of
the exact input bytes, the ALDER version and the schema version. Exit codes: 0 valid, 1 invalid
or unreadable, 2 bad invocation.

## Changes in 0.2 (additive)

- `[[mass.items]]` may carry `spanwise = { surface, eta_start, eta_end }` to spread the item along a
  surface (wing structure, wing fuel).
- `[[surfaces]]` may carry `cm_ac`, the section pitching-moment coefficient about the quarter chord.

## Start a file, get the schema

    alder new my_aircraft.toml      # commented starter file (synthetic placeholder aircraft)
    alder schema > alder-contract.schema.json

`alder new` refuses to overwrite an existing file. `alder schema` prints the JSON Schema generated from
the same Rust types the validator uses, so editors can complete and check the file and the schema
cannot drift from the code.
