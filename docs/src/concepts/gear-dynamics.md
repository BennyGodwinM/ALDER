# Gear dynamic loads

`alder ground` computes these from designer data in `gear.legs[].dynamics` and `gear.dynamics`
(contract 0.34, extended in 0.38; `alder new` writes a commented example). A load whose data is missing is reported as
not computed. All values are SI, loads are limit loads.

Most of these clauses say what must be considered and give no method. The table says which is which.

| Load | Clause | Method | Data you give |
| --- | --- | --- | --- |
| Spin-up and spring-back, Part 23 | 23.479(b), (c), App. D | **The regulation's** (Appendix D) | per wheel `wheel_inertia_kgm2`, `rolling_radius_m` (or `axle_height_m`), `time_to_peak_load_s`, `prerotation_speed_ms`; `speeds.vs0_eas_ms` |
| Spin-up and spring-back, Part 25 | 25.473(c)(2) | ALDER's choice of Part 23 Appendix D | as above, and `friction_coefficient` (25.473(e), at most 0.8) |
| Landing contact speeds | 25.479(a) | **The regulation's**; the tailwind addition is ALDER's | `landing_altitudes_m`, `tailwind_ms` |
| Taxi, take-off and landing roll | 25.491 | ALDER's (the clause gives none) | `taxi_load_factor` from test, or `runway_profile_m`, `roll_speeds_ms` and each leg's `tire_stiffness_npm`, `strut_stiffness_npm`, `strut_damping_nspm` |
| Wheel-to-wheel distribution | 25.511(b) | the factors are the regulation's, the tire model is ALDER's | `tire_stiffness_npm`, `tire_diameter_differential_m`, `wheel_spacing_m`, `truck_pair_fraction`, `attitude_axle_tilt_deg`, `structural_axle_tilt_deg` |
| Wheels with deflated tires | 25.511(c) | **The regulation's** default; your share for a multi-strut unit | `wheels`, `multi_strut_deflated_share` |
| Dynamic landing | 25.473(c)(1), (3) | ALDER's (the clause gives none) | `strut_curve_m_n`, `tire_curve_m_n`, strut damping, `unsprung_mass_kg` on every leg |
| Transient stresses | 25.305(c), 25.473(c)(4) | ALDER's (the clause gives none) | `gear.dynamics.structural_modes` (frequency, damping) |
| Tip tanks and overhung masses | 23.479(d), 25.473(c)(4) | ALDER's (the clause gives none) | `overhung_masses` (mass, vertical frequency, damping), main-gear `time_to_peak_load_s` |

## Spin-up and spring-back

Appendix D (printed pp. 351-352):

```text
F_Hmax = (1 / r_e) sqrt( 2 I_w (V_H - V_c) n F_Vmax / t_s ),   not more than 0.8 F_Vmax
```

`n` is the friction coefficient, `F_Vmax` the largest vertical load on the wheel (`n_j W_e` of 23.725; ALDER
takes the vertical reaction of the landing case, divided by the wheels of the leg), `t_s` the time to that
load, `V_c` the tire speed from pre-rotation. The page prints "if the value of F_Vmax from the above equation
exceeds 0.8 F_Vmax"; the value meant is `F_Hmax`. The load is assumed to rise linearly, so the wheel is up to
speed when the vertical load is `F_Hmax / n`; that vertical load is combined with the drag. Spring-back is the
same pair with the drag forward (D23.1(c)). Appendix D asks for allowance where the load does not rise
linearly; ALDER makes none.

For Part 23, `V_H = 1.2 V_S0`, the friction is 0.8 (23.479(b)), and the drag used is not less than the
Appendix C drag of the same case (23.479(c)), which also covers the 25 % of 23.479(b). Cases: the level
landings and the one-wheel landing. The tail-down landing has none (23.481(b)).

