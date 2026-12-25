# Validation: gust and turbulence response

These are comparisons of ALDER's vertical gust model with published **calculations** (not flight tests) for an airplane that can only move up and down, rigid or with one wing bending mode. They say nothing about pitch or the tail. Measurements on models are on the [gust-tunnel page](gust_tunnel.md): there ALDER is up to 12 % **low** for short gusts. The downwash lag has [its own page](downwash.md). ALDER's results are not a compliance showing.

## Discrete gust: alleviation factor against mass ratio

Reference: NACA TN 2964 (K. G. Pratt, 1953, [NTRS 19930084025](https://ntrs.nasa.gov/citations/19930084025)), the work behind NACA Report 1206 and the `Kg` formula. Rigid airplane, heave only, unsteady lift, one-minus-cosine gust with a gradient distance of 12.5 chords (figure 2; lift functions on printed p. 7).

Inputs to ALDER: rectangular wing, no modes, indicial lift, mass set from `mu = 2 m / (a rho c S)`. TN 2964 normalises its lift functions, so the lift-curve slope `a` matters to ALDER only through the apparent mass; **a = 5.0 per rad is assumed** (2 pi changes the results by less than 0.7 %). `Kg` is the peak load factor increment divided by the quasi-steady one, `a rho S V U / (2 W)`.

| Mass ratio | TN 2964 `Kg` (digitised) | ALDER | Difference |
| --- | --- | --- | --- |
| 3 | 0.315 | 0.305 | -3.2 % |
| 5 | 0.426 | 0.420 | -1.5 % |
| 10 | 0.584 | 0.576 | -1.3 % |
| 20 | 0.699 | 0.705 | +0.8 % |
| 30 | 0.753 | 0.761 | +1.0 % |
| 50 | 0.805 | 0.812 | +0.8 % |
| 100 | 0.840 | 0.855 | +1.8 % |

The reference values are **read from the figure** (about +/-0.007). The peak also comes at the right place: figure 1 has it at 10, 13 and 13.5 chords for mass ratios 3, 20 and 100 (digitised, about +/-0.25); ALDER gives 10.1, 12.9 and 13.8.

The differences have known causes. ALDER adds the apparent mass of the air, which TN 2964 does not (it matters for light airplanes), and uses R. T. Jones' two-term Küssner function where TN 2964 uses a three-term one. TN 2964 itself says finite-aspect-ratio lift functions would change its results by less than 5 %.

## Continuous turbulence: rms response factor

Reference: NACA Report 1272 (Press, Meadows and Hadlock, 1956, [NTRS 19930091002](https://ntrs.nasa.gov/citations/19930091002)), figure 7 and equations (21), (22), printed pp. 13-14: Y. C. Fung's response factor for a rigid airplane in vertical motion with unsteady lift, against the mass parameter `K = 4 W / (g pi rho S c)` and chord over turbulence scale `c/L`.

The report uses the **Dryden** spectrum, not the von Karman spectrum of 25.341(b). The test therefore integrates ALDER's own frequency response against the report's spectrum. Inputs: rectangular wing, lift-curve slope 2 pi. The value compared is `A_bar (1+K)/K / (rho V S a / 2W)`; the `(1+K)/K` puts back the apparent mass term that the figure leaves out.

| c/L | K | Figure 7 (digitised) | ALDER | Difference |
| --- | --- | --- | --- | --- |
| 0.002 | 225 | 0.365 | 0.381 | +4.4 % |
| 0.002 | 975 | 0.641 | 0.660 | +3.0 % |
| 0.004 | 225 | 0.464 | 0.505 | +8.9 % |
| 0.004 | 975 | 0.752 | 0.782 | +4.0 % |
| 0.006 | 225 | 0.539 | 0.583 | +8.2 % |
| 0.006 | 975 | 0.805 | 0.837 | +4.0 % |
| 0.01 | 225 | 0.637 | 0.679 | +6.6 % |
| 0.01 | 975 | 0.845 | 0.886 | +4.8 % |

All 16 points in the test (K = 225, 425, 625, 975) are between +3.0 % and +8.9 %, well outside the reading
uncertainty of about +/-0.006.

### Why ALDER is higher

The report does not say which unsteady lift functions Fung used. Writing the same airplane in closed form and
swapping them shows that two simpler, older choices reproduce the figure:

- gust lift `|S(k)|^2 = 1/(1 + 2 pi k)` (`k` is the reduced frequency on the semichord; Liepmann's approximation,
  given as equation (49) of NACA Report 1181, [NTRS 19930092204](https://ntrs.nasa.gov/citations/19930092204)), and
- no wake lag on the lift from the airplane's own heaving motion.

With these, all 16 points are within -1.4 % to +2.3 % of the figure (mean +0.3 %), about the reading uncertainty.
This is an **inference** from the match, not something the report states.

The mean difference of 5.2 % splits as follows (computed once with exact Theodorsen and Sears functions; not part
of the test):

| Part | Effect on ALDER against figure 7 |
| --- | --- |
| ALDER keeps the wake lag on the airplane's own motion; the figure appears not to | +1.4 % |
| R. T. Jones' Küssner approximation against the exact two-dimensional Sears function | +1.7 % |
| Exact Sears function against `1/(1 + 2 pi k)` | +1.8 % |
| Left over (reading the figure) | +0.3 % |

ALDER is therefore about 1.5 % above exact two-dimensional theory, on the high (conservative) side, mainly
because of the Jones approximation, which it also uses for discrete gusts. The other parts come from the chart being simpler than
ALDER. ALDER's calculation is unchanged. Its state-space model agrees with the closed form using the same Jones
functions within 0.2 %.

## Flexible wing: NACA TN 2763

J. C. Houbolt and E. E. Kordes, *Gust-response analysis of an airplane including wing bending flexibility*, NACA TN 2763, 1952 ([NTRS 19930083540](https://ntrs.nasa.gov/citations/19930083540)): heave and the first symmetrical bending mode, strip theory. Test: `crates/alder-core/tests/validation_flexible_gust.rs` (add `-- --nocapture` to print the tables).

ALDER's `[[flexible]]` model solves the same two equations of motion. Two assumptions differ. ALDER always adds the apparent mass of the air, which the report leaves out. ALDER grows the lift with the two-dimensional Wagner function, on half of each wing's mean chord weighted by chord; the report uses the midspan semichord.

### Dynamic response factor (example airplane B, figure 7)

Here the report uses the two-dimensional lift functions too (the same R. T. Jones approximations as ALDER). `K` is the largest wing bending moment over the quasi-steady one in a **half-sine** gust, `H` chords to the peak. ALDER takes only 1-cosine gusts, so its half-sine response is added up from its own responses to short steps (the model is linear). Figure values are digitised (about +/-0.008).

| H, chords | K rigid: TN 2763 / ALDER | K flexible: TN 2763 / ALDER | Flexible over rigid: TN 2763 / ALDER |
| --- | --- | --- | --- |
| 1 | 0.338 / 0.326 | 0.291 / 0.267 | 0.86 / 0.82 |
| 2 | 0.410 / 0.392 | 0.472 / 0.456 | 1.15 / 1.17 |
| 3 | 0.430 / 0.417 | 0.529 / 0.530 | 1.23 / 1.27 |
| 4 | 0.440 / 0.428 | 0.531 / 0.541 | 1.21 / 1.26 |
| 6 | 0.440 / 0.430 | 0.490 / 0.506 | 1.11 / 1.18 |
| 8 | 0.431 / 0.421 | 0.455 / 0.459 | 1.06 / 1.09 |
| 10 | 0.411 / 0.406 | 0.421 / 0.422 | 1.02 / 1.04 |

Solving the report's equations independently in the test gives its figure within 0.012, and the same equations with the apparent mass added give ALDER's numbers within 0.003. The apparent mass is 2 % of the airplane but **19 % of the generalised mass of this bending mode**, which lowers the mode's frequency. That is why ALDER's flexible moment is 8 % lower at `H` = 1 (below the 30 ft, 2.2 chords here, that 25.341 starts at) and 3 % lower at 2, and slightly higher for long gusts.

The wing is not published for this airplane. The test uses a constant-chord wing and a mode shape with the tabulated `r1`, `r2` and `r3`; the equations depend on nothing else.

### Sharp-edged gust (example airplane A, figure 6)

A 10 ft/s sharp-edged gust at 210 mph. The chord (figure 4) and mode shape (figure 5) are digitised; they give the report's `r1` and `r2` within 1 %. The mass distribution is replaced by two point masses with the report's first moments, which is all the bending moment depends on. The report gives no station positions; they follow from its `r3` (0.09 and 0.27 of the semi-span). The curves of figure 6 are digitised (about +/-0.04 in and +/-0.05 ksi); the dashed ones are the report's "more precise" method, which sums loads along the span as ALDER does.

| Peak | Dashed (its reference 1) | Solid (its own method) | ALDER | ALDER against dashed |
| --- | --- | --- | --- | --- |
| Wing tip bending deflection, in | 5.51 | 5.74 | 6.38 | +16 % |
| Fuselage station stress, ksi | 5.70 | 5.59 | 6.20 | +9 % |
| Engine station stress, ksi | 5.05 | 4.91 | 5.41 | +7 % |

**ALDER is higher.** Here the report uses the lift function of a wing of aspect ratio 6, which grows faster than the two-dimensional one and so damps the wing's motion more. The report's equations, solved in the test, give 5.43 ksi at the fuselage station (3 % under the solid curve). Changing one assumption after another raises that by: apparent mass 0.4 %, two-dimensional Wagner function 8 %, ALDER's shorter semichord 4 %. So on this airplane ALDER's flexible gust loads are on the high side of a finite-aspect-ratio calculation. ALDER's calculation is unchanged.

## Flexible wing: torsion

`crates/alder-core/tests/validation_torsion.rs`, for modes with `twist_rad_per_m`:

| Check | Reference | Result |
| --- | --- | --- |
| Pitching and plunging section with gust: accelerations, shear and torque against frequency | Theodorsen's equations (NACA Report 496) with R. T. Jones' Wagner and Kuessner functions, written out again in the test | agree to 1e-9 |
| Uniform cantilever wing, divergence speed | `q = pi^2 GJ / (4 l^2 c e a)` (Bisplinghoff, Ashley and Halfman, ch. 8) | stable 2 % below, unstable 2 % above |
| Same wing, lift, root bending and torque of the twisted wing | `tan(kl)/(kl)` lift effectiveness, `k^2 = q c a e / GJ` | within 0.2 % |
| Uniform wing near its first torsion resonance, root torque summed from air and inertia loads | the structural torque `GJ d(theta)/dy` of the modal deflection | within 2 % (without the wing pitch inertia it is wrong by more than 50 %) |
| Wing pitch inertia and a wing point mass in heave and pitch | Newton's law | 1e-6 |
| Goland wing (J. Applied Mechanics 12, 1945), flutter | published 137 m/s and about 70 rad/s with strip aerodynamics | within 2 % |

The Goland check feeds the wing's coupled natural modes (Rayleigh-Ritz) to the model as `phi` and twist, as a
finite element run would. Signs are checked too: sweep-back (nose-down twist with upward bending) lowers the
root bending, sweep-forward raises it, and a real MYSTRAN run confirms that a grid rotation about the spanwise
axis follows the right-hand rule the importer assumes. No gust response of a twisting wing is compared with
flight or wind-tunnel data.

## Not validated

- The **von Karman** `A_bar` that `alder turbulence` prints has no published chart here. NASA TR R-199 (Houbolt, Steiner and Pratt, 1964) has such charts, but no public copy was found. The frequency response behind it is the one compared above.
- **Flexible airplanes in flight.** NACA TN 2897 (Kordes and Houbolt, 1953, [NTRS 19930083841](https://ntrs.nasa.gov/citations/19930083841)) and NACA Report 1181 (Houbolt and Kordes, [NTRS 19930092204](https://ntrs.nasa.gov/citations/19930092204)) have flight results. Using them needs the mode shapes and mass distributions rebuilt from their figures; this has not been done. More than one bending mode, torsion in a gust (see the checks above) and engines that are not rigid on the wing are not compared.
- **The fuselage normal force** of `[longitudinal]`. It is your input (slope and position), flown as one quasi-steady force. A limited search of NTRS found no published gust calculation or measurement that gives these inputs together with a result. The effect of static margin, which this force changes, is compared on the [gust-tunnel page](gust_tunnel.md).
- **Pitch and the tail** against a whole airplane, flight test data, lateral gusts ([their own page](lateral.md)), gust penetration along a swept wing, root shear, finite aspect ratio (see above) and Mach number effects.

Tests: `crates/alder-core/tests/validation_gust.rs` and `validation_turbulence.rs`.
