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

## Where the approximation itself is weak

The same report compares the simple lag with a model that includes the growth of the wing's circulation (figures 5 to 7). The two agree at low frequency. In its example of a transport airplane at reduced frequency `omega l/V` = 0.96, it finds the unsteady downwash amplitude about **twice** the simple one, with 0.12 s of time difference (printed p. 14). ALDER does not model this: the wing's downwash follows its angle of attack, not its lift build-up or its elastic modes.

## Not validated

No comparison with measured downwash lag, with flight or wind-tunnel data, or with the short-period behaviour of a published airplane. Sets such as NASA CR-2144 give measured stability derivatives, while ALDER builds them from tail geometry, lift slope and downwash gradient; matching them would mean choosing those values to fit.

Test: `crates/alder-core/tests/validation_gust.rs`.
