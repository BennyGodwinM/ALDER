# Landing gear and water loads

Three comparisons with NACA measurements. The tests are in
`crates/alder-core/tests/validation_ground_water.rs`. No ALDER result changed.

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
unsprung weight; about 1 % on the peak here) and has no tire hysteresis, which the report's loop shows.

The strut stroke is not compared. The measured records stop while the strut is still closing (0.44 ft at 0.158 s and
0.51 ft at 0.15 s); ALDER's largest stroke, reached later, is 0.52 ft and 0.56 ft. At the instants of those
readings the model is about 0.05 ft high, as the report's calculation is.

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

## Not validated

- Rough water, bow and stern landings (figure 2 factors `K1`), unsymmetrical cases, take-off (`23.531`), bottom
  pressures (`23.533`) and auxiliary floats (`23.535`): no published measurement was compared.
- Gear drag and side loads, inclined or metered-pin struts, strut friction, tire hysteresis, pitch coupling between
  legs, spring-back, and the structural-mode amplification.
- Rough-runway and taxi loads (`25.491`): no comparison.
- The static ground load cases are the regulation's equations; they are checked against the printed pages, not
  against measurements.
