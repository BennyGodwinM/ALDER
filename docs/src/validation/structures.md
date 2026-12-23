# Structural margin equations

Comparisons for `alder box` ([Wing box margins](../box.md)), `alder mil-divergence` and `alder mil-crack`.
The tests are in `crates/alder-core/tests/validation_structures.rs`. Every reference number was read from the
page image of the cited report. None of this substantiates a structure: it checks formulas against their
sources and, for crippling, against specimen tests.

## Worked examples

| Quantity | Reference | Reference value | ALDER | Difference |
|---|---|---|---|---|
| Torsion shear stress, 6 x 3 x 0.2 in tube, 100,000 in.lbf | NASA TM X-73306, B8.3.4 Example 1, pages 20 and 21 | 15,394 psi | 15,394 psi | 0.0 % |
| Web shear stress `P / (h_e t)`, thin-web beam | NACA TN 2661, Example 1, printed p. 57 | 18.8 ksi | 18.77 ksi | -0.2 % |
| Elastic web shear buckling, 37.1 x 19.37 x 0.039 in, simple supports | NACA TN 2661, printed p. 57 (0.416 ksi over its restraint factor 1.62) | 256.8 psi | 255.0 psi | -0.7 % |
| Column stress, 6061-T6 square tube at 500 F, `L / rho` = 34.7 | NASA TM X-73306, C1.3.2 sample problem, pages 18 and 19 (read from its chart) | 15,960 psi | 15,911 psi | -0.3 % |

Poisson's ratio 0.33 in the buckling case is **assumed** (the page gives none). The square tube's `Fcc` of
17,030 psi is the manual's, taken as input.

## Crippling against tests

NACA TN 3784, tables 10 and 12 (printed pp. 56 and 58): 48 formed alclad 2024 sections with two to six
corners. The inputs are each test's correlation parameter, which includes the report's cladding factor.
Where table 12's columns disagree (two rows print the yield strengths exchanged), its printed
`F_cc / F_cy` is used.

| Sections | ALDER / test: minimum | mean | maximum |
|---|---|---|---|
| Two corners, 22 tests (`beta` = 3.3) | 0.78 | 0.87 | 0.96 |
| Three to six corners, 26 tests (`beta_c` = 1.1) | 0.81 | 0.86 | 0.91 |

ALDER is below every test. These specimens were formed after heat treatment, which strengthens the corners,
and the report correlates them with `beta_c` = 1.3 (all 26 within 8 %). ALDER has no input for the corner
yield strength, so it takes the lowest coefficient of the tables. Until 2026-12-23 it used 1.30 for every
section of three or more corners; table 15 (printed p. 60) gives 1.1 for formed and 1.2 for extruded ones.

**Clad sheet.** For an alclad stringer give `cladding_fraction`: ALDER multiplies `E` by the report's cladding
factor, equation (66), `(1 + 3 (s_cl/s_cr) f) / (1 + 3 f)`, with `s_cl/s_cr` = 0 (lowest allowable) unless
you give `cladding_stress_ratio`. Without it the allowable of a clad stringer is high. Plate buckling has no
cladding factor: give skin and web properties with the cladding allowed for.

The C1.3.2 sample problem's square tube has `Fcc / Fcy` = 0.64 by the manual's element method (C1.3.1).
Gerard's formula as ALDER applies it gives 0.53, 17 % lower (TN 3784 table 15 would give 0.62 with its
separate coefficient for extruded square tubes, which ALDER has no shape for).

## Torsional divergence

NACA TN 1680 (Diederich and Budiansky, 1948), equation (7), printed pp. 8 and 9: unswept linearly tapered
wings with `GJ` as chord^4 diverge at `q = K1 GJ_r / (m c_r^2 e1 L^2)`.

| Taper ratio | K1, NACA | K1, ALDER | Difference |
|---|---|---|---|
| 0.2 | 2.81 | 2.826 | +0.6 % |
| 0.5 | 2.74 | 2.732 | -0.3 % |
| 1.0 | 2.47 | 2.467 | -0.1 % |
| 1.5 | 2.22 | 2.216 | -0.2 % |

ALDER takes `GJ^(1/4)` as linear between stations, which is exact for these wings, so root and tip stations
are enough; a `GJ` that steps or varies otherwise still needs stations where it changes. Swept wings are not compared: ALDER takes no credit for aft
sweep and refuses forward sweep.

## Crack growth

DOT/FAA/CT-93/69 (Damage Tolerance Assessment Handbook), volume I, printed pp. 3-7 and 3-8: one data set
written as `da/dN = 5e-8 dK^2.3` at R = 0.05 and as the Walker equation `4.76e-8 dK^2.3 / (1 - R)`. ALDER's
Walker law with `gamma = 1 - 1/m` gives the first rate within 0.3 %. The handbook's Forman equation (3-9) and
its truncation of negative-R cycles to R = 0 (p. 3-34) are the forms ALDER uses.

**Threshold.** The handbook's estimate for a threshold not measured at other ratios is `(1 - R)` times the
R = 0 value (equation (3-10)). ALDER applies it above the ratio the value was measured at (`threshold_r`,
default 0) and keeps the given value below it.

## Not validated

- Joint shear-out `P / (2 t (e - d/2))`: no printed source. NASA TM X-73305 B2 treats lugs with empirical
  curves instead. No joint worked example was compared.
- Compression buckling and the interaction: checked against the charts and equations of NACA TN 3781 (see
  [Wing box margins](../box.md)), not against specimen tests. No skin-stringer panel test (NACA TN 3785) was
  compared, because ALDER does not compute panel failure.
- One-corner (angle) crippling: no tabulated test data compared.
- The fuselage shell's smearing, hoop and end stresses, and curvature (NASA SP-8007 cylinder buckling does
  not apply to ALDER's flat panels).
- Crack life: no published life calculation was compared; the integration is tested against the closed-form
  Paris solution in the module's own tests. ALDER takes `beta` from you, so surface-crack solutions such as
  Newman and Raju are not involved.
- Rear lift truss (23.369) and the tail box's Schrenk spread: no published numbers compared.
