# Wing box margins (`alder box`)

> **Preliminary sizing, not a stress substantiation.** ALDER is a loads tool. `alder box` turns the
> critical-case spanwise shear, bending moment and torque of `alder loads` into simple section
> stresses and margins of safety for a box you define, with allowables you supply. Use it to
> size the primary structure early and to see which case and which element governs. Do not use it
> as the stress report, the finite element model or the test evidence.

```
alder box contract.toml [--json out.json]
```

It runs the same V-n and wing loads as `alder loads`, then evaluates every `[[wing_box.sections]]`
entry at its span station for every critical case. Each result is the smallest margin over all cases and
names the case. `alder report` adds the same margins as Section 10 of the technical report, with the equations and their verification status. An example is `examples/light_twin_wing_box.toml` (synthetic placeholders, illustrative aluminium values).

## Input

```toml
[[structure.materials]]            # allowables are yours; every one needs a source
name = "7075-T6 extrusion"
youngs_modulus_pa = 71.7e9
poisson = 0.33
density_kgm3 = 2810.0
yield_pa = 470.0e6
ultimate_pa = 540.0e6
compressive_yield_pa = 480.0e6     # optional; default = yield_pa (flagged as estimated)
shear_ultimate_pa = 310.0e6        # optional; default = 0.6 x ultimate_pa (flagged as estimated)
shear_yield_pa = 270.0e6           # optional; default = yield_pa / sqrt(3) (flagged as estimated)
allowable_source = "MMPDS-2023 Table ..."

[wing_box]
cap_material = "7075-T6 extrusion"     # names from [structure].materials
skin_material = "2024-T3 sheet"
web_material = "2024-T3 sheet"

[[wing_box.sections]]                 # root first, eta increasing
eta = 0.0                              # fraction of the semi-span
depth_m = 0.19                         # between the upper and lower cap centroids
width_m = 0.62                         # between the front and rear webs
upper_cap_area_m2 = 2.2e-3             # both spar caps plus stringers and effective skin
lower_cap_area_m2 = 2.0e-3
upper_skin_thickness_m = 3.0e-3
lower_skin_thickness_m = 2.5e-3
front_web_thickness_m = 3.0e-3
rear_web_thickness_m = 2.5e-3
panel_width_m = 0.09                   # optional: skin panel width between stiffeners (default width_m)
rib_pitch_m = 0.30                     # optional: panel length and web panel length (default width_m)
upper_stiffener = { corners = 3, form = "extruded", area_m2 = 1.9e-4, thickness_m = 1.4e-3 }   # optional
lower_stiffener = { corners = 3, form = "extruded", area_m2 = 1.9e-4, thickness_m = 1.4e-3 }   # optional
```

`end_fixity` (on a section, optional) is the end fixity coefficient `c` of the stringer columns: 1 for pin
ends (default), up to 4 for both ends fully fixed.

### Joints

List the fastened joints of a section as `[[wing_box.sections.joints]]` entries after that section:

```toml
[[wing_box.sections.joints]]
name = "rear spar web to cap"
element = "rear_web"                 # upper_skin, lower_skin, front_web, rear_web, upper_cap, lower_cap
kind = "attachment"                  # attachment (spanwise fastener line) or splice (at this station)
fastener_diameter_m = 4.8e-3
# hole_diameter_m = 4.9e-3           # optional, for the net section (default: the fastener diameter)
pitch_m = 20.0e-3                    # spacing along the line (skins and webs)
rows = 2                             # rows of a skin or web joint; fasteners in one cross-section of a cap splice
# fasteners = 24                     # cap splice: fasteners on one side
edge_distance_m = 9.6e-3
# sheet_thickness_m = 2.0e-3         # thinnest joined sheet (default: skin or web; required for caps)
fastener_shear_n = 5800.0            # one fastener, one shear plane, ultimate
# shear_planes = 2
bearing_ultimate_pa = 800.0e6        # for this edge distance
bearing_yield_pa = 600.0e6           # optional
# fitting_factor = 1.0               # default 1.15; 1.0 only with comprehensive test data
allowable_source = "MMPDS-2023 Table ..."
```