For Part 25 the level landings use `V_H = 1.25 V_L2` and the tail-down landing `V_L2`, where `V_L1` is
`V_S0` (TAS) in standard sea-level air and `V_L2` is `V_S0` (TAS) on a day 41 F above standard at the
highest density altitude of `landing_altitudes_m` (25.479(a), 25.481(a)). Downwind components above 10 knots
are added in full (ALDER's choice; 25.479(a)(3) only asks that they be investigated). `vs0_eas_ms` is taken
as quoted at the design landing mass or above; heavier landing cases (6 ft/s at take-off weight) scale it by
the square root of weight. Drift, side and deflated-tire cases get no spin-up.

With `fore_aft_frequency_hz` there is one more case, **ALDER's own**: the forward load with the vertical load
half a gear period after spin-up.

Example: `I_w` = 0.4 kg m2, `r_e` = 0.2 m, `V_H` = 36 m/s, `F_Vmax` = 22 882 N, `t_s` = 0.1 s gives
`F_Hmax` = 11 481 N, reached at a vertical load of 14 351 N.

## Rough ground, 25.491

The clause only requires loads not less than those over the roughest ground reasonably expected.

* `taxi_load_factor`: your measured total vertical load factor, shared as the static reactions.
* `runway_profile_m`: each leg is run over the profile at each speed as a linear quarter-car (the model of
  the MIL field-roughness loads). There is no pitch or heave coupling, no bottoming stop, no wing lift and no
  drag; the leg peaks are applied together although they need not be simultaneous. A stroke past `stroke_m`
  is flagged, because the linear model is then not valid.

The stroke compared with `stroke_m` is counted from full extension: the static strut compression plus the
largest compression beyond the static position over all speeds (printed as two columns,
`static_stroke_m` and `peak_stroke_m` in `--json`). The static part is the leg's `static_deflection_m`
(shock absorber plus tire) less the static load over `tire_stiffness_npm`; without it, the sprung weight
over `strut_stiffness_npm`, a linear spring without preload. `static_deflection_m` is one value per leg,
used for every loading condition: give it for the heaviest.

Cases are at the condition weight, for every loading condition.

## Wheel-to-wheel distribution, 25.511(b)

For each leg with two or more wheels and every case with all tires inflated, ALDER gives the heavier and
lighter wheel of an axle (`--json` lists every case; the text output the worst). ALDER's model: linear tires
on a level rigid axle; the heavier tire is compressed more by half of 2/3 of the diameter differential
((b)(2)) and by the 1.5 % crown rise across `wheel_spacing_m` ((b)(4)), and is at +5 % pressure against -5 %
with stiffness proportional to pressure ((b)(3)). Four or more wheels need `truck_pair_fraction`, the
seesaw result of (b)(1); without it the axle pairs share equally and the output says so. Airplane attitude
((b)(5)) and structural deflection ((b)(6)) tilt the axle: give the angles from your analysis
(`attitude_axle_tilt_deg`, `structural_axle_tilt_deg`), and `wheel_spacing_m` times their tangents is added to
the height difference across the wheels, all in the same direction. Without them the output says so.

## Deflated tires, 25.511(c)

The unit loads of (d) to (f) are listed in [Part 25 ground loads](load-cases.md#part-25-ground-loads). (c)(2)
puts the ground reactions on the inflated tires, so each takes the unit load over their number. For a unit with
more than one shock strut (c)(2) also allows a rational distribution that accounts for the strut extensions:
give its result as `multi_strut_deflated_share`, the fraction of the unit load on each deflated tire, and the
inflated tires share the rest. ALDER does not derive that fraction.

## Dynamic landing, 25.473(c)

25.473(c) lists what the analysis must take into account: gear dynamic characteristics, spin-up and springback,
rigid-body response and significant structural response. It prints no method. ALDER's: a rigid airplane in heave
and pitch with lift equal to the weight (25.473(b)); each leg an unsprung mass between your tire curve and your
strut curve with `strut_damping_nspm` and `strut_damping_quadratic_ns2pm2`; 10 ft/s at the design landing weight
and 6 ft/s at the take-off weight (25.473(a)); all wheels touching at once, and main wheels only. Gravity and lift
cancel on every mass, and there is no roll or fore-and-aft motion. The instant of each leg's peak load is a
ground case (`dynamic landing, ...`) with 25 % aft drag (25.479(d)(1)), so it enters the gear envelope and the
airframe loads. A load factor above the one the other landing cases use is flagged; so is a stroke past
`stroke_m`.

Four optional inputs on `dynamics` add terms of Milwitzky and Cook, *Analysis of Landing-Gear Behavior*, NACA
Report 1154 ([NTRS 19930092181](https://ntrs.nasa.gov/citations/19930092181)). Without them the results are as
before.

- `tire_unload_curve_m_n` with `tire_unload_exponent` (both or neither): tire hysteresis. From the largest
  deflection `z_turn` the force falls as `F_turn (z/z_turn)^r` until it meets the rebound curve, and is never above
  the loading curve (figure 3; the report's tire has r = 9.70). Reloading retraces the rebound up to `z_turn`
  (ALDER's choice; the report does not treat reloading); leaving the ground resets it. It does not change the first
  peak load of a leg.
- `strut_inclination_deg` (0 to below 45): the strut curve and damping act along the axis, and the normal force at the
  axle enters the vertical equations (6) and (7). Only the size of the angle matters, as the motion has no drag.
- `strut_friction` (`upper_coefficient`, `lower_coefficient`, `bearing_spacing_m`, `axle_to_lower_bearing_m`):
  equation (4). The normal force is that of the inclination alone, so **a vertical strut gets no friction**; a real
  one does, from the spin-up drag, which the motion leaves out. No static breakout friction. Inputs that would lock
  the strut are refused.

See [the comparison with drop tests](../validation/ground_water.md): the tire loop helps the rebound at one sink
speed, not the peak load or the stroke; inclination and friction are not validated against measurements.

Check: a strut much stiffer than the tire, without damping, gives the one-spring result `V sqrt(k m)` at
`(pi/2) sqrt(m/k)`. The regulation requires the gear characteristics to be validated by test (25.473(d),
25.723(a)); that is not something ALDER computes.

## Transient stresses, 25.305(c)

Each mode in `structural_modes` is one damped oscillator driven by the history of the total ground reaction of the
simulated landings (without gear curves: a half-sine peaking at the shortest main-gear `time_to_peak_load_s`). The
amplification is the peak response over the response to the same peak load applied slowly: multiply that mode's
static stress by it. Example: an undamped 5 Hz mode under a load rising in 0.1 s has
`1 + 2/pi = 1.64`. There is no coupling back into the airframe and no fore-and-aft excitation.

## Tip tanks and overhung masses, 23.479(d)

With airplane lift equal to the weight, as the clause allows, the rigid airplane accelerates with the
vertical ground reaction of the level landing. ALDER applies it as a half-sine pulse peaking at the main
gear's `time_to_peak_load_s` to one damped mode per mass. The load on the attachment is
`m g (1 + DAF n_ground)`. There is no coupling back into the airframe and no fore-and-aft response.

## Not computed

A coupled flexible-airframe response (25.473(c)(4), 25.305(c)) beyond the single modes above, and validation of
the gear characteristics by test (25.473(d)), are yours. The dual-wheel variants of 23.511 are not run with spin-up.
