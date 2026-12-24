# Validation: lateral and antisymmetric gust

This page compares ALDER's lateral gust model (`alder gust --lateral`, `alder turbulence --lateral`) with public
data. The tests are in `crates/alder-core/tests/validation_lateral.rs`
(`cargo test -p alder-core --test validation_lateral -- --nocapture` prints the tables).

It does **not** make the lateral analysis a means of compliance with 14 CFR 25.341.

| What | Result |
| --- | --- |
| Fin load response to side gust, sway and yaw, quasi-steady | Matches a published calculation within 2 % |
| Fin gust load, one degree of freedom, unsteady lift | Within 2 % of the 23.443 formula at mass ratios of 50 and more; 10 % at 3 |
| Dutch roll and roll mode of three airplanes | Trend right, errors large: see below |
| Default unsteady lift on a yawing fin | Not validated; raises the resonant load, probably too much (section 1) |
| Roll, wing loads, elastic modes, round-the-clock and multi-axis loads | Not validated |

## 1. Vertical tail load in a side gust: NACA TN 3741

J. Funk and R. H. Rhyne, *An investigation of the loads on the vertical tail of a jet-bomber airplane resulting
from flight through rough air*, NACA TN 3741, October 1956
([NTRS 19930084537](https://ntrs.nasa.gov/citations/19930084537)). The report calculates the tail load transfer
function of a jet medium bomber in sway and yaw (eq. 9, p. 15) and compares its rms load with flight measurement.
The airplane is the B-45: the report does not name it, but its reference 9 (NACA RM L52G21,
[NTRS 19930087215](https://ntrs.nasa.gov/citations/19930087215)) is the B-45A, and the span (89.04 ft) and wing area
agree. Earlier versions of this page and its test said B-47; no number changes.

Inputs, from Table I (p. 24) and Table IV (p. 27):

| ALDER input | Value (rearward / forward c.g.) | How obtained |
| --- | --- | --- |
| mass, yaw inertia | 60,200 / 61,200 lb; 699,000 / 735,000 slug ft² | published |
| air density, equivalent airspeed | 0.002233 / 0.002337 slug/ft³; 662 / 652 ft/s | published (last digits of the densities hard to read) |
| fin area, mean chord, lift-curve slope | 127.8 ft², 9.57 ft, 1.83 per rad | published |
| fin position | quarter chord 32.1 / 32.9 ft aft of the c.g., no sweep or taper | published tail length |
| body side force | total C_Yβ 0.25 less the fin's share, at the c.g. | the report takes the yaw moment to come from the tail only |
| load read | fin side force × 96/127.8 | the report measures the 96 ft² above its strain gages |

Response |load / gust velocity| with quasi-steady lift, ALDER against eq. (9), at 0.2 to 1.6 cycles/s: within 2 %.
Rms load, using the report's gust spectrum (eq. 10, L = 1000 ft). The report does not give the gust intensity
in a usable form, so the ALDER figure is the report's value scaled by the ratio of the two responses (derived):

| c.g. | Report calculation (Fig. 5) | ALDER quasi-steady | ALDER unsteady | Flight (Fig. 5, two filters) |
| --- | --- | --- | --- | --- |
| rearward | 712 lb | 711 lb | 824 lb | 852, 840 lb |
| forward | 829 lb | 829 lb | 957 lb | 917, 910 lb |

ALDER's continuous-turbulence integral (`A_bar`, the 25.341(b) von Karman spectrum) on this model also matches the
same spectrum integrated over eq. (9) within 1 %.

Two warnings:

- **The unsteady lift (ALDER's default) is not confirmed** and is probably too high on this fin. See below.
- **The report's Figure 8 (plotted response) does not follow from its own tables.** It peaks at about 0.333
  cycles/s (digitised); eq. (9) with Tables I and IV, and ALDER, peak at 0.37 to 0.38, near the measured 0.36
  (p. 19). The plotted peak is also 14 to 18 % lower. Figure 8 is not used as a check.

### Why the unsteady load is higher

ALDER's unsteady rms load is 15 to 16 % above the report's calculation and its resonant peak 37 to 38 % above. It is
not a programming error: a direct solution of ALDER's stated equations matches its model within 0.001 % at every
frequency tried. The difference is the assumptions, changed here one group at a time (rearward / forward c.g.; rms
and peak are ratios to eq. 9 of the report):

| Model | rms | rms load, lb | Resonant peak |
| --- | --- | --- | --- |
| Quasi-steady | 1.00 / 1.00 | 711 / 829 | 1.00 / 1.00 |
| + two-dimensional apparent mass and gust penetration from body to fin | 0.92 / 0.92 | 653 / 763 | 0.85 / 0.85 |
| + Küssner lag of the gust (the report also lags the gust) | 0.90 / 0.91 | 643 / 751 | 0.84 / 0.85 |
| **+ Wagner lag of the airplane's motion: ALDER's default** | **1.16 / 1.16** | **824 / 957** | **1.38 / 1.37** |
| ALDER with Jones' lift functions for aspect ratio 6 | 0.95 / 0.96 | 679 / 793 | 0.92 / 0.93 |
| ALDER with Jones' lift functions for aspect ratio 3 | 0.94 / 0.94 | 667 / 779 | 0.89 / 0.89 |
| the same without apparent mass | 1.02 / 1.03 | 728 / 849 | 1.05 / 1.06 |
| ALDER with the flow angle at the 3/4 chord | 1.08 / 1.08 | 772 / 898 | 1.21 / 1.21 |
| quasi-steady with the flow angle at the 3/4 chord | 0.95 / 0.95 | 677 / 791 | 0.91 / 0.91 |

- **The cause is the two-dimensional Wagner function on the airplane's motion.** A lagged weathercock stiffness feeds
  energy into the Dutch roll. The report lags only the gust.
- This fin has aspect ratio about 1.4 (about 2.1 effective with the horizontal tail, NACA RM L52G21). With the
  finite-aspect-ratio lift functions of R. T. Jones (NACA Report 681,
  [NTRS 19930091758](https://ntrs.nasa.gov/citations/19930091758), eq. 29 and 45), even at aspect ratio 3, the
  lowest given, the increase disappears. The lift missing at the first instant falls with aspect ratio (0.50, 0.36,
  0.28 for two dimensions, 6 and 3), so a fin of lower aspect ratio should lag less still (inference).
- **ALDER takes the flow angle of a yawing (or pitching) surface at its quarter chord.** Two-dimensional unsteady
  theory takes it at the three-quarter chord (NACA Report 681, eq. 32 and 33), which adds damping. The quarter
  chord is the usual stability-derivative convention, and it is what makes the quasi-steady model match eq. 9. It
  matters only where the chord is not small against the tail arm (here 4.8 ft against 32 ft).
- The flight values (840 to 917 lb) lie above the quasi-steady calculation and near ALDER's unsteady one. That
  proves nothing: the report puts its own shortfall down to uncertain derivatives and gust spectra.

ALDER is unchanged. It takes no fin lift function as input; `--quasi-steady` gives the other bound. On this
airplane the finite-span results are within 6 % of the quasi-steady rms, but the quasi-steady value is also 9 to
17 % below flight, so this is no reason to use `--quasi-steady` for design.

## 2. One-degree-of-freedom fin gust formula: 14 CFR 23.443(c)

1 January 2017 edition, p. 229: `L = K_gt U_de V a S / 498`, `K_gt = 0.88 μ / (5.3 + μ)`,
`μ = (2 W / (ρ c g a S)) (K / l)²`, with the 1-cosine gust of 23.333(c)(2)(i) (p. 218), 25 chords long. ALDER
uses a gradient distance of 12.5 fin mean chords (our reading: the clause defines the chord for the wing).

ALDER fin side force, unsteady lift, divided by the formula:

| Case | Mass ratio μ | ALDER / formula |
| --- | --- | --- |
| Formula's own idealisation (mass `I_zz / l²` at the fin) | 3 | 0.90 |
| | 5 to 20 | 0.93 to 0.98 |
| | 50 to 1100 | 1.00 to 1.02 |
| Sway and yaw, fin only (the three airplanes of section 3, 27 conditions) | 97 to 1100 | 0.93 to 1.01 |
| Full model with body and wing roll (same) | 97 to 1100 | 0.72 to 1.00 |

The formula has no weathercock stiffness, sway, roll or body, so only the first block is a test of accuracy.

## 3. Dutch roll and roll mode: NASA CR-2144

R. K. Heffley and W. F. Jewell, *Aircraft Handling Qualities Data*, NASA CR-2144, December 1972
([NTRS 19730003312](https://ntrs.nasa.gov/citations/19730003312)): JetStar (10 flight conditions), Convair 880M
(7) and Boeing 747 (10). Page numbers are the printed ones.

| Airplane | Mass, inertia, flight condition | Derivatives | Published roots |
| --- | --- | --- | --- |
| JetStar | Table VII-2, p. 183 | VII-7, p. 188 | VII-8, p. 189 |
| 880M | VIII-3, p. 200 | VIII-8, p. 205 | VIII-9, p. 206 |
| 747 | IX-3, p. 229 | IX-8, p. 234 | IX-9, p. 235 (augmentation off) |

The report's own equations built from the transcribed numbers reproduce its frequencies within 1 %, damping
ratios within 0.0015 and roll time constants within 1 %, so the data were read correctly.

How ALDER's inputs were made:

| ALDER input | How obtained |
| --- | --- |
| mass, roll and yaw inertia | published, rotated from body to stability axes (ALDER has no product of inertia) |
| wing area, span, lift-curve slope | published; the slope is digitised for the JetStar (p. 174) and 747 conditions 3 to 10 (p. 220) |
| wing taper, sweep; fin area, height, taper, sweep, position | **digitised** from the three-view drawings (pp. 169, 196, 213), about ±10 % on area |
| 747 c.g. height | **assumed** on the fuselage reference line (not given) |
| fin lift-curve slope | ALDER's default (Helmbold), dynamic pressure ratio and sidewash factor 1 |
| body side force and yaw moment | **derived**: published C_Yβ and C_nβ less the fin's share |
| effective dihedral | **derived**: fin plus wing give the published C_lβ |

So the three static derivatives match by construction. The rate derivatives and the modes are ALDER's own.
Changing the digitised fin by 5 % in position or 10 % in area moves the frequency by under 1 % and the damping
ratio by under 0.02. ALDER's modes are fitted to its free response after a short gust, quasi-steady.

`ω` = Dutch roll frequency (rad/s), `ζ` = its damping ratio, `R` = 1/T of the roll mode (1/s).

| Airplane, condition | ω ref | ω ALDER | diff | ζ ref | ζ ALDER | diff | R ref | R ALDER | diff |
|---|---|---|---|---|---|---|---|---|---|
| JetStar 1 | 1.45 | 1.24 | -14% | 0.083 | 0.123 | +0.039 | 1.95 | 2.46 | +26% |
| JetStar 2 | 1.39 | 1.20 | -13% | 0.023 | 0.110 | +0.087 | 0.96 | 0.95 | -0% |
| JetStar 3 | 1.97 | 1.87 | -5% | 0.073 | 0.111 | +0.038 | 1.45 | 1.77 | +22% |
| JetStar 4 | 2.47 | 2.38 | -4% | 0.086 | 0.112 | +0.027 | 1.89 | 2.41 | +28% |
| JetStar 5 | 1.37 | 1.23 | -10% | 0.015 | 0.082 | +0.067 | 0.74 | 0.74 | +0% |
| JetStar 6 | 1.86 | 1.79 | -4% | 0.050 | 0.081 | +0.031 | 1.04 | 1.25 | +20% |
| JetStar 7 | 2.45 | 2.41 | -2% | 0.069 | 0.078 | +0.009 | 1.42 | 1.92 | +35% |
| JetStar 8 | 1.26 | 1.15 | -8% | 0.004 | 0.056 | +0.052 | 0.50 | 0.46 | -8% |
| JetStar 9 | 1.46 | 1.40 | -4% | 0.027 | 0.055 | +0.029 | 0.58 | 0.65 | +13% |
| JetStar 10 | 1.69 | 1.66 | -1% | 0.045 | 0.053 | +0.007 | 0.68 | 0.95 | +39% |
| Convair 880M 1 | 1.02 | 0.74 | -28% | 0.119 | 0.215 | +0.096 | 1.50 | 1.55 | +3% |
| Convair 880M 2 | 1.11 | 0.89 | -20% | 0.136 | 0.201 | +0.065 | 1.69 | 1.87 | +11% |
| Convair 880M 3 | 1.41 | 1.24 | -12% | 0.112 | 0.142 | +0.030 | 1.12 | 1.38 | +23% |
| Convair 880M 4 | 1.88 | 1.74 | -8% | 0.132 | 0.142 | +0.010 | 1.17 | 2.08 | +78% |
| Convair 880M 5 | 1.33 | 1.12 | -16% | 0.105 | 0.121 | +0.016 | 0.79 | 1.03 | +30% |
| Convair 880M 6 | 1.43 | 1.27 | -11% | 0.090 | 0.119 | +0.029 | 0.87 | 1.26 | +45% |
| Convair 880M 7 | 1.54 | 1.39 | -10% | 0.093 | 0.118 | +0.025 | 0.88 | 1.40 | +59% |
| Boeing 747 1 | 0.73 | 0.48 | -34% | 0.088 | 0.206 | +0.118 | 1.11 | 1.11 | +0% |
| Boeing 747 2 | 0.75 | 0.55 | -26% | 0.107 | 0.208 | +0.101 | 1.23 | 1.45 | +18% |
| Boeing 747 3 | 1.06 | 0.93 | -12% | 0.126 | 0.202 | +0.076 | 1.23 | 1.57 | +27% |
| Boeing 747 4 | 1.40 | 1.34 | -4% | 0.153 | 0.199 | +0.046 | 1.56 | 2.06 | +32% |
| Boeing 747 5 | 0.86 | 0.72 | -17% | 0.069 | 0.160 | +0.091 | 0.74 | 0.88 | +18% |
| Boeing 747 6 | 1.07 | 0.99 | -8% | 0.082 | 0.146 | +0.064 | 0.91 | 1.13 | +24% |
| Boeing 747 7 | 1.31 | 1.28 | -3% | 0.098 | 0.137 | +0.039 | 1.06 | 1.31 | +24% |
| Boeing 747 8 | 0.79 | 0.70 | -12% | 0.057 | 0.102 | +0.045 | 0.46 | 0.57 | +23% |
| Boeing 747 9 | 0.95 | 0.85 | -11% | 0.035 | 0.112 | +0.077 | 0.56 | 0.63 | +11% |
| Boeing 747 10 | 1.02 | 1.00 | -2% | 0.093 | 0.082 | -0.011 | 0.48 | 0.86 | +79% |

Mean size of the error: frequency 11 %, damping ratio 0.049, roll mode 26 %. ALDER's frequency is always low,
worst at flaps-down conditions (880M 1 and 2, 747 1 and 2; up to 34 %). Its damping is high in all but one case,
and several-fold high where the real airplane is lightly damped (JetStar 8). No spiral root exists in ALDER.

### Where the differences come from

With the report's four rate derivatives put into ALDER's equations, the modes equal those of the report's
equations without gravity and without I_xz. The differences above are therefore only these:

| Cause | ALDER | Published |
| --- | --- | --- |
| C_np: the wing's yawing moment due to roll is missing | +0.04 to +0.05 | −0.22 to +0.02 |
| C_nr: the wing's yaw damping is missing | −0.11 to −0.16 | −0.15 to −0.36 |
| C_lr: rolling moment due to the wing's lift in yaw is missing | 0.04 to 0.07 | 0.04 to 0.31 |
| C_lp: strip theory, still high | −0.43 to −0.64 | −0.24 to −0.50 |

C_np mainly affects Dutch roll damping and C_lp the roll mode. The first three depend on the wing lift
coefficient; ALDER does not model them.

Gravity and I_xz (stability axes), from the report's equations with and without them:

| | frequency | damping ratio | roll mode |
| --- | --- | --- | --- |
| mean change | 6 % | 0.025 | 5 % |
| largest change | 13 % | 0.075 | 12 % |

**What this means for loads.** ALDER's quasi-steady Dutch roll damping is usually too high. Near resonance the
load goes as 1/ζ and the rms turbulence load roughly as 1/√ζ, so quasi-steady lateral turbulence loads can be
well below those of the real airframe. The default two-dimensional lag works in the other direction (section 1),
by an amount that is not validated either. The peak of a discrete gust depends much less on damping.

## Errors found and fixed

- **The wing used the symmetric lift-curve slope for antisymmetric loads.** A rolling load has twice the induced
  angle, so the slope is lower. The wing strips now use `(A + 2 cos Λ) / (A + 4 cos Λ)` times the given slope
  (`A` aspect ratio, `Λ` quarter-chord sweep), from the lifting-line results of T. A. Toll and M. J. Queijo,
  NACA TN 1581, 1948, eq. 6 (p. 9) and eq. 27 (p. 17)
  ([NTRS 19930082233](https://ntrs.nasa.gov/citations/19930082233)). On the CR-2144 airplanes C_lp went from
  1.4 to 2.3 times the published value to 1.2 to 2.0 times, and the mean roll mode error from 52 % to 26 %
  (mean damping ratio error rose slightly, 0.044 to 0.049). This lowers the lateral-gust wing loads and roll
  acceleration. If you derive `wing_effective_dihedral_deg` from a wind-tunnel C_lβ, use the reduced slope:
  `C_lβ(wing) = −Γ a_reduced (1 + 2λ) / (6 (1 + λ))`, λ the taper ratio.
- **A stabilising body yaw moment was ignored.** A negative `body_cn_beta_per_rad` was silently replaced by
  zero. It now puts the body side force aft of the c.g. A yaw moment given without a side force now warns.

## Not validated, and what would be needed

| Item | Source needed |
| --- | --- |
| Unsteady lift on a yawing, low-aspect-ratio fin | Measured fin loads in forced yaw. Published finite-aspect-ratio lift functions (section 1) stop at aspect ratio 3 |
| Tuned 25.341(a) lateral gust loads against flight | Measured side-gust time history together with fin root loads |
| Effect of roll on the fin load; wing root and nacelle loads in a side gust | A published three-degree-of-freedom lateral gust calculation with its inputs |
| Antisymmetric wing modes, fin bending, fin torque and bending distribution | A published modal model with calculated or measured loads |
| Round-the-clock and multi-axis combinations | A published worked example |
| Fin lift-curve slope, sidewash, body side force | Set from data here, not predicted. For the B-45 fin, ALDER's default slope is 10 % above the report's flight value |
