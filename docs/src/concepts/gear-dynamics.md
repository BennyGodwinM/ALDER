# Gear dynamic loads

`alder ground` computes these from designer data in `gear.legs[].dynamics` and `gear.dynamics`
(contract 0.34; `alder new` writes a commented example). A load whose data is missing is reported as
not computed. All values are SI, loads are limit loads.

Most of these clauses say what must be considered and give no method. The table says which is which.

| Load | Clause | Method | Data you give |
| --- | --- | --- | --- |
| Spin-up and spring-back, Part 23 | 23.479(b), (c), App. D | **The regulation's** (Appendix D) | per wheel `wheel_inertia_kgm2`, `rolling_radius_m` (or `axle_height_m`), `time_to_peak_load_s`, `prerotation_speed_ms`; `speeds.vs0_eas_ms` |
| Spin-up and spring-back, Part 25 | 25.473(c)(2) | ALDER's choice of Part 23 Appendix D | as above, and `friction_coefficient` (25.473(e), at most 0.8) |
| Landing contact speeds | 25.479(a) | **The regulation's**; the tailwind addition is ALDER's | `landing_altitudes_m`, `tailwind_ms` |
| Taxi, take-off and landing roll | 25.491 | ALDER's (the clause gives none) | `taxi_load_factor` from test, or `runway_profile_m`, `roll_speeds_ms` and each leg's `tire_stiffness_npm`, `strut_stiffness_npm`, `strut_damping_nspm` |
| Wheel-to-wheel distribution | 25.511(b) | the factors are the regulation's, the tire model is ALDER's | `tire_stiffness_npm`, `tire_diameter_differential_m`, `wheel_spacing_m`, `truck_pair_fraction` |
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

Cases are at the condition weight, for every loading condition.

## Wheel-to-wheel distribution, 25.511(b)

For each leg with two or more wheels and every case with all tires inflated, ALDER gives the heavier and
lighter wheel of an axle (`--json` lists every case; the text output the worst). ALDER's model: linear tires
on a level rigid axle; the heavier tire is compressed more by half of 2/3 of the diameter differential
((b)(2)) and by the 1.5 % crown rise across `wheel_spacing_m` ((b)(4)), and is at +5 % pressure against -5 %
with stiffness proportional to pressure ((b)(3)). Four or more wheels need `truck_pair_fraction`, the
seesaw result of (b)(1); without it the axle pairs share equally and the output says so. Airplane attitude
and structural deflection ((b)(5), (b)(6)) are not included.

## Tip tanks and overhung masses, 23.479(d)

With airplane lift equal to the weight, as the clause allows, the rigid airplane accelerates with the
vertical ground reaction of the level landing. ALDER applies it as a half-sine pulse peaking at the main
gear's `time_to_peak_load_s` to one damped mode per mass. The load on the attachment is
`m g (1 + DAF n_ground)`. There is no coupling back into the airframe and no fore-and-aft response.

## Not computed

Transient stresses from the rate of load application (25.305(c)) need a stress and structural model.
Airframe structural dynamic response beyond the single modes above (25.473(c)(4)) and validation of the gear
characteristics by test (25.473(d)) are yours. The dual-wheel variants of 23.511 are not run with spin-up.