The load on a fastener is the line load times the pitch, divided by the number of rows. An `attachment`
carries the shear flow of the element. A `splice` carries the shear flow (webs), the direct stress and the
shear flow combined (skins), or the whole cap load shared by `fasteners` (caps; a cap joint must be a splice,
and its fasteners are loaded in compression too, with no credit for butting ends).

A stiffener entry describes ONE stringer of the cap material: the number of corners of its cross-section
(1 = angle, 2 = Z, channel or J, 3 or more = hat and lipped shapes), `form` (`extruded` or `formed`), its
area without effective skin, and its thickness. It switches on the crippling check below. An optional
`radius_of_gyration_m` (of the stringer alone, or with the effective skin you choose to count, about its
centroidal axis parallel to the skin) switches on the column check too; `rib_pitch_m` is then required. For
alclad add `cladding_fraction` (see below).

`[wing_box]` is part of contract 0.15 (additive); the optional stiffeners came in 0.16, and `radius_of_gyration_m`,
`end_fixity` and `joints` in 0.29, `cladding_fraction` and `cladding_stress_ratio` in 0.43. The materials block gained three optional strengths in 0.14.

## Tail boxes

`[[tail_boxes]]` checks the horizontal and vertical tail the same way, with the loads of `alder tail`
(contract 0.29):

```toml
[[tail_boxes]]
surface = "htail"                    # an htail or vtail of [[surfaces]]
cap_material = "7075-T6 extrusion"
skin_material = "2024-T3 sheet"
web_material = "2024-T3 sheet"
# cp_chord_fracs = [0.25, 0.5]       # where the tail force acts along the chord

[[tail_boxes.sections]]              # same fields as the wing box sections, eta 0 root to 1 tip
eta = 0.0
depth_m = 0.09
# ...
```

The tail cases give each surface's total force. ALDER spreads it along the span with Schrenk's
approximation (NACA TM 948), puts it on the more heavily loaded side of the horizontal tail (23.427, 25.427;
half of a symmetric load) or on the whole fin, and runs every case with the force at each
`cp_chord_fracs` position. The default positions, 0.25 and 0.50 of the chord, are **estimated** (the
aerodynamic centre, and an aft position for control-surface loads), as is an elastic axis at 0.4 where the
surface gives none. The tail's own inertia relief is ignored. On the fin, "upper" means the right-hand side
and "lower" the left. T-tail loads into the fin are not included. A contract may have tail boxes without a
wing box. `--json` adds them under `tail_boxes`.

## Fuselage

`[fuselage_box]` (contract 0.29) checks a stiffened fuselage shell at the stations you list, with the loads of
the fuselage module (flight cases, vertical tail cases, cabin pressure, emergency landing). It needs
`[fuselage]`.

```toml
[fuselage_box]
skin_material = "2024-T3 sheet"
stringer_material = "7075-T6 extrusion"

[[fuselage_box.stations]]            # nose to tail
x_m = 3.0
skin_thickness_m = 1.2e-3
stringers = 24                       # evenly spaced around the section
stringer = { corners = 2, form = "extruded", area_m2 = 1.0e-4, thickness_m = 1.2e-3, radius_of_gyration_m = 7.0e-3 }
frame_pitch_m = 0.40
# width_m, height_m                  # default: interpolated from fuselage.stations
# end_fixity = 1.0
```

The section is a thin ellipse with the stringers smeared into the skin, `t_e = t + n A_s / P`. Bending gives
`M c / I` with `I = ∮ z² t_e ds`; the shear flow is `V Q / I` at the neutral axis plus `T / (2 A)`, added in
magnitude. With cabin pressure every flight case runs without it and with the relief valve setting
(23.365(a), 25.365(a)): end stress `p A / (P t_e)`, hoop stress `p R / t` (R the larger half-dimension); the
pressure alone is also checked at 1.33 or 1.67 times the setting (23.365(d), 25.365(d)). Skin panels are
flat plates of one stringer pitch by one frame pitch, so curvature is **not** credited; stringers get the
compression, crippling and column checks. Not modelled: cut-outs, frames, bulkheads, floors, local loads,
fatigue. The thin-shell section formulas are textbook beam theory and are not verified against a printed
page, except: `M c / I` and `V Q / I` are equations (1) and (2) of NACA TN 2661 (printed p. 5) and `T / (2 A)` is NASA TM X-73306, section B8.3.0; the smearing, the hoop and the end stress are not verified. `--json` adds the result under `fuselage_box`, with `x_m` in place of `eta` and `y_m`.

