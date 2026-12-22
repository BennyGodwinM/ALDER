# Input contract (v0.16)

# Input contract (v0.8)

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
| `[[angular_conditions]]` | optional: designer's pitch and yaw rates and load factor for the gyroscopic loads of 25.371 and 23.371 (0.12) |
| `[[plugins]]` | optional: company plugins pinned by id, version and hash (0.11) |
| `[[control_surfaces]]` | optional: ailerons, elevators, rudders, flaps and tabs (area, mean chord and mass aft of the hinge line) for `alder controls` (0.14) |
| `[wing_box]` | optional: two-spar wing box (materials, sections) for the preliminary margins of `alder box` (0.15) |
| `[[flexible]]` | optional: symmetric elastic wing modes per loading condition for the dynamic gust of 25.341(a) (0.13) |
| `[aircraft]` | name, category, certification basis and amendment, MTOW |
| `[frame]` | origin and axes |
| `[[surfaces]]` | wing, tails, canard: area, span, taper, sweep, position, elastic axis |
| `[fuselage]` | length, width, height, pressurisation, stations |
| `[speeds]` | Vs1, Vs0, VA, VB, VC, VD, VF, design altitude, maximum operating altitude |
| `[rudder]` | optional: rudder stop and pilot-force-limited deflection, side-force slope, static sideslip per deflection, damping ratio (25.351 yaw manoeuvre) |
| `[aileron]` | optional: aileron span, stop deflection, Cl_delta, Cl_p (25.349(a) rolling manoeuvres) |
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

## Changes in 0.3 (additive)

- `speeds.max_operating_altitude_m`: chooses 1.33 or 1.67 in 25.365(d) (above 45,000 ft).
- `[rudder]`: the designer's rudder data for the Part 25 yaw manoeuvre, 25.351.

## Changes in 0.4 (additive)

- `[[gear.legs]].unsprung_mass_kg`: the 25.487 rebound load (20 g on the unsprung weight).

## Changes in 0.5 (additive)

- `[[surfaces]].fin_above_m2` and `fin_below_m2` (horizontal tail only): outboard fin areas above and below the horizontal surface, for the unsymmetrical fin loading of 25.445(b).
- `[[gear.legs]].wheels`: number of wheels on the leg (default 1); units with two or more wheels get the deflated-tire landing and towing cases of 25.511(d) and (f).

## Changes in 0.6 (additive)

- `[[propulsion]].flap_area_in_slipstream_m2` and `aero.cn_flap`: with them `alder flaps` gives the local flap normal force of 23.345(d), q(slipstream) x area x CN.

## Changes in 0.7 (additive)

