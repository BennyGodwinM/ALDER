# Validation: downwash lag

With indicial lift and `[longitudinal]`, the downwash from the wing's heave and pitch reaches the tail one travel time `l/V` later, `l` being the distance from the wing's aerodynamic centre to the tail's. This applies to `alder gust` and to `alder turbulence`; quasi-steady runs have no lag.

## Against the lag-in-downwash formula

Reference: NASA/CR-1999-209547 (V. Klein, 1999, [NTRS 19990100653](https://ntrs.nasa.gov/citations/19990100653)), printed pp. 6 and 10: the classical Cowley-Glauert "lag-in-downwash", `G(ik) = epsilon e^(-i k L/l)` (equation 29), that is, the downwash is the steady value of the angle of attack `l/V` earlier. Its low-frequency limit is the usual downwash-lag (alpha-dot) derivative of the tail.

ALDER uses a second order Padé approximation of that delay. Amplitude is exact; the phase is:

| omega l/V | Exact phase (rad) | ALDER | Difference |
| --- | --- | --- | --- |
| 0.05 | -0.0500 | -0.0500 | 0.0 % |
| 0.5 | -0.500 | -0.500 | -0.01 % |
| 1 | -1.000 | -0.999 | -0.13 % |
| 2 | -2.000 | -1.966 | -1.7 % |
| 3 | -3.000 | -2.81 | -6.3 % |

The test also checks that the pitch model uses the delay `l/V` with `l` between the two aerodynamic centres.

This shows that ALDER computes the textbook approximation correctly. It does **not** show that the approximation is good.

## Against an unsteady wing and tail calculation: NACA TN 771

R. T. Jones and L. F. Fehlner, *Transient effects of the wing wake on the horizontal tail*, NACA TN 771, 1940
([NTRS 19930081625](https://ntrs.nasa.gov/citations/19930081625)). It computes the tail lift after a change of wing
angle of attack, with the growth of the wing's circulation and of the tail's lift, for one example (p. 5): wing aspect
ratio 6, tail aspect ratio 3, tail chord half the wing's. Its equation (12) is the lift from the wing's wake, below
`n = 0.35` (`n = omega c / (2 V)`, wing semichord). This is a **calculation**, not a measurement.

ALDER's tail length for that geometry is 7.29 wing semichords (our reading of figure 1: 5.54 from wing trailing
edge to tail leading edge). ALDER delays the downwash by that and then grows the tail's lift with the
two-dimensional Wagner function. Effective delay is phase lag over `n`, in semichords; amplitude is over its value
at low frequency.

| n | Amplitude: TN 771 | ALDER | Delay: TN 771 | ALDER | Simple lag |
| --- | --- | --- | --- | --- | --- |
| 0.02 | 1.00 | 0.99 | 8.3 | 9.6 | 7.29 |
| 0.05 | 1.01 | 0.96 | 8.2 | 9.3 | 7.29 |
| 0.10 | 1.04 | 0.91 | 8.1 | 8.8 | 7.29 |
| 0.20 | 1.15 | 0.85 | 7.8 | 8.2 | 7.29 |
| 0.35 | 1.29 | 0.78 | 7.4 | 7.7 | 7.29 |

- **The delay** is 16 % longer than TN 771 at the lowest frequency and 5 % longer at 0.35. The simple lag alone is
  2 to 12 % short. The report's one-step fit for the whole airplane (equations 14, 15) has 7.48.
- **The amplitude** falls in ALDER and rises in TN 771: 40 % low at `n` = 0.35. The two-dimensional lag on a tail of
  aspect ratio 3 is more than the report's finite-span one, and ALDER has no wake effect that raises the amplitude.
  Klein (below) found the same direction for a transport.

At short-period frequencies (`n` of a few hundredths) the amplitude agrees within 5 %. No ALDER result changed.

Test: `crates/alder-core/tests/validation_downwash.rs`.

## Where the approximation itself is weak

The same report compares the simple lag with a model that includes the growth of the wing's circulation (figures 5 to 7). The two agree at low frequency. In its example of a transport airplane at reduced frequency `omega l/V` = 0.96, it finds the unsteady downwash amplitude about **twice** the simple one, with 0.12 s of time difference (printed p. 14). ALDER does not model this: the wing's downwash follows its angle of attack, not its lift build-up or its elastic modes.

## Not validated

No comparison with **measured** downwash lag, with flight or wind-tunnel data, or with the short-period behaviour of a
published airplane. The pitch-damping tests of NACA TN 1080 (1946) were published with the lag already taken out
using downwash gradients that the note does not tabulate, so they cannot be used. Sets such as NASA CR-2144 give measured stability derivatives, while ALDER builds them from tail geometry, lift slope and downwash gradient; matching them would mean choosing those values to fit.

Test: `crates/alder-core/tests/validation_gust.rs`.
