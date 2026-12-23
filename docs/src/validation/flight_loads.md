# Validation: vertical-tail loads in rudder kicks

ALDER's yawing manoeuvres (`alder tail`, 25.351 and 23.441; `alder yaw`, 25.353) use a linear fin:
`F = q S (a_d d - a b)` for rudder `d` and sideslip `b`. This page compares that with loads measured in flight by
pressure orifices on the vertical tail of a single-engine fighter (8200 lb, fin and rudder 22.9 ft2). The tests are
in `crates/alder-core/tests/validation_flight_loads.rs`. It is one airplane, and not a compliance showing.

Reference: NACA Report 885 (J. Boshar, 1947,
[NTRS 19930091954](https://ntrs.nasa.gov/citations/19930091954)), rudder kicks of table III (printed p. 45) and
steady sideslips of table II (p. 44).

## Inputs

| Input to ALDER | Value | Source |
| --- | --- | --- |
| fin area | 22.9 ft2 | table I, p. 43 |
| fin lift-curve slope `a` | 1.486 per rad | **digitised** from the line of figure 31 (p. 21), about +/-2 % |
| rudder slope `a_d` | 1.097 per rad | **digitised** from the line of figure 25 (p. 18), about +/-2 % |
| sideslip per rudder | 1.5 | p. 21 |
| damping ratio | 0.215 | **derived** from the sideslip magnification 1.5 the report takes for 300 mph (p. 15) |
| speed and rudder angle | each run's own | tables II and III |

None of these is fitted to the loads compared below. The two slopes are the report's own lines, drawn with its
steady-flight coefficients.

## 1. First load peak: the sudden rudder of 25.351(a) and 23.441(a)(1)

ALDER applies the rudder instantly, before the airplane yaws, so `q S a_d d` should be an upper value. All 29 kicks
from wings level with a recorded rudder angle were compared. At 300 mph (rows marked "on" have power):

| mph, power | rudder, deg | measured, lb | ALDER (a), lb | measured / ALDER |
| --- | --- | --- | --- | --- |
| 296.5 on | 4.51 | 400 | 444 | 0.90 |
| 298.5 on | 4.51 | 450 | 450 | 1.00 |
| 297.0 on | 4.03 | 370 | 398 | 0.93 |
| 296.0 on | 3.86 | 250 | 379 | 0.66 |
| 294.5 off | 4.83 | 485 | 470 | 1.03 |
| 295.5 off | 4.03 | 265 | 394 | 0.67 |
| 299.5 off | 4.90 | 300 | 493 | 0.61 |
| 299.8 off | 4.51 | 190 | 454 | 0.42 |

The mean is 0.78. The low values are slow rudder movements, during which the airplane already yaws (the report's
figure 26). At 200 mph the ratios are 0.65 to 1.12. So the sudden value is conservative, or at worst 12 % low.

**Not conservative at low speed with power:** at 100 mph the ratios of the three power-on kicks are 0.99, 1.12 and
**1.54**; power-off they are 0.64 to 1.09. ALDER puts no propeller slipstream on the fin unless you give
`directional.fin_dynamic_pressure_ratio` above 1; these comparisons use none. That the slipstream is the cause is an
inference.

## 2. Second load peak: overswing and return of the rudder

Here the airplane is at its largest sideslip and, as the report finds, the pilot has usually returned the rudder
towards neutral at about that time. ALDER's cases at 300 mph, all opposing the rudder, in lb:

| mph, power | measured | 25.351(b) rudder held | 25.351(d) neutral, static sideslip | neutral at overswing | 25.353(b) reversal |
| --- | --- | --- | --- | --- | --- |
| 296.5 on | 1458 | 911 | 903 | 1355 | 1800 |
| 298.5 on | 1400 | 923 | 915 | 1374 | 1824 |
| 297.0 on | 1185 | 817 | 810 | 1215 | 1614 |
| 296.0 on | 1067 | 777 | 770 | 1156 | 1535 |
| 294.5 off | 1539 | 962 | 954 | 1432 | 1901 |
| 295.5 off | 1150 | 808 | 801 | 1203 | 1597 |
| 299.5 off | 1077 | 1010 | 1001 | 1502 | 1995 |
| 299.8 off | 1111 | 931 | 923 | 1386 | 1840 |

"Neutral at overswing" is the sum of ALDER's 25.353(a) and (b) forces. No rule asks for it; it is the closest to
what the pilot did. For all 18 kicks at 200 and 300 mph:

- **25.351 with the airplane's damping is exceeded by up to 65 %** (measured / largest of (b), (c), (d): up to 1.65).
  This is the regulation, not an ALDER error: 25.351(d) returns the rudder from the *static* sideslip. A pilot who
  reverses at the overswing is outside it.
- Without `rudder.yaw_damping_ratio` (overswing factor 2), 25.351(b) covers every kick within 9 %.
- Neutral at overswing covers them within 10 %; 25.353(b) (ultimate, powered rudders under 14 CFR) covers all of
  them with at least 17 % to spare.
- 23.441(a)(3), 15 degrees of yaw with the rudder neutral, covers every 300 mph kick (about 1970 lb against at most
  1539 lb).

If your pilots can return the rudder at the overswing, set `rudder.return_at_overswing = true` to get the "neutral at
overswing" load where 25.353 does not apply.
The same is true of the `yaw_mil` rudder kicks, which have no return to neutral; the MIL-A-8861B(AS) 3.3.3 text was
not re-read to see whether it asks for one.

## 3. Steady sideslip, 25.351(c)

All 24 power-off runs of table II with at least 1 degree of rudder, 100 to 220 mph. Summed over the runs, ALDER is
13 % above the measured loads; single runs are 0.65 to 1.43 times them. The static load is the small difference of
the rudder and sideslip terms (`a_d - 1.5 a` is about half of `1.5 a`), so an error of 10 % in the sideslip per
rudder gives about 20 % in this load. In the power-on runs the measured sideslip per rudder ranges from 0.8 to 4, so
the report's single value does not describe them and they are not compared.

## The fin slope estimate

When `rudder.cl_alpha_per_rad` is not given, ALDER uses the Helmbold
slope from the aspect ratio. For this fin (height above the fuselage 5.67 ft, total area 22.9 ft2, aspect ratio
1.40) it gives 1.99 per rad against 1.49 in flight: **34 % high**. The estimate raises the gust and returned-rudder
loads of this fin; where the rudder and sideslip terms oppose each other it can move the total either way. Give the slope
where you have it.

## Not validated

- The load **distribution** over fin and rudder, the fishtail manoeuvres, and kicks from an initial sideslip.
- Transport airplanes, powered rudders, Mach number effects, and the sidewash factor.
- **Speed brakes and spoilers extended** in gusts (25.373(a)): no flight or tunnel gust-load data were found. ALDER
  only takes your lift-curve slope and downwash gradient with the device out.
- Flap loads, hinge moments, tabs, rolling manoeuvres and canard loads: these depend on coefficients you give, and
  no published case with both the coefficients and the measured loads was compared.
- Engine mount torques and gyroscopic moments, ground gust loads and Appendix A are the printed formulas; nothing
  here compares them with measurements.
