# Validation: gust and turbulence response

These are comparisons of ALDER's vertical gust model with published **calculations** (not flight tests) for a rigid airplane that can only move up and down. They say nothing about flexibility, pitch or the tail. The downwash lag has [its own page](downwash.md). ALDER's results are not a compliance showing.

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

## Not validated

- The **von Karman** `A_bar` that `alder turbulence` prints has no published chart here. NASA TR R-199 (Houbolt, Steiner and Pratt, 1964) has such charts, but no public copy was found. The frequency response behind it is the one compared above.
- **Wing bending modes.** NACA TN 2897 (Kordes and Houbolt, 1953, [NTRS 19930083841](https://ntrs.nasa.gov/citations/19930083841)) and NACA Report 1181 (Houbolt and Kordes, [NTRS 19930092204](https://ntrs.nasa.gov/citations/19930092204)) have calculated and flight results for flexible airplanes. Using them needs the mode shapes and mass distributions rebuilt from their figures and analysis method (TN 2763); this has not been done.
- **Pitch and the tail** against a whole airplane, flight test data, lateral gusts, gust penetration along a swept wing, root shear and bending loads, finite aspect ratio and Mach number effects.

Tests: `crates/alder-core/tests/validation_gust.rs` and `validation_turbulence.rs`.
