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

A stiffener entry describes ONE stringer of the cap material: the number of corners of its cross-section
(1 = angle, 2 = Z, channel or J, 3 or more = hat and lipped shapes), `form` (`extruded` or `formed`), its
area without effective skin, and its thickness. It switches on the crippling check below.

`[wing_box]` is part of contract 0.15 (additive); the optional stiffeners came in 0.16. The materials block gained three optional strengths in 0.14.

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
| 3 or more | 1.30 | 0.85 | 1/2 | number of corners | eq. (75) |

The stress is capped at 0.75 `F_cy`. TN 3784 says that beyond its cutoff the crippling stress equals the
buckling stress of the section, which ALDER does not compute; the cap is a safe stand-in because the
buckling stress cannot be lower at the cutoff. No cladding factor is applied (eta = 1). The stringer is
assumed to carry the same compressive stress as the cap and to be of the cap material.

Plate buckling above half the reference yield is reduced by the Johnson-Euler parabola
`F (1 - F / (4 sigma_E))`. Ultimate load is limit load times the ultimate factor of `[structure]`.
The upper cap is in compression under positive (tip-up) bending.

## Assumptions and limits (all printed with every run)

- Idealised two-spar box: caps carry all bending, webs carry shear, the closed cell carries torque.
  Put stringers and effective skin into the cap areas yourself.
- The torque comes about the elastic axis of the contract; that axis is taken to be the shear centre of
  the box. Shear and torsion flows are added in magnitude on both webs, which is conservative.
- Skin buckling is checked at ultimate load with no post-buckling credit. Stiffened skins are often allowed
  to buckle between limit and ultimate load; read that margin as a criterion, not as a failure.
- Each section is evaluated at its own station only; the loads are the quasi-static critical cases from
  `alder loads` (limit loads, symmetric flight, no flexibility).
- Stringer crippling comes from Gerard's empirical formulas only where you give a stiffener; the formulas were fitted to test data on aluminium sections, so use them for similar shapes and materials. Not modelled: column buckling of the stringers, shear lag, joints and fasteners, cut-outs, fatigue and damage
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
| Stringer crippling | Gerard, NACA TN 3784 eq. (61), (75), (A6), tables 13 and 14 | Yes: printed pp. 41, 42, 45, 46 and 59. Needham's own 1954 paper was not obtainable |
| Cap stress, web shear, Bredt-Batho torsion | Megson; Niu; Peery; Bruhn | No: the textbook pages were not available. Hand calculations in the tests check the arithmetic, not the source |
| Johnson-Euler cutoff | Bruhn; Niu; Peery | No |

NACA TN 3781 and TN 3784 are public NASA technical reports (Gerard and Becker, and Gerard, *Handbook of
Structural Stability*, Parts I and IV, 1957). If you check a formula against your own copy of a textbook,
say so in your stress report: ALDER prints "NOT verified" until its record changes.