## What is computed

All formulas are standard thin-walled beam and plate theory (Megson, *Aircraft Structures for
Engineering Students*; Niu, *Airframe Stress Analysis and Sizing*; Peery, *Aircraft Structures*; Bruhn,
*Analysis and Design of Flight Vehicle Structures*; Timoshenko and Gere, *Theory of Elastic Stability*).
The margin is always `MS = allowable / applied - 1`: negative fails.

| Element | Check | Method |
|---|---|---|
| Upper and lower cap | ultimate strength | `sigma = M / (A h)`, tension against Ftu, compression against the compressive yield (a crippling stand-in); at ultimate load |
| Upper and lower cap | yield at limit | the same stress at limit load against the yield strengths |
| Upper and lower stiffener | crippling (only if a stiffener is given and the cap is in compression) | Gerard's generalised crippling formula `F_cc / F_cy = beta [ (g t^2 / A) (E / F_cy)^p ]^m` (below); at ultimate load |
| Upper and lower stiffener | column buckling (only with `radius_of_gyration_m`) | `c pi^2 E / (L/rho)^2`, Johnson's 2.0 parabola below half of the lower of crippling and `Fcy`; at ultimate load |
| Joints | fastener shear, bearing, bearing yield, shear-out, net section | `P / (planes x shank area)`, `P / (d t)`, `P / (2 t (e - d/2))`, load over the net area; `P` includes the fitting factor |
| Upper and lower skin | compression buckling | simply supported plate, `k = min over m of (m b/a + a/(m b))^2`, `sigma_E = k pi^2 E / (12 (1 - nu^2)) (t/b)^2`; skin carries the cap stress |
| Upper and lower skin | shear strength and shear buckling | torsion shear flow `q = T / (2 b h)` (Bredt-Batho), `ks = 5.34 + 4 (b/a)^2` |
| Upper and lower skin | compression + shear interaction | `R_c + R_s^2 = 1`, `MS = 2 / (R_c + sqrt(R_c^2 + 4 R_s^2)) - 1` |
| Front and rear web | shear strength, yield at limit, shear buckling | shear shared by web thickness, `tau = V_i / (h t) + q / t` |

**Crippling coefficients** (Gerard, NACA TN 3784; ALDER takes the lowest listed value of each table, so the
result is on the safe side):

| Corners | beta | m | p | g | Source in TN 3784 |
|---|---|---|---|---|---|
| 1 (angle) | 0.57 extruded, 0.59 formed | 0.85 | 1/2 | 2 flanges | eq. (A6), table 13 |
| 2 (Z, channel, J) | 3.6 extruded, 3.3 formed | 0.75 | 1/3 | 1 | eq. (61), table 14 |
| 3 or more | 1.2 extruded, 1.1 formed | 0.85 | 1/2 | number of corners | eq. (75), table 15 |

The stress is capped at 0.75 `F_cy`. TN 3784 says that beyond its cutoff the crippling stress equals the
buckling stress of the section, which ALDER does not compute; the cap is a safe stand-in because the
buckling stress cannot be lower at the cutoff. For a clad stringer give `cladding_fraction` (total cladding
thickness over total thickness; 0.10 for alclad 2024-T3, 0.08 for alclad 7075-T6): `E` is multiplied by the
cladding factor `(1 + 3 (s_cl/s_cr) f) / (1 + 3 f)` of TN 3784 equation (66), with `s_cl/s_cr` = 0 (the
lowest allowable) unless you give `cladding_stress_ratio`. Without `cladding_fraction` no factor is applied. The stringer is
assumed to carry the same compressive stress as the cap and to be of the cap material.

Plate buckling above half the reference yield is reduced by the Johnson-Euler parabola
`F (1 - F / (4 sigma_E))`. Ultimate load is limit load times the ultimate factor of `[structure]`.
The upper cap is in compression under positive (tip-up) bending.