- `[[propulsion]].propeller_blades` (contract 0.31, at least 2): under `cs23`, AMC 23.371 doubles the gyroscopic couples of a two-blade propeller. Without it ALDER assumes two blades and says so.
- `[[propulsion]].prop_polar_inertia_kgm2`, `max_continuous_rpm` and `rotation_sense` (`"clockwise"` or `"counterclockwise"`, seen from behind, the pilot's view): with them `alder engine` gives the gyroscopic moments of 23.371. `alder validate` warns, for each propeller engine (piston, turboprop, electric) of a `far23` contract, about every one that is missing. The polar inertia is that of the propeller plus any part turning with it (refer geared parts to propeller speed); `max_continuous_rpm` is separate from `rpm`, which is the speed at the power rating used for the torque cases.

## Changes in 0.8 (additive)

- `[aileron]` (optional): `eta_start`, `eta_end` (fractions of the semi-span), `max_deflection_deg`, `max_deflection_va_deg` (optional pilot-effort limit at VA), `cl_delta_per_rad` (rolling-moment coefficient per radian, both ailerons, on S x b, including wing flexibility) and `cl_p` (roll damping per unit pb/2V, negative). With it `alder roll` gives the 25.349(a) steady rolling manoeuvres for `far25`. ALDER does not estimate these values.

## Changes in 0.9 (additive)

- `[[propulsion]]` engine data from the manufacturer, all optional and positive when given: `max_accelerating_torque_nm` (25.361(a)(2)(ii) limit torque of a turbine engine other than a turboprop, and 25.361(a)(3)(ii)), `sudden_stop_torque_nm` (limit torque of a sudden maximum engine deceleration, 25.361(a)(3)(i)), `engine_failure_torque_nm` (ultimate torque of the most critical transient from a blade, shaft, bearing or bearing-support failure or a bird strike, from dynamic analysis, 25.362), and `rotor_polar_inertia_kgm2` with `max_rotor_rpm` (rotating assemblies referred to that speed, for the gyroscopic loads of 25.371; `rotation_sense` fixes the sign). A propeller engine also uses `prop_polar_inertia_kgm2` and `max_continuous_rpm` (the two terms add, assumed to turn the same way). `alder validate` warns, for each turbine engine of a `far25` contract, about every field it needs and lacks (`max_accelerating_torque_nm` not for turboprops).

## Changes in 0.10 (additive)

- `aircraft.max_landing_mass_kg` and `aircraft.max_zero_fuel_mass_kg` (kg, each above 0 and not above `mtow_kg`): with them and `speeds.max_operating_altitude_m`, `alder gust` computes the flight profile alleviation factor Fg of 14 CFR 25.341(a)(6). Without them ALDER warns and uses Fg = 1 (the maximum landing mass may also come from a `mass.conditions` entry whose name contains "landing").

## Changes in 0.11 (additive)

- `aircraft.cert_basis = "plugin"` and `[[plugins]]`: each entry gives a plugin `id` and exact `version`, optionally the content `sha256` to pin, the `envelope` id to use for V-n, and `params` (overrides of the plugin's parameters, in each parameter's own unit, within its range). `alder vn` and `alder loads` then take the limit load factors and gust velocities from the plugin's envelope, label every point with the plugin, its version and clause citation, and report failed plugin checks as errors. The plugin is searched in `<contract folder>/plugins`, the folders in `ALDER_PLUGIN_PATH`, then `~/.alder/plugins`. `cert_amendment` is not required for `plugin`. See [Plugin system](src/plugins/design.md).

## Changes in 0.12 (additive)

- `propulsion[].kind = "apu"`: an auxiliary power unit. With `sudden_stop_torque_nm` and `max_accelerating_torque_nm` it gets the 1 g torque cases of 14 CFR 25.361(b); it also gets the 25.363 side load and 25.371 gyroscopic loads.
- `[[angular_conditions]]` (`name`, `clause`, `pitch_rate_rad_s`, `yaw_rate_rad_s`, `load_factor`): the airframe angular velocities of a manoeuvre (rudder kick, gust, landing, ...) from the designer's simulation; `alder engine` multiplies them by the angular momentum of each rotating engine. Rates are rad/s, magnitudes up to 20 are accepted.

## Changes in 0.13 (additive)

- `[[flexible]]` (`source`, optional `condition` and `surface`, `modes[]`): the symmetric free-free elastic modes of the wing for one loading condition from a finite element normal-modes run. Each mode has `name`, `frequency_hz`, optional `damping_ratio` (0.015 assumed, per AC 25.341-1 para 7.3, flagged estimated), `generalised_mass_kg` (integral of phi^2 dm over the whole airplane, both wings; phi dimensionless) and the vertical shape `eta` (span fractions, strictly increasing from the root) and `phi`. With it `alder gust` adds the dynamic discrete gust analysis of 25.341(a) on a modal strip model. See [Load cases](src/concepts/load-cases.md).

## Changes in 0.14 (additive)

- `[[control_surfaces]]` (`name`, `kind` = `aileron`, `elevator`, `rudder`, `flap` or `tab`, `parent` = the name of the fixed surface it is hinged to, `area_m2` and `mean_chord_m` of ONE piece aft of the hinge line, optional `count` of identical pieces (default 1), optional `mass_kg` of one piece, optional `cn` normal-force coefficient): the movable surfaces for the ground-gust hinge moments, the inertia loads parallel to the hinge line and the control-system loads of `alder controls` (23.391-23.415, 25.391-25.415). See [Load cases](src/concepts/load-cases.md).

## Changes in 0.15 (additive)

- `[wing_box]` (`cap_material`, `skin_material`, `web_material`, optional `surface`, `sections[]`): an idealised two-spar box for the preliminary stress and margin check of `alder box`. Each section gives `eta`, `depth_m`, `width_m`, the upper and lower cap areas, the skin and web thicknesses and optionally `panel_width_m` and `rib_pitch_m`. The materials are names from `[structure].materials`. See [Wing box margins](src/box.md).
- `structure.materials[]` gained the optional `compressive_yield_pa`, `shear_ultimate_pa` and `shear_yield_pa`.

## Changes in 0.16 (additive)

- `wing_box.sections[].upper_stiffener` and `lower_stiffener` (`corners`, `form` = `extruded` or `formed`, `area_m2` of one stringer, `thickness_m`): the stringers of the skins for the crippling check of `alder box` (Gerard's formulas, NACA TN 3784). See [Wing box margins](src/box.md).

## Start a file, get the schema

    alder new my_aircraft.toml      # commented starter file (synthetic placeholder aircraft)
    alder schema > alder-contract.schema.json

`alder new` refuses to overwrite an existing file. `alder schema` prints the JSON Schema generated from
the same Rust types the validator uses, so editors can complete and check the file and the schema
cannot drift from the code.

## Changes in 0.25 (additive)

- `[[gear.legs]].axle_height_m`: height of the wheel axle above the ground contact point; the landing loads of 25.479(d)(3) and 25.481(a)(3) act there.

## Changes in 0.26 (additive)

- `[[gear.legs]]`: `max_brake_torque_nm` (23.493(c)), `swivel_trail_m` and `tail_wheel_lock` (23.497(b)), `steering_torque_nm`, `steering_torque_limit_nm` and `pedal_steering_ratio_m` (23.499(d), (e)).
- `[gear]`: `skiplane` and `ski_side_force_point_m` (23.505), `[gear.tail_bumper]` (23.497(c)), `[[gear.jack_points]]` (23.507), `[[gear.tow_points]]` (23.509(b)).

## Changes in 0.35 (additive)

- `aircraft.max_ramp_mass_kg`: design ramp weight of 25.489.
- `[gear]`: `tail_down_attitude_deg` (25.481(c)), `brake_drag_substantiated` (25.493(c)), `max_jacking_mass_kg`, `[gear.tie_down]` with wind coefficients and tie-down points (23.415(c), 25.519(c)).
- `[[gear.legs]]`: `attach` (`"wing"` or `"fuselage"`), `static_brake_torque_nm` (25.507(a)), `static_deflection_m` and `max_reaction_deflection_m` (25.479(d)(2)(ii)).

## Schema and compatibility

The contract has a JSON Schema generated from the same Rust types ALDER reads, so the two cannot
drift. The schema, its semantic version and golden examples are vendored in
`contracts/alder-contract/`. The versioned source for all of Benny's tool contracts
(ALDER, AVIDES export, StokesFOAM export) is the private `interface-contracts` repository.
Minor versions are additive and major versions are breaking. A reader accepts the same major
version with an equal or older minor; ALDER never fetches the schema while running.

To change the contract: edit the types, run `ALDER_BLESS=1 cargo test -p alder-core --test schema`,
bump `contracts/alder-contract/VERSION` as the compatibility rules say, and make the matching
change in the interface-contracts repository.
