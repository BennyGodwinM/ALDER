# Landing gear and water loads

Four comparisons with NACA measurements. The tests are in
`crates/alder-core/tests/validation_ground_water.rs`. No ALDER result changed: the optional gear terms are off unless given.

## Dynamic landing: oleo gear drop tests

`25.473(c)(1), (3)` print no method; ALDER's two-mass model (`alder ground` with `strut_curve_m_n`,
`tire_curve_m_n`, strut damping and `unsprung_mass_kg`) is compared with the impact-basin drop tests of Milwitzky
and Cook, *Analysis of Landing-Gear Behavior*, NACA Report 1154, 1953
([NTRS 19930092181](https://ntrs.nasa.gov/citations/19930092181)).

The inputs are the report's, with nothing adjusted: table III (p. 42: weights 2,411 lb and 131 lb, pneumatic,
hydraulic and orifice areas, air volume, 43.5 psi inflation), the air spring with the report's polytropic exponent
1.12, the orifice damping of equation (2) with its discharge coefficient 0.9, and the tire curves of figure 3
(p. 10). The lift of the tests equalled the weight (p. 42). **Assumed:** hydraulic fluid density 1.65 slug/ft³
(the report prints no value; 1.6 to 1.7 moves the peak load less than 2 %).

| Sink speed | Quantity | Measured (digitised) | ALDER | Difference |
| --- | --- | --- | --- | --- |
| 8.86 ft/s | Peak ground reaction, tire loop of figure 2(a) | 6,690 lb | 7,135 lb | +6.7 % |
| | Peak ground reaction, histories of figure 4(a) | 6,830 lb | | +4.5 % |
| | Time of peak load | 0.08 s | 0.086 s | +0.006 s |
| | Largest tire deflection (report's calculation 0.378 ft) | 0.365 ft | 0.375 ft | +0.010 ft |
| 11.63 ft/s, tire bottoming | Peak ground reaction, tire loop of figure 2(a) | 12,800 lb | 11,233 lb | **−12 %** |
| | Peak ground reaction, histories of figure 5(a) | 10,790 lb | | +4.1 % |
| | Time of peak load | 0.07 s | 0.081 s | +0.011 s |
| | Largest tire deflection (report's calculation 0.486 ft) | 0.488 ft | 0.487 ft | −0.001 ft |

The "histories" load is the measured upper-mass force plus the unsprung weight times one plus the measured
lower-mass load factor. Readings are within about 150 lb, 0.01 s and 0.01 ft; the report gives the instrument
accuracy as 500 lb and 0.03 ft.

At 11.63 ft/s the two readings of the report differ by 2,000 lb. The bottomed tire gains about 1,000 lb for each
0.01 ft, so a deflection difference inside the measurement accuracy covers it. ALDER lies between them, **below the
higher one**: do not read this as ALDER being conservative on a bottoming tire.

Differences from the report's own analysis: ALDER cancels gravity and lift on every mass (the report keeps the
unsprung weight; about 1 % on the peak here). The table above has no tire hysteresis, which the report's loop shows.

The largest strut stroke is not compared: the measured records stop while the strut is still closing (0.44 ft at
0.158 s and 0.51 ft at 0.15 s), and ALDER's largest stroke, reached later, is 0.52 ft and 0.56 ft. At the instants
of those readings the model is 0.06 ft and 0.05 ft high, as the report's calculation is.

### With the report's tire loop (optional inputs)

`tire_unload_curve_m_n` and `tire_unload_exponent` add the hysteresis of figure 3. The inputs are its printed
constants: the loading curve with regime 2 (which the table above leaves out at 8.86 ft/s), the rebound leaving the
largest deflection with exponent 9.70 (regime 3), then regimes 4 and 5. Nothing is fitted.

| Sink speed | Quantity | Measured | Table above | With regime 2 on loading | Whole loop |
| --- | --- | --- | --- | --- | --- |
| 8.86 ft/s | Peak ground reaction | 6,690 / 6,830 lb | 7,135 lb (+6.7 / +4.5 %) | 6,932 lb (+3.6 / +1.5 %) | 6,932 lb |
| | Tire deflection at 0.14 s | 0.273 ft | 0.275 ft | 0.279 ft | 0.284 ft |
| | Tire deflection at 0.158 s | 0.225 ft | 0.220 ft | 0.223 ft | 0.235 ft |
| | Strut stroke at 0.158 s | 0.44 ft | 0.502 ft | 0.503 ft | 0.496 ft |
| 11.63 ft/s | Peak ground reaction | 12,800 / 10,790 lb | 11,233 lb (−12 / +4.1 %) | 11,233 lb | 11,233 lb |
| | Tire deflection at 0.14 s | 0.362 ft | 0.329 ft | 0.329 ft | 0.360 ft |
| | Tire deflection at 0.15 s | 0.330 ft | 0.298 ft | 0.298 ft | 0.330 ft |
| | Strut stroke at 0.15 s | 0.51 ft | 0.563 ft | 0.563 ft | 0.554 ft |

- **Hysteresis cannot change the peak load** of a single landing: the peak is at the largest tire deflection, before
  any rebound. The 8.86 ft/s improvement comes from the report's loading curve (regime 2), which needs no new input.
- The rebound deflection improves clearly at 11.63 ft/s and gets slightly worse at 8.86 ft/s.
- The stroke excess stays (0.06 ft and 0.04 ft): hysteresis is not what the model misses.
- The printed constants of regime 3 of figure 3(a) do not reproduce its drawn loop: ALDER takes regime 3 from the
  turning point (which the printed constant of figure 3(b) matches). The printed regime 4 of figure 3(a) also lies
  above its drawn line (by about 13 %, digitised); the printed value is used.
- **Strut friction and inclination cannot be checked on these tests.** The strut was vertical and there was no drag
  load, so equation (4) gives no friction (the report neglects it for that reason, p. 14), and the report prints no
  friction coefficient. ALDER's `strut_inclination_deg` and `strut_friction` follow equations (4), (6) and (7) and
  are checked against closed-form spring results only.

## Wheel spin-up: friction and cap

Milwitzky, Lindquist and Potter, *An Experimental Study of Applied Ground Loads in Landing*, NACA Report 1248, 1955
([NTRS 19930092250](https://ntrs.nasa.gov/citations/19930092250)), figures 11(e) and 11(f) (p. 11), forward speeds to
86 ft/s and sink speeds of 3 to 9.6 ft/s.

| Quantity | Measured (digitised, ±0.02) | ALDER (14 CFR Part 23 Appendix D) |
| --- | --- | --- |
| Friction coefficient at the largest drag | 0.73 to 0.84 | 0.8 |
| Largest drag over largest vertical load | 0.70 or less | capped at 0.8 |

This checks only the two constants. The spin-up drag itself is **not validated**: the report gives no wheel inertia,
which Appendix D needs.

## Seaplane step landing load factor

Steiner, *Comparison of Over-All Impact Loads Obtained During Seaplane Landing Tests with Loads Predicted by
Hydrodynamic Theory*, NACA TN 1781, 1949 ([NTRS 19930082453](https://ntrs.nasa.gov/citations/19930082453)):
32 landings of a full-scale flying boat in smooth water.

Inputs: 20,000 lb (approximate flying weight in the tests) and stalling speed 56 kt flaps down (table I, p. 20),
dead rise of the main plating 20 degrees (p. 1).

| Quantity | Value |
| --- | --- |
| ALDER `23.527(a)(1)` / `25.527` step landing load factor | 2.72 |
| Largest measured load factor (table VI, p. 25), of 32 landings at 0.9 to 9.1 ft/s sink | 1.94 |
| Ratio | 1.40 |

The measured values are accelerations; with the wing carrying 0.7 to 1.0 of the weight at contact (table V), the
water reaction was at most 2.24 g. The rule bounds every landing. That is an envelope check of a design formula, not
a prediction: the formula takes no sinking speed, trim or sea state.

## Hull bottom pressures: they are not the peaks a gauge sees

Smiley and Haines, *Comparison of Water-Load Distributions Obtained during Seaplane Landings with Bureau of
Aeronautics Specifications*, NACA RM SL9G01, 1949 ([NTRS 20090026524](https://ntrs.nasa.gov/citations/20090026524)):
50 moderate landings in calm water of a flying boat with 1 inch pressure gauges in the forebody.

Inputs: 20,000 lb and stalling speed 65 mph flaps down (table I, p. 11), used for both `VS0` and `VS1` (no take-off
flap value is given; a higher `VS1` would raise the local pressures by its square); dead rise from figures 2 and 3
(20 degrees aft of 110 in from the bow; **digitised** ahead of that, about +/-1.5 degrees). The partial chine
flare (about 1.5 degrees less dead rise at the chine) is left out. Pressures are the report's table VII (p. 17).

`23.533(b)(1)` local pressure (keel to chine, interpolated to the gauge) against the largest of the 50 landings:

| Gauge | Ahead of step, in | From keel, in | Largest measured, lb/in² (run) | ALDER local (limit) | Measured / ALDER |
| --- | --- | --- | --- | --- | --- |
| 3 | 162.8 | 2.2 | 9 (1) | 16.5 | 0.55 |
| 4 | 149.8 | 2.2 | 13 (1) | 16.9 | 0.77 |
| 5 | 122.4 | 2.2 | 14 (5) | 14.0 | 1.00 |
| 6 | 92.5 | 2.4 | 19 (50) | 15.1 | 1.26 |
| 7 | 92.5 | 17.0 | 20 (50) | 13.8 | 1.45 |
| 8 | 92.5 | 32.0 | 5 (1) | 12.6 | 0.40 |
| 9 | 92.5 | 43.5 | 2 (1) | 11.6 | 0.17 |
| 10 | 81.5 | 2.2 | 22 (29) | 15.5 | 1.42 |
| 11 | 58.6 | 2.2 | 29 (21) | 16.3 | 1.78 |
| 14 | 31.1 | 12.0 | 47 (50) | 16.4 | **2.87** |
| 15 | 31.1 | 17.0 | 37 (20) | 15.9 | 2.33 |
| 17 | 31.1 | 43.2 | 32 (23) | 13.3 | 2.41 |
| 18 | 18.8 | 2.2 | 41 (50) | 17.8 | 2.31 |

**Near the step the measured peaks are above the rule's local pressure, by up to 2.9 times**, and above 1.5 times it
(ultimate) by up to 1.9 times. It is not one bad landing: gauge 14 was above the limit value in 41 of 50. The report
says the same of the Navy specification of the day, and judges it less serious than it looks: a peak covers an inch
or two, the plating between stringers about 5 inches (p. 7). ALDER prints the 14 CFR equation correctly; do not read
its local pressure as the largest pressure a point of the bottom will see.

Averaged over the whole beam the report gives only "less than 9 lb/in²" at sections 31 and 92.5 in ahead of the step
(pp. 8, 9). ALDER's `(c)` distributed pressures there are 7.7 and 6.7 lb/in², so this neither confirms them nor shows
them exceeded. The report's total water loads were about half its design values.

## Not validated

- Rough water, bow and stern landings (figure 2 factors `K1`), unsymmetrical cases, take-off (`23.531`),
  afterbody and flared-bottom pressures and auxiliary floats (`23.535`): no published measurement was compared.
- Structural (area-averaged) pressures on plating and stringers: the comparison above is with point gauges.
- Gear drag and side loads, inclined or metered-pin struts, strut friction, pitch coupling between legs,
  spring-back, and the structural-mode amplification. Tire hysteresis only against the two drops above, of one tire.
- Rough-runway and taxi loads (`25.491`): no comparison.
- The static ground load cases are the regulation's equations; they are checked against the printed pages, not
  against measurements.
