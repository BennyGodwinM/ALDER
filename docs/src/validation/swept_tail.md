# Validation: tail loads of a swept-wing airplane at Mach 0.6 to 1.0

ALDER's short-period pitch model (the one `alder pitch` uses) and `tail_load_increment_n`, against strain-gauge
tail loads measured in flight on a swept-wing jet fighter at 35 000 ft: Sadoff, NACA RM A53G10, 1953
([NTRS 19930087620](https://ntrs.nasa.gov/citations/19930087620)). The tests are in
`crates/alder-core/tests/validation_swept_tail.rs`. It is not a compliance showing.

**The main result:** at Mach 0.59 the first tail-load peak of an elevator pulse and the peak load factor came out
within 1 %. The second, opposite, peak was 49 % high and the pitching acceleration 29 to 37 % high. The report's own
calculation is high in the same places.

## The data

| Input | Value at Mach 0.59 / 0.85 / 1.0 | From |
| --- | --- | --- |
| Lift slope, per rad | 4.30 / 5.35 / 4.50 | maker's estimate, NACA RM A50J09a figure 8 ([NTRS 19930086390](https://ntrs.nasa.gov/citations/19930086390)) |
| `Cm_alpha` | -0.37 / -0.53 / -1.03 | flight oscillations, same report figure 6 |
| `Cm_q + Cm_alphadot` | -11.5 / -10.4 / -6.3 | flight oscillations, same report figure 7 |
| Wing-fuselage centre of pressure, % chord | 20.2 / 19 / 33 | flight tail loads, RM A53G10 figure 6 |
| Downwash slope (only splits the damping) | 0.33 / 0.28 / 0.33 | NACA RM A51I12 figure 15 ([NTRS 19930086840](https://ntrs.nasa.gov/citations/19930086840)) |
| Elevator effectiveness `Cm_delta` | -0.42 | RM A51I12 figure 15 (Mach 0.6) |

Wing area 287.9 ft2, chord 8.08 ft, tail length 18.25 ft, CG 22.5 % chord, 12 400 lb, pitch inertia 17 480 slug ft2.
The elevator's lift is taken as `Cm_delta` times chord over tail length. Every value from a graph, and every time
history, is **digitised**. With these derivatives ALDER's damped short-period frequencies are 2.38, 4.15 and
6.89 rad/s; the report prints 2.34, 4.18 and 7.14.

## Elevator pulse at Mach 0.59

The measured elevator (RM A53G10 figure 16) through ALDER, loads as increments from trimmed flight:

| | Measured | ALDER | Report's calculation |
| --- | --- | --- | --- |
| Load factor increment, peak | -1.21 | -1.22 (+1 %) | -1.31 |
| Pitching acceleration, rad/s2 | -1.0 / +0.61 | -1.29 (+29 %) / +0.84 (+37 %) | -1.20 / +0.73 |
| Tail load, first peak, lb | 1222 | 1230 (+1 %) | 1260 |
| Tail load, second peak, lb | -622 | -927 (**+49 %**) | -880 |

The tail load equation alone, fed the **measured** load factor and pitching acceleration, gives 934 lb (-24 %) and
-697 lb (+12 %). So the two measured records do not quite agree with each other at the first peak, and the 1 %
agreement there is partly two errors cancelling: too much pitching acceleration against a low record of it.
The differences are **not explained**; the airplane's flexibility and nonlinear elevator effectiveness are not
modelled.

## Peak tail load per g against how fast the elevator moves

Figure 17 gives the two peaks per g of peak load factor against the control frequency `w1` (pi over the time of one
half-cycle). The report does not print the pulse shape, so ALDER is run with the measured pulse of figure 16
stretched to each `w1` (a plain half sine instead lowers the first peak by 14 to 25 % and changes the second by -7 to +18 %).

| Mach | `w1`, rad/s | First peak: flight / ALDER, lb per g | Second peak: flight / ALDER, lb per g |
| --- | --- | --- | --- |
| 0.59 | 7.2 to 7.4 | 800 to 1035 / 1141 to 1175 (+14 to +43 %) | 505 to 520 / 764 (+47 to +51 %) |
| 0.85 | 3.7 to 5.8 | not measured | 315 to 500 / 624 to 802 (+59 to +98 %) |
| 0.85 | 7.5 to 10.1 | 715 to 1060 / 739 to 1008 (-12 to +3 %) | 500 to 625 / 838 to 856 (+37 to +71 %) |
| 1.00 | 3.7 | 535 / 658 (+23 %) | 225 / 129 (**-43 %**) |
| 1.00 | 5.4 | 690 / 795 (+15 %) | 270 / 484 (+79 %) |

The report's calculated curves are also above the flight points for the second peak at Mach 0.59 and 0.85, by less
than ALDER's.

## What this means for your loads

* On a swept wing at high subsonic speed, expect the first tail-load peak of an abrupt elevator movement to be right
  within roughly 25 % (one point of seven here was 43 % high).
* The load on the way back (the second peak) was usually **high**, by up to about a factor of two. At Mach 1.0, where
  the centre of pressure has moved aft, it was once low.
* The balancing part depends strongly on where the wing and body centre of pressure is. The wind-tunnel value in
  RM A53G10 (23.5 % chord at Mach 0.6) and the flight value (20 %) differ by about 180 lb per g on this 12 400 lb
  airplane. Give `aero.body_dcm_dcl` from data at your Mach number.
* The rigid model leaves flexibility out, and on a flexible swept wing that matters in both directions. From flight
  tests of the B-47A, Donegan and Huss (NACA RM L54L16, 1955,
  [NTRS 19930088589](https://ntrs.nasa.gov/citations/19930088589)) found that static bending and twist reduce the
  peak pitching velocity by about 11 %, while the structural modes, excited by the fastest elevator movements,
  raise it by up to 90 %. `alder pitch` has neither.

## Not validated

* Tail load in trimmed flight, total tail load including its own inertia, spanwise or chordwise distribution,
  root bending moment, elevator hinge moment.
* Wing root loads of a swept wing: neither report measures them.
* The control shapes of 23.423, 25.331 and MIL-A-8861B.
* Any airplane other than this one; a flexible airplane (the B-47A report above is used only for the size of the
  effect, ALDER was not run against it).
