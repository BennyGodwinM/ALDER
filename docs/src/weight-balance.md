# Weight and balance

`alder wb` is ALDER's detailed weight and balance. It works from the items in your contract and
needs no other tool. The same loading conditions it lists are the ones every load case is computed
for, so a loading you declare here reaches the V-n diagrams, the wing, tail and fuselage loads, the
gust analyses, the FEA export and the report.

```sh
alder wb examples/light_twin_wb_far23.toml --svg out --csv out --json out/wb.json
```

The same results are on the [Weight and balance screen](ui/weight.md) of `alder ui`.

## Mass items

Each `[[mass.items]]` entry has a `name`, `group`, `mass_kg` and `position_m` (x aft, y right,
z up). Optional fields:

| Field | Meaning |
|---|---|
| `inertia_kgm2 = [Ixx, Iyy, Izz, Ixz]` | The item's own inertia about its centre |
| `variable = true` | Fuel, payload, occupants and stores that a loading may or may not carry |
| `spanwise = { surface, eta_start, eta_end }` | Spread along a surface in proportion to chord (wing structure, wing fuel) |
| `lengthwise = { x_start_m, x_end_m }` | Spread along the fuselage with a linear density; `position_m` x stays its centre and must lie in the middle third of the range |
| `burn_order` | Order in which fuel items burn, lowest first; equal numbers burn together |

A list kept in a spreadsheet can be imported from CSV:

```sh
alder import mass items.csv --into aircraft.toml -o aircraft.toml
```

The header row names the columns: `name`, `group`, `mass_kg`, `x_m`, `y_m`, `z_m`, and optionally
`variable`, `ixx`, `iyy`, `izz`, `ixz`, `surface`, `eta_start`, `eta_end`, `x_start_m`, `x_end_m`,
`burn_order`. Units are SI. `--append` keeps the items already in the contract. The
[Import screen](ui/import.md) of the app does the same, with a preview.

## Loadings

```toml
[[mass.loadings]]
name = "two up, full fuel"
fill = [
  { item = "pilot" },
  { item = "front passenger" },
  { item = "main tanks" },
  { item = "outboard tanks", fraction = 0.5 },
]
```

Items that are not `variable` are always carried. A variable item is carried only when listed, in
full or by `fraction` or `mass_kg`.

## Weight and CG envelope

```toml
[mass.envelope]
min_mass_kg = 1290.0
forward = [
  { mass_kg = 1290.0, pct_mac = 19.0 },
  { mass_kg = 1700.0, pct_mac = 22.0 },
  { mass_kg = 2000.0, pct_mac = 32.0 },
]
aft = [{ mass_kg = 2000.0, pct_mac = 34.0 }]
```

Limits are given in percent of the wing mean aerodynamic chord (`pct_mac`) or in metres (`x_m`).
They vary linearly with mass between points and are constant beyond them. `max_mass_kg` defaults
to MTOW. The requirements behind the envelope are 14 CFR 23.23 and 23.25, or 25.23, 25.25 and
25.27.

`alder wb` reports whether every condition is inside the envelope, including along the fuel burn
path, and draws the envelope chart (`--svg`).

## Which conditions feed the loads

1. **Derived**: every item, and every combination with a variable group (fuel, payload, ...)
   switched off. With loadings or an envelope, combinations heavier than the maximum mass are left
   out. Set `derived_conditions = false` under `[mass]` to use only your loadings and the limit
   cases.
2. **Declared loadings**.
3. **Envelope limit cases** (turn off with `cases = false`): at the maximum, minimum, landing and
   every limit-point mass, a loading of the variable items with its CG on the forward limit and one
   on the aft limit; and the same at the maximum zero fuel mass with no variable fuel, which is
   often what sizes the wing root.

A limit case is built by filling the items from the front (or back) and blending the two, so it is
a mass distribution that puts the CG on the limit, not an operational loading. Where no loading of
your items reaches a limit, ALDER uses the nearest one and says so. It never adds ballast on its
own.

## Inertias and distributions

For every condition ALDER gives `Ixx`, `Iyy`, `Izz` and the product `Ixz = sum m dx dz` about the
CG: the parallel-axis sum of the items, plus each item's own inertia or, for a spread item without
one, the inertia of its spread. Point items without their own inertia add none, so give it for
large items such as engines.

`--csv` writes the conditions table, the running mass along the semi-span (with wing point masses)
and the mass along the fuselage in 40 bins.

The gust analyses still take `directional.ixx_kgm2`, `directional.izz_kgm2` and
`longitudinal.iyy_kgm2` when you give them, and otherwise sum the point items. To use the fuller
figures from `alder wb` there, copy them into those fields.

## Not covered

Lateral CG limits and unsymmetrical fuel or stores as separate envelope axes, fuel tank geometry
(CG shift with fuel level), weighing reports and ballast design.