**Plugin special factors.** With `cert_basis = "plugin"`, the plugin's fitting, joint, attachment,
bearing and company-wide factors raise the margins (wing, tail and fuselage; the fuselage has no
joint checks, so only company-wide ones act there): each check takes the highest that applies,
not the product (14 CFR 23.619, 25.619). Each raised check names the plugin in its method. See the
[author guide](plugins/author-guide.md). `examples/plugin_company_light_twin.toml` shows it.

## Assumptions and limits (all printed with every run)

- Idealised two-spar box: caps carry all bending, webs carry shear, the closed cell carries torque.
  Put stringers and effective skin into the cap areas yourself.
- The torque comes about the elastic axis of the contract; that axis is taken to be the shear centre of
  the box. Shear and torsion flows are added in magnitude on both webs, which is conservative.
- Skin buckling is checked at ultimate load with no post-buckling credit. Stiffened skins are often allowed
  to buckle between limit and ultimate load; read that margin as a criterion, not as a failure.
- Each section is evaluated at its own station only; the loads are the quasi-static critical cases from
  `alder loads` (limit loads, symmetric flight, no flexibility).
- Stringer crippling comes from Gerard's empirical formulas only where you give a stiffener; the formulas were fitted to test data on aluminium sections, so use them for similar shapes and materials. Columns are
  assumed torsionally stable. Joints assume equal load sharing, no friction, eccentricity, prying or fastener
  tension. The contract warns on edge distances under 1.5 diameters and pitches outside 3 to 7 diameters
  (NASA TM X-73305 B1.1.1). Not modelled: torsional instability, shear lag, cut-outs, fatigue and damage
  tolerance, fuel pressure and thermal loads.
- A material strength that the contract does not give is defaulted and ALDER warns that it is estimated.
  Give real values with a source.

The exit code is 1 when a contract error or a missing `[wing_box]` stops the run. Negative margins are warnings, not errors,
because this is a sizing aid.

## Where the formulas come from, and what was checked

| Equation | Source | Checked against a printed page? |
|---|---|---|
| Plate compression buckling, `k` | Timoshenko and Gere; NACA TN 3781 Fig. 14 | Yes: Fig. 14 curve C (all edges simply supported), printed p. 80, read from the page image: `k = 4` for long plates, cusps at `a/b` = 1.41 and 2.45 |
| Plate shear buckling, `ks` | Timoshenko and Gere; Bruhn; NACA TN 3781 Fig. 23 | Partly: Fig. 23 (printed p. 89) gives `ks` = 5.35 for a long plate (ALDER uses 5.34) and about 1.74 times that at `b/a` = 1 (closed form 1.75); the closed-form expression is not printed there |
| Compression and shear interaction | Stowell and Schwartz in NACA TN 3781 eq. (55) | Yes: printed p. 38. Stated there for long panels; ALDER applies it to finite panels |
| Stringer crippling | Gerard, NACA TN 3784 eq. (61), (75), (A6), tables 13 to 15 | Yes: printed pp. 41, 42, 45 to 47, 59 and 60. Needham's own 1954 paper was not obtainable |
| Cap stress and web shear | NACA TN 2661 eq. (1), (4), (5) | Yes: printed pp. 5, 6 and 57. Sharing the shear between two webs and adding the torsion flow are ALDER's assumptions |
| Bredt-Batho torsion | NASA TM X-73306, section B8.3.0 | Yes: pages 6, 13, 20 and 21 |
| Johnson parabola and stringer column | NASA TM X-73306, section C1.3, Fig. C1.3.2-3 | Yes: page image. The figure is for columns; ALDER also uses the parabola for plate buckling |
| Joint stresses and edge and pitch rules | NASA TM X-73305, section B1.1.1 | Yes: page images |
| Fitting factor 1.15 | 14 CFR 23.625(a), 25.625(a) | Yes: 2017 edition pp. 245 and 455 |
| Joint shear-out `P / (2 t (e - d/2))` | textbook form | No |

Comparisons with published examples and test data are on [Structural margin equations](validation/structures.md).

NASA TM X-73305 and X-73306 (Astronautic Structures Manual, 1975), NACA TN 2661, TN 3781 and TN 3784 are public NASA technical reports (Gerard and Becker, and Gerard, *Handbook of
Structural Stability*, Parts I and IV, 1957). If you check a formula against your own copy of a textbook,
say so in your stress report: ALDER prints "NOT verified" until its record changes.
