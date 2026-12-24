# Validation: wing span loading, atmosphere, airspeeds and compressibility

ALDER's atmosphere, airspeed relation, spanwise wing lift and compressibility corrections against published
tables, calculations and one set of flight measurements. ALDER's results are not a compliance showing. The tests are
in `crates/alder-core/tests/validation_wing_aero.rs` and `span_loading.rs`.

## Standard atmosphere and airspeeds

U.S. Standard Atmosphere, 1976 ([NTRS 19770009539](https://ntrs.nasa.gov/citations/19770009539)), Table I,
geopotential altitude (printed pp. 52, 56, 58, 60, 62): temperature, pressure and density at 11 altitudes from sea
level to 32 km. ALDER agrees to the five figures the table prints (within 0.006 %).

NACA Report 837 (Aiken, 1946, [NTRS 19930091914](https://ntrs.nasa.gov/citations/19930091914)), equation (14),
printed p. 5: `Ve = 760.9 M sqrt(p/p0)` mph. ALDER's Mach number of an equivalent airspeed agrees within 0.05 %
(its sea-level speed of sound is 340.294 m/s; the report's is 340.16 m/s).

## Span loading of unswept wings: Schrenk against lifting line

ALDER uses Schrenk's approximation (NACA TM 948, checked on printed pp. 2-3: the mean of the chord distribution and
the semiellipse of equal area) unless you give `aero.sectional`. NACA Report 572 (R. F. Anderson, 1937,
[NTRS 19930091647](https://ntrs.nasa.gov/citations/19930091647)), Table II (printed pp. 18-19), tabulates the
lifting-line span load of straight tapered wings with rounded tips. The same wings in ALDER (square tips), no twist:

| Aspect ratio | Taper | Centre of pressure, Report 572 (semi-span) | ALDER | Root bending moment | Shear at 0.8 | Bending at 0.8 |
| --- | --- | --- | --- | --- | --- | --- |
| 6 | 0.5 | 0.427 | 0.434 | +1.8 % | +12.5 % | +22.3 % |
| 6 | 1.0 | 0.443 | 0.462 | +4.3 % | +24.6 % | +40.2 % |
| 8 | 0.2 | 0.401 | 0.407 | +1.4 % | +9.3 % | +16.3 % |
| 10 | 0.4 | 0.421 | 0.427 | +1.3 % | +6.7 % | +13.1 % |
| 10 | 1.0 | 0.454 | 0.462 | +1.8 % | +13.3 % | +24.2 % |
| 20 | 1.0 | 0.473 | 0.462 | -2.2 % | -3.7 % | +1.2 % |

The percentages compare the two for the same semi-span lift. The reference values are the table's, interpolated
linearly in `acos(eta)` (this interpolation is good to about 0.3 % of the centre of pressure). Schrenk is close and
on the high side at the root for the usual planforms, well on the high side outboard, and low for a long rectangular
wing. Schrenk does not depend on the aspect ratio; lifting-line theory does.

Given the report's own loading as `aero.sectional`, ALDER reproduces its centre of pressure within 0.6 %.

## Swept wings: Schrenk ignores sweep

NACA Report 921 (DeYoung and Harper, 1948, [NTRS 19930091985](https://ntrs.nasa.gov/citations/19930091985)),
figure 5 (printed p. 45): spanwise centre of pressure from lifting-surface theory, against quarter-chord sweep,
aspect ratio, taper and Mach number. Values are **digitised** (about +/-0.002); the section lift slope is taken as
`2 pi / beta`.

| Aspect ratio | Taper | Quarter-chord sweep | Mach | Report 921 | ALDER | Root bending moment |
| --- | --- | --- | --- | --- | --- | --- |
| 6 | 0.5 | 35 | 0 | 0.453 | 0.434 | **-4.2 %** |
| 6 | 0.5 | 35 | 0.8 | 0.453 | 0.434 | **-4.0 %** |
| 7.5 | 0.5 | 25 | 0 | 0.454 | 0.434 | **-4.3 %** |
| 7.5 | 0.5 | 25 | 0.8 | 0.449 | 0.434 | **-3.3 %** |
| 4.5 | 0.25 | 35 | 0 | 0.432 | 0.412 | **-4.6 %** |

On a swept-back wing Schrenk's root bending moment from the airload is **unconservative**. The wing loads now warn
when the quarter-chord sweep is above 15 degrees and no `aero.sectional` is given. The loads themselves are
unchanged. Sweep also changes how the load is divided along the span, so outboard stations are not covered by this
comparison. Forward sweep was not compared.

## Weissinger's method

With `aero.span_loading = "weissinger"` ALDER solves Weissinger's lifting-surface approximation (NACA
Report 921) with 100 horseshoe vortices per semi-span. Doubling them moves the centre of pressure by
less than 0.2 %. The default is still Schrenk. The tests are in `crates/alder-core/tests/span_loading.rs`.

**Wind-tunnel pressure measurements.** NACA TN 1476 (Van Dorn and DeYoung, 1947,
[NTRS 19930082478](https://ntrs.nasa.gov/citations/19930082478)) measured the additional span loading
of five wings and compared it with Weissinger's method and Falkner's lifting surface. Table I (PDF
p. 85), spanwise centre of pressure in semi-spans, with the report's section lift-curve slope of
0.103 per degree:

| Quarter-chord sweep, aspect ratio, taper | Measured | Report's Weissinger | Falkner | ALDER Weissinger | Schrenk |
| --- | --- | --- | --- | --- | --- |
| -45.2, 2.99, 0.376 | 0.401 | 0.399 | 0.398 | 0.396 | 0.424 (+5.8 %) |
| -29.6, 4.45, 0.405 | 0.420 | 0.403 | 0.408 | 0.404 | 0.427 (+1.6 %) |
| 0.9, 4.47, 0.542 | 0.433 | 0.425 | 0.429 | 0.426 | 0.437 (+1.0 %) |
| 31.0, 4.66, 0.442 | 0.444 | 0.440 | 0.439 | 0.437 (**-1.5 %**) | 0.430 (**-3.2 %**) |
| 46.4, 3.45, 0.418 | 0.450 | 0.442 | 0.446 | 0.441 (**-1.9 %**) | 0.428 (**-4.9 %**) |

The percentages are against the measurement and are those of the root bending moment from the
additional airload. ALDER takes a section lift-curve slope of `2 pi / beta` in its loads; with it the
centres of pressure differ from the column above by 0.001 at most.

The measured loading itself (figure 2, PDF p. 88, **digitised**, about +/-0.015), `c cl / (c_mean CL)`
of the two swept-back wings, agrees with ALDER within 0.035 at `eta` = 0.35 to 0.85. Nearer the root the
measured loading of the 46 degree wing dips (about 1.13 at `eta` = 0.25, against 1.18).

**Report 921's own charts.** The wings of the table in the sweep section above, against figure 5:
ALDER's centre of pressure is 0.9 to 2.7 % below the chart. The charts are the report's seven-point
solution; a finer solution of the same theory gives a slightly more inboard load (for aspect ratio 6,
35 degrees: 0.451 with seven points, 0.446 with 31). So against the converged theory Schrenk is low
by about 1 to 3 %, not the 3 to 5 % of the chart comparison, and against the measurements above by 3
to 5 %.

**Twist.** Report 921, figure 7 (printed p. 47, **digitised**, about +/-0.0003): basic loading per
degree of twist of an unswept wing, aspect ratio 6, taper 0.5. At the root the report's Weissinger
curve has 0.0207 and Falkner's 0.0168; ALDER has 0.0191. At `eta` = 0.8 they have -0.0138, -0.0130
and ALDER -0.0135. No measurement of a twisted swept wing is compared.

**What this does and does not show.** On the swept-back wings the method is closer to the
measurements than Schrenk, and still 1.5 to 2 % low at the root: it is not conservative, and no
factor is added. The comparison is at low speed, on wings of aspect ratio 3 to 4.7, with the
additional load only. Nacelles, fuselage carry-over, flow separation and aeroelastic bending (which
unloads the tip of a swept-back wing: see `[wing_stiffness]`) are not in it. The Mach number
correction is the Prandtl-Glauert rule, checked only against Report 921's charts.

## Flight measurement: centre of pressure of a wing panel

NACA Report 859 (Clousing, Turner and Rolls, 1946,
[NTRS 19930091931](https://ntrs.nasa.gov/citations/19930091931)) measured the pressure distribution on the right
wing of a single-engine pursuit airplane in flight up to Mach 0.8. Inputs from printed p. 1: span 34.0 ft, area
213.22 sq ft, chord 8.22 ft at 22 in. from the centre line and 4.17 ft at 204 in. (so a taper ratio of 0.479,
derived), leading-edge sweep 4.58 degrees.

Figure 19 (printed p. 19) gives the lateral distance from the root chord (at 22 in.) to the centre of pressure of
the wing panel. Power off, **digitised** (about +/-0.07 ft):

| Mach | 0.3 | 0.4 | 0.5 | 0.6 | 0.7 |
| --- | --- | --- | --- | --- | --- |
| `CL` = 0.5, ft | 6.09 | 6.42 | 6.45 | 6.45 | 6.33 |
| `CL` = 1.0, ft | 6.43 | 6.39 | 6.46 | 6.59 | |

ALDER gives **6.57 ft** at every Mach number: 2.6 % above the mean of these points (6.40 ft), and between -0.3 %
and +8 % of each. The root bending moment for a given panel lift is in proportion to this distance. The
measurement shows no steady movement of the centre of pressure with Mach number. It does show that the lift carried
by the wing panels (as against the fuselage and tail) changes with Mach number, which ALDER does not model.

## Design airspeeds and V-n equations

The V-n equations were compared again with the printed pages of the 2017 edition: 14 CFR 23.333, 23.335, 23.337 and
23.341 (printed pp. 218-221) and 25.335, 25.337 and 25.341(a)(5) (printed pp. 426-428). No difference was found.
VB of the Part 25 example agrees with the formula of 25.335(d)(1) evaluated by hand (within 0.1 %).

## Compressibility

With `[compressibility]`, the V-n points, wing loads and tail loads use your data against Mach number. What is left
uncorrected, and how large it is:

* **Spanwise lift shape.** With Schrenk, not corrected (with [Weissinger's method](#weissingers-method)
  it is). The change of the centre of pressure from Mach 0 to 0.8 in Report 921 is -0.2 % to -1.0 %
  for the swept cases above; for an unswept rectangular wing of aspect ratio 10, lifting line at the reduced aspect
  ratio (Report 572, aspect ratio 6) gives -2.4 %. The flight measurement above agrees. No correction is made.
* **Fin loads of the rudder reversal (25.353) and engine failure (23.367, 25.367).** These were not corrected. For
  an aspect-ratio-3 fin, Report 921 figure 4(b) (digitised) gives a lift slope 1.19 times the low-speed value at
  Mach 0.8, and about 1.09 at Mach 0.6 (Helmbold's formula gives 1.195 and 1.095). `alder yaw` multiplies the
  fin and rudder slopes by your `compressibility.tail_cl_alpha_ratio`.
* **Gust, turbulence, manoeuvre and dihedral-gust loads.** These take the slopes at the Mach number of each speed
  and altitude from your `[compressibility]` data (see [load cases](../concepts/load-cases.md)). The slope of a
  high-aspect-ratio wing rises much more than a fin's (about 1.4 times at Mach 0.8 for aspect ratio 10, unswept,
  from figure 4(b)), so give the data for a fast airplane. The correction is checked by hand and against the same
  airplane with scaled low-speed slopes (`crates/alder-core/tests/mach_correction.rs`), not against test data.
* **Still not corrected:** loads that rest on your coefficients (control surfaces, tabs, flaps, rolling),
  `alder special` and the other load commands.

## Inertia relief

Inertia relief is statics: each wing-carried mass times the load factor, as 23.301(b) and 25.301(b) require. It is
tested against hand sums, not against a measurement.

## Not validated

Flaps, ailerons and nacelle or fuselage carry-over in the span load; twist against a measurement; chordwise loading
and wing torsion; root shear and bending measured on a swept wing; aeroelastic redistribution. The balancing tail load
is compared with flight measurements on [another page](tail_loads.md).
