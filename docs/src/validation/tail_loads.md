# Validation: horizontal tail loads in pull-ups

The horizontal tail load ALDER computes, against flight measurements in six pull-ups of four airplanes: Matheny, *Comparison between calculated and measured loads on wing and horizontal tail in
pull-up maneuvers*, NACA ARR L5H11, 1945 ([NTRS 19930092473](https://ntrs.nasa.gov/citations/19930092473)). The
tests are in `crates/alder-core/tests/validation_tail_loads.rs`. It is not a compliance showing.

**The main result:** without the fuselage and nacelle pitching moment the manoeuvre tail load on these airplanes is
much too low. With the moment put in from wind-tunnel data, ALDER's balancing load on the dive bomber was within 10 %
of the measurement; without it, 80 % low. Since contract 0.45 you give it as `aero.body_cm0` and
`aero.body_dcm_dcl` ([definitions](../concepts/load-cases.md#fuselage-pitching-moment-in-the-balance-contract-045));
without them `alder loads`, `tail` and `pitch` leave it out and say so.

## The data

| Flight | Airplane | Tail load measured by | Stated accuracy |
| --- | --- | --- | --- |
| dives 6, 10, 11 | SB2C-1 dive bomber, 11 800 to 12 000 lb | pressure distribution | ±50 lb |
| dive pull-out | P-40K fighter | pressure distribution | ±50 lb |
| flight 10 | XP-51 fighter | beam deflection | ±150 lb |
| pull-up | BT-9B trainer | springs under the tail | ±50 lb |

Aerodynamic data are the report's Table I (printed p. 12), weights and geometry Table II (p. 13), the measurement
methods Table III (p. 14). The elevator and airspeed histories (Figure 1) and the load factor and tail load
(Figures 2 to 4, 6, 8 and 9) are **digitised** from the page images: about 0.02 s, 0.1 g, 100 lb (15 lb for the
BT-9B) and 0.1 degree of elevator. All loads are increments from the start of the manoeuvre; the tail loads are air
loads. The B-24D figure is missing from the scan; the PBM-3 and the other XP-51 flight had no measured tail load.

## Balancing load at the measured load factor

ALDER's `balancing_tail_load` at the measured peak load factor, against the tail load measured at that instant. No
elevator history or dynamics enter. The measurement also holds the pitch-inertia load, which at a load-factor peak
acts upward, so the balancing part alone should be somewhat lower.

"25 % chord" is what the commands do without the fuselage input: the wing lift acts at the quarter chord of the wing
mean chord and no other body adds a moment. "Tunnel moment" moves that point to where the wind tunnel puts it for
wing and body together, 16 to 22 % of the mean chord (from the report's tail-off `dCm/dalpha`), 3 to 9 % of chord
further forward. The commands give the tunnel column when `aero.body_dcm_dcl` is that movement: 0.091 (SB2C-1),
0.034 (P-40K), 0.043 (XP-51), 0.077 (BT-9B), with `body_cm0 = 0` (it cancels in an increment from 1 g). This is the
same data put in another way, not a second, independent comparison.

| Flight | Load factor increment | Measured tail load, lb | ALDER, tunnel moment | ALDER, 25 % chord |
| --- | --- | --- | --- | --- |
| SB2C-1 dive 6 | 4.83 | 3360 | 3031 (-10 %) | 683 (**-80 %**) |
| SB2C-1 dive 10 | 5.82 | 3720 | 3412 (-8 %) | 616 (**-83 %**) |
| SB2C-1 dive 11 | 1.69 | 1136 | 1029 (-9 %) | 209 (**-82 %**) |
| P-40K | 4.57 | 2536 | 1264 (-50 %) | 799 (**-68 %**) |
| XP-51 flight 10 | 6.13 | 2680 | 1006 (-62 %) | 237 (**-91 %**) |
| BT-9B | 2.74 | 544 | 195 (-64 %) | -186 (**wrong sign**) |

The XP-51 pull-out was abrupt, so a large part of its tail load is pitch inertia, which the next table includes.

## Pull-ups from the measured elevator

The measured elevator history through ALDER's short-period model (the one `alder pitch` uses, at constant speed) and
`tail_load_increment_n`. The report's data are converted with its method's equations (NACA Report 759, equations 4
to 8); ALDER's frequency, damping and steady angle of attack then match the report's equation of motion within
0.5 %. `Cm_alphadot` is included (`alder pitch --mil-class --cm-alpha-dot`; the civil manoeuvres take it as zero).

Peak load factor increment:

| Flight | Measured | ALDER | Report's own calculation |
| --- | --- | --- | --- |
| SB2C-1 dive 6 | 4.83 | 4.82 (-0 %) | 5.0 |
| SB2C-1 dive 10 | 5.82 | 4.92 (-15 %) | 5.4 |
| SB2C-1 dive 11 | 1.69 | 1.38 (-18 %) | 1.61 |
| P-40K | 4.57 | 8.31 (+82 %) | 8.2 |
| XP-51 flight 10 | 6.13 | 5.23 (-15 %) | 6.25 |
| BT-9B | 2.74 | 3.12 (+14 %) | 3.3 |

Peak up tail load increment, lb:

| Flight | Measured | ALDER, tunnel moment | Report's own calculation | ALDER, 25 % chord |
| --- | --- | --- | --- | --- |
| SB2C-1 dive 6 | 3360 | 3662 (+9 %) | 3750 | 1375 (-59 %) |
| SB2C-1 dive 10 | 3720 | 3467 (-7 %) | 4000 | 1164 (-69 %) |
| SB2C-1 dive 11 | 1420 | 1413 (-1 %) | 1460 | 930 (-35 %) |
| P-40K | 2580 | 3786 (+47 %) | 4550 | 2991 (+16 %) |
| XP-51 flight 10 | 2680 | 2358 (-12 %) | 2700 | 1735 (-35 %) |
| BT-9B | 558 | 268 (-52 %) | 300 | 0 (-100 %) |

* On the SB2C-1 and XP-51 the peak tail load is within 12 %, but the whole history is not as close:
  root-mean-square differences reach 520 lb, mostly because ALDER's load falls earlier after the elevator is returned.
* ALDER's load factor is up to 18 % low on three of these four flights. The report's calculated curves are higher
  than ALDER's there, although the equations agree; part is that the report leaves the elevator's own lift out of
  the load factor. The rest is **not explained**. The elevator traces are small: 0.1 degree of reading is a tenth
  of the dive 11 movement.
* On the P-40K and BT-9B the report's own calculation misses by as much as ALDER's. The report blames poor
  aerodynamic data for the P-40K and large speed and attitude changes for the BT-9B.
* Peak tail loads come within 0.1 s of the measured ones.

## Tail load equation

`tail_load_increment_n` is moment equilibrium. Along ALDER's motion it was also compared with the report's tail
angle-of-attack equations 13 and 14: with the elevator's section moment added (ALDER leaves it out of the tail
load) the two differ by at most 45 lb on every flight.

## What this means for your loads

* Give `aero.body_cm0` and `aero.body_dcm_dcl`. Without them the balancing and manoeuvre tail loads have
  **no fuselage or nacelle pitching moment**, only the wing `cm_ac`.
  A body moves the wing-body aerodynamic centre forward. If it lies `dx` ahead of the wing's, the up tail load at
  load factor `n` is low by about `n W dx / l`, with `l` the distance between the wing and tail aerodynamic centres.
  The same applies to the down load at negative load factor. Get `dx` from tail-off wind-tunnel data:
  `dx / c = dCm/dalpha (body) / CL_alpha`.
* Where the tail load is low, the wing lift (the load factor times the weight, less the tail load) is high by the
  same amount.

## Not validated

* The tail load in trimmed 1 g flight (these are increments, so `cm_ac` is not tested).
* How the load divides over the tail's span and chord, and the elevator hinge moment.
* Swept wings and Mach number effects (see [swept-wing tail loads](swept_tail.md) for one airplane),
  flexibility, propeller power changes.
* The control shapes of 23.423, 25.331 and MIL-A-8861B: only the response to a given elevator history.
