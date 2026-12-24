# Validation: discrete gust against gust-tunnel tests

ALDER's dynamic gust model (rigid airplane) against free-flying models flown through jets of air in the Langley
gust tunnel. The tests are in `crates/alder-core/tests/validation_gust_tunnel.rs` (add `-- --nocapture` for the
tables). It is not a compliance showing.

**The main result: ALDER can be low for short gusts.** On a straight wing of aspect ratio 6 its load factor was
12 % below the measurement in a sharp-edged gust and 3 % below with the gust rising over 9 chords. The cause is
ALDER's two-dimensional lift-growth functions: on a finite wing the lift builds up faster.

## Straight and swept wing, NACA TN 1528

H. B. Pierce, *Tests of a 45 degree sweptback-wing model in the Langley gust tunnel*, NACA TN 1528, 1948
([NTRS 19930082210](https://ntrs.nasa.gov/citations/19930082210)). Models, table I: straight wing 9.875 lb,
6.00 ft2, aspect ratio 6, lift slope 4.41 (measured); swept wing 9.25 lb, 6.05 ft2, aspect ratio 3, lift slope
3.12 (the report's cosine of sweep times 4.41; the force test gave 2.58). 60 mph, 10 ft/s. The gust rises within
about half a chord (figure 7); it is taken as sharp edged.

The measured values are table II's "reduced to zero pitch" (an approximate correction by the report; the pitch
inertia is not published, so ALDER is run without pitch). ALDER takes 1-cosine gusts only, so its ramp response
is added up from its own responses to short steps.

| Model, gust | Measured, g | ALDER | Report's calculation | Aspect-ratio-6 lift functions |
| --- | --- | --- | --- | --- |
| Straight, sharp edge | 2.03 | 1.79 (**-12 %**) | 1.96 | 2.04 (+1 %) |
| Straight, 9 chords | 1.67 | 1.61 (-3 %) | 1.65 | 1.69 (+1 %) |
| Swept, sharp edge | 1.34 | 1.32 (-1 %) | 1.35 | |
| Swept, 9 chords | 1.03 | 1.18 (+14 %) | 1.05 | |

The last column is an independent solution in the test with R. T. Jones' functions for an elliptic wing of aspect
ratio 6; the same solution with the two-dimensional functions gives ALDER's numbers within 1 %. On the swept
model ALDER's penetration delay changes the peak by less than 0.5 %; the report also shortens the lift growth
there, which ALDER does not.

## What this means for 25.341

`alder gust` searches gradient distances of 30 to 350 ft, which on many airplanes starts at a few chords. Solving
a rigid airplane in heave with both sets of functions, 1-cosine gusts of 2.5 to 30 chords, the **largest** load
factor with the aspect-ratio-6 functions is above the two-dimensional one by:

| Mass ratio `2 W / (rho c a g S)` | 10 | 20 | 50 |
| --- | --- | --- | --- |
| Above ALDER | +13 % | +11 % | +7 % |

These are for aspect ratio 6 with the same lift slope; a higher aspect ratio is closer to two dimensions. At
TN 2964's gradient of 12.5 chords the difference is a few percent. AC 25.341-1 accepts a two-dimensional
analysis, and ALDER has no finite-span option. On a light or low-aspect-ratio straight wing, compare the rigid
result of `alder gust` with the `Kg` formula of `alder loads`.

## Static margin and pitch, NACA TN 1976

*Summary of information relating to gust loads on airplanes*, NACA TN 1976
([NTRS 19930083192](https://ntrs.nasa.gov/citations/19930083192)), a tailed model at three CG positions (table XI,
figure 35; measured points digitised, about +/-0.03 g). Moving the CG aft cuts the static margin, which is also
what a fuselage pitching moment does. Smallest tail (0.199 ft2 at 0.91 ft), 1.27 lb, 6 ft/s; the tail lift slope
(3.5 per rad) and downwash (0.5) are not printed and are **assumed** (changing them moves ALDER by under 0.02 g).

| Gust rises over | Measured at 17.5 / 25 / 30 % chord, g | ALDER | Change 17.5 to 30 %: measured / ALDER |
| --- | --- | --- | --- |
| 0 chords | 1.64 / 1.71 / 1.68 | 1.30 / 1.33 / 1.36 | +2 % / +5 % |
| 8 chords | 1.37 / 1.39 / 1.59 | 1.13 / 1.20 / 1.26 | +16 % / +12 % |
| 16 chords | 1.13 / 1.11 / 1.51 | 0.75 / 0.90 / 1.02 | +33 % / +36 % |

The **change** with CG position over the whole range agrees; the steps between do not (the measurements are not
smooth). The **level** is 17 to 34 % low in ALDER. The report's own calculation of this model (table XII, 1.76 g
for the sharp edge at 25 %) is also well above ALDER, and above the aspect-ratio-6 solution; the difference could
not be reconciled from what the report prints, so the test conditions of these points are uncertain.

## Not validated

* The `[longitudinal]` fuselage normal force: no published case with its inputs and a gust result was found.
  TN 1528 found that adding a fuselage to its swept model changed the load factor by 3 % or less (1.48 to 1.43 g
  and 1.13 to 1.12 g with pitch), but gives no fuselage force data.
* Pitch on a swept wing, a canard or a tailless airplane, and any full-scale flight measurement.
