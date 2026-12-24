# Pitch manoeuvre model (`alder pitch`)

`alder pitch` flies the MIL-A-8861B(AS) 3.2.2 control movements through a linear short-period model. This page
compares that model with published public data. The tests are in `crates/alder-core/tests/validation_pitch.rs`.

It validates the **dynamics and the tail load equation**, not the specification's load cases: no public worked
example of 3.2.2 was found.

## Boeing 747, NASA CR-2144

Heffley and Jewell, *Aircraft Handling Qualities Data*, NASA CR-2144, 1972
([NTRS 19730003312](https://ntrs.nasa.gov/citations/19730003312)).

Inputs: derivatives of Table IX-4 (printed p. 230) with the mass and flight data of Table IX-3 (p. 229), made
non-dimensional. `CL_alpha` comes from `Z_w`, so it includes the drag term. `Cm_alphadot` comes from `M_wdot`.
Reference values: short period from Table IX-5 (p. 231), `n/alpha` and elevator per g from Table IX-7 (p. 233).
The references use three degrees of freedom; ALDER uses two (constant speed).

| Condition | Quantity | CR-2144 | ALDER | Difference |
| --- | --- | --- | --- | --- |
| SL, M 0.249 | frequency, rad/s | 0.910 | 0.897 | -1.4 % |
| | damping ratio | 0.629 | 0.623 | -1.0 % |
| | n/alpha, g/rad | 5.00 | 4.88 | -2.3 % |
| | elevator, deg/g | 15.7 | 16.01 | +2.0 % |
| SL, M 0.45 | frequency | 1.37 | 1.353 | -1.3 % |
| | damping ratio | 0.575 | 0.571 | -0.6 % |
| | n/alpha | 10.8 | 10.62 | -1.7 % |
| | deg/g | 6.80 | 6.90 | +1.5 % |
| 20 000 ft, M 0.50 | frequency | 1.04 | 1.031 | -0.9 % |
| | damping ratio | 0.446 | 0.446 | -0.1 % |
| | n/alpha | 6.50 | 6.47 | -0.5 % |
| | deg/g | 8.45 | 8.53 | +1.0 % |
| 20 000 ft, M 0.80 | frequency | 1.30 | 1.299 | -0.1 % |
| | damping ratio | 0.567 | 0.565 | -0.3 % |
| | n/alpha | 15.4 | 15.28 | -0.8 % |
| | deg/g | 2.98 | 3.00 | +0.7 % |
| 40 000 ft, M 0.80 | frequency | 0.964 | 0.959 | -0.5 % |
| | damping ratio | 0.387 | 0.389 | +0.4 % |
| | n/alpha | 7.22 | 7.19 | -0.4 % |
| | deg/g | 6.25 | 6.28 | +0.5 % |

The power-approach derivatives of Table IX-2 (p. 217), entered directly, give frequency 0.894 rad/s and damping
0.614 (without `Cm_alphadot`: 0.576, 8 % low).

**Time history.** A 1 degree elevator pulse at SL, M 0.45, run through the published four-pole transfer
functions of Table IX-5 and through ALDER: pitch rate agrees within 2.2 % of its peak, angle of attack within
1.7 %, over 6 s.

## Fighter pull-up with tail load, NACA Report 759

Pearson, *Derivation of charts for determining the horizontal tail load variation with any elevator motion*,
NACA Report 759, 1943 ([NTRS 19930091838](https://ntrs.nasa.gov/citations/19930091838)). This is an
independent hand computation, not flight test.

Inputs: the example airplane of p. 110 (12 000 lb, 300 ft2, 400 mph indicated at 19 100 ft) converted to ALDER
derivatives with the report's equations 4 to 8. The elevator motion, load factor and tail load are **digitised
from Figure 8** (p. 112). Reading uncertainty is about 0.15 g, 150 lb and 0.03 s.

The report's coefficients are reproduced: `K1'` 8.00 (published 8.0), `K2'` 20.03 and 39.42 (published 20 and 40).

| CG | Quantity | NACA 759 | ALDER | Difference |
| --- | --- | --- | --- | --- |
| 30 % | load factor increment on the plateau (2.0 s) | 8.29 | 8.09 | -2 % |
| | largest up tail load increment, lb | 5850 | 5473 | -6 % |
| | largest down tail load increment, lb | -2810 | -2438 | -13 % |
| | tail load on the plateau (2.0 s), lb | 5600 | 4852 | -13 % |
| 25 % | peak load factor increment | 8.88 | 8.80 | -1 % |
| | largest up tail load increment, lb | 4780 | 4619 | -3 % |
| | largest down tail load increment, lb | -2750 | -2403 | -13 % |
| | tail load on the plateau (2.0 s), lb | 4040 | 3327 | -18 % |

The load factor agrees within 0.3 g at every point read, through the pull-up and the reversal.

### The plotted tail load is about 10 % high

ALDER is as much as 18 % below Figure 8, but Figure 8 does not agree with the report's own equations. ALDER is
within 200 lb of equations 13 and 14 along the whole motion.

On the plateau (2.0 s) the airplane is in a steady pull-up, so the tail load must balance the pitching moments of
the wing-body and of the elevator camber (the report's equation 6 with no accelerations). At the load factor that
Figure 8 plots:

| CG | Tail load that balances the airplane | Figure 8 |
| --- | --- | --- |
| 30 % | 5090 lb | 5600 lb (+10 %) |
| 25 % | 3550 lb | 4040 lb (+14 %) |

At ALDER's own load factor at 2.0 s (8.09 and 8.21 g from angle of attack) the same equation gives 4964 and 3514 lb.
ALDER gives 4852 and 3327 lb, and leaves out the elevator's camber moment (83 and 166 lb, see below): with it
added, ALDER is within 1 % of the equation.

A second motion in the report (Figures 9 to 11, a rapid reversal) shows the same thing: the load factor peak of
8.75 given in the text is reproduced (ALDER 8.57; the 2 % is the report's rounded `K3' = 100`), but the tail load peak is plotted at about 8000 lb (digitised) where
equations 13 and 14 give about 7200 lb.

The curves of Figure 8 are reproduced within reading accuracy (rms 120 lb against 490 lb) when the report's
empirical damping factor `K = 1.1` multiplies both angle-of-attack terms of equation 13. The report applies `K`
only to the pitch-rate term of its moment equation, and leaves it out of equation 13 as printed. This explanation
is an **inference**; the report does not say how the curves were computed. ALDER's calculation is unchanged.

The tail load leaves out the elevator's own camber moment. The contract has one elevator moment coefficient, which
cannot be split into tail lift and camber.

An earlier version of this comparison passed the distance from the CG to the tail to `tail_load_increment_n`, which
takes the distance between the wing-body and tail aerodynamic centres. The tail loads of ALDER printed here were
3 to 5 % high. ALDER's commands already used the right distance.

## Errors found and fixed

- **3.2.2b and c used the stop deflection**, although the clause asks for a deflection "just sufficient". With
  large control power the load factor went far past the target: on a test transport, 7.1 for a target of 3.5 in (b),
  marked "yes". Shape (c) could show a peak above the target marked "NO (stops)", with an arbitrary 2 s hold.
  Those loads are now smaller; see [load cases](../concepts/load-cases.md) for what each shape does.
- **`Cm_alphadot` was missing.** Without it the 25 % case overshoots to 9.54 g instead of 8.88 g, and the
  747 damping is 8 % low. Give it with `alder pitch --cm-alpha-dot` (per radian of `alpha' c / 2V`, negative
  for an aft tail). Adding it to `cm_q_per_rad` instead is not equivalent: it makes the airplane too stiff.
- **The tail force was inertia only.** `Iyy q'` over the tail arm is zero in a steady pull-up, where the tail
  increment above is 3.3 to 4.9 klb. In the 25 % case its peak is 39 % of the total peak. ALDER now also
  reports the largest and smallest total tail load (balancing plus inertia).
- A positive `cl_delta_per_rad` with an aft tail now gives a warning: with ALDER's sign (positive is nose up)
  it must be negative.

## Not validated

- Flight-measured pull-ups are on [Horizontal tail loads in pull-ups](tail_loads.md).
- The control shapes and search of 3.2.2a to d and 3.2.2.1 (only the dynamics underneath).
- `alder pitch` runs at sea level. At altitude the same equivalent airspeed gives less aerodynamic pitch
  damping (roughly by the square root of the density ratio). The comparisons above at altitude use the model
  directly, not the command.
- The tail load leaves out the elevator's own section moment, downwash lag beyond `Cm_alphadot`, the spanwise
  split and flexibility, and the fuselage pitching moment unless `aero.body_cm0` and `body_dcm_dcl` are given. A fuselage moment moves the wing-body aerodynamic
  centre forward, which raises the manoeuvre tail load; [in flight](tail_loads.md) this was most of the tail load
  per g.
- Compressibility, nonlinear lift, control-system and pilot-force effects.
