# Water loads (seaplanes and amphibians)

    alder water examples/amphibian_far23.toml --json out/water.json

Water loads of 14 CFR 23.521 to 23.537 with Appendix I, and 25.521 to 25.537 with Appendix B
(`cert_basis` `far25` or `cs25` selects Part 25; anything else uses the Part 23 text, with a
warning unless it is `far23`). All hull and float geometry is yours, in `[water]` of the contract
(schema 0.24); ALDER estimates none of it. Without `[water]` nothing is computed. The loads are
limit loads.

## Input

| Field | Meaning |
|---|---|
| `water.arrangement` | `hull`, `single_float` or `twin_float` (`[water.hull]` is then one float) |
| `water.hull` | `bow_x_m`, `step_x_m`, `stern_x_m` and `[[water.hull.stations]]` (x, dead rise; optional flare, keel and chine) |
| `speeds.vs0_eas_ms` | VS0, landing flaps, no slipstream (required) |
| `water.vs1_takeoff_eas_ms` | VS1 at the water take-off weight, take-off flaps; default `speeds.vs1_eas_ms` |
| `water.design_landing_mass_kg`, `takeoff_mass_kg` | 23.523(a); defaults: maximum landing mass or MTOW |
| `water.pitch_radius_of_gyration_m` | rx; default from `longitudinal.iyy_kgm2`, else mass items (flagged, low side) |
| `water.roll_radius_of_gyration_m` | ry; default from `directional.ixx_kgm2`, else no float loads |
| `water.aux_float` | position, volume, bow, step, dead rise at 3/4 of bow to step |
| `water.water_density_kgm3` | default 1025 (sea water, **assumed**) |
| `water.seawing_loads` | 23.537 test loads, recorded as given |

## What is computed

| Clause (25.x alike) | Content |
|---|---|
| 23.523 | design landing mass at the forward and aft CG, and every loading condition not above it |
| 23.525(c), (d) | twin floats at half weight each; wing lift 2/3 of the weight stated |
| 23.527 | step, bow and stern load factors, C1 = 0.012 raised to give a step factor of at least 2.33, K1 of figure 2; twin-float 0.8 K1 reduction shown separately (carry-through and seaplane structure only) |
| 23.529(a)-(c) | symmetrical and unsymmetrical landings, application points, pitching moment about the CG |
| 23.531 | take-off inertia load factor, C_TO = 0.004, wing lift zero |
| 23.533(b), (c) | keel, chine (flared: flare start and chine) and distributed pressures by station, K2 of figure 2 |
| 23.535(b)-(g) | auxiliary float step, bow, unsymmetrical, immersed loads and bottom pressures, with the three-displacements limit and the 15 degree minimum dead rise |
| 23.537 | your test loads, listed |

The K1 and K2 factors are the values lettered on figure 2, joined by the straight lines drawn
there; nothing is scaled off a curve.

## Where the printed text needs care

* 23.535(d) prints a side component of 0.025 tan beta, and the 2017 print of 25.535(d) has
  3.25 tan beta where the current 14 CFR 25.535(d) reads 0.25. ALDER uses 0.25 (as in (e) and the
  current 25.535(d)) and reports what the older value would give. Agree this with your authority.
* 23.533(b)(2): the pressure at the beginning of a flare is that of the unflared bottom at that
  point, on the straight line from Pk at the keel to 0.75 Pk at the chine (figure 3). The contract
  does not say where the flare begins, so ALDER lists the upper bound, Pk. To do better, take
  Pk (1 - 0.25 y/b), with y/b the fraction of the half breadth from keel to chine.
* 23.535(d) refers to "the load specified in paragraph (a)", which gives none; the step load of (b)
  is used.
* 23.535(f) defines VS0 in knots without a unit factor. ALDER evaluates the drag and side forces
  as dynamic pressure, with VS0 in units consistent with the density (m/s in SI).
* 23.535(b) lets the float dead rise be taken as not less than 15 degrees; ALDER does so.
* 25.525(b) of the 2017 edition points to 25.533(b); Amendment 25-148 corrected it to 25.533(c).

## Assumptions and limits

* VS0 is not rescaled to lighter weights, so their load factors are on the high side.
* The hull reference axis of rx is taken as the contract x axis. Dead rise, keel and chine are
  interpolated linearly between stations. Without keel heights a load is only "perpendicular to
  the keel" and its moment uses the whole load as vertical.
* Bow and stern cases need the CG forward of the step, as figure 2 is drawn.
* The local pressures are the rule's design values, not the largest a point of the bottom sees: flight
  measurements with 1 inch gauges reach 2.9 times them near the step
  ([Validation: landing gear and water loads](../validation/ground_water.md)).
* Not computed: a rational analysis (23.521(b)) or ANC-3 (25.521(b)); the distribution of the
  hull loads into wing and fuselage shear and bending; the pressure loading areas of 23.533(b).
