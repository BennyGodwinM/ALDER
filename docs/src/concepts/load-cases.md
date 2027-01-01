# Load cases and clause citations

Every case and every result carries the clause it comes from. Loads are reported per component,
not only as a total.

## V-n diagram (14 CFR Part 23)

    alder vn examples/light_twin_far23.toml --svg out/ --json out/vn.json

For each loading condition ALDER builds the manoeuvre and gust envelope and lists every corner
point with its speed, load factor and clause. Points on the boundary of the combined envelope are
marked as governing; these are the critical cases that the wing-root loads are computed for.

| Item | Clause |
|---|---|
| Positive limit manoeuvring load factor, `2.1 + 24000/(W+10000)` capped at 3.8 (normal, commuter), 4.4 utility, 6.0 aerobatic | 23.337(a) |
| Negative limit load factor, 0.4 n (0.5 n aerobatic) | 23.337(b) |
| Envelope shape: A, D, G, F, E | 23.333(b) |
| Gust 50 ft/s at VC, 25 ft/s at VD, 66 ft/s at VB (commuter); reduced above 20,000 ft | 23.333(c) |
| Gust load factor `n = 1 + Kg Ude V a / (498 W/S)`, `Kg = 0.88 mu/(5.3 + mu)` | 23.341(c) |
| Gusts at the critical altitude: sea level, every 1,000 ft (with the 20,000 ft break), the design and the maximum operating altitude | 23.321(b)(1), 23.333(c)(1) |
| Minimum VC, VD, VA, VB checks | 23.335 |

The equations were checked against the printed pages of 14 CFR Part 23 as in force through
Amdt 23-48 (the 1 January 2017 edition), not against extracted text.

### Conditions

Declared loadings and weight and CG envelope limit cases ([Weight and balance](../weight-balance.md)) are load cases too. ALDER builds loading conditions from `[[mass.items]]`: the full load, then every combination of
the variable groups (fuel, payload, ...) removed. The envelope is computed for each, because the
gust load factor rises as weight falls and the stall boundary moves with weight
(23.321(b)(2)-(3), 23.343(a)).

`mass.fuel_steps` adds intermediate fuel states (1 is half fuel, 3 is 25, 50 and 75 %); without it, or partial-fuel
`mass.loadings`, a civil contract with variable fuel gets a warning. Where a condition without fuel is heavier than
`aircraft.max_zero_fuel_mass_kg`, its payload is reduced in proportion to that mass (23.343(b), 25.343(a)); forward
and aft payload at that mass come from the `[mass.envelope]` cases.

### Factor of safety, design speeds and lower load factors

- **23.303 / 25.303:** ultimate = limit x `structure.ultimate_factor` (1.5 without it). For Part 23, Part 25, CS and
  ASTM bases a value below 1.5 is an error. The limit-load commands of a `far23` or `far25` contract state the factor
  on screen and in their `--json` file (`factor_of_safety`); wing, fuselage, wing box, FEA and report outputs also
  apply it. Values marked ultimate already include their factor. Those commands (and `alder yaw` for a civil contract)
  end with an **Ultimate loads** table: the largest and smallest limit value of every load quantity of the output, its
  value times the factor and the case it comes from; the `--json` file has the same rows in `ultimate_loads`. Loads
  that are ultimate already (25.353, 23.561/25.561) are not factored again. `alder residual` loads are considered
  ultimate as they stand (25.571(b)).
- **23.335 / 25.335(a)-(c):** `speeds.va_eas_ms` below `VS sqrt(n)` (not above VC) is an error. 23.335(a)(3): VC need
  not exceed 0.9 `vh_eas_ms`; 25.335(a)(2): nor VH. 23.335(b)(4): with `mc`, `md` and `upset_speed_increase_ms`, a
  margin of Mach 0.05 (commuter 0.07) replaces the VD minima. 25.335(b): VC above 0.8 VD needs the upset increase
  covered; MD - MC below 0.05 is an error and below 0.07 needs a rational analysis. The upset manoeuvre itself and the
  atmospheric margin are not computed.
- **23.337(c) / 25.337(d):** `[lower_load_factors]` (`n_pos`, `n_neg`, `justification`) replaces the regulation load
  factors in the V-n diagrams and everything computed from them, with a warning that repeats the justification.

### Compressibility, thrust balance and aeroelastic redistribution (23.301(c), 23.321(c), 25.301(c), 25.321(b), (d))

Each is computed only from data you give; without it the output says the airplane is incompressible, thrust-free or
rigid. The regulations print no method, so these methods are ALDER's.

* **`[compressibility]`** (`mach`, `cl_alpha_per_rad`, `cl_max_clean`, optional `cl_max_neg`, `cm_ac`, `ac_frac`): the
  V-n points of the wing loads are evaluated at sea level, the design and highest altitudes, the altitudes where VC
  reaches MC and VD reaches MD and the gust altitude. Speeds are limited by MC (MD), `CL max(M)` limits the manoeuvre
  load factors (A and G move along the stall line), gust increments follow `a(M)`, and the wing moment and aerodynamic
  centre take the values at M. Cases away from sea level are named `A@20000ft`. With `tail_cl_alpha_ratio`
  (tail slope over its low-speed value) the tail gust, sideslip and rudder loads of `alder tail` are multiplied by it at
  the case speed, the largest over the altitudes, and so are the fin forces of the rudder reversal and engine-failure
  cases of `alder yaw`. For Part 23 the tail table adds the balancing tail loads of
  the corrected wing cases.
* **The gust, turbulence and manoeuvre analyses** use the same data. Each takes the slope at the Mach number of its
  speed and altitude, no higher than MC (MD above VC): the load keeps its speed even where that exceeds MC at altitude,
  which errs high. Wing and whole-airplane slopes are multiplied by `cl_alpha_per_rad(M) / aero.cl_alpha_per_rad`,
  tail and fin slopes by `tail_cl_alpha_ratio` (1 when not given). The altitudes where VC reaches MC and VD reaches MD
  are added. Slopes you give elsewhere (`htail_lift_slope_per_rad`, `rudder.cl_alpha_per_rad`, the `mil-gust` slope
  options) are taken as low-speed values.

  | Analysis | What is corrected |
  | --- | --- |
  | `alder gust`, `alder turbulence`, with `--lateral`, `--multi-axis`, `--round-clock`, `--nacelle` | wing, tail, fin and device slopes; the default downwash gradient follows the wing slope |
  | `alder pitch`, the MIL 3.2.2 manoeuvres and the steady pitch rates of `alder tail` | `[pitch_control]` derivatives, taken as low-speed values: `CL_alpha` and `Cm_alpha` with the wing slope, `CL_delta`, `Cm_delta`, `Cm_q` with the tail slope; `cm_ac`, `ac_frac` (which also moves `Cm_alpha`) and `CL max` in the balancing load and stall value |
  | `alder mil-gust` | wing and tail slopes |
  | 23.427(c), 25.427(c) dihedral gust | wing, tail and fin slopes; the downwash keeps its low-speed (larger load) value |
  | 23.345 and 25.345 flap gusts, `alder mil-translate` | wing slope |

  Not corrected: the spanwise lift shape, the indicial lift lag, loads that rest on your coefficients (control surface
  hinge moments and pressures, tabs, flaps, rolling), `alder special` (canard and tandem data) and the other load
  commands.
* **`max_continuous_thrust_n`** on each engine: every case is balanced without thrust and with maximum continuous thrust
  (`+thrust` cases), with drag (from `aero.cd0`, `aero.k1`) and the fuselage normal force of `[longitudinal]` (not when `aero.body_dcm_dcl` is given, see [the fuselage moment](#fuselage-pitching-moment-in-the-balance-contract-045)). Wing-mounted
  thrust and the fore-and-aft inertia of off-centre masses twist the wing; the fuselage takes the remaining couple.
  Nacelle aerodynamics enter only through that fuselage normal force (give it for fuselage and nacelles
  together) and the wing moment coefficient; propeller forces, slipstream and in-plane wing loads are not computed.
* **`[wing_stiffness]`** (`eta`, `ei_nm2`, `gj_nm2`): the airload is iterated with the streamwise incidence change from
  twist and swept bending at constant total lift, and the balancing tail load follows the centre of lift. A case that
  does not converge (at or above divergence) is an error. Fuselage and tail deflection are not included.

### V-n diagram (14 CFR Part 25)

Set `cert_basis = "far25"` and `category = "transport"` (see `examples/transport_far25.toml`).

| Item | Clause |
| --- | --- |
| Positive limit load factor `2.1 + 24000/(W+10000)`, not below 2.5, not above 3.8 (W = MTOW, lb) | 25.337(b) |
| Negative limit -1.0 to VC, then linear to 0 at VD | 25.333(b), 25.337(b) |
| VA at least VS1 sqrt(n); VB from VS1 sqrt(1 + Kg Uref VC a / (498 W/S)); VC at least VB + 1.32 Uref at every altitude | 25.335(c), (d), (a)(2) |

**The gust part is a preliminary estimate, not a compliance method.** 25.341 requires a dynamic
analysis: discrete 1-cos gusts of tuned gradient length and continuous turbulence on the flexible
aircraft. ALDER gives a rigid quasi-static envelope with Uref (56 ft/s at sea level, 44 ft/s at
15,000 ft, 20.86 ft/s at 60,000 ft, half at VD) and Fg = 1. Use it to size a first envelope and to
see which weight governs; every result carries a warning saying so. The VD margin of 25.335(b)
(upset analysis) is not checked.

### Discrete gust, 25.341(a): `alder gust`

`alder gust <contract>` (Part 25 only) goes one step beyond the preliminary estimate, using the
equations of 25.341(a) as printed on p. 428 of the 1 Jan 2017 edition:

| Item | Clause |
| --- | --- |
| 1-cosine gust `U = Uds/2 [1 - cos(pi s/H)]`, `0 <= s <= 2H` | 25.341(a)(2) |
| Gradient distance `H` from 30 to 350 ft, scanned in 1 ft steps for the critical value | 25.341(a)(3) |
| `Uds = Uref Fg (H/350)^(1/6)`, Uref as above, 0.5 Uref at VD | 25.341(a)(4), (a)(5) |
| `Fg = 0.5 (Fgz + Fgm)`, `Fgz = 1 - Zmo/250000`, `Fgm = sqrt(R2 tan(pi R1/4))`, `R1` = maximum landing weight / MTOW, `R2` = maximum zero fuel weight / MTOW, rising linearly from the sea level value to 1.0 at Zmo | 25.341(a)(6) |

The airplane is one rigid body free to heave at constant speed (`dw/dt = k (U - w)`, `k = rho V S a
/ (2 m)`, the whole-airplane lift-curve slope `a`). The closed-form solution gives the peak load
factor increment for every `H`; the largest one, at the speeds VB, VC and VD and at sea level, the
design altitude and the maximum operating altitude, is reported with its gradient distance, `Uds`,
the quasi-static increment for comparison, `n` up and down, and the load factor of the same point in
the preliminary estimate of `alder vn`. `Fg` needs the maximum landing mass and the maximum zero fuel
mass (`aircraft.max_landing_mass_kg`, `aircraft.max_zero_fuel_mass_kg`, contract 0.8; the maximum
landing mass may also come from a `mass.conditions` entry whose name contains "landing") and Zmo
(`speeds.max_operating_altitude_m`). When they are missing ALDER warns and uses Fg = 1, which is
conservative.

**This is not a full 25.341 compliance method.** Structural flexibility and elastic modes (25.341(a)(1)
asks for all significant structural degrees of freedom), unsteady aerodynamics, pitch and tail effects,
continuous turbulence (25.341(b)), lateral gusts and stability augmentation (25.341(a)(7)) are not
modelled. Use the result to size a first envelope and to check a flexible-aircraft analysis. The V-n
diagram, `alder loads` and the tail, roll and engine cases still use the preliminary points.

### Dynamic gust on a flexible wing: `[[flexible]]`

When the contract has one or more `[[flexible]]` entries, `alder gust` adds a second table: the
dynamic response of a **modal strip model**, with the gradient distance of 25.341(a)(3) tuned
separately for each load quantity. You supply the symmetric free-free elastic modes of a finite
element normal-modes run for each loading condition (or one set without `condition` for all); the
rigid heave mode is added by ALDER. A mode may also give the wing twist (see Wing torsion below).

```toml
[[flexible]]
source = "MSC Nastran SOL 103, wing-fuselage model rev C"
condition = "full load"          # optional; omit to use for every condition

[[flexible.modes]]
name = "wing first bending"
frequency_hz = 2.6
damping_ratio = 0.02             # optional; 0.015 assumed (AC 25.341-1 para 7.3) and flagged estimated
generalised_mass_kg = 650.0      # integral of phi^2 dm, with phi dimensionless
eta = [0.0, 0.25, 0.5, 0.75, 1.0]   # span fraction, 0 root to 1 tip
phi = [0.0, 0.06, 0.25, 0.56, 1.0]  # vertical shape, same on both wings
twist_rad_per_m = [0.0, -0.01, -0.03, -0.05, -0.06]  # optional: nose-up twist, rad per unit of phi's coordinate
```

`examples/transport_far25_flexible.toml` is a synthetic example (the mode data are placeholders).
Remove the rigid-body content from each mode (`integral phi dm = 0`) and use the same scaling for
`phi` and `generalised_mass_kg`. The generalised mass (and the integrals) are taken over the whole
airplane, both wings, because the strips carry the lift of both wings.

The wing is cut into 40 strips. By default each strip has **unsteady lift** by indicial functions, which
AC 25.341-1 (12/12/14) para 7.4.2 accepts for a two-dimensional analysis: the plunge velocity builds lift
with the Wagner function, the gust with the Kuessner function (so the lift of a short gust builds up late,
para 7.4.3; it starts when the leading edge meets the gust and covers its passage across the chord), both as R. T. Jones' two-exponential approximations in semichords travelled (Wagner
`1 - 0.165 e^(-0.0455 s) - 0.335 e^(-0.3 s)`, Kuessner `1 - 0.5 e^(-0.13 s) - 0.5 e^(-s)`), plus the apparent
mass `pi rho b^2` per unit span. The lag rates are taken at the semi mean aerodynamic chord of the wing (of each spanwise group when the wing is split for gust penetration),
and the functions are scaled to the whole-airplane lift-curve slope `a` spread in proportion to the chord, so
the steady limit is the quasi-steady lift. `--quasi-steady` switches this off (then, with no elastic mode,
the model is exactly the heave equation of the table above, a test checks this to 0.1 %). The
indicial equations are checked against an independent RK4 integration. The gust is applied along the whole
span at once and the equations of motion `M q'' + (C + B) q' + K q = Q` (modal mass, damping and stiffness,
the strip forces and the lag states) are stepped through the 1-cosine gust and the ringing after it with an
exact matrix exponential. For every speed point (VB, VC, VD) and altitude (sea level, design altitude,
Zmo) ALDER scans `H` from 30 to 350 ft and reports, for the governing altitude:

| Quantity | Meaning |
| --- | --- |
| `n_cg` | load factor increment at the CG |
| `root_shear`, `root_bending` | net shear and bending moment increment of one wing at the root: strip lift minus the inertia of the wing items that carry `spanwise` (wing structure, wing fuel); point masses on the wing are not included |

Each quantity shows its own critical `H`, the largest up or down increment (the down gust is the mirror
image, and the rebound after the gust is included), the same result without the elastic modes and the
ratio of the two. Add the increment to the 1 g load (`P_L = P_L-1g +/- increment`). Without a `spanwise`
wing item the shear and bending are skipped with a warning.

#### Wing torsion

Without `twist_rad_per_m` a mode only bends the wing. On a swept or slender wing that leaves out bend-twist
coupling (a swept-back wing that bends up twists nose down and sheds load; a swept-forward one does the
opposite). `twist_rad_per_m` gives the **streamwise** twist of the sections of each wing mode at the `eta`
stations, nose up positive, in radians per unit of the same modal coordinate as `phi` (metres). A finite
element model already holds it: it is the rotation of the elastic-axis grids about the spanwise body axis,
which includes the twist that comes from bending about a swept axis (`alder import modes --twist`, see
[Importers](../importers.md)).

Assumptions, also printed with the results:

- The **elastic axis** is the line at `surfaces[].elastic_axis_frac` of the chord (default 0.40, estimated).
  `phi` is the displacement of that line and each section rotates about it.
- The **aerodynamic centre** is at 0.25 chord, or `compressibility.ac_frac` at the Mach number of each speed
  and altitude. The circulatory and gust lift act there; the downwash of the twist is taken at 0.75 chord and
  lags like the rest (Wagner); the apparent mass of the midchord, its inertia `pi rho b^4/8` and the lift
  `pi rho b^2 V theta'` of thin airfoil theory (Theodorsen, NACA Report 496) are added. The last is also in
  `--quasi-steady` runs, which would otherwise have negatively damped torsion. Rigid heave and pitch keep
  their quarter-chord treatment.
- A new quantity, **`root_torsion`**, is the increment of the torque of one wing about the elastic axis at the
  root, nose up positive, resolved along that axis as in `alder loads`. It holds the air loads, the inertia of
  the `spanwise` wing items at the chord position of their centre of gravity (`position_m`) with their pitch
  inertia, and the point masses that the mass items put on the right wing (off the centreline, with their
  `inertia_kgm2` Iyy when given). So give each wing engine as its own mass item. Every item off the centreline and
  inside the span counts as wing-mounted, as in `alder loads`; a warning names those further than a chord from the
  elastic axis. Root shear and bending do not
  include point masses; the torque does.
- The torque needs the **pitch inertia of the wing**: give every `spanwise` wing item
  `pitch_radius_of_gyration_frac`, its radius of gyration in pitch about its own centre of gravity as a
  fraction of the local chord (from the mass properties model; a wing section is about 0.2 to 0.3). Near a
  torsion mode this inertia is as large as the air load, so without it on every item `root_torsion` is not
  given and a warning says why.

  ```toml
  [mass.items.spanwise]
  surface = "wing"
  eta_start = 0.0
  eta_end = 1.0
  pitch_radius_of_gyration_frac = 0.25
  ```

  Keep it consistent with the mass model of the modes. If in some mode the pitch inertia of the wing mass
  items is more than 1.5 times the mode's whole generalised mass, the two cannot describe the same wing, and
  no torque is given.
- `root_bending` stays the moment about the fore-and-aft axis. With the elastic axis swept by `L`, the bending
  moment across the axis is `root_bending / cos L - root_torsion tan L`.
- The twist is not fed into the downwash at the tail, and there is no chordwise bending (camber) of the
  sections, no control surface and no finite-span effect on the twist lift.
- **Divergence and flutter.** Twist gives the wing an aerodynamic stiffness. If the model is unstable at a
  speed point, at any altitude, `alder` reports an error and gives no dynamic loads for that point (the
  others are still given). Stability is checked at the same altitudes as the loads, including any where the
  speed is beyond MC at that altitude, so an instability there drops the whole speed point. This strip model is **not** a flutter or divergence clearance (25.629): a stable
  result shows no margin.

`alder gust --lateral` takes the twist of the antisymmetric wing modes in the same way (`wing_root_torsion`);
fin modes cannot twist. With `--nacelle` the engine follows the section it hangs on.

Checks (`crates/alder-core/tests/validation_torsion.rs`, see [validation](../validation/gust.md)).

**Time-correlated loads.** The gradient that maximises the root shear is not the one that maximises the root
bending moment, so a design load set needs the other quantities at the same instant. `alder gust --correlated` (vertical gust only; refused with `--lateral`)
prints, for each critical quantity, every quantity of the model at the moment it peaks (up gust, increments
over 1 g; the down gust changes every sign), and the JSON carries it as `correlated_loads` (AC 25.341-1
para 6.3.2.3). Each set is for the gradient that is critical for the named quantity only; ALDER does not search
for other gradients that might give a larger combined load.

**Nacelle loads (25.341(c), 25.371).** `alder gust <contract> --nacelle` gives, for every wing-mounted engine
(more than 1 m off the centreline, not an APU and not named in `emergency_landing.fuselage_engines`), the
loads at the nacelle centre of gravity in all six degrees of freedom: `Fx`, `Fy`, `Fz`, `Mx`, `My`, `Mz`
(x aft, y right, z up, loads that the nacelle puts into its mount). Engines that mirror each other share one
table. Each load is taken from the vertical gust model and the lateral gust model:

| Criterion | What is taken |
|---|---|
| 25.341(a) | vertical and lateral discrete gust, each tuned over H from 30 to 350 ft |
| 25.341(c)(1) | one gust at any angle: max over time of sqrt(V² + L²), common H and start, with the angle |
| 25.341(c)(2) | 0.85 sqrt(L_V² + L_L²) of the separately tuned pair |
| 25.341(b) | vertical and lateral continuous turbulence |

The governing increment is the largest of these over VB, VC and VD (and halfway from VC to VD for turbulence)
and over sea level, the design altitude and Zmo; the limit load is the 1 g load (the weight, in `Fz`) plus and
minus it. The rotor gyroscopic moments of 25.371 (AC 25.341-1 para 7.5) are added to `My` (from the yaw rate
of the lateral response) and `Mz` (from the pitch rate of the vertical response) when the engine has
`rotor_polar_inertia_kgm2` and `max_rotor_rpm`, or the propeller equivalents. Both senses of rotation are run
and the larger value is listed: mirrored engines that turn the same way are opposite senses, and where a
gyroscopic moment adds to an inertia moment the two differ. The moments need
`propulsion.inertia_kgm2` (`[Ixx, Iyy, Izz]` of engine, propeller and nacelle about their own centre of
gravity); without it `Mx`, `My` and `Mz` are reported as not computed. `examples/transport_far25_nacelle.toml`
(SYNTHETIC values) shows all of it, the flexible mounts below included.

**Flexible nacelle and pylon** (optional). By default nacelle and pylon are rigid. Give an engine its mount modes
and `--nacelle` lets it move on them:

```toml
[[propulsion]]
name = "engine right"
# kind, position_m, mass_kg, inertia_kgm2 ... as before
mount_modes = [
  { name = "vertical", frequency_hz = 5.2, damping_ratio = 0.02, shape = [0.0, 0.0, 1.0, 0.0, 0.0, 0.0] },
  { name = "side bending", frequency_hz = 3.4, damping_ratio = 0.02, shape = [0.0, 0.5, 0.0, 1.0, 0.0, 0.0] },
]
```

These are the natural modes of the nacelle, as one rigid body on its pylon or mount, **with the wing fitting held
fixed** (a pylon finite element model or a rig test; frequencies measured on the whole airplane are not these).
`shape` is the motion of the nacelle centre of gravity, `[dx, dy, dz, rx, ry, rz]` in m and rad (x aft, y right,
z up), for the engine where it is: a left engine has `dy`, `rx` and `rz` of the opposite sign to its mirror image.
Only the ratios matter. Up to six modes; they must be orthogonal with respect to the nacelle mass and inertia;
directions without a mode are rigid.

With `q` the airplane coordinates (rigid body and wing modes), `B q` the motion of a rigidly attached nacelle,
`psi_r` the shapes, `u_r` the mount deflections and `D = diag(m, m, m, Ix, Iy, Iz)`, for the `n` engines of a
mirrored set:

```text
M q'' + n sum_r B' D psi_r u_r'' + (airplane damping, stiffness, air loads) = F
mu_r (u_r'' + 2 z_r w_r u_r' + w_r^2 u_r) = -psi_r' D B q''      mu_r = psi_r' D psi_r
load on the mount = -D (B q'' + sum_r psi_r u_r'')
```

So the nacelle both responds to the wing and acts back on it (a tuned pylon can take load out of the wing modes).
Two limits follow, and the tests check them: a one-direction mode gives the mount `T` times the rigid load for the
same motion of the fitting, `T = (w_r^2 + 2i z_r w_r w) / (w_r^2 - w^2 + 2i z_r w_r w)`, and as `w_r` grows the
rigid results come back.

- The `[[flexible]]` modes, their generalised masses and the airplane mass and inertias **must be those with the
  nacelles rigidly attached**, their mass included. Modes computed with the pylon already flexible would count it
  twice. Masses that cannot hold the nacelles are refused, with the coordinate named.
- Continuous turbulence reaches a lightly damped mount resonance even at high frequency, and the lift model has no
  three-dimensional roll-off there, so a stiff mount can still raise turbulence loads by some percent.
- Very high mount frequencies make the run slower and add little: leave those directions rigid.
- `alder gust`, `alder turbulence` and `--lateral` keep the nacelle rigid, their wing loads and `nacelle_force`
  rows included, and say so.

The nacelle moves with the wing section it hangs on: a centre of gravity below (or above) the elastic axis also
moves sideways as the section rolls with the bending slope, so the vertical gust gives `Fy`.

Limits: nacelle and pylon rigid without `mount_modes`, and no flexibility within the nacelle or engine; the wing
modes give bending, its slope and (with `twist_rad_per_m`) torsion, but no in-plane (chordwise or fore-aft) wing
motion; the gyroscopic moments act neither on the mount nor on the airplane (no whirl modes); no aerodynamic loads
on the nacelle or propeller, no
thrust or torque (take those from `alder engine`); clean airplane only; without `[longitudinal]` the vertical
gust has no pitch, so its pitch terms are missing.

The dynamic tables of `alder gust` and `alder gust --lateral` also list `nacelle_force_z` and `nacelle_force_y`
for the outermost engine alone.

**Still not a 25.341 compliance method.** The unsteady lift is two-dimensional (no aspect ratio, sweep or
Mach number effect on the lag, which can make short gusts [low by about 10 %](../validation/gust_tunnel.md); the slopes follow Mach number with `[compressibility]`; AC 25.341-1 prefers a three-dimensional panel method), the model is
wing-only (no tail, rigid pitch, fuselage flexibility or antisymmetric modes) and has no stability
augmentation (25.341(a)(7)). The unsteady run does include the gust penetration delay: when sweep or
taper put the strip leading edges more than 2 ms of flight apart, the strips are split into four spanwise groups,
each meeting the gust after the most forward leading edge has met it (AC 25.341-1 para 7.4.3; the quasi-steady
run applies the gust to the whole wing at once). The tail delay runs from the same leading edge to the tail's
leading edge. `--round-clock` puts the vertical and lateral models on the same clock, so one gust crosses both. Use it to see how much the flexibility of the
wing changes the loads and to check a full aeroelastic model.

### Pitch and horizontal tail: `[longitudinal]`

An optional `[longitudinal]` table (contract 0.19; an empty table is enough) adds rigid pitch and the horizontal tail to the dynamic model of `alder gust` and
`alder turbulence`. The pitch angle `theta` (nose up) is a degree of freedom with inertia `iyy_kgm2` (otherwise summed from the mass items, which under-estimates it, with a warning); it
gives the wing and tail strips an angle of attack and, through the pitch rate, a vertical velocity at their distance from the CG. The horizontal tail is cut into ten strips
with the same indicial lift as the wing, meets the gust after the wing's aerodynamic centre (AC 25.341-1 para 7.4.3, the time to fly the distance) and sees the wing's downwash
as a fraction `d(epsilon)/d(alpha)` of the wing's wash (`downwash_gradient`, default `2a/(pi AR)` of the wing, flagged). In the indicial model (`alder gust`) the wash from the wing's heave and pitch reaches the tail one travel time later (wing aerodynamic centre to tail, `epsilon(t) = e alpha(t - l/V)`, the delay a second order Pade approximation, good to about `omega l/V` = 2) and the gust part of it arrives with the delayed gust; `alder turbulence` uses the same model, so it has the lag too; only the quasi-steady runs (`--quasi-steady`) keep the instantaneous downwash. The wing's wash is its kinematic angle of attack (not its lagged lift or elastic modes). Tail lift-curve slope: `htail_lift_slope_per_rad` or the
Helmbold estimate, times `htail_dynamic_pressure_ratio` (default 1.0). The result gains three channels per speed point, `pitch_accel`, `tail_load` (net, both halves) and `tail_bending` (one tail root), and the
load factor and wing loads include the pitch-heave coupling. **Fuselage pitch moment (contract 0.22).** Give `fuselage_normal_force_slope_per_rad` (`dCN/dalpha` of the fuselage and other bodies, based on the wing area) and `fuselage_ac_x_m` (the x position of the centre of that force) together to add the fuselage normal force: it sees the gust and the airplane's heave and pitch like the wing but with no downwash, quasi-steady, and meets the gust no earlier than the wing (a fuselage force ahead of the CG is destabilising and its true earlier arrival is not modelled). Both values are designer inputs (wind tunnel, Multhopp or similar), not estimated by ALDER; absent, the fuselage adds no moment to the gust response. (The balancing tail load takes `aero.body_cm0` and `body_dcm_dcl`, see [the fuselage moment](#fuselage-pitching-moment-in-the-balance-contract-045).) The airplane must be statically stable on the wing, tail and this force: where the CG is at or behind their neutral point that condition is
skipped with an error that says so. Check: heave, pitch, tail and the fuselage force match an independent RK4 of the strip forces to 0.4 %. **Still not a compliance method** (no tail flexibility; the fuselage force is a single quasi-steady lump; downwash lag only with indicial lift; the delay is checked against the published lag-in-downwash formula, not against a measured airplane, see the validation pages). Example `examples/transport_far25_pitch.toml` (synthetic).

### Lateral gust: `alder gust --lateral`

    alder gust examples/transport_far25_lateral.toml --lateral --multi-axis --json out/gust-lateral.json

25.341(a) assumes "symmetrical vertical and lateral gusts in level flight" (printed p. 428). The lateral
gust has the same 1-cosine shape, gradient distances (30 to 350 ft), `Uds = Uref Fg (H/350)^(1/6)`,
`Uref` (half at VD) and `Fg` as the vertical one, so ALDER reuses them. The airplane has sway, yaw and roll
(AC 25.341-1 para 7.6.1 treats the lateral gust as the antisymmetric analysis). The vertical tail is cut into ten
strips over its height; a strip at distance `l` ahead of the CG and height `z` above the roll axis sees the lateral
flow `U - y' - l psi' + V psi - z phi'`, so the yaw motion gives the weathercock stiffness and the damping of the tail
and the roll motion its coupling. The wing (40 strips, right wing with the antisymmetric pairing of the left) sees a
vertical flow of `-Gamma` times the lateral flow (the dihedral effect, `Gamma` the effective dihedral) plus
the flow of its roll and elastic motion, which gives the roll moment of the gust and the roll damping; because
that loading is antisymmetric, the wing lift-curve slope is reduced by `(A + 2 cos L) / (A + 4 cos L)`
(aspect ratio `A`, quarter-chord sweep `L`; NACA TN 1581). Comparisons with published data, and what they
do not cover, are in [Validation: lateral gust](../validation/lateral.md). The lift of
the fin and the wing lags behind as the Wagner and Kuessner indicial functions of AC 25.341-1 para 7.4.2 (`--quasi-steady`
turns the lag and the delay off), and the gust reaches each surface later than the most forward one by the time to fly the
distance between them (AC 25.341-1 para 7.4.3). Per loading condition and at VB, VC and VD, ALDER reports at the
governing altitude and the critical `H`: the lateral load factor at the CG, the yaw and roll accelerations, the net side force
(shear), bending moment and aerodynamic torque about the elastic axis at the fin root (with the inertia of the fin mass items that have a `spanwise` range on
the fin), and the shear and bending moment at the root of one wing (with the inertia of the `spanwise` wing items). The load is the
increment over level flight (the lateral 1 g load is zero) and the opposite gust gives the mirror image. The quasi-steady,
simultaneous-gust result is shown next to it as a ratio.

Modes: `[[flexible]]` entries with `symmetry = "antisymmetric"` give the antisymmetric wing modes (the shape is the vertical
displacement of the right wing; the left wing moves the opposite way) and, with `surface` set to the vertical tail, its lateral
bending modes (the shape is the lateral displacement along the height). The symmetric entries are used only by the vertical gust.

`--multi-axis` adds the multi-axis combination of 25.341(c) and AC 25.341-1 para 6.2.4.2 for the wing root shear and bending: the
separately tuned vertical increment `L_V` (from the vertical gust model of the same wing, rigid or with the symmetric modes) and the
lateral increment `L_L` give `P_I = 0.85 sqrt(L_V^2 + L_L^2)`. 25.341(c) applies to the engine mounts, pylons and wing supporting structure of
airplanes with wing-mounted engines, and the output says whether the contract has engines off the centreline. The vertical gust of
25.341(a) still has to be checked on its own, because the combination can be smaller than `L_V`. The round-the-clock gust of para 6.2.3 is `--round-clock` (below).

`--round-clock` (instead of `--multi-axis`) computes the round-the-clock gust of AC 25.341-1 para 6.2.3 for the
wing root shear and bending: one gust of the design velocity at any angle in the plane normal to the flight
path, its vertical and lateral components sharing the gradient distance and start. The vertical component
acts on the symmetric model of `alder gust` and the lateral one on the lateral model; for each gradient distance
and altitude both are run on one time grid and the load is `max over t of sqrt(P_V(t)^2 + P_L(t)^2)`, the peak over
gust angle at each instant. The result lists the gradient distance, the vertical and lateral peaks at it, the
combined limit increment and the gust angle at the peak (0 deg = vertical). Checks: the combined value is at
least each component and at most their sum, and each component is at most its separately tuned peak. The two
models are linear and separate (no coupling between them), the loads at the engine mounts are `--nacelle`, and
the result is not independently verified.

The data beyond the planform are in `[directional]` (contract 0.18, all optional): the yaw and roll inertia `izz_kgm2`, `ixx_kgm2`
(otherwise summed from the mass items, which under-estimates them, with a warning), the effective dihedral `wing_effective_dihedral_deg`
(otherwise the wing dihedral, which leaves out the sweep and wing-body effects, flagged), the dynamic pressure ratio and sidewash factor at the
fin (default 1.0, flagged), and the side-force slope and destabilising yaw-moment slope of the body without the fin. The fin lift-curve slope is
the rudder's `cl_alpha_per_rad` or the Helmbold estimate.

Checks: with the fin at the CG the sway response equals the closed-form heave response of the vertical gust to 0.2 %; sway and yaw, and
sway, yaw and roll with the dihedral effect, match independent RK4 integrations written strip by strip (within 0.4 %); a gust from the
left rolls the airplane to the right; a stiff antisymmetric mode approaches the rigid response and a soft one does not; a gust delay changes the phase and
not the gain. **Still not a 25.341 compliance method.** The unsteady lift is two-dimensional, the sweep contribution to the
dihedral effect is only in through `wing_effective_dihedral_deg`, there are no products of inertia, fuselage flexibility, rudder or stability
augmentation.

### Continuous turbulence, 25.341(b): `alder turbulence`

    alder turbulence examples/transport_far25_flexible.toml --discrete --json out/turbulence.json

Uses the same modal strip model (with `[[flexible]]` modes, or the rigid airplane without them) in
the frequency domain, with the equations of 25.341(b) as printed on pp. 428-429 of the 1 Jan 2017 edition:

| Item | Clause |
| --- | --- |
| `P_L = P_L-1g +/- U_sigma A_bar` | (b)(1) |
| `A_bar = sqrt( integral_0^inf abs(H(Omega))^2 Phi(Omega) dOmega )`, `Phi(Omega) = L/pi (1 + 8/3 (1.339 Omega L)^2) / (1 + (1.339 Omega L)^2)^(11/6)`, `L = 2500 ft`, `Omega` in rad/ft | (b)(2) |
| `U_sigma = U_sigma_ref Fg` from VB to VC, with `U_sigma_ref` 90 ft/s TAS at sea level falling linearly to 79 ft/s at 24,000 ft and constant above; half of it at VD; linear in between | (b)(3) |
| positive and negative incremental loads | (b)(3)(iv) |

`H(Omega)` is the frequency response of the load to the turbulence velocity, evaluated at
`omega = Omega V` (true airspeed `V`); the integral is done by the trapezoid rule on a logarithmic grid
with a dense band around each elastic frequency. ALDER reports, for VB, VC, the point halfway between
VC and VD (`CD`, `U_sigma` 0.75 of the VC value) and VD, at the governing altitude: `U_sigma`, `A_bar` per
ft/s, the limit increment `U_sigma A_bar` for the load factor at the CG and the root shear and bending
of one wing, the same without the elastic modes and their ratio. With `--discrete` the limit
increment of the discrete gust (tuned gradient, same model) is shown next to it and the larger
criterion is marked as governing. Add the increment to the 1 g load as for the discrete gust.

With `--correlated` (vertical turbulence only; refused with `--lateral`) ALDER also prints the equiprobable load sets of AC 25.341-1 para 6.3.2.3: with the
correlation coefficient `rho_ij = integral Phi Re[h_i h_j*] dOmega / (A_i A_j)`, the loads that go with
quantity `i` at its limit are `P_Lj = P_1g +/- U_sigma rho_ij A_j`. Use them for balanced load sets (for example the
root shear and load factor that accompany the maximum bending moment); in the JSON they are
`correlated_loads`. `--quasi-steady` drops the unsteady lift.

Checks: `Phi` integrates to 1; the heave frequency response equals the analytic filter
`|a/g|^2 = (k/g)^2 w^2/(k^2 + w^2)`; `A_bar` of the rigid airplane matches an independent Simpson
quadrature of that filter to 0.2 %. **Same limits as the discrete gust** (the unsteady lift is on by default, `--quasi-steady` turns it off): wing-only, no
tail, pitch, lateral turbulence or system non-linearities (25.341(b)(4), (5)), so it is not a 25.341(b)
means of compliance.

**Lateral turbulence.** `alder turbulence <contract> --lateral` applies the same spectrum and `U_sigma`
(VB, VC, CD, VD; sea level, design altitude, Zmo) to the lateral model of `alder gust --lateral`
(sway, yaw and roll, the vertical tail and the wing with the dihedral effect, antisymmetric modes when
the contract has them) and gives the limit increment `U_sigma A_bar` of the lateral load factor, yaw and
roll acceleration, the fin shear, bending and torque and the wing root shear and bending. The rule gives
one spectrum and no separate transverse form, so the same one is used; the run does not compute the
discrete lateral rows. Check: the fin shear `A_bar` is a fraction of, and below, the steady gain of the
fin lift to a side gust; on a B-45 the quasi-steady fin load matches NACA TN 3741
([Validation: lateral gust](../validation/lateral.md)). The limits of the lateral gust model apply.

### Speed brakes and spoilers extended: 25.373(a)

25.373(a) (printed p. 434) asks for the vertical and lateral gust and turbulence conditions of 25.341(a) and (b)
"at each setting and the maximum speed associated with that setting" of a speed-control device installed for
en route use. When the contract has `[[high_lift.speed_devices]]` (see
[High-lift and speed-control devices](#high-lift-and-speed-control-devices-14-cfr-23345-23373-25335e-f-25345-25373-25457)),
`alder gust` and `alder turbulence`, each with and without `--lateral`, repeat the dynamic analysis above once per
device setting. The clean results are unchanged and the device results follow them.

| What | How |
| --- | --- |
| Speeds | VB and VC where below the device's design speed, then that speed (at most VD), called `DD`. Turbulence also takes the speed halfway between VC and `DD` (`CDD`) |
| Gust velocity and turbulence intensity | Full up to VC, falling linearly to half at VD. Printed for turbulence (25.341(b)(3)(iii)); between VC and VD for the discrete gust it is ALDER's assumption |
| 1 g load (`P_1g`) | Level flight with the device's `delta_cl` spread over its span in proportion to chord and its `cm_ac`, as in `alder highlift` |
| Limit totals | `P_1g` plus and minus the increment, for the load factor, the wing root shear and bending and the tail load (lateral loads have no 1 g part) |
| Device aerodynamics | Optional `cl_alpha_per_rad` and `downwash_gradient` with the device extended; `directional.fin_cl_alpha_per_rad` for the fin. Absent: the clean values, and the output says so |

    [[high_lift.speed_devices]]
    name = "speed brake full"
    v_design_eas_ms = 150.0
    delta_cl = -0.25
    cm_ac = -0.08
    eta_start = 0.3
    eta_end = 0.65
    cl_alpha_per_rad = 4.6     # optional, contract 0.41
    downwash_gradient = 0.35   # optional, contract 0.41

The structural modes are those of the clean airplane, the 1 g load includes every mass item while the gust increment
has only the inertia of the `spanwise` items, and buffet and unsteady separated flow behind the device are not
modelled. For an automatic or load-limiting device (25.373(b)) list each position with the highest speed the mechanism
allows. A contract without `[[flexible]]` gets these rows from the rigid airplane. `--multi-axis` and `--round-clock`
(25.341(c) and AC guidance) are not repeated with devices. These are the same models as the clean analyses, with the
same limits, so they are **not a compliance method**. Nothing here was compared with test or flight data for a
deployed device.

### What is not covered yet

- Amdt 23-64 replaced the detailed text with a means-of-compliance approach (ASTM F3116). The
  envelope is the same shape, but ALDER warns when the contract names a later amendment: confirm
  your accepted means of compliance.
- CS-23 and CS-25 bases are computed; see [EASA CS-23 and CS-25](easa.md) for what differs.
- CN max is taken equal to CL max; the gust slope `a` is the whole-aircraft lift-curve slope.

## Wing root shear, bending and torque

    alder loads examples/light_twin_far23.toml --svg out/ --json out/loads.json

For every V-n point of every loading condition, inside the envelope too, and at VC with the limit manoeuvring
load factor (23.333(a), 25.321(c)), ALDER balances the aircraft and
integrates the wing loads from the tip to each station. It reports limit loads (and ultimate, the
limit times `structure.ultimate_factor`, 23.303) at the root and at 200 stations, the extreme
root values with the case that produces them, and a per-component breakdown at the root: wing
aerodynamic lift, the section pitching moment, and the inertia relief of each item the wing
carries (wing structure, wing fuel, engines).

| Step | Basis |
|---|---|
| Symmetric flight at the point's load factor and speed | 23.321, 23.333 to 23.341 |
| Balancing tail (or canard) load from moment equilibrium about the CG | 23.331(a) |
| Lift distribution: Schrenk's approximation (default), [Weissinger's method](#swept-or-twisted-wings-the-span-loading-method) if you ask for it, or your own `aero.sectional` (AVL, StokesFOAM, hand) | NACA TM 948; NACA Report 921 |
| Inertia relief at n g from items on the wing | 23.321, 23.343 |

Conventions: x aft, y right, z up. Shear is positive up; the bending moment is positive when the
outboard loading is upward; torsion is positive nose-up, about the elastic axis. For a swept
elastic axis the moment is resolved along and across it.

**Wing mass and fuel** are given with `spanwise = { surface = "wing", eta_start = 0.0, eta_end = 1.0 }`
on a mass item (total for both sides, spread by chord, its centre of gravity at the item's x). Point masses off the centreline, such as
engines, are carried by the wing at their position. Items on the centreline without `spanwise` are
carried by the fuselage.

**Section pitching moment** comes from `cm_ac` on the surface. If absent and the airfoil is a
NACA 4-digit name, ALDER estimates it by thin-airfoil theory and flags it as estimated (it
over-predicts by roughly 10%).

### Fuselage pitching moment in the balance (contract 0.45)

The fuselage (with nacelles) has its own pitching moment, and the balancing tail load has to hold it. ALDER has no
way to work it out from the geometry and does not estimate it. Give both values in `[aero]`, from tail-off
wind-tunnel or CFD data:

| Field | Definition |
| --- | --- |
| `body_cm0` | zero-lift moment of the wing-body (tail off) less that of the wing alone |
| `body_dcm_dcl` | change of the fuselage moment per unit lift coefficient: how far, in mean aerodynamic chords, the fuselage moves the aerodynamic centre **forward** of the wing's. Positive (the usual sign) is destabilising |

Both are about the wing aerodynamic centre (quarter chord of the mean aerodynamic chord), on the wing area and mean
aerodynamic chord, nose up positive, so `Cm_body = body_cm0 + body_dcm_dcl CL`. `CL` is the lift coefficient of the
wing and body, `(n W - L_tail) / (q S)`. From a tail-off `dCm/dalpha` about a CG at `x_cg` (x aft) and the tail-off
lift slope `CL_alpha`, on the chord `c`:

    body_dcm_dcl = (dCm/dalpha) / CL_alpha - (x_cg - x_ac,wing) / c

The balance then is, with `x_wb = x_ac,wing - body_dcm_dcl c`,

    L_tail = [ (cm_ac + body_cm0) q S c - (x_wb - x_cg) n W ] / (x_tail - x_wb)

plus the thrust, drag, twist and deflection terms of the sections further down.

**Do not count the fuselage twice.** `surfaces.cm_ac` of the wing, `compressibility.cm_ac` and `ac_frac`, and
`cm_c4` of `aero.sectional` must be wing-alone values. If yours are wing-body values, leave `body_cm0` and
`body_dcm_dcl` out, or take the fuselage out of them.

The values are used at every Mach number. Without them no load changes, and `alder loads`, `tail`, `pitch`,
`fuselage`, `special` and the MIL commands say that the fuselage moment is not included.

| Used in | How |
| --- | --- |
| `alder loads`, and the fuselage loads, FEA export, box margins, residual strength and report built on it | every balanced case; the fuselage loads apply the moment as one couple at the wing root (its spread along the fuselage is not known) |
| `alder tail` | balancing rows, the 1 g or `n` balance that gust and manoeuvre increments are added to, empennage and fin-interference rows |
| `alder pitch` (civil and MIL-A-8861B(AS) 3.2.2) | the balancing part at the instantaneous `n`; the tail arm is from the wing-body aerodynamic centre. Your `[pitch_control]` derivatives must already be for the whole airplane |
| `alder mil-gust` (1 g balance), `alder mil-flight` 3.1.13 | the balancing load |
| flaps out: `aero.cm_ac_flaps` (tail) and the positions of `[high_lift]` | those `cm_ac` values are wing-body values at zero lift, so **only `body_dcm_dcl` is added**. If yours were measured at the lift of the condition, that change is counted twice |
| `alder special`, canard | referred to the aft wing |

| Not used in | |
| --- | --- |
| the gust and manoeuvre **increments** of the rule formulas | the formulas have no fuselage term |
| the dynamic pitch model of `alder gust` and `alder turbulence` | only the `[longitudinal]` fuselage normal force (the values here are in the 1 g tail load) |
| `alder special`, tandem wings | there is no single wing to refer it to |
| `alder mil-translate`, `alder appendix-a`, `[[empennage_loads]]` | no moment balance about a wing aerodynamic centre |
| `alder mil-bumper` | takes the whole-airplane `aero.cm0` |

With these values given, the thrust balance does not also add the moment of the `[longitudinal]` fuselage normal
force. Without them that normal force still enters the thrust-balanced wing cases, as before, and nowhere else in
the balance.

**Check.** With the forward movement of the aerodynamic centre from the wind tunnel (0.09 chords), the balancing
tail load of an SB2C-1 dive bomber in three flight pull-ups is 8 to 10 % below the measurement; without it, 80 % low
([validation](../validation/tail_loads.md)).

Not modelled yet: pitch acceleration, flaps, drag and thrust offsets, twist and aeroelastic
effects, asymmetric (single-engine or one-sided) mass, and landing, ground and control-surface
cases. These are on the roadmap. (Twist is modelled with the Weissinger method below; thrust, drag
and deflection with the data of the sections further down.)

### Swept or twisted wings: the span loading method

Schrenk's approximation knows the chord and the span, not the sweep or the twist. On a swept-back
wing it puts too little lift outboard. To use lifting-surface theory instead, add

```toml
[aero]
span_loading = "weissinger"   # default "schrenk"

[[surfaces]]
name = "wing"
tip_twist_deg = -3.0          # optional: tip relative to root, negative = washout
```

(contract 0.44). The method is Weissinger's L-method (NACA Report 921): a lifting line on the
quarter-chord line and no flow through the wing at the three-quarter chord, solved for your
straight-tapered planform with its sweep, aspect ratio and taper.

* **Mach number.** With `[compressibility]`, each case's load shape takes the Prandtl-Glauert stretch
  at its Mach number; without it, the shape is incompressible, as everything else then is.
* **Twist** is linear along the span. It adds a lift in proportion to `q` with no net force (with
  washout, up inboard and down outboard). Its pitching couple goes into the balancing tail load, so
  the tail, pitch and flight loads change with it.
* **What uses it:** `alder loads`, the report, the FEA export, the wing box margins, the flap
  cases (`alder highlift`), `alder fuel`, and every other load that starts from the
  wing loads. Wing lift in the landing cases takes its low-speed shape without the twist load.
* **What does not:** the tail surfaces (Schrenk), the strip theory of the rolling, discrete gust,
  turbulence and static aeroelastic analyses, `alder special`, `alder truss` and Appendix A
  (their rules or methods fix the distribution). The wing aerodynamic centre of the tail balance
  does not move with the method.
* **`aero.sectional` wins.** With sectional data for the wing, the method and the twist are not used.
* **The app's Spanwise screen** labels the plot with the method used.

It is not conservative against measurement: see
[the validation](../validation/wing_aero.md#weissingers-method).

### Wing loads for Part 25

`alder loads` also runs on `cert_basis = "far25"` contracts. The cases are the points of
the Part 25 V-n diagram and VC at the limit load factor. Gust-point (B, C, D) loads inherit the preliminary rigid gust estimate
and carry a warning; they are not a 25.341 result.

## Tail loads (14 CFR Part 23)

`alder tail <contract>` gives horizontal and vertical tail limit loads for every loading condition.

| Case | Clause |
| --- | --- |
| Balancing load at each V-n point (moment balance about the CG) | 23.421 |
| Checked manoeuvre at VA, VC, VD: nose-up n = 1.0, angular acceleration `+39 nm/V (nm - 1.5)`; nose-down n = nm, `-39 nm/V (nm - 1.5)` (V in knots); total = balancing load plus `Iyy x acceleration / arm` | 23.423(b) |
| Sudden pitch control at VA, nose-up and nose-down, as a time history (see below); needs `[pitch_control]` | 23.423(a) |
| Flaps fully extended at VF: balancing at n = 1 and 2.0, and gusts of 25 ft/s on the 1 g balancing load, at the critical altitude; needs `vf_eas_ms` and `aero.cm_ac_flaps` | 23.421(b), 23.425(a)(2), (c), 23.345(a) |
| Horizontal gust `Kg Ude V a_ht S_ht (1 - de/da) / 498`, added to the 1 g balancing load, at VC (50 ft/s), VD (25 ft/s) and, for commuters, VB (66 ft/s), each at its critical altitude (the clause column of the result names it) | 23.425(a), (d), 23.333(c)(1) |
| Unsymmetrical loading: one side 100 %, the other `100 - 10 (n - 1)` % (at most 80 %) | 23.427(b) |
| Vertical gust `Kgt Ude V a_vt S_vt / 498` with the lateral mass ratio, at the critical altitude; `a_vt` is `rudder.cl_alpha_per_rad` when given, else the Helmbold estimate | 23.443(a), (c) |
| Commuter: the same formula at VB (66 ft/s) and VF (25 ft/s), at the critical altitude (VB reduced to 38 ft/s at 50,000 ft) | 23.443(b) |
| Yawing manoeuvres with `[rudder]` (see below) | 23.441 |
| Outboard fins above and below the horizontal surface: the largest fin loading per unit area, 100 % on one side and 80 % on the other | 23.445(b) |

Tail lift-curve slopes (Helmbold), the wing downwash factor and the pitch and yaw inertias (from the
mass items, point masses unless an item gives its own inertia) are estimates and are flagged. A case whose data is
missing is reported as not computed. 23.445(a), (c), (d) (induced loads and end-plate effects of outboard
fins) are in the combined and induced empennage loads below.

## Yawing manoeuvres: 23.441

The side force is `q S (a_d d - a b)` for rudder deflection `d` and sideslip `b`, with the fin lift slope `a`
(`rudder.cl_alpha_per_rad` or Helmbold), no yawing velocity, both directions.

| Case | Sideslip `b` | Speeds | Clause |
| --- | --- | --- | --- |
| Sudden rudder | 0 | VA | 23.441(a)(1) |
| Overswing, rudder held | your `k d (1 + exp(-pi z / sqrt(1 - z^2)))` when `yaw_damping_ratio` is given, else 1.5 x 15 deg = 22.5 deg | VA | 23.441(a)(2) |
| Rudder neutral | 15 deg, or your `max_attainable_yaw_deg` | VA | 23.441(a)(3), (c) |
| Commuter: steady sideslip with full rudder | `k d` | VA, VC, VD | 23.441(b)(1) |
| Commuter: rudder suddenly to neutral | `k d`, `d = 0` | VA, VC, VD | 23.441(b)(2) |

`d` is the stop or your limit-force value: `deflection_va_deg` (200 lb at VA) and `deflection_vc_deg` (133 lb at VC and
VD). The printed (a)(2) refers its "1.5 times" to the static sideslip angle of (a)(3), so without a damping ratio the
overswing angle is 22.5 deg. Sources: printed Part 23 pp. 227-229.

**Propeller slipstream on the fin.** `directional.fin_dynamic_pressure_ratio` above 1 multiplies `q` in the yawing
manoeuvres of 23.441, 25.351 and `yaw_mil`, and in 25.353. A value below 1 does not lower them (it still applies to
the lateral gust and engine-failure models), and the fin gust formula of 23.443(c) has no such term. ALDER does not
estimate the ratio: it is your value, and one number stands for every speed.

**Rudder back to neutral at the overswing** (contract 0.43). No rule asks for it: 23.441(a) and 25.351(d) return the
rudder from the static or a fixed yaw angle. Pilots in the NACA Report 885 flight tests did it, and the loads were
larger than the 25.351 cases ([validation](../validation/flight_loads.md)). With `rudder.return_at_overswing = true`
ALDER adds the load `q S a b_os` (sideslip `b_os` of the overswing, rudder neutral), labelled "not required", at VA
for Part 23 and at each 25.351 speed. For `far25` and `cs25` it also counts in the lateral factor of 25.363(a), which
errs high.

## Rudder control reversal: 25.353

    alder yaw aircraft.toml [--json out.json]

For `far25` with `rudder.powered = true`, and for `cs25` with any rudder (CS 25.353 has no powered-surface limit). **The loads are ultimate**: they are listed apart from the limit cases of
`alder tail`, and are not to be multiplied by 1.5. 25.353 (Amdt 25-147, 2022) is later than the 2017 printed edition
ALDER otherwise checks against; its text was read from the eCFR XML only.

A 200 lb pilot force gives the rudder deflection (`deflection_200lb_va_deg` at VMC and VA, `deflection_vc_deg` at VC,
otherwise the stop). Conditions: (a) sudden full rudder; (b), (c), (d) a full reversal at each successive overswing
sideslip; (e) return to neutral at the last overswing. The overswing sideslips come from a second-order response with
`yaw_damping_ratio`, each swing starting at the previous peak; without the ratio the case is not computed. Speeds:
VMC (`speeds.vmc_eas_ms`, if given), VA, VC. Not modelled: flaps and slats en route; the inertia reaction of the
airplane to the fin load.

## Pitch manoeuvres: 23.423(a) and 25.331(c)

    alder pitch aircraft.toml [--json histories.json]

(with `--mil-class` the same command gives the military cases below). ALDER integrates the linear short-period model
(angle of attack and pitch rate, constant speed) from 1 g trim with your `[pitch_control]` derivatives, at sea level
and the design altitude, for every loading condition. The horizontal tail load at each instant is the moment balance of
the rigid airplane, `L_t = L_bal(n, V) - Iyy q' / (x_t - x_ac)`, `x_ac` the wing aerodynamic centre, or the wing-body one with `aero.body_dcm_dcl`: the balancing load at the instantaneous load
factor plus the pitching-inertia part. Give `[longitudinal] iyy_kgm2`; without it the inertia is summed from the mass
items and flagged. The `--json` file holds each history every 0.02 s.

| Clause | Control input | End of the history used |
| --- | --- | --- |
| 23.423(a) | at VA, moved suddenly to the nose-up and the nose-down limit and held | when n reaches the stall value of `[aero]` (the linear model has no stall), or 10 s |
| 25.331(c)(1) | at VA, moved suddenly to the nose-up limit and held | when n first exceeds the positive limit load factor, or 10 s |
| 25.331(c)(2)(i), (ii) | `d1 sin(w t)` to `3 pi/(2 w)` at VA, VC, VD, nose-up and nose-down, scaled down so that n stops at the limit load factor (nose-up) or 0 g (nose-down) | the input duration; (v): cut at 0 g (nose-up) or above the positive limit (nose-down) |
| 25.331(c)(2)(iii) | when the sine does not reach the limit load factor: the peak is held for the least time that does, at most 5 s | as above |
| 25.331(c)(2)(iv) | (i) to (iii) solved again with your `[pitch_control.system_input]` added | as above |

`w` is the undamped short-period frequency of the model, but not less than `pi V / (2 VA)`. The deflection limit is the
stop (`max_deflection_deg`, and `max_deflection_nose_down_deg` if it differs) or your pilot-effort value
(`deflection_va_deg`, `_vc_deg`, `_vd_deg`; 23.397(b), 25.397(b)); the reverse half of the sine is truncated at the
opposite limit. A "sudden" movement is instantaneous unless you give `max_rate_deg_s` (25.331(a)(1)). `alder tail` adds
the largest up and down tail load of each clause and loading condition, so 23.427(b) and 25.427(b) include them.

The result is only as good as the derivatives: the same values are used for every loading condition (scaled with Mach
number only when `[compressibility]` is given, see above), the model has no
thrust, flexibility or nonlinear effects, and the surface deflection is taken proportional to the flight deck
control. Not computed: canard airplanes. Sources: printed Part 23 p. 226 and Part 25 pp. 421 and 423-425.

**System inputs (25.331(c)(2)(iv), Part 25).** A stick pusher or similar is your data; neither the rule nor ALDER
defines one:

    [pitch_control.system_input]
    name = "stick pusher"
    activation_cl = 1.4     # or activation_n; a load factor of 1 or less means it acts at 1 g
    deflection_deg = 8.0    # nose-down control deflection it adds
    rate_deg_s = 30.0       # optional, else instantaneous
    duration_s = 1.0        # optional, else held

It acts from the first instant the load factor reaches the activation value (once; no re-activation) and the sum of
pilot and system stays within the surface stops. The scaling and hold of (ii) and (iii) are solved with the system in
the response, so the pilot may need more input to reach the limit load factor. The manoeuvres without it are kept, so
the governing loads are the envelope of both. It is applied to (c)(2) only.

**Out of trim (25.331(a)(2), 25.255(a), Part 25).** With `[pitch_control.mistrim]` every manoeuvre of (c) is also
started out of trim in both directions:

    [pitch_control.mistrim]
    trim_rate_deg_s = 0.3          # 3 s of movement; or equivalent_trim_deg for manual trim
    autopilot_mistrim_deg = 0.5    # optional; the greater of the two is used
    travel_nose_up_deg = 4.0       # optional trim stops, limit the 3 s movement; also _nose_down_deg
    control_per_trim_deg = 2.5     # control degrees with the pitching moment of 1 degree of trim

The airplane is in 1 g flight with the control holding the mistrim, so the travel left to the stops and to the pilot
limit is larger in one direction and smaller in the other by `mistrim x control_per_trim_deg`; control deflections
are from that initial position (`trim_offset_deg` gives it). `alder tail` also lists the elevator angles of the
balanced manoeuvres out of trim. The same mistrim is used at every speed. Not computed: the chordwise load
distribution of the tail, which needs its pressure data.

**Pitching velocities (25.337(a), 25.331(a)(2)).** `alder tail` lists, at the manoeuvre points A, D, E, F and G of each
loading condition (sea level), the pitch rate of the pull-up `q = g (n - 1) / V` and of the level steady turn
`q = g (n - 1/n) / V`, `r = g sqrt(1 - 1/n^2) / V`, with the angle-of-attack increment `q l / V` at the horizontal tail.
With `[pitch_control]` it also gives the elevator increment from 1 g trim, including `Cm_q`, for your chordwise tail
loading. **Condition I (25.331(b)).** For Part 25, with `speeds.vf_eas_ms` and `aero.cm_ac_flaps`, `alder tail` adds the
flaps-down balancing tail loads at VF, n = 1 and 2.0; without them it says they are not computed.

## Ground and landing loads (14 CFR Part 23)

`alder ground <contract> [--n-inertia n]` needs a `[gear]` section (kind and one `[[gear.legs]]` entry per
leg: name, position, stroke; see `examples/light_twin_gear_far23.toml`) and gives limit loads per leg.

Every loading condition of the mass items is run (23.321(b)(2), 23.473(a)). For each case the full-load
set is listed, and the set of another condition is added, with `, condition <name>` in its label, when it
raises a leg load above the sets already listed. A condition whose CG is outside the wheelbase is skipped
with a warning. The cases need a nose or tail wheel arrangement (23.477): `gear.kind = "retractable"` is
read from the leg positions (and says so); bicycle, skid and no gear are refused as not computed.

| Item | Clause |
| --- | --- |
| Descent velocity `4.4 (W/S)^(1/4)` ft/s, between 7 and 10 | 23.473(d) |
| Wing lift up to 2/3 W; ground reaction factor `n - L/W`; inertia factor at least 2.67, reaction factor at least 2.0 | 23.473(e), (g) |
| Design landing weight `aircraft.max_landing_mass_kg` for the level, tail-down and one-wheel landings (a warning below 95 % of the maximum, or the maximum less 25 % of the fuel); everything else at the condition mass | 23.473(a)-(c) |
| Level, nose-wheel-clear and tail-down landing: vertical `(n - L) W`, fore-aft `K n W` (K 0.25 to 0.33 with weight). With inclined reactions on three wheels the shares are `a'/d'` and `b'/d'`, arms measured normal to the reactions | 23.479, 23.481, Appendix C |
| One-wheel landing | 23.483 |
| Side load: 1.33 vertical, 0.83 W side (0.5 W inboard on one side, 0.33 W outboard on the other), both senses | 23.485 |
| Braked roll: 1.33 vertical, drag 0.8 x vertical on the main wheels; nose-wheel airplanes with three wheels down (in pitch equilibrium) and with the nose wheel just clear; drag not above `max_brake_torque_nm / axle_height_m` | 23.493 |
| Tail wheel: tail-down reaction up and aft at 45 degrees; side load equal to the static load, swivelled 90 degrees (`swivel_trail_m`) and trailing (`tail_wheel_lock`); tail bumper with the designer's load (`[gear.tail_bumper]`) | 23.497 |
| Nose wheel: vertical 2.25 x static, aft drag 0.8, forward 0.4, side 0.7 (both senses) | 23.499(a)-(c) |
| Steering torque: 1.33 x `steering_torque_nm` (not above `steering_torque_limit_nm`) with 1.33 x static; or `pedal_steering_ratio_m` x the 23.397(b) maximum rudder force (200 lb, raised with weight) | 23.499(d), (e) |
| Skiplane (`gear.skiplane`): 0.036 W side force near the tail, one main ski frozen; factor of safety 1 | 23.505 |
| Jacking: 1.35 x static alone and with 0.4 x static aft, forward and to each side, on the gear and on `[[gear.jack_points]]` | 23.507 |
| Towing: 0.225 W at each main gear (loads 1-4), 0.3 W and 0.15 W at the nose or tail wheel (loads 5-12), and at `[[gear.tow_points]]` | 23.509 |
| Pivoting about each main gear, n = 1, friction 0.8 | 23.511(a) |
| Dual wheels (`wheels = 2`) 60/40; a deflated tire with 60 % of the landing loads, and 60 % drag and side with 100 % vertical of the side and braked-roll loads | 23.511(b), (c) |
| Tied down in a 65 knot wind: control surface, system (x 1.25) and gust lock hinge moments `K c S q` for `[[control_surfaces]]` | 23.415(c) |

**Balance (23.471).** Each case gives the application points, the moment of the loads about the CG, the
load factors (external loads over weight) and the angular accelerations (moment over the inertia of that
condition: `[directional]` and `[longitudinal]` values when given, else the mass items; products of
inertia neglected). Conditions on a single wheel or point list only that load. Axle loads (landings,
23.497(a), 23.499(a)-(b)) act at `axle_height_m` above the ground contact point when it is given.

**ALDER's readings.** 23.511(a) prints only n = 1 and friction 0.8, so the force split is that used for
25.503. For 23.509(c) the reaction at the loaded wheel equals the applied horizontal load up to its
vertical reaction and airplane inertia takes the rest. Jacks on the airframe share the weight as on equally
stiff jacks (exact for three). The all-wheel braked roll has an unbraked nose wheel.

**Gear dynamics.** Spin-up and spring-back (23.479(b), (c), Appendix D) and the response of tip tanks and
overhung masses (23.479(d)) are computed from designer data; see [Gear dynamic loads](gear-dynamics.md).

**Not computed.** Steering,
skiplane, tail bumper, airframe jack point and tie-down point cases are reported as not computed when
their data is absent. The loads carried into the wing and fuselage and the tie-down points are described
under [Ground loads in the airframe](#ground-loads-in-the-airframe-23471-25471a2) and
[Tie-down](#tie-down-23415c-25519c).

The limit inertia load factor comes from a drop test (23.723). Without one, ALDER uses an energy
estimate (assumed efficiency 0.7 and the main leg stroke), flags it, and `--n-inertia` replaces it.

## Engine mount loads (14 CFR Part 23)

`alder engine <contract> [--cylinders n]` gives limit loads per engine.

For Part 25 (`cert_basis = "far25"`) `alder engine` gives the torque cases of 25.361(a) (printed page 432): turboprop limit torque (mean torque times 1.25) with 75 % of condition A, with 100 % of condition A, and times the propeller-control factor 1.6 with 1 g loads. Piston engines have no 25.361 factor. With the contract 0.8 engine data (page images of printed pp. 432-434 read), `alder engine` also gives, for each turbine engine:

| Case | Clause | Torque | Vertical load |
| --- | --- | --- | --- |
| Turbofan or turbojet at takeoff power | 25.361(a)(1)(i), (a)(2)(ii) | `max_accelerating_torque_nm` | 0.75 nA W |
| Turbofan or turbojet at maximum continuous power | 25.361(a)(1)(ii), (a)(2)(ii) | `max_accelerating_torque_nm` | nA W |
| Sudden maximum engine deceleration (malfunction, seizure) | 25.361(a)(3)(i) | `sudden_stop_torque_nm` | 1 g |
| Maximum acceleration of the engine | 25.361(a)(3)(ii) | `max_accelerating_torque_nm` | 1 g |
| Engine failure or bird strike, ULTIMATE, engine mount and pylon | 25.362(a), (b)(1) | `engine_failure_torque_nm` x 1.0 | 1 g |
| Engine failure or bird strike, ULTIMATE, adjacent supporting airframe | 25.362(a), (b)(2) | `engine_failure_torque_nm` x 1.25 | 1 g |

The 1 Jan 2017 printed text has no engine paragraphs (b) and (c) in 25.361: (b) is the auxiliary power unit (see below). The contract holds one maximum accelerating torque, used for the takeoff and the maximum continuous case (conservative if they differ). The sudden-stop, maximum accelerating and engine failure torques are manufacturer data that no formula gives; a case whose datum is missing is skipped with a warning, and `alder validate` warns too. 25.362 asks for the most critical transient dynamic loads from dynamic analysis. Give all six components in `failure_loads` (contract 0.37; `engine_failure_torque_nm` remains for a torque-only value): each is combined with the 1 g engine weight and the whole condition is multiplied by 1.0 on mounts and pylons and 1.25 on adjacent airframe (25.362(b)). 25.371 (printed p. 434) requires gyroscopic loads from the conditions of 25.331, 25.341, 25.349, 25.351, 25.473, 25.479 and 25.481 at the maximum rotating speed, with the 25.331(c)(1) pitch manoeuvre carried to point A2 of 25.333(b); it prints no angular velocity. ALDER gives H = (propeller `prop_polar_inertia_kgm2` x `max_continuous_rpm` + `rotor_polar_inertia_kgm2` x `max_rotor_rpm`) x 2 pi / 60 and the yawing moment H q for a steady pull-up rate q = g (n - 1) / VA at point A (A2 coincides with A because ALDER takes VA = VS1 sqrt(n1)); that rate is an estimate and is flagged. ALDER also computes, as rows labelled "(computed)": the level steady turn at condition A, the peak pitch rate of the 25.331(c) histories (needs `[pitch_control]`) and the peak yaw rate of the sudden rudder input of 25.351(a) (needs `[rudder]`; damped second-order response); Part 23 gets the same from 23.423(a) and 23.441(a). For the gust and landing conditions multiply H by the rates from your manoeuvre simulation. The 25.363(a) side load is the larger of 1.33, one third of the condition A factor and the lateral factor of the 25.351 yaw conditions (see below).

| Item | Clause |
| --- | --- |
| Takeoff torque with 75 % of the flight condition A limit loads; maximum continuous torque with 100 % | 23.361(a)(1), (2) |
| Turboprop: limit torque (mean x 1.25) times 1.6 (propeller control malfunction), so 2.0 x mean torque, with 1 g loads | 23.361(a)(3), (c)(1) |
| Turbine engines: sudden engine stoppage torque (`sudden_stop_torque_nm`) and maximum acceleration torque (`max_accelerating_torque_nm`), torque alone (no flight load is printed) | 23.361(b) |
| Limit torque = mean torque times 1.25 (turboprop), 1.33 (five or more cylinders) or 2, 3, 4 (four, three, two cylinders) | 23.361(c) |
| Side load factor, the larger of 1.33 and one third of the condition A load factor | 23.363 |

Mean torque is `power_w / angular speed` from `power_w` and `rpm`; the contract has one power rating, used
for both torque cases (conservative). A piston engine needs `--cylinders`; without it ALDER assumes four and warns.
Electric motors: 23.361(c) prints no factor, so the (a)(1), (2) torque cases need the designer's `limit_torque_factor` (contract 0.27) with
`power_w` and `rpm`; without it they are not computed and a warning says so. Turbofans and turbojets have no printed (a) factor either:
only their (b) cases are computed. Engine failure (23.367) is in `alder yaw`, not in the mount loads of `alder engine`.

**Supporting structure** (23.361(a), 23.363, 25.361(a)(1), 25.363(a): the structure that carries the mount takes the same loads).
`alder engine` lists, per case, the engine inertia force, its moment about the wing elastic axis at the engine span station (engines off the
centreline inside the semi-span) or about the fuselage axis at CG height, and the torque about x (either sign; an increment of wing bending or
fuselage torsion). The engine inertia is already in the wing and fuselage cases when the engine is also a mass item.

### Gyroscopic loads (23.371)

23.371(a) (printed page 223) requires each engine mount to carry the gyroscopic, inertial and aerodynamic loads at maximum continuous rpm
under either (1) the conditions of 23.351 and 23.423, or (2) all possible combinations of a yaw velocity of 2.5 rad/s, a pitch velocity of
1.0 rad/s, a normal load factor of 2.5 and maximum continuous thrust. With `prop_polar_inertia_kgm2` and `max_continuous_rpm` on a piston, turboprop or
electric propulsor (contract 0.7), `alder engine` prints a gyroscopic table: the propeller angular momentum `H = Ip x 2 pi rpm / 60`, a pitching moment
`H x yaw rate` and a yawing moment `H x pitch rate` on the mount, their resultant, and the inertia load `n x W` at the engine CG.

| Row | Rates | Source |
| --- | --- | --- |
| (a)(2) | pitch 1.0 rad/s, yaw 2.5 rad/s, n = 2.5 | stated in the clause |
| (a)(1) | pitch `g (n - 1) / VA` at condition A (sea level), yaw 0, n = nA | ALDER's reading, flagged |

23.351 only points to the vertical-surface loads of 23.441 to 23.445, and 23.423 gives pitch angular accelerations, not rates, so the rates behind (a)(1)
are not in the regulation; 23.441(a) lets the yaw velocity be zero. The (a)(2) row is the one stated by the clause and is larger.
`rotation_sense` (seen from behind) fixes the sign: for a clockwise propeller a nose-up pitch rate loads the mount with a nose-right yawing moment, and
reversing a rate reverses its moment. Without it the moments are printed as magnitudes. Not modelled, and listed as a warning: the propeller
the propeller aerodynamic moments of 23.371(a); thrust (`thrust_n`, taken as maximum continuous) and the propeller normal force (`prop_normal_force_n`, contract 0.27) are listed with each Part 23 gyroscopic condition when given. 23.371(b) and (c) are covered as described under Part 25 additions below. Part 25 (25.371) is described above. `alder validate` warns when a Part 23 propeller engine lacks any of the three fields.

### Part 25 additions: APU, yaw side load, designer angular rates

**APU (25.361(b), printed p. 432).** Give an auxiliary power unit as a `[[propulsion]]` entry with `kind = "apu"`. Its mount and adjacent structure carry 1 g flight loads with the limit torque of each of (1) sudden maximum deceleration (`sudden_stop_torque_nm`) and (2) the maximum acceleration (`max_accelerating_torque_nm`), considered separately. The engine-only cases (25.361(a), 25.362) are not applied to it; 25.363 side load and 25.371 gyroscopic loads are (the clauses say "engine and auxiliary power unit").

**Yaw side load (25.363(a), printed p. 433).** The lateral factor is at least the largest obtained in the yawing conditions, but not less than 1.33 or nA / 3. ALDER takes the 25.351 yaw cases (needs `[rudder]`) and divides each vertical-tail force by the weight of its loading condition. This reads the net lateral force as the fin force: the fuselage side force is not included. With `[directional] izz_kgm2` the yaw acceleration `F l / Izz` times the engine's distance from the CG is added at the engine stations; without it that term is left out and a warning says so (point masses would give a meaningless value). The table label says which term governs. Without `[rudder]` only the minimum is applied and a warning says so.

**Angular conditions (25.371, 23.371).** 25.371 asks for gyroscopic loads from the conditions of 25.331, 25.341, 25.349, 25.351, 25.473, 25.479 and 25.481 but prints no angular velocities, so ALDER cannot invent them. Add `[[angular_conditions]]` (contract 0.12) with the clause, the peak pitch and yaw rates in rad/s and the load factor from your manoeuvre simulation; `alder engine` then gives `H x rate` for every rotating engine, labelled "(designer's rates)". A steady roll about the propeller or rotor axis gives no gyroscopic moment (the angular velocity is parallel to H); only the pitch and yaw rates matter; the angular acceleration of an outboard engine in the 25.349(a)(1) roll is in `alder roll`.

**Part 23 categories.** Aerobatic (23.371(b)): the (a)(2) rates are paired with the limit positive load factor of the category, flagged as an estimate because the rule asks for the load factors expected at the designer's combined maximum yaw and pitch velocities; give the real values in `[[angular_conditions]]`. Commuter (23.371(c), printed p. 223): the engine mount must also meet the gust conditions of 23.341; ALDER gives the vertical inertia at the largest positive and negative gust load factors of the V-n diagram and, as a conservative reading, the lateral inertia of the 23.443 fin gust (fin side force divided by airplane weight, with 1 g; fuselage side force and yaw acceleration not included). No gust rotation rates.

## Source checks

Reports list each equation with its verification status. The V-n, tail, ground and engine clauses
carry a recorded check (document, pages, date) in `alder_core::verification`: the equation was
compared with the rendered printed page of the 14 CFR 2017 edition. This checks the transcription, not
the results. Equations without a recorded check, such as the Schrenk distribution, are reported as not verified.

## Flaps-extended conditions (14 CFR 23.345)

`alder flaps <contract>` needs `speeds.vf_eas_ms` and `aero.cl_max_landing`. It checks that VF is at least
1.4 VS and 1.8 VSF (23.345(b)), and gives the n = 2.0 manoeuvre points (FA where the flap stall line meets 2.0,
FF at VF) and the 25 ft/s up and down gust points at VF (23.345(a), gust factor of 23.341(c)), for every loading condition.
For 23.345(d) (head-on gust of 25 ft/s with slipstream at 75 % of maximum continuous power, and slipstream at take-off power) ALDER gives the
slipstream velocity and dynamic pressure per propeller from actuator-disc momentum theory (propeller efficiency 0.8 assumed; needs `power_w` and
`prop_diameter_m`; the one power rating stands for both conditions). With `propulsion[].flap_area_in_slipstream_m2` and `aero.cn_flap` (contract 0.6) the local flap normal force is q(slipstream) x area x CN. Mechanism and support loads are in `alder highlift`, below.

With `cert_basis = "far25"` the same command applies 25.345(a) and (d) (printed pages 430-431): n = 2.0 points, the 25 ft/s gust
points (the clause requires a rational dynamic analysis, so ALDER gives the same preliminary quasi-static estimate and flags it),
and the 1.5 g case at maximum take-off weight (the heaviest loading condition, wherever it is listed). The
slipstream and en route conditions of 25.345(b) and (c) are in `alder highlift`, below.
For Part 25 the VF minimum of 25.335(e)(3) (printed page 427) is checked too:
- (i) 1.6 VS1 with take-off flaps at maximum take-off weight (needs `aero.cl_max_takeoff`; heaviest condition): an error.
- (iii) 1.8 VS0 with landing flaps at **maximum landing weight**: `aircraft.max_landing_mass_kg`, else the heaviest `mass.conditions` entry whose name contains "landing" (any case); a shortfall is then an error. Without either the check runs at the heaviest condition, which can only over-state the speed: a pass is a pass, and a shortfall is only a warning that asks for the landing weight.
- `alder flaps` does not check (e)(1), (e)(2) or (e)(3)(ii); `alder highlift` does, per flap position.

## High-lift and speed-control devices (14 CFR 23.345, 23.373, 25.335(e)-(f), 25.345, 25.373, 25.457)

`alder highlift <contract>` needs `[high_lift]` (contract 0.32): `flap_settings` (name, phase, design speed, `cl_max`,
lift increment `delta_cl`, `cm_ac`; optional operating speed, lift slope, flap `cn_flap` and centre of pressure), the
`flap` geometry of one side and `speed_devices` (design speed, `delta_cl`, `cm_ac`, span). All coefficients are yours.
Without the block, or without a value a clause needs, the output says what is not computed.

**Design speeds.** Per position, Part 25: (e)(1) not below the operating speed (the rule gives no margin, so judge it),
(e)(3) 1.6 VS1 take-off at maximum take-off weight, 1.8 VS1 approach and 1.8 VS0 landing at maximum landing weight
(a warning, not an error, for an `automatic` position, 25.335(e)(2), or without a landing weight). Part 23: 1.4 VS and
1.8 VSF for the landing position (23.345(b)); an `automatic` position uses its schedule (23.345(b)(3)). Devices:
25.335(f) VDD not below VD for `high_speed_descent` devices.

**Airplane loads**, for every position, device and loading condition: balancing tail load, wing root shear, bending and
torsion, and the fuselage bending maximum.

| Points | Clause |
| --- | --- |
| n = 2.0 at the stall line and at VF; gust of 25 ft/s at VF (23.341(c)) | 23.345(a) |
| n = 2.0; 25 ft/s gust, `H` = 12.5 mean chords (length 25 chords); head-on gust of 25 ft/s at n = 1.0; 1.5 g landing position at the heaviest condition | 25.345(a), (b)(2), (d) |
| en route positions: n of 25.337(b) and the preliminary rigid gust with Uref (not a 25.341 analysis) | 25.345(c) |
| devices: n of 23.337 / 25.337 and the negative envelope up to the device design speed; the gust load factors of the clean diagram at VC and at the device speed | 23.373(a), 25.373(a) |

The 25.345(a)(2) gust is a rational estimate: rigid airplane free to heave, 1-cosine gust, indicial (Wagner and
Kuessner) lift; pitch and elastic modes are not included.

**The lift of a flap or device** (`delta_cl q S`) is spread over its span in proportion to chord, the remaining wing
lift keeps the clean distribution, and `cm_ac` of the position acts over the whole span (`[compressibility]` is
clean-wing data and is not applied to the flap and device cases, which use the position's own values at sea level). This is an engineering
approximation of ALDER, not part of the rules; replace it with measured distributions for certification.

**Flap, mechanism and supports** (one side): normal force `cn q S_flap` at the design speed, in the head-on gust, with
propeller slipstream (25.345(b)(1) at VF and at 1.4 VS; 23.345(d) at 75 % and full power; `flap_area_in_slipstream_m2`)
and, Part 25, between adjacent positions (25.457: the larger CN at the higher speed, a bounding case). Hinge moment from
the centre of pressure and hinge position, actuator force from its arm, the two support reactions by statics with the
force at the spanwise centroid of the flap. Flap weight and chordwise forces are not included.

The gust points here are the rigid preliminary estimate. For Part 25 the dynamic gust and continuous turbulence
with each device extended are in `alder gust` and `alder turbulence`
([25.373(a)](#speed-brakes-and-spoilers-extended-25373a)).

Loads of slots, slats and spoilers themselves (23.459, 25.459) are test data: `[[special_devices]]`, reported by
`alder controls`. Not computed: turbulence with flaps extended, and automatic schedules other than the positions and
speeds you list.

**Fin loads with a device extended (23.373(a), 25.373(a)).** With a vertical tail, each speed device also gets the
yawing manoeuvres (23.441, or 25.351 with `[rudder]`) and the lateral gusts, at speeds up to its design speed (at most
VD). The gust is the rigid formula of 23.443(c) (its yaw radius of gyration is from `directional.izz_kgm2` where
given, else from the mass items), for Part 25 with the Uref of 25.341(a)(5); above VC its velocity is
interpolated between the VC and VD values. Commuters also get the 23.443(b) gust at VB when VB is within the range.
Give what the device changes, or it is taken to change nothing at the fin:

    [[high_lift.speed_devices]]
    # ...
    directional = { sideslip_per_deflection = 0.35, yaw_damping_ratio = 0.08 }
    # also rudder_cl_delta_per_rad, fin_cl_alpha_per_rad

The rudder deflection below VA grows with `(VA/V)^2` up to the stop, and between VA and VC the VA value is kept
(conservative).

## Zero fuel in the wing with a reserve fuel (14 CFR 23.343(c), 25.343(b)(1))

`alder fuel <contract>` needs `[structural_reserve_fuel]` (the reserve fuel items, fixed, and the minutes, at most 45).
The fixed reserve makes it the minimum fuel of every other flight load command. The command then removes all wing fuel
and computes the wing root loads at 90 % of the 23.337 load factors and 85 % of the gust velocities (commuter), or at
n = +2.25 and 85 % of the preliminary gust (Part 25). The same airplane gets its tail loads (balancing at those
points, pitch manoeuvres to the reduced load factor, tail gusts at 85 % of the velocities, rudder and yaw manoeuvres in
full, since they have no load factor) and, with `[fuselage]`, its fuselage flight cases. Emergency-landing,
pressurisation and ground cases are not flight load conditions of these paragraphs. For Part 25 it also lists 85 % of
the `alder gust` and `alder turbulence` increments of the airplane with no wing fuel (25.343(b)(1)(ii)). Fatigue
(25.343(b)(2)) and flutter and vibration (25.343(b)(3)) evaluations of this airplane are record only: they are not load
calculations, so run them with your own fatigue and flutter analyses. Without a reserve fuel, the flight loads run down
to zero fuel at full load factors.

## Control surface and system loads (14 CFR 23.391-23.415, 25.391-25.415)

`alder controls <contract>` lists the loads on the movable surfaces and their control systems that the rules print a
formula or table for. It needs `[[control_surfaces]]` (contract 0.14: area, mean chord and, for the hinge-parallel load, mass of ONE
piece aft of the hinge line, plus the number of identical pieces) and works for `far23` and `far25` contracts. Every value was read from the
printed pages of the 1 Jan 2017 edition (Part 23 printed pp. 223-225, Part 25 pp. 434-437), not from OCR text.

- **Ground gust (23.415, 25.415):** `H = K c S q` per piece. Part 25: `q = 1/2 rho0 V^2` at 65 knots, K from the table of 25.415(c)
  (aileron 0.75 with the column locked in mid-position, +-0.50 at full throw, elevator +-0.75 full down (+) or up (-), rudder 0.75 in neutral and at
  full throw). Part 23: `q` from the design speed `14.6 sqrt(W/S) + 14.6` ft/s, at most 88 ft/s (ALDER uses the lowest speed the rule
  allows), K from the table of 23.415(b), which gives the same values. A K printed without a sign is listed as a magnitude "either direction"; the
  elevator signs follow the (+) and (-) marks of the Part 23 table, which Part 25 prints as +-0.75 for both rows. Flaps and tabs have no K and
  are skipped with a warning.
- **System limit load:** 1.25 x the computed hinge moment (23.395(a), 25.395(a), 25.415(d)). For Part 25 the load with the further 1.6 factor of
  25.415(e) (flexible control system) is listed beside it, or your `gust_dynamic_factor`; ALDER does not decide for you whether it applies.
- **Inertia loads parallel to the hinge line (23.393, 25.393):** `K W` with K = 24 for vertical and 12 for horizontal surfaces and W the weight of
  one movable piece ("in the absence of more rational data").
- **Limit pilot forces (23.397(b), 25.397(c)):** the maximum and minimum force table. Part 23 maxima are scaled with design weight (footnote 1: linearly from 1.0 at 5,000 lb to
  1.18 at 12,500 lb, and to 1.35 at 19,000 lb for commuter category airplanes). Wheel rows are couple forces: the torque is the force times the wheel
  diameter D. The dual-control opposition force is at most 0.75 of the maximum (23.399(a), 25.399(a)).

- **Aileron single tangential force (23.397(b) footnote 3, 25.397(c) footnote 1):** 1.25 x the couple force, listed with the wheel row.

### Flight-condition loads, control systems and tabs

The regulations print no hinge-moment coefficients, so these loads come from your data (contract 0.23). Anything without data is listed
under "Not computed".

**Surface loads (23.391, 25.391).** With `[control_surfaces.hinge]`, for one piece, `H = (ch0 + ch_alpha a + ch_delta d) q S c` and, with
`cn_alpha_per_rad` and `cn_delta_per_rad`, `N = (cn0 + cn_alpha a + cn_delta d) q S`. `S` and `c` are the area and mean chord aft of the
hinge; deflection and hinge moment are positive trailing edge down; `a` is positive when it loads the surface the same way as `d`. Each
`[[control_surfaces.conditions]]` entry gives a speed, angle of attack and deflection from your own manoeuvre, gust and yaw analysis;
entries of one control with the same name act together. ALDER does not generate elevator or rudder conditions itself.

**Ailerons (23.455, 25.349(a)).** With `[aileron]` the deflections are listed: the stop (or `max_deflection_va_deg`) at VA, the same roll rate
at VC and one third of it at VD (`d_C = d_A VA / VC`, `d_D = d_A VA / (3 VD)`). With hinge data ALDER also computes each aileron at those
deflections at `n = 0` and `2/3 n1`, and the neutral aileron at every V-n point (largest and smallest kept). The angle of attack there is
`n W / (q S CL_alpha)`: no wing twist, zero-lift angle or roll-damping angle.

**Pilot-effort limit (23.397(a), 25.397(b)).** With `[[control_systems]]` (`gearing_m` = total surface hinge moment per newton of pilot force),
surface loads need not exceed what the maximum pilot force, or a stronger autopilot or power actuator, produces. ALDER reduces the deflection
until the hinge moments of the pieces together equal that, and prints both. For Part 25 with `reliable_hinge_data = true` the aileron and
elevator limit uses two-thirds of the maximum force. If the angle of attack alone exceeds the limit, the unlimited load is kept and said so.

**Appendix A surfaces (A23.11(b)).** The Appendix A surface loads are limited the same way: the load need not exceed
what the maximum pilot force or device produces, with the trim tab at VD helping. The output gives the factor applied to
each surface (`pilot_limit_factor`), and a tab load is held to its Table 2 value.

**Trim tabs (23.407, 25.407).** Only for pilot-limited loads: with `[control_surfaces.hinge.trim_tab]` the tab is set to its largest
deflection on the side that helps the pilot, so the surface can go further.

**System loads (23.395, 25.395).** 1.25 x the largest computed hinge moment (Part 23 may give `hinge_moment_factor` down to 1.0 for accurate
flight-test data), not more than the pilot or devices can produce and not less than the minimum pilot forces. The horn force is that moment
over `horn_arm_m`. Appendix A hinge moments feed the same calculation (A23.13(a)). Magnitudes of all pieces are added, the two ailerons
included.

**Dual controls (23.399, 25.399).** Each pilot takes 0.75 of the pilot force of the system load: in opposition (not below the minimum force)
and in the same direction (1.5 times that force in total at the surfaces).

**Secondary controls (23.405, 25.405).** Part 25: `((1 + R)/3) x 50` lb, 50 to 150 lb, for a crank, wheel or lever (ALDER reads `R` in inches;
the table does not state the unit), 133 in-lb for a twist control, your value for push-pull. Part 23 prints no values: give `force_n` or
`torque_nm`.

**Tabs (23.409, 25.409).** A control surface of kind `tab` with `[control_surfaces.tab]`: `N = (|cn0| + |cn_delta| d) q S`. A trim tab takes its
largest deflection at VD (or your `v_eas_ms`); balance and servo tabs follow the primary surface's deflection times `deflection_ratio`
(a servo tab follows the pilot-limited deflection), plus `trim_offset_deg`.

**Special devices (23.459, 25.459).** `[[special_devices]]` records loads from your test data with their source; ALDER computes nothing for them.

**Ground gust on the system (25.415(e)-(g)).** With a control system: 1.25 x the largest ground gust hinge moment of the pieces together, times
the dynamic factor (1.6, or `gust_dynamic_factor` of 1.2 to 1.6 from a rational analysis) and your `stop_impact_factor`. That is the load from
the surfaces to the locks (with `gust_lock`) or stops; from the stops to the flight deck it need not exceed one pilot at the maximum force, or
0.75 of it each with dual controls.

Not modelled in `alder controls`: the tie-down condition of 23.415(c) (its hinge moments are in `alder ground`), the split between pilot and autopilot acting in opposition (23.395(a)(1)), the reduced
minimum forces of footnote 2 to 23.397(b), and any computation of stop impact.

### Part 23 Appendix A surface loadings

For a single-engine airplane that meets A23.1 (6,000 lb or less, one non-turbine engine, wing aspect ratio at most 7 and quarter-chord sweep at most 15
degrees, horizontal tail aspect ratio at most 4, vertical tail aspect ratio at most 2 and area at most 10 percent of the wing area) `alder controls`
also applies the simplified criteria of Appendix A (printed pp. 342-350), which are an approved equivalent of 23.321-23.459. With `n1` from Table 1 (3.8
normal, 4.4 utility, 6.0 acrobatic) and `n1 W/S` in lb/ft2 it takes the average surface loading `w`:

| Surface | `w` (lb/ft2, never below 12) |
|---|---|
| Horizontal tail (up and down) | `4.8 + 0.534 n1 W/S` (Figure A5) |
| Vertical tail | `3.66 sqrt(n1 W/S)` below 47, `0.534 n1 W/S` above (Figure A5) |
| Aileron | `0.466 n1 W/S` (Figure A6) |
| Flap (up; down is 0.25 x up) | `0.64 n1 W/S (Cn / 1.6)` (Figure A6) |
| Tab | `0.78 n1 W/S (Cn / 0.80)` (Figure A6) |

The 12 lb/ft2 floor is read from the graphs (digitised). `Cn` is the `cn` of the control surface (a flap falls back to `aero.cn_flap`); without it the
value the figure is drawn for is used. For an elevator or rudder the chord ratio `E` is the mean chord aft of the hinge over the mean chord (area over span) of the
parent surface, and ALDER lists the parabolic loading of A23.11(c)(1)(v) (three times `w` at the control leading edge, load `w S`, centre of pressure
a quarter of the control chord aft of the hinge) and the Figure A7 distribution with the centre of pressure at 0 and at 0.5 of the chord
(A23.11(c)(1)(iii)): `P2 = 2 w (3 d' + E - 1)` at the control leading edge, giving a load `P2 S / 2` and a hinge moment `P2 S c / 6` per piece. For the
horizontal tail the unsymmetrical loading is added: 65 percent on the other side (Table 2), 50 percent in the acrobatic category (A23.11(c)(2)).

Table 2 is printed on p. 344 as a graphic. It gives the chordwise shapes used for the other surfaces:

- **Aileron:** `w` up to the hinge line, then tapering to zero at the trailing edge. ALDER gives the load `w S` and the hinge moment `w S c / 6`
  (no credit for balance area ahead of the hinge).
- **Flap and tab:** `2w` at the leading edge and `w` at the trailing edge: load `1.5 w S`, hinge moment `2/3 w S c`. The table heading calls `w`
  the average loading, but the printed ordinates average `1.5 w`; ALDER applies the ordinates (the larger load).

**Table 2 note.** The loadings are for the minimum design speeds of Figure A3 (knots, lb/ft2): `VA = 15 sqrt(n1 W/S)` (need not exceed VC),
`VC = 17 sqrt(n1 W/S)` (need not exceed 0.9 VH, taken only with `speeds.vh_eas_ms`), `VF = 11 sqrt(n1 W/S)`. Tail, aileron and tab loadings are
multiplied by the higher of `(VA/VA_min)^2` and `(VC/VC_min)^2`, flap loadings by `(VF/VF_min)^2`, never by less than 1.

When the airplane does not meet A23.1 the
command says which criterion fails and skips this section. The criteria ALDER cannot check (symmetrical tail airfoils; T, V, cruciform, delta,
slatted or winglet arrangements not named in `aircraft.layout`) are named in the output.

### Appendix A flight conditions and tail loads: `alder appendix-a`

    alder appendix-a aircraft.toml --cylinders 4

For an airplane that meets A23.1 the command gives the rest of the appendix (printed pp. 340-350). 23.301(d) says the **whole** appendix
replaces 23.321 to 23.459, so do not mix these numbers with the rational cases of the other commands.

- **Applicability (A23.1):** besides the limits above, a canard, a second wing, outboard fins, a tail volume coefficient below 0.34 (arm between
  the mean-chord quarter points of wing and tail), a wing farther from the CG than the tail, or an excluded `aircraft.layout` refuses the appendix.
- **Load factors (Table 1):** `n1` 3.8 / 4.4 / 6.0, `n2 = -0.5 n1`, flaps down `0.5 n1` and zero.
- **Minimum speeds (Figure A3):** `VA = 15 sqrt(x)` (need not exceed VC), `VC = 17 sqrt(x)` (need not exceed 0.9 VH), `VD = 24 sqrt(x)` (need not
  exceed `1.4 sqrt(n1/3.8) VC min`), `VF = 11 sqrt(x)`, with `x = n1 W/S` in lb/ft2 and speeds in knots. A design speed below its minimum is an
  error. The print of the VD relief reads `1.4 sqrt(n1)/3.8`; ALDER uses `1.4 sqrt(n1/3.8)`, the literal form would put VD below VC.
- **Gust factors `n3`, `n4` (Figures A1, A2):** these are graphs with no equation. ALDER holds values **digitised** from the page images (to
  about 0.01 in `n/n1`; the two charts agree with each other within 2 percent), at `K = VC / VC min` from 1.0 to 1.5 and `n1 W/S` from 5. Outside
  that range they are reported as not computed. They are given at the design weight and at the lightest loading condition (A23.7(c)).
- **Flight conditions (Figure A4):** A, D, E, G, plus C when `n3 > n1` and F when `n4` is below `n2`. A and G speeds come from the load factor
  and `CNA` (`aero.cl_max_clean` and `cl_max_neg`, else 1.35). The wing airload is `1.05 n W` for positive and `n W` for negative conditions
  (A23.7(e)(1)), with estimated chordwise components; flap conditions when the airplane has flaps.
- **Unsymmetrical (A23.9(c)):** 100 / 70 percent of the condition A wing load (60 percent acrobatic); 75 percent on both sides with the aileron
  torsion of (c)(3)-(4), `dCm = +/-0.01 delta`, the critical deflection and speed chosen with the printed `K` (needs `[aileron]`; both ailerons
  move equally).
- **Tail (A23.11(c)(1)):** total load on each whole tail surface from Figure A5 with the Table 2 speed factor, the unsymmetrical 65 percent
  (50 percent acrobatic) side, Figure A7 pressures at centre of pressure 0, 0.25 and 0.5 chord, and the case with the leading 10 percent of chord
  raised by 50 percent at the same total (given for the most forward centre of pressure).
- **Engine mount (A23.9(d)):** `n1` vertical with METO torque (`power_w`, `rpm`; factor 1.33, 2, 3, 4 by `--cylinders`, or
  `limit_torque_factor` for electric) and the side load factor 1.47 (2.0 acrobatic). The rear lift truss alternative is `alder truss`.

The pilot-force relief of A23.11(b) is applied by `alder controls` (above). A23.11(d) (outboard fins) is covered by the
outboard-fin loads of `alder tail` (23.445), and A23.11(e) (special devices) by the test-data loads of
`alder controls` (23.459).
Not computed: certification in several categories at once (A23.5); the appendix does not apply to outboard fins. Movable-surface loadings, hinge moments and control-system loads (A23.13) stay in `alder controls`.

## Rolling conditions (14 CFR 23.349)

`alder roll <contract>` takes the wing loads at condition A and applies 100 % of the semispan airload on one
side and 75 % on the other (acrobatic: 60 %, conditions A and F). It reports each side's root loads and the rolling
moment and shear the fuselage and centre section must react. Inertia relief stays at 100 % on both sides; With `--aileron <eta0>:<eta1>:<deg>`
the 23.349(b) torsion increment (`dCm = -0.01 delta`, delta the down deflection in degrees, over the aileron span) is added
at points A and C+, and again with the load factor at two thirds of the positive manoeuvring factor (the least the
clause names); the deflection is an input because 23.455 gives it by speed and control layout.

With `[compressibility]` or a thrust balance, the unsymmetrical cases and the 23.349(b) aileron torsion take every altitude
and thrust variant of these points, and so do the steady-roll manoeuvres of 25.349(a) with point A (the case name ends in
`[A+thrust]`, `[A@20000ft]` and so on).

**Roll inertia (23.347(a), 25.349).** The unbalanced rolling moment of each unsymmetrical case is reacted by the
principal masses: `alder roll` gives the roll acceleration `moment / Ixx` and the root shear and Mx of both wings with
the inertia of the wing-carried masses. Ixx is `[directional] ixx_kgm2`, else the mass items (`spanwise` items spread
with the local chord). It warns when the radius of gyration from the items is under 5 % of the span.

**Maximum angular acceleration (25.349(a)(1)).** With `[aileron]`, the deflections of (a)(2) to (a)(4) are also applied
with no roll velocity, at load factors 0 and 2/3: roll acceleration = aileron rolling moment / Ixx, root loads of both
wings with the airload and the inertia, and the vertical load-factor increment `p' y / g` of each engine and off-centre
point mass. With `aileron.section_cm_delta_per_rad` the wing torsion increment of the aileron is given for these and the
steady-roll cases (without it: not computed). Estimates, strip theory.

For Part 25 (`cert_basis = "far25"`) `alder roll` applies the unsymmetrical gust of 25.349(b) (printed page 431, 1 Jan 2017 edition): 100 % of the
wing airload on one side and 80 % on the other, at the gust points of the V-n diagram. These are the preliminary rigid gust points, so the
result is flagged as not a 25.341 compliance method. With an `[aileron]` section (contract 0.8) `alder roll` also gives the rolling manoeuvres of 25.349(a) (printed p. 431):

- Load factors zero and two-thirds of the positive manoeuvring factor.
- VA: sudden aileron deflection to the stop (or `max_deflection_va_deg`, the pilot-effort limit the rule allows).
- VC: the deflection that gives a roll rate not less than the VA one (ALDER reads "that obtained in paragraph (a)(2)" as the steady rate at VA, so d_C = d_A VA / VC).
- VD: the deflection for one third of that rate (d_D = d_A VA / 3 VD).

The steady roll rate is the moment balance `Cl_delta d + Cl_p (p b / 2V) = 0`. The loads are estimates: the rule gives no
distribution, so ALDER uses strip theory. The aileron lift is proportional to the local chord over the aileron span, scaled to the contract's `cl_delta_per_rad`, and the
roll-damping lift is proportional to chord times span station, scaled so the two rolling moments cancel. The root bending
increment is therefore zero and the root shear increment and the bending at the aileron's inboard end are reported; the wing with the down-going
aileron carries the symmetric part plus the increment and the other wing the symmetric part minus it. The symmetric part is the point A case (each altitude and thrust variant) scaled linearly
(lift and inertia terms with n, the section pitching moment with V squared; the tail balance is not re-solved). The wing's torsional flexibility (25.349(a), 25.301(b)) is in
the `cl_delta_per_rad` you supply.

## Asymmetric masses

Off-centre point masses (an engine, a tip tank) relieve only the wing that carries them. `alder loads` reports the right wing as
`root` and the left wing as `root_left`; with symmetric items they are equal. The aerodynamic loads stay symmetric, so a
difference appears as a net rolling moment at the root (`net_root_roll_moment_nm` in the JSON), which the fuselage reacts by
inertia. Spanwise `spanwise` items are shared equally by both wings. The critical root loads, the envelopes, `alder box`,
`alder fea` (extra `(left wing)` load sets), the report and the Load cases and Spanwise screens take the left wing too when it
differs. The case table of `alder loads` has a `(left wing)` row for such a case, and its root breakdown is that of the side that governs. `alder roll`,
`alder highlift` and `alder fuel` list the right wing only; mirror the items and run again to see the other side.

## Part 25 tail loads

`alder tail` with `cert_basis = "far25"` gives the horizontal-tail balancing load of every symmetric manoeuvre and gust case
(25.331(a); sections 25.421 to 25.425 were removed from Part 25 and are absent from the printed 2017 text), the 25.427(b)
unsymmetrical loading (100 % of the half-tail load on one side, 80 % on the other, for the largest up and down load of each
condition) and a vertical-tail lateral gust. The lateral gust is a preliminary rigid quasi-static estimate: the Part 23
formula of 23.443(c) with Ude = Uref (VC) and Uref/2 (VD) from 25.341(a)(5). It is not the dynamic analysis of 25.341 (see `alder gust --lateral`
for that). The yaw manoeuvre of 25.351 needs `[rudder]`, described below. The rudder reversal of 25.353 is in `alder yaw`. With `[pitch_control]`
the 25.331(c) pitch manoeuvres above are included.

## Combined, induced and unsymmetrical empennage loads

`alder tail` (Part 23 and Part 25) adds a table of limit loads per half of the horizontal tail, normal to the surface,
with the fin side force and the rolling moment into the support.

| Clause | Computed | Needs |
| --- | --- | --- |
| 25.427(c), 23.427(c) | the 25.341(a)(5) (Part 25) or 23.333(c) (Part 23) gust turned to 0, 45, 90, 135 and 180 degrees from vertical: each half `(dH/2)(cos th cos G -/+ sin th sin G / k)`, fin load x sin th, plus the 1 g balancing load | more than 10 degrees of htail dihedral `G`, or `supported_by_vertical_tail = true` |
| 25.445(a), 23.445(a), (c), (d) | induced antisymmetric load and moment of the outboard fins, with the 1 g and the largest horizontal load; end-plate factor on the fin loading | `fin_above_m2` / `fin_below_m2` and `fin_interference` |
| 25.427(a), (d), 23.427(a) | your slipstream, interference or buffet increments added to the largest up and down symmetric tail load | `[[empennage_loads]]` |
| 23.427(a), 25.427(b) | the largest unsymmetrical split of each condition; `alder fuselage` carries every rolling moment as torsion between the tail and the wing | - |

Estimates: the dihedral limit of 10 degrees is that of 25.427(c) and ALDER also reads 23.427(c)'s "appreciable
dihedral" so; `dH` is the rigid gust formula of 23.425(d) with its downwash factor `k` (or
`[longitudinal] downwash_gradient`, which also serves the tail gusts of 23.425: 23.331(c), mutual influence). Not
computed: sideslip-induced loads on the horizontal tail in yawing manoeuvres, fin interference in pitch and roll
manoeuvres. A case without its data is listed as not computed. Sources: printed Part 23 pp. 227 and 229, Part 25 p. 437.

**Pitching inertia (23.331(b), 25.331).** For every horizontal-tail case with a manoeuvre or gust increment,
`alder fuselage` adds a free body with that tail load, the fuselage masses at `n g` plus the pitching acceleration
`increment x arm / Iyy`, and the wing root force and couple that close it.

## Engine failure: 23.367 and 25.367

`alder yaw <contract>` integrates the sideslip after the failure of each off-centre engine (turbopropellers only for
Part 23) as one degree of freedom, `b'' + 2 z w b' + w^2 b = w^2 (N / N_b - k d)`: `N = |y| (thrust + drag)` ramped over
your thrust-decay time, `N_b = q S_v a_d l / k` from `[rudder]`, `w^2 = N_b / Izz`. The pilot's rudder
(`deflection_va_deg`, the pilot-force value) is applied at the first maximum of the yawing velocity, not before 2 s. The
load is the largest fin side force `q S_v (a b + a_d d)`. Conditions: (a)(1) fuel-flow interruption, limit, at VMC (if
given), VA, VC and VD; (a)(2) compressor disconnection or blade loss, ultimate, at VMC, VA and VC. Per engine:

    [propulsion.engine_failure]
    thrust_decay_s = 1.0
    windmill_drag_n = 900.0      # turbopropeller: with one drag-limiting malfunction
    disconnect_decay_s = 0.2     # optional, else instantaneous
    disconnect_drag_n = 2500.0   # optional; without it (a)(2) is not computed

Estimate: no roll, no flight-path response; large sideslips at low speed are beyond the linear model (warned). Without
the data the clause is reported as not computed. Sources: printed Part 23 pp. 222-223, Part 25 p. 434.
`alder report` and the Analyses screen list these results, the 25.351 fuselage side force and the 25.353 reversals
under `alder yaw`.

## Mutual influence of the surfaces (23.331(c))

The rule asks for it without giving a method. Where ALDER takes it into account:

| Influence | Where | Data |
| --- | --- | --- |
| Wing and body on the balancing tail load | the tail load is the moment balance about the CG with the wing lift at its aerodynamic centre and the wing `cm_ac`. With Weissinger's method that centre is at the spanwise centre of pressure of its additional load (NACA Report 921), so it moves aft with sweep-back; with Schrenk or `aero.sectional` it is the planform's point on the mean aerodynamic chord. The fuselage and nacelle pitching moment is included only if you give it; without it the manoeuvre tail load can be [much too low](../validation/tail_loads.md) | wing `cm_ac`, `aero.body_cm0`, `aero.body_dcm_dcl` |
| Wing downwash on the horizontal tail | tail gusts, combined empennage gust | `[longitudinal] downwash_gradient`, else an estimate |
| Downwash and Cm in the pitch manoeuvres | your airplane derivatives | `[pitch_control]` |
| Sidewash on the fin | the sideslip part of the fin load in 23.441, 25.351, 25.353 and engine failure, and the lateral gust of 25.341 | `[directional] fin_sidewash_factor` (1 without it) |
| Horizontal tail and outboard or supporting fins | induced loads and combined gust (23.445, 25.427(c)) | `fin_interference`, dihedral |
| Canard or tandem wing | interference factors of `alder special` | `[forward_surface]` |
| Slipstream, interference and buffet on the empennage | added to the symmetric tail loads | `[[empennage_loads]]` |

Not computed: sideslip-induced loads on the horizontal tail, and wing downwash lag in the rigid manoeuvre histories.

## Part 25 ground loads

`alder ground` with `cert_basis = "far25"` applies 25.473-25.499 from the printed pages: the vertical ground reaction is
`n - 1` times the weight (lift = W, 25.473(b)) with `n` from a flagged energy estimate or `--n-inertia` (the 25.723 drop test);
level and tail-down landings carry an aft drag of 25 % of the vertical, the drift landing (to each side) 75 % vertical with 40 % drag and 25 %
side, braked roll 1.2 W (design landing weight) and 1.0 W (ramp weight) with drag 0.8 of the vertical, and the nose gear gets the 25.493(e) dynamic braking reaction with
f = 2.0 and mu = 0.8 (the main gear carries the rest of 1 g and its braking drag).

**Weights and conditions (25.471(b), 25.473(a)).** Every loading condition of the mass items is run; the full-load set of each
case is listed and another condition's set is added (`, condition <name>`) when it raises a leg load. The design landing weight is
`aircraft.max_landing_mass_kg` (or the condition mass when lighter): 10 ft/s landings and the 1.2 braked roll use it. The condition
mass is the take-off and ramp weight: the 6 ft/s landing cases of 25.473(a)(3) (`, 6 fps at take-off weight`, with an energy-estimate
load factor never above the 10 ft/s one) and the ground handling cases use it. Without the landing mass the condition mass serves
as both and the 6 ft/s case is covered by the 10 ft/s case.

**Critical centres of gravity (25.471(b), contract 0.38).** The mass items give the fore-and-aft loadings. With a
`mass.envelope` ALDER also runs, for the gear loads, the forward and aft limit themselves at every corner mass, and with
`vertical_m = [lowest, highest]` and `lateral_m = [left, right]` every combination of them
(`, condition forward CG limit at 17000 kg, CG high, CG left`). A lateral offset shares the main gear loads of the
symmetrical conditions by the lever rule (ALDER's choice; the rule prints no method): on a 5.2 m track, 0.13 m gives 105 %
and 95 %. Set `lateral_random_loading = true` when the offset comes only from random passenger, cargo or fuel disposition
and loading instructions keep it within `lateral_m` (25.471(b)(1)-(2)); it is then neglected where it raises no main gear
load above 103 %. These CG positions have no mass distribution of their own, so they are not carried into the wing and
fuselage. Without `mass.envelope`, `vertical_m` or `lateral_m` the output says what is not searched.

**Where the loads act (25.479(d)(3), 25.481(a)(3)).** Give `gear.legs[].axle_height_m` (contract 0.25), the axle height above the
ground contact point, and the landing loads act at the axle; without it they act at the contact point, with a warning. Braking, side
load and ground handling loads act at the ground. The result gives the moment of each case about the CG.

**Arrangement and equilibrium (25.477, 25.481(b), 25.493, 25.495).** Cases are computed for nose and tail wheel arrangements only
(`retractable` is read from the leg positions; bicycle, skid and no gear are refused). A tail-wheel airplane also gets the tail-down
case with the tail wheel reaction up and aft at 45 degrees, taken as the same vertical component plus an equal aft component
(ALDER's reading; the text gives no magnitude). The all-wheel braked roll is in pitch equilibrium with the braking drag at the
ground (Appendix A Figure 6, unbraked nose wheel): `V_main = n W A / (A + B + 0.8 E)`, with `A`, `B` the horizontal distances of
the CG from the nose wheel and main axles line and `E` its height. Turning (Figure 7) moves `0.5 W E / track` from the inner to the
outer main wheel, and both turn directions are listed.

Rebound (25.487(b), printed p. 440) is 20 g on each leg's unsprung weight (`gear.legs[].unsprung_mass_kg`,
schema 0.4); it is skipped with a warning when none is given.

**Ramp weight (25.489).** `aircraft.max_ramp_mass_kg` (contract 0.35) is the design ramp weight: the maximum-mass
ground handling cases (braked roll at 1.0, turning, yaw, one-side braking, pivoting, reversed braking, towing,
jacking by the gear) use it at the CG of those loadings. Without it the condition mass serves. The 25.493(d) nose gear
braking stays at the take-off weight.

**Cases that need your data** (each is warned as not computed, or not reduced, without it):

| Clause | Case | Input |
| --- | --- | --- |
| 25.479(d)(2)(ii) | lateral drift loads with the wheels at 75 % of the maximum deflection | `gear.legs[].static_deflection_m`, `max_reaction_deflection_m` |
| 25.481(c) | tail-down attitude of a nose wheel airplane (the loads are turned into airplane axes) | `gear.tail_down_attitude_deg`: the lesser of stall and ground-clearance angle |
| 25.493(c) | braked-roll drag limited by the brakes | `gear.brake_drag_substantiated = true` with `max_brake_torque_nm` and `axle_height_m` |
| 25.497(b), (c) | tail wheel swivelled 90 degrees; trailing with a lock | `swivel_trail_m`, `tail_wheel_lock` |
| 25.499(e) | full steering torque with 1.33 x the maximum static nose reaction, both senses | `steering_torque_nm` |
| 25.507(a) | 1.2 x the static brake torque where less than 0.55 of the vertical | `static_brake_torque_nm`, `axle_height_m` |
| 25.509(b) | towing at fittings off the gear | `[[gear.tow_points]]` |
| 25.519(b)(2) | airframe jacks: 1.33 (structure) and 2.0 (pads) x static, with 0.33 horizontal | `[[gear.jack_points]]`, `gear.max_jacking_mass_kg` |
| 25.519(c) | tie-down point loads | `[gear.tie_down]` |

**Other conditions.** Nose wheel yaw (25.499(a)) and tail wheel yawing (25.497(a)) are listed in both senses
with the other wheels at their static load. One-side braking (25.499(b)-(c)) is solved in equilibrium: 1 g, a
drag of 0.8 of the braked side's vertical, its forward inertia at the CG, and the side and vertical loads at the
nose wheel; the nose side load is limited to 0.8 of its vertical, the rest of the yawing moment going to inertia.
The reductions of 25.499(d) for the rest of the structure are not taken. Reversed braking (25.507(a)) is 0.55 of
the vertical, forward, on braked wheels; a nose wheel airplane's pitching moment goes to inertia (b), a tail
wheel airplane's resultant passes through the CG (c). Towing (25.509, printed pp. 442-443) applies loads 1-12 at
the towing fittings and reacts them as in (c): a side load at a main gear at the static ground line, drag and
auxiliary-gear loads by a force at the axle up to the wheel's vertical reaction, the rest by inertia. Pivoting
(25.503, Appendix A Figure 8, printed p. 569) is ALDER's reading of the figure, which shows static reactions and
the inertia torque but no force table: every sliding wheel carries 0.8 of its static vertical perpendicular to
the line to the pivot, and the pivot unit balances the horizontal sum. On the three-wheel level landing
(25.479(c)(2)) and the tail-wheel tail-down case (25.481(b)) the split that gives no pitching acceleration is
run besides the static shares (ALDER's choice; the rule prints no split).

**Multiple wheels (25.511, printed pp. 443-444).** Where a leg has `wheels` of two or more: (d) landing cases at
60 % of the unit load (one deflated tire) and 50 % (two, four or more wheels), 100 % vertical in the side-load
condition; (e)(1) and (3) turning and reversed braking with 50 % and 40 % of the side or drag factor at 1 g
(ALDER's reading of "the most severe condition"); (e)(2)-(3) braked roll with a vertical factor of 1.0 and the
drag on each inflated tire unchanged; (f) towing with F_TOW at 60 % and 50 %. Jacking by the landing gear
(25.519(b)(1)) gives each leg, acting singly, 1.33 times its static reaction alone and with 0.33 of it aft,
forward and lateral; intermediate directions are not evaluated.

Spin-up and springback (25.473(c)(2)), the landing speeds of 25.479(a), the rough-ground roll of 25.491 and
the wheel-to-wheel distribution of 25.511(b) are computed from designer data; see
[Gear dynamic loads](gear-dynamics.md), as are the dynamic landing with your gear curves (25.473(c)), transient
stresses (25.305(c)) and the wheel loads with deflated tires (25.511(c)). On `cs25` the discrete load cases of
AMC 25.491 are computed as well.

## Ground loads in the airframe (23.471, 25.471(a)(2))

`alder ground` carries every complete ground condition of Part 23 and Part 25 into the wing and the fuselage,
with the inertia loads that balance it (also 25.483(b) and 25.485: unbalanced loads reacted by inertia). The
rules ask for equilibrium; the method is ALDER's:

- The airplane is rigid. Every mass item of the loading condition takes `-m g n - m (a x r)`: `n` is the sum of
  the external forces over the weight, `a` solves `J a = M` with the full inertia tensor of the mass model, `r`
  is from its CG. The free body closes to rounding.
- An item with a `spanwise` range is spread over both wings in proportion to chord. Items and gear legs outboard
  of half the fuselage width are on the wing, the rest on the fuselage; set `gear.legs[].attach` to `"wing"` or
  `"fuselage"` where that is wrong. Given `ixx_kgm2`, `iyy_kgm2` or `izz_kgm2` larger than the items' own is
  spread over them.
- The wing lift of the landing cases is spread as in the flight loads, with its resultant through the CG.
- Gear loads enter at the point the case applies them (axle or ground), with their moments; the leg attachment
  points are not in the contract. The wing's loads reach the fuselage as one force and moment at the wing root.

The result gives, at each span station, the drag, spanwise and vertical force, bending, torsion (about the
elastic axis) and in-plane bending of either wing, and at each fuselage station the axial force, vertical and
lateral shear and bending and torsion, each with the case that makes it (CLI: the extremes; `--json`: the whole
envelope and the root and fuselage values of every case). Single-wheel and single-point conditions, jacking and
rebound are local and are listed as not carried in. Limit loads; the airframe's elastic response
(25.473(c)(4)) is not included.

A mass list with every item on the centreline has almost no roll inertia, which makes the roll accelerations
of the one-sided cases meaningless; ALDER warns when the roll radius of gyration is below a tenth of the
semi-span.

## Tie-down (23.415(c), 25.519(c))

Give `[gear.tie_down]` (contract 0.35): the force and moment coefficients of the parked airplane at each wind
azimuth (`reference_area_m2`, `reference_length_m`, `moment_reference_m`, `[[gear.tie_down.wind]]`), and each
tie-down fitting with the ground anchor of its rope (`[[gear.tie_down.points]]`). ALDER applies a 65 knot
(CS 23.415(c): 120 km/h) horizontal wind at sea-level density and solves the rigid airplane on its wheels and ropes, for every loading
condition up to `max_mass_kg`. Its assumptions: wheels react vertically in compression only (no friction, no
chocks), so the ropes hold all the side and drag load; ropes pull only, along their own lines, all with the same
stiffness, much softer than the wheels. The solution is linear in the displacement, so a rope in the plane of
symmetry gives no side restraint; a wind the ropes cannot hold is reported. Only your azimuths are computed
(a gap over 45 degrees is warned). The result is the largest rope tension at each point and its force on the
fitting (limit). Without the data the point loads are reported as not computed. For Part 23 the control surface
and gust lock hinge moments of 23.415(c) are listed as before.

## Fuselage loads

`alder fuselage <contract> [--json out.json]` needs a `[fuselage]` section (stations give the x range) and works
from the wing and tail loads. It reports, per case, shear and bending by station and the contribution of each load
(every mass item, the wing root reaction, the tail) at the station of largest bending:

* **Symmetric flight**: one case per governing wing-load case. The free body is the wing root reaction (force and
  pitching moment), the balancing tail load, the fuselage pitching moment of `aero.body_cm0` and `body_dcm_dcl` if given (a couple at the wing root), and the inertia of every mass item the wing does not carry. The force and moment
  closure is reported (about 0 % when the wing, tail and mass positions agree); the diagram is stepped because items are point masses.
* **Pressure, 23.365(d)**: axial force (ellipse area) and hoop line load at 1.33 times the relief valve setting
  (`fuselage.delta_p_pa`), read from the printed page. The combinations with other loads are below.
* **Emergency landing, 23.561(b)**: ultimate forces on crew and passengers (3.0 g up, 9.0 g forward, 1.5 g side) and on
  baggage, payload and equipment (3.0, 18.0, 4.5 g), by item, plus a forward axial-force diagram. Which items sit in the
  cabin is decided by mass group; check the list.
* **Vertical tail (Part 23)**: lateral shear, yaw bending and torsion for each `alder tail` vertical-tail case, with the
  airplane free body accelerated in sway, yaw and roll (point masses, no aerodynamic damping, axis at CG height).

Part 25 gets the flight cases and the lateral cases from the preliminary vertical-tail gust, and these two clauses
(read from printed pages 433 and 448 of the 2017 edition):

* **Pressure, 25.365(d)**: the same axial force and hoop load at 1.33 times the relief valve setting, or 1.67 above
  45,000 ft. The contract has no maximum operating altitude, so ALDER uses the design cruise altitude and says so.
  The sudden-release opening Ho = P As (25.365(e)(2), P = As/6240 + 0.024, at most 20 ft2) is reported.
* **Emergency landing, 25.561(b)(3) and (c)(2)**: ultimate inertia forces on occupants and cabin items by item: 3.0 g up,
  9.0 g forward, 6.0 g down, 1.5 g rearward, 3.0 g sideways (4.0 g on seats, applied to occupant items). Fuselage-mounted
  engines and APUs (centreline, or named in `emergency_landing.fuselage_engines`) take the same loads, and items named in
  `emergency_landing.frequently_removed` carry 1.33 on their local attachments. The dynamic conditions of 25.562 are tests.

The 25.351 yaw manoeuvre (printed pages 431-432) is computed by `alder tail` when the contract has a `[rudder]`
section (schema 0.3): the stop deflection, optionally the deflection the 300 lb (VA) and 200 lb (VC, VD) pilot force
allows, the vertical-tail side-force slope per rudder deflection, the static sideslip per deflection, and optionally the
dutch-roll damping ratio. It gives the fin load for (a) sudden rudder displacement, (b) overswing sideslip,
(c) static equilibrium sideslip and (d) rudder returned to neutral, both directions, at VA, VC and VD, and
`alder fuselage` reacts each with the airplane inertia. Slipstream and the optional rudder return at the overswing are
as described for [23.441](#yawing-manoeuvres-23441). These are the designer's rudder and sideslip values, not ALDER's
estimates; without `[rudder]` the report says the manoeuvre was not computed.

With `speeds.vmc_eas_ms` the cases are also given at VMC (the VA deflection scaled by `(VA/VMC)^2` for the same 300 lb,
not above the stop). Where the stop limits at VA but the pilot force at VC, they are added at the speed where the force
(linear from 300 lb at VA to 200 lb at VC, 25.351(a)(2)) stops reaching the stop. With
`rudder.fuselage_cy_beta_per_rad` (on wing area) `alder yaw` lists the fuselage side force `q S_w Cy_beta b` of (b), (c)
and (d); it is not added to the fin loads or to the fuselage load cases.

### Pressure combinations and emergency-landing cases (contract 0.28)

`alder fuselage` also gives (23.365 printed p. 222, 25.365 pp. 433-434, 23.561 p. 238, 23.562 pp. 239-240):

| Case | Clause | Needs |
| --- | --- | --- |
| Flight-load shear and bending at each station with 0 to the relief differential, hoop range with external pressure | 23.365(a), (b) / 25.365(a), (b) | `cabin_pressure.external` (zero, with a warning, if absent) |
| Landing differential to superpose on the ground cases | 23.365(c) / 25.365(c) | `cabin_pressure.landing_delta_p_pa` |
| Force on each floor, bulkhead or partition after a sudden release, with 1 g; ultimate for Part 25 (25.365(f)) | 23.365(e) / 25.365(e), (g) | `cabin_pressure.partitions` |
| 6 g down on occupants | 23.561(b)(2)(iv) | `emergency_landing.exits_23_807_d4` |
| Wheels-up landing: 3 g down, friction 0.5 | 23.561(c) | retractable gear |
| Turnover (9 g forward, 1 g vertical) and inverted airplane (3 g, friction 0.5) | 23.561(d) | `turnover_contact_m`; without it the inverted case is applied |
| Engine aft of the cabin: 18 g forward plus takeoff thrust | 23.561(e)(1) | `engines_aft_of_cabin`, `thrust_n` |
| 23.561(b) factors times (VS0 / 61 kt)^2, VS0 at most 79 kt; acrobatic upward at most 5 g | 23.562(d)(1) | `vs0_eas_ms`, `complies_23_67_a1` |

ALDER has no venting model: a partition without `delta_p_pa` takes the whole relief differential plus the peak suction, an
upper bound. It does not build fuselage shear and bending for the landing cases, and it does not do the stress combination.

### Residual strength and system failures: `alder residual`

Loads only; showing that the damaged structure carries them is the analysis or test. Wing root shear, bending and torsion
and the tail loads are envelopes of the `alder loads` and `alder tail` cases; pressure loads are axial and hoop loads by station.

* **Part 23** (printed pp. 240-242): the fail-safe set of 23.571(b) and 23.572(a)(2) (cases at or below VC; shear and bending
  x 0.75 x 1.15, torsion, tail and pressure x 1.15; 1.15 is dropped with `damage_tolerance.failure_dynamics_considered`), and
  the damage-tolerance set of 23.573(a)(3), (b) (limit flight loads as ultimate; operating differential with external pressure,
  and 1.1 x operating differential with 1 g external pressure).
* **Part 25** (pp. 450-451): 25.571(b)(1)-(5): flight loads up to VC as ultimate, operating differential with external pressure,
  and 1.15 x (operating differential with 1 g external pressure). The other sets of (b) are rows of their own, from the
  calculations of `alder highlift` (25.345 flaps), `alder gust` (25.341(a) dynamic increments), `alder roll` (25.349),
  `alder yaw` (25.367 fin force) and `alder ground` ((b)(6): 25.473, 25.491, 25.493 gear legs and airframe), all up to
  VC and considered ultimate. A set whose data are missing is named in a warning. 25.571(e) uses your
  `damage_tolerance.discrete_source` load factors to scale wing root shear and bending (approximate).
* **25.302** (not in the 2017 edition; read from 89 FR 68732-68734, 27 August 2024): for each `[[failure_conditions]]` entry,
  the factor of safety at occurrence (Figure 1: 1.25 at 1e-9 to 1.5 at 1e-5 and above) and for continuation of flight
  (Figure 2: 1.0 up to Qj = 1e-5, 1.5 at 1; 1.5 if Pj exceeds 1e-3 per hour), applied to your limit loads; residual strength is
  two thirds of the ultimate load. Interpolation is linear in log10 of the probability.
  25.302(b): give the limit loads with the systems working in `[[system_operative_loads]]`; ALDER applies the factor of
  safety. (d)(2): a condition with `strength_ratio` below 1.25 is marked as needing indication. (e): `qj_dispatch` replaces
  `Tj * Pj` for Figure 2 when dispatch in the failed condition is intended.
  Record only (analysis and design statements, no load to compute): (c)(1)(iv) and (c)(2)(iv) freedom from flutter and
  divergence, including 25.629, and (d)(1) failure detection and annunciation.

### Rear lift truss: `alder truss` (23.369)

With a strut surface or `[rear_lift_truss]`: reversed airflow at V = 8.7 sqrt(W/S) + 8.7 kt (W/S in lb/ft2 at maximum takeoff
weight), CL = -0.8 triangular from zero at the leading edge to a peak at the trailing edge (printed p. 223). ALDER gives the
air load, wing root shear, bending and torsion and, with the truss geometry, the strut force (rear spar pinned at the centreline,
lever-rule share between the spars).

### Canard, tandem and flick manoeuvre: `alder special`

    alder special aircraft.toml

The regulation prints no loads for these configurations, so they use your data (contract 0.33). Without it the command lists them as not
computed.

`[forward_surface]` gives the forward surface (a `canard`, or the forward `wing` of a tandem pair), the lift slopes of both surfaces, the
downwash at the aft wing and upwash at the forward surface, the pitch control, and the `data_source`; 23.301(b) asks for flight-test validation
of the method unless it is shown reliable or conservative, and `flight_test_validated = false` is flagged. For every loading condition:

- **Balance (23.302, 23.421(a)):** lift and pitching moment about the CG solved for both surfaces at each manoeuvre point of the V-n diagram.
- **Gust (23.341(b)):** each surface takes `Kg Ude V a_i S_i / 498` with its interference factor, on the balanced 1 g load, with the pitch
  acceleration from the unbalanced moment (23.331(b)). If 23.341(c) with `aero.cl_alpha_per_rad` gives a larger total, the surface increments
  are scaled up to it. Gust penetration is covered only by also giving the pitch acceleration with the forward surface's load alone.
- **Pitch manoeuvres (23.423):** the sudden control movement at VA (instantaneous, no pitch response) and the checked manoeuvre with
  `+/-39 nm (nm - 1.5) / V` rad/s2, both surfaces solved.
- **Unsymmetrical (23.302(a), 23.349(a)):** semi-span loads of the forward surface at condition A (75 percent on the other side; 60 percent and
  also condition F for acrobatic).

The spanwise distribution and structure of the forward surface, its flaps-extended cases and Subpart D are not computed, and `alder loads`
still distributes only the first wing.

`[[flick_manoeuvres]]` (23.347(b), acrobatic airplanes certified for flick manoeuvres) takes the semi-span wing loads and half-tail loads from
flight test or analysis; ALDER gives the totals, the rolling moment at the mean-chord stations (estimate), the roll acceleration and the
force the inertia reacts beyond `n W`.

## User-defined envelope (military and special requirements)

Set `cert_basis = "none"` and give the limits on the command line:

    alder vn aircraft.toml --n-pos 6.5 --n-neg -3 --n-vd-neg 0 --ude-vc 40 --ude-vd 20
    alder loads aircraft.toml --n-pos 6.5 --n-neg -3

Specifications such as the MIL-A-8861 family take limit load factors and speeds from the airplane
specification rather than from a formula, so ALDER takes them as input. The envelope uses the stall lines up to the
limit load factors, flat to VD, the negative side held to VC and then linear to `--n-vd-neg` at VD; the optional gust
lines use the rigid quasi-static formula. Every point is labelled `user-defined` and no regulation is cited: the
result is not a compliance result, and ALDER says so.

### MIL-A-8861B(AS) preset

    alder vn aircraft.toml --mil-class VF

`--mil-class <VF|VT|VO|VU|VS|VP>` fills the limits from Table I of MIL-A-8861B(AS) (clause 3.1.1, basic flight
design gross weight) and the gust velocities of 3.5.1 (50 ft/s at VH, 25 ft/s at VL), and labels every point with the
clause. The table values were checked against the page image. Read these limits:

- This is the **Navy (AS) version**; the USAF text is not applied. MIL-A-8860B, 8865B and 8867C are covered by `alder mil-general`, `alder mil-misc` and `alder mil-test` (below). MIL-A-8862 and 8864 are cancelled.
- VH is mapped to the contract's VC and VL to VD. Set `speeds.vg_eas_ms` (contract 0.20) to draw the 66 ft/s gust at
  VG (3.5.1a, points `VG+`/`VG-`); without it the result says that gust is missing. The landing-approach gust (3.5.1d)
  is not drawn (`alder mil-gust` lists it). The V-n gust points use the subsonic Kw of Figure 4.
- The positive stall line carries the Figure 2 buffet factor K on CNmax (1.25 to M 0.6, falling to 1.0 at M 1.0, sea
  level), so point A is at a lower speed than the 1 g stall speed times the square root of n.
- Above the basic flight design gross weight (`--mil-basic-kg`, default MTOW so the rule is off) the limit load factors
  fall with constant n.W per loading condition, not below the maximum-design-gross-weight values of Table I (3.1.1).
- Explicit limits (`--n-pos` and so on) override the preset's numbers.

### MIL-A-8863C(AS) ground maneuvering and handling (3.12, 3.13)

    alder mil-ground aircraft.toml [--landing-kg 15000]

Needs `[gear]` (a nose or tail leg and the mains, at the ground contact points). The maximum design gross weight is the
full-load mass; the landing design gross weight is `--landing-kg`, else `aircraft.max_landing_mass_kg`, else the full load
(with a warning). The tables give limit loads per leg (vertical, drag aft-acting, side):

- **3.12.1.1 and 3.12.1.2** two- and three-point braked roll: 1.2 at the landing weight and 1.0 at the maximum weight, drag 0.8 of the vertical on every braked wheel.
- **3.12.1.3** unsymmetrical braking, one main braked at a time (tricycle gear). The braked drag is balanced by the CG inertia force; the pitching moment moves vertical load onto the nose and the yawing moment is reacted by side loads at the nose (not above 0.8 of its vertical) and the mains.
- **3.12.1.4** reverse braking: forward drag 0.8 of the vertical on the mains.
- **3.12.2** turning: no drag, the same side to vertical ratio at every gear, side loads summing to 0.5 W, limited to the value at which the inboard main unloads, and the total resultant through the CG: the load shift between the mains from the side force at the CG height and from a lateral CG offset is included. The other ground cases still share the load equally between the mains.
- **3.12.3** pivoting about each main gear unit (friction 0.8; the same reading as 25.503).
- **3.12.4** taxiing: vertical loads summing to 2 W, and 3 W on the nose gear alone. The clause prints the second case for the nose gear only, so a tail-wheel airplane gets the 2 W case alone.
- **3.13.1** towing: `T` from Figure 10 (0.3 W to 30 kips, (6W + 450)/70 to 100 kips, 0.15 W above) and the twelve conditions of Table II. Only the applied force is listed; the balancing reactions are not distributed.
- **3.13.2 and 3.13.3.1** jacking at the landing gear (1.35 F vertical, 0.4 F longitudinal and lateral) and normal hoisting (2.0 W).

Where the clause gives no vertical factor (3.12.1.3, 3.12.1.4, 3.12.3) ALDER uses 1.0 at the maximum design gross weight. Not
in this command: 3.12.5 frozen ski and 3.12.6 steering (`alder mil-gear`) and 3.9 to 3.11 and 3.14 (the other `alder mil-*`
commands). Jack points off the gear take your static reaction: `--jack-point <name>=<N>`. Not computed: 3.13.4 securing.

    alder mil-hoist aircraft.toml --hoist-m 7.2,0,1.1

3.13.3.2 emergency hoisting: the gear contact points rest on a 45 degree plane at every azimuth, wheels locked, vertical
load factor 2.0, cable vertical. Wheel reactions are taken vertical too (the friction split between locked wheels is
indeterminate). The cable tension is not given by the clause, so both ends of the range that keeps all wheels on the plane
are computed; azimuths where no tension does are listed. Without `--hoist-m` the cable carries nothing.

### Other MIL clauses

    alder mil-cg aircraft.toml --stores stores.toml
    alder mil-flight aircraft.toml --mil-class VO --relief-pa 50000 --valve-tol-pa 2000
    alder mil-gust aircraft.toml --mil-class VO --altitude-m 0 --altitude-m 9000

`mil-cg`: design CG limits (8861B 3.1.2, 8863C 3.2) and the asymmetric store moment. `mil-flight`: pressurization, tab
loads, unsymmetrical horizontal tail and direct side force (3.1.7, 3.1.12, 3.1.13, 3.3.3.8). `mil-gust`: the 3.5.1
wing and tail gust formulas and the 3.5.2.2 gust velocities. Run a command without arguments for its flags. The clause by
clause status is in [MIL specification coverage](mil-coverage.md).

### MIL-A-8863C(AS) drift, arrested, catapult and flat-tire cases

    alder mil-gear aircraft.toml --n-ground 2.0 [--hook-n 600000 --hook-z-m -1.5] [--carrier] [--thrust-n 100000 --holdback-deg 20] [--tow-n 400000] [--bumper-x-m 14 --bumper-z-m -1.8 [--bumper-skid]] [--thrust-cold-n 120000]

Inputs that the specification leaves to your program come from flags: `--n-ground` (the ground reaction factor of your worst
symmetrical landing, from the drop test), `--hook-n` (upper boundary of the arresting force, MIL-STD-2066), `--steering-torque-nm`,
`--thrust-n` with `--holdback-deg` and `--tow-n` (catapult). It lists 3.11.3.5 drift landing (half the maximum vertical load; side
0.4 on the auxiliary gear either way; 0.8 inward on one main and 0.6 outward on the other, then with the sides exchanged), 3.11.3.9.2 arrested run with brakes
(vertical 2 W, drag 0.8 of the vertical but not more than W in total), 3.11.3.9.1 side load 1.0 W when the hook force exceeds 2 W,
3.12.6 steering, 3.14.1.1(e) 20 g on each unsprung mass, the 60/40 dual-wheel inflation and the flat-tire landing (60 %, or 45 % with
`--carrier`) and taxiing (50 %, for the 2 W taxi case and, on a nose gear, the 3 W case) loads on a single wheel (legs with `wheels = 2`; the
inflation and flat-tire landing rows also cover the 3.11.3.4 and 3.11.3.9.2 loads; 3.14.3 covers dual wheels only, so a unit
with more wheels has no rows and a warning), and the catapult formulas
`H = 1.65 (T + 5500 + 0.2 W)/cos(theta) + 0.06 R` and `R = 1.35 (T + 5500 + 0.2 W)/cos(theta)` (pounds in the specification;
ALDER takes and returns newtons). Further cases, each needing data the specification leaves to your program (all flagged user-supplied):

- **3.11.3.4 taxi-in engagement** (`--hook-n` with `--hook-z-m`): free-rolling wheels, horizontal aft hook force; the moment `H x (CG height - hook height)` moves load forward, onto a nose gear and off a tail wheel (as braking does), and a warning says when a gear unloads completely (the static result is then invalid). Three-point attitude only; run it once per boundary of the MIL-STD-2066 arresting force.
- **3.14.5.3 tail bumper tipback** (`--bumper-x-m`, `--bumper-z-m`, `--bumper-skid`): rolling backwards, braked, friction 0.95 at the mains, the airplane inclined 5 degrees either way, bumper and mains on the deck, quasi-static (the rotation onto the bumper and its impact are not modelled, so a dynamic overshoot is not covered). Bumper drag 0.4 for a skid or pad, plus the 3.14.5 side load of 0.2 times the vertical.
- **3.12.5 frozen ski** (`--thrust-cold-n`, thrust per engine at -60 F): each leg alternately fixed in the three-point attitude, thrust of the engines on the opposite side taken as the fixed ski's drag (the other skis are assumed to give none), with the yaw moment and the side couple needed to react it. The ski torque and the distribution of the side reaction are not computed.

Not in this command: 3.8, 3.11.3.3, 3.14.5.1 and 3.14.6 (`alder mil-supplement`), field roughness (`alder mil-field`), and the drop-test, deck-reaction, barricade, retraction, hook, ski and over-rotation commands [below](#mil-a-8863cas-deck-reactions-ski-barricade-drop-test-retraction-hook-and-tail-bumper).

### MIL-A-8863C(AS) field roughness and obstructions

    alder mil-field aircraft.toml --type cb [--max-speed-ms 80 --tire-k-npm 2e6 --strut-k-npm 4e5 [--strut-c-nspm 2e4] [--stroke-time-s 0.3] [--skew-deg 0 --skew-deg 45]]

Always lists **Figure 1** (read from the page image, printed p. 6): the allowed bump height `H` of the one-minus-cosine contour
`z = H/2 (1 - cos(2 pi x / L))` against wavelength `L` for paved runways (below `H4 = 0.01 L`), semi-prepared fields (`H4` to
`H3 = 0.048 L + 2`) and unprepared fields (`H3` to `H2 = 0.2067 L + 4` up to 150 ft, then `H1 = 0.01765 L + 32.35`; `L` in feet,
`H` in inches). `--type` applies the 3.9 assignment: CB paved and semi-prepared, LB and LBT paved, STOL all three, SKI
semi-prepared.

The specification prints no method to turn a contour into gear loads, so the response is a **labelled estimate that needs your data**:
give the tire stiffness, strut stiffness (and damping if known) and the maximum ground speed. ALDER then runs a linear
quarter-car per leg (static share of the weight, the leg's `unsprung_mass_kg`) over the continuous undulations (3.9, 3.10.2
take-off, 3.11.3.8 roll-out, at skew angles from the square crossing, default 0 and 45 degrees), the single contours of 3.11.3.7.1
(2 ft up to speed times `--stroke-time-s`), the steps and holes of 3.11.3.7.2 (2 in semi-prepared, 4 in unprepared) and the carrier
deck obstructions of 3.11.3.7.3 (1-5/8 in cable, 1-1/4 in plate; steps, conservative). It reports the worst peak tire force per leg and
case, the ratio to the static load, the strut compression and whether the tire lifts off or the stroke is exceeded.

**What is swept.** Wavelengths from 2 to 1000 ft at most 6.5 % apart (single contours, which pass once, about 21 % apart), the
upper height bound of each class, and 8 speeds up to `--max-speed-ms`. Figure 1 is drawn from 0 ft; 2 ft (the shortest single contour of 3.11.3.7.1) is ALDER's floor, and for a light
leg the shortest wavelengths can govern. With damping, a denser sweep changed the peaks of the examples by about 2 % at most;
without `--strut-c-nspm` it can find peaks some 15 % higher. Each continuous run is 4 wavelengths long (at most 30 s). The
specification gives no number, and a longer traverse at one speed built up peaks up to about a third higher on the unprepared
field of the example transport.

**Exceeds stroke.** The output gives the strut compression in the static position (from full extension) and the largest
compression beyond it over all runs of the row, which need not come from the speed and wavelength of the peak force. Their sum is
compared with `stroke_m`. The static part is the leg's `static_deflection_m` (shock absorber plus tire) less the static load over
`--tire-k-npm`; without it, the sprung weight over `--strut-k-npm`, a linear spring without preload.

Each run starts at rest where the contour leaves level ground; the legs are independent, so their positions on the airplane
do not enter. Limits: no pitch, heave or roll coupling between the legs, no bottoming stops, soil strength (CBR) not modelled, the
printed "45 degrees to the lateral axis" is read as skew from the square crossing. The values are not a compliance method.

### MIL-A-8863C(AS) supplemental cases (no airplane geometry)

    alder mil-supplement [--strut-pa p --oil v --tire-pa p] [--vpa-kn 120] [--barricade-drag-n 1e6] [--bumper-landing-n N [--bumper-skid]] [--seat-g 18]

Small clauses that need only numbers from your program: **3.8** the eight combinations of strut pressure and oil volume
(each +-15 %) and tire pressure (+-20 %) around your recommended values (the test matrix for your drop-test and load runs);
**3.11.3.3** free-flight engagement for type (a) carrier landings: the mean sinking speed, V_TD = 1.05 V_PA, V_E = V_TD - 20 kn,
lift 1.0 W and 1.3 W (no obstruction run-over at 1.3 W) and the 3.11.3.3(i) pitching velocity
`g/(1.69 V_TD) (L/W - 1)` (V_TD in knots, read from the page image) at touchdown speeds V_PA, V_TD and V_TD + 12 kn (the
range of 3.11.3.3(d)), with roll 0 and 2.0 degrees (3.11.3.3(f)); **3.11.3.10** barricade, the yaw moment of your drag
component at 0, 5 and 10 ft off-centre (gear position and strap slipping are not modelled; the Figure 9 strap loads are
`alder mil-barricade`); **3.14.5.1** tail bumper
landing load (your 3.11 vertical load, drag 0.4 for a skid, side 0.2); and **3.14.6** a check of your seat load factor
against 20. Values you supply are labelled user-supplied in the output.

### MIL-A-8863C(AS) deck reactions, ski, barricade, drop test, retraction, hook and tail bumper

Navy version, clauses, formulas and figures read from the page images. All inputs are SI; values the specification leaves
to your program are flags, and a missing one is named in the error or warning.

#### Allowable deck reactions: `alder mil-deck`

    alder mil-deck --area carrier --rated-load-n 94747 --tire-pa 2757903 --rated-tire-pa 2482113 [--dual-spacing-m 0.3556] [--load-n main=800000]...

`catapult` uses Figures 2 and 3 (3.10.1.1, CB), `carrier` Figures 5 and 3 and `amphibious` (LPH-2 and LPD-1 classes)
Figures 6 and 7 (3.11.3.6). The figures give `C = K P/p` with `K = sqrt(0.7 p/r + 0.3)` (`P` rated tire load in lb, `p`
operating and `r` rated pressure in psi); a dual-wheel unit's allowable is the single-wheel value divided by `Ke` for the
wheel spacing. Each `--load-n` (the largest vertical load of one gear unit from your catapult or landing analysis; ALDER
does not compute it) is checked, with exit code 1 if one exceeds the allowable.

The values are **digitised**: Figures 2, 5 and 6 are nomograms without a printed equation, so ALDER holds the pixel rows of
their tick marks, interpolates `C` logarithmically and `F` linearly between ticks, and refuses values outside the drawn
scales. Against the printed worked examples (`C = 55`): 176.8 kips for 176.5, 176.9 for 177, 52.5 for 52.5; `Ke` at 14 in
0.930 for 0.925 and at 16 in (Figure 7) 0.647 for 0.65. Reading precision is about 0.3 kips and 0.005 in `Ke`.

#### Ski load distribution (3.14.4): `alder mil-ski`

    alder mil-ski --length-m 3 --width-m 0.5 --vertical-n 40000 [--drag-n 10000] [--side-n 8000] [--pivot-m 1.4] [--treadwise-ratio 2]

For each of the seven lengthwise shapes A to G of Figure 11 (triangles, uniform, half-length triangles, double and single
triangle): the line load at the quarter points, peak pressure, resultant position and moment about the pivot (default
mid-length). `x` is from the left end of the figure, which does not say which end is forward; the mirrored shapes cover
both. **Discrepancy:** Figure 12 draws the treadwise distribution as `2P` to `P`, while 3.14.4(b) says that for rolled
landings it shall be 3 to 1 (and refers the other treadwise distributions to Figure 11, which is lengthwise). ALDER uses 3
to 1, the more severe, unless you pass `--treadwise-ratio 2`.

#### Barricade strap loads (3.11.3.10, Figure 9): `alder mil-barricade`

    alder mil-barricade --drag-n 1e6 --sweep-deg 35 --span-m 13 --inboard-m 1.2 [--straps-per-side 4]

Straps every 4 ft along the leading edge, each loaded `Ps` normal to it, so that the aft components sum to your ultimate
drag force: `Ps = D / (2 N cos(sweep))`. **ALDER assumptions:** equal sharing, all the drag on the wing straps, straps in
the wing plane, first strap at `--inboard-m`, centred engagement. Slipping, bunching and cut straps depend on the wing
design: `--straps-per-side` changes the number that carry. The off-centre yaw moment is in `alder mil-supplement`.

#### Drop test conditions (3.11.3.2): `alder mil-drop`

    alder mil-drop aircraft.toml --type cb-a --vpa-kn 130 --cl-max-pa 1.8 --cl-alpha-pa 5 --alpha0-pa-deg -4

The matrix of three-point and tail-down attitudes, roll 0 and 2 degrees and the minimum, mean and maximum Table I touchdown
speeds, at lift = weight and the maximum (design) sinking speed, with the energy each leg absorbs. The three-point pitch
comes from the `[gear]` contact points (taken as struts extended and tires undeflected, or `--three-point-deg`); the
tail-down pitch is the angle of attack at 0.9 CL max from your trimmed power-approach lift curve (`--alpha-tail-down-deg`,
or the linear curve flags). Energy is `0.5 m Vv^2`, shared statically (three-point) or by the mains (tail-down); pitch
coupling and roll asymmetry are not computed. `--reduced-sigma` applies Table I note (b) to flared landings.

#### Retraction and braking in air (3.14.1.2, 3.14.1.3): `alder mil-retract`

    alder mil-retract --cda-m2 0.5 --limit-speed-ms 100 --gear-mass-kg 200 --n-max 2 --n-min 0 --accel-rad-s2 3 --cg-radius-m 0.8 --rate-rad-s 0.4 --vs-ms 55 --rolling-radius-m 0.4 --wheel-inertia-kgm2 3 --wheels 2 --brake-torque-nm 20000 [--mode-hz 15]

Per leg: aerodynamic drag at the limit speed (`q CdA`), inertia at the two limit load factors, the actuation inertia force
and torque, the wheel gyroscopic moment at a peripheral speed of 1.3 Vs, and for braking in air the torque reaction,
stopping time and energy. Cases with missing inputs are listed by flag. The loads act in all gear positions; their
directions through the retraction geometry are yours. The brake torque is applied **instantaneously**, so the static
reaction is not the peak: an undamped structure can reach twice it. `--mode-hz` gives a one-mode estimate; a dynamic
analysis is needed for more.

#### Arresting hook (3.14.2): `alder mil-hook`

    alder mil-hook --inertia-kgm2 40 --mass-kg 60 --cg-radius-m 1.2 --up-deg -5 --down-deg 45 --drive-torque-nm 500 --stop-travel-deg 4 --stop-efficiency 0.6 [--stop-arm-m 0.25]

The stop torque and force of the sudden extension over the deck edge by an energy balance (estimate: rigid hook, 1 g, no
aerodynamics or airplane motion). **Not computable:** hook impact and bounce and the shock-absorber axial force. They need
the damper characteristics of MIL-A-18717 (referenced by 3.14.2.3, not held by ALDER), a model of the hook point against
the deck and its obstructions, and the arresting forces.

#### Tail bumper over-rotation (3.14.5.2): `alder mil-bumper`

    alder mil-bumper aircraft.toml --cl0 0.5 --takeoff-speed-ms 75 --bumper-x-m 15 --bumper-z-m -1.6 [--bumper-skid] [--stroke-m 0.2 --efficiency 0.5] [--cl-max 2.0] [--cm0 0] [--thrust-n T --thrust-arm-m d]

**Estimate.** Needs `[pitch_control]`, a tricycle `[gear]` and take-off lift data. One rigid-body pitch equation about the
main wheel contact, full aft stick applied instantaneously, integrated from rest at every speed step up to take-off for
every loading condition of the contract (add `[[mass.conditions]]` down to the minimum flying weight), until bumper contact
or the 0.9 CL max attitude. The bumper load comes from the rotational energy and the remaining moment over your stroke and
efficiency, with 0.2 side and, for a skid, 0.4 drag. Assumptions: constant ground speed, zero wind, sea level, linear
aerodynamics without ground effect, rigid gear, no friction. Without a tail bumper, the rows show whether the point you give
would touch (3.14.5); landing is not covered by this command.

### MIL-A-8863C(AS) landing sinking speed

    alder mil-landing --type lbt --vpa-kn 80

Prints the extreme (design) sinking speed of MIL-A-8863C(AS) 3.11.3.1 Table I (Navy version, table read from the page
image) for the landing types `cb-a`, `cb-bc`, `cb-d`, `flared`, `lbt` and `stol`: mean, standard deviation, skewness
and `P0`, and `mean + K sigma`. For skewness zero `K` is the normal deviate (3.090 for P0 = 1e-3). The flared field
landing uses a Pearson Type III with skewness 0.5, evaluated from the incomplete gamma function. `P0` is
read as the probability beyond the extreme on each side. The carrier arresting cases are not computed (drop-test
conditions are `alder mil-drop`). Use the speed in your own drop-test value for `alder ground --n-inertia`.

    alder mil-multivariate --type cb-a --vpa-kn 130 --pitch-deg 6 --csv cases.csv

Generates 3.11.3.1 landing impact conditions: approach, engaging and sinking speed, pitch, roll, roll rate, yaw and,
for the carrier types 3.11.2(a) to (c), off-centre distance, with the Table I means, sigmas and skews. The product of
the probabilities of all variables is the constant `PT` of Table I. The clause asks for every combination on that
surface; ALDER returns a sample: each set of `k` variables off their means with equal probability and every sign, for
`k` = 1, 2 and all (change with `--orders`). `--pitch-deg` is your trimmed power-approach pitch angle at lift 1.1 W
(Table I note (a); give it twice for the two speeds). The pitching velocity of note (c) is printed with each case.
`--reduced-sigma` is note (b). The dynamic analysis of each case is yours.

### JSSG-2006 and how its blanks map to ALDER inputs

JSSG-2006 (Aircraft Structures, 1998) is a template: its requirement text has blanks that the procuring activity fills
for each program, so it holds almost no numbers of its own. ALDER therefore does not hard-code JSSG values. You supply
what the program specification says, and ALDER labels the results `user-defined` (or with the MIL-A-8861B(AS) clause
when you use `--mil-class`). The clauses that carry inputs, and where they go:

| JSSG-2006 clause | Content, filled per program | ALDER input |
| --- | --- | --- |
| 3.2.5.4, 3.2.5.5 | Basic flight design gross weight, maximum flight weight | `[[mass.conditions]]` / `--mil-basic-kg` |
| 3.2.7.4 | Maneuver speed VA | `speeds.va_eas_ms` |
| 3.2.7.5 | Take-off, approach, landing limit speed VLF | `speeds.vf_eas_ms` |
| 3.2.7.9 | Gust limit speed VG | `speeds.vg_eas_ms` (contract 0.20) |
| 3.2.9.1, 3.2.9.2 | Maximum and minimum load factors at basic and maximum weight | `--n-pos`, `--n-neg`, `--n-vd-neg`, or `--mil-class` |
| 3.2.9.3, 3.2.9.4 | Take-off, approach, landing and high-drag load factors | not modelled (flap and drag-device airloads) |
| 3.2.12 | Factors of uncertainty for ultimate loads | `structure.ultimate_factor` (default 1.5) |
| 3.2.14.7 | Design damage tolerance spectrum | your stress spectrum for `alder mil-crack` (MIL-A-8866C(AS) 3.4) |

Citing a JSSG clause in a report means "the program specification filled this clause with the value shown"; it does not
mean ALDER checked the value against JSSG, because JSSG has none.

#### `alder jssg`: record the filled blanks

    alder jssg program.toml [--json record.json]

The program file is plain TOML with your values (see `examples/jssg/program_SYNTHETIC.toml`, whose numbers are made up).
`alder jssg` prints each value you gave with its clause and the source `user-supplied`, lists the blanks you left empty as
unfilled (it never invents a value), and computes only what the clause guidance supports:

- **3.2.5.10 to 3.2.5.12** jacking and hoisting weights as the operating weight plus your increment (`computed`).
- **3.2.9.1 to 3.2.9.5** load factors. The Appendix A guidance says the normal-weight and maximum-weight `n * W`
  products should be equal "if practical"; a gap above 5 % is a warning, not an error. A 3.2.9.5 post-failure fraction
  gives an `estimated` load factor `1 + f (n - 1)`, which assumes loads scale with `n - 1`; the clause limits loads, so
  check the distribution.
- **3.2.10.3** landing touchdown attitudes. Roll, yaw, pitch (mean plus and minus) and sink speed (mean plus and minus)
  are combined on an ellipsoid. The clause prints no combination rule, so ALDER lists the six axis extremes and the eight
  corners at `1/sqrt(3)` of each axis, each with the mean and the design (mean plus) sink speed. That choice is an ALDER
  assumption: use your program's combinations if it states them. Give `crosswind_mps` and `approach_mps` and ALDER also
  shows the yaw angle `asin(Vcrosswind / Vapproach)` that the guidance says the yaw extreme should not be below (an
  `estimated` velocity-triangle value) and warns if yours is smaller. The roll-angle guidance needs aerodynamics that
  ALDER does not have.

The exit code is 1 if an input is invalid (for example a maximum load factor below the minimum). The attitude points
feed your own landing-gear analysis or `alder ground`; ALDER does not turn them into gear loads here.

### MIL-A-8870C(AS) flutter margin envelope and balance weights

    alder mil-flutter envelope.csv [--aeroacoustic-pa 2000 --vibro-hours 500]
    alder mil-balance --mass-kg 1.5 --mode-hz 25

ALDER does not compute flutter. `alder mil-flutter` takes the limit-speed (VL/ML) envelope as altitude and Mach points
(CSV: `label, altitude_m, mach`, see `examples/mil/flutter_envelope_SYNTHETIC.csv`) and computes the **required flutter
boundary** of 3.1.1 and Figure 1: at constant Mach number the equivalent airspeed `Ve` must be at least 1.15 times the limit
value, and separately at constant altitude (where Mach and `Ve` scale together) both are 1.15 times the limit values.
`Ve = M a sqrt(rho/rho0)` in the standard atmosphere. Add your own flutter results to the same rows (`flutter_eas_mps` at that
Mach, `flutter_mach` at that altitude, and `damping_g`, the lowest total damping of the critical modes up to VL) and each
point is passed or failed against the 15 percent margin and the damping floor g = 0.03 (Figure 2); the exit code is 1 on any
failure. `--aeroacoustic-pa` and `--vibro-hours` apply 3.1.2.2: design pressure 1.5 times, and a scatter factor 2 on the
vibroacoustic life exposure. `alder mil-balance` gives the 3.2.1.1.1.3 balance-weight attachment loads (limit 100 g and repeated
60 g for 500 kilocycles normal to the control surface plane; 50 g and 30 g in the other two directions) and the minimum
installed natural frequency of 3.2.1.1.1.2 (twice the flutter mode). The freeplay and balance requirements that need
hardware (mass-balance location, rigidity, flutter-model tests) stay in the record `mil-check`.

### MIL-A-8870C(AS) vibroacoustic exposure and sonic fatigue estimate

    alder mil-exposure --flight-hours 6000 --catapults 1000 --condition low-level=600
    alder mil-sonic examples/mil/sonic_panel_SYNTHETIC.toml

`mil-exposure` computes the service-life exposure of 3.1.2.1 (Navy version): 30 s at maximum power on the shipboard
catapult per launch, 30 s behind a raised jet blast deflector (one wait per launch unless `--jbd` says otherwise), and 15 min
per 50 flight hours each for ground runs and hush house operations (pro rata). Flight-condition hours per your MIL-A-8866
usage and mission profiles are inputs (`--condition name=hours`). The demonstration time applies the scatter factor 2 of
3.1.2.2b.

`mil-sonic` is an **ESTIMATE** for one mode of one panel. Its input file requires `flight_hours` and `catapult_launches`
(0 if never catapulted), a `[panel]`, an `[sn]` curve and one `[[condition]]` per exposure. The specification prescribes the factors and the times, and refers
to AFFDL TR-74-112 as a guide for the analysis method (4.2.2.4). ALDER does not implement that guide; its method is its own
choice:

- Miles single-mode response: `stress_rms = Kt * sqrt((pi/2) fn Q W(fn)) * s0`, where `W` is the one-sided pressure PSD at
  the natural frequency `fn` (times 1.5 squared for the 1.5 factor on pressure, 3.1.2.2a), `Q = 1/(2 zeta)` and `s0` the
  static stress per unit pressure. Levels are **spectrum levels (1 Hz band)** in dB re 2e-5 Pa (6.5.33), or a PSD in Pa^2/Hz.
  Convert a one-third octave band level first: subtract `10 log10(0.2316 f)`. An overall level is not a spectrum level.
- Miner damage of `fn` cycles per second with Rayleigh peaks on `N = c / S^b` (`S` in MPa):
  `D = fn T (sqrt(2) stress_rms)^b Gamma(1 + b/2) / c`. With `stress = "rms"` (random-amplitude S-N data, preferred by
  4.2.2.4.1b) it is `D = fn T stress_rms^b / c`.
- Damage is summed over the conditions, then doubled for the scatter factor 2 on life exposure. The limit is 1.
- A level backed by fewer than three data samples (`data_samples`) gets the 3.5 dB margin of 4.2.2.6d. Without
  `data_samples` your level is taken as the maximum predicted environment.

The result is `INCOMPLETE` (exit 1) when a prescribed condition with exposure, or any flight condition, has no level. One
mode and linear response only; mean stress, temperature, combined environments (4.2.2.4.1d) and nonlinear stiffening are not
included. Demonstration is by test (4.3.7).

### MIL-A-8870C(AS) torsional divergence estimate

    alder mil-divergence examples/mil/divergence_wing_SYNTHETIC.toml

An **ESTIMATE** by strip theory for a cantilever surface, unswept or aft-swept: `(GJ theta')' + q c e a theta = 0`, clamped at
the root and free at the tip, solved for the lowest positive dynamic pressure (finite elements and bisection). Inputs per
station: `y_m`, `chord_m`, `e_m` (aerodynamic centre **ahead** of the elastic axis) and `gj_nm2`, measured along and normal to
the elastic axis, plus `lift_slope_per_rad` (include finite-span effects). `limit_mach` applies Prandtl-Glauert at 1.15 ML
(the compressibility correction of 4.2.1.2e; refused at Mach 0.8 and above). The divergence equivalent airspeed
`sqrt(2 q_D / rho0)` is compared with 1.15 VL (3.1.1a); exit 1 if it is lower. A uniform wing reproduces
`q_D = (pi / (2 L))^2 GJ / (e c a0)`.

Forward sweep is refused: bending then adds nose-up incidence and lowers the divergence speed, so torsion alone would be
unconservative. Aft sweep gets no credit. Not included: root flexibility, tip loss, stores (with and without tip stores,
4.2.1.2a), pylon-mounted bodies (4.2.1.2b), doors (4.2.1.2c) and heating.

### MIL-A-8870C(AS) store carriage configurations (3.2.1.2)

    alder mil-stores examples/mil/stores_SYNTHETIC.toml
    alder mil-stores examples/mil/stores_SYNTHETIC.toml --results examples/mil/stores_results_SYNTHETIC.csv

The input lists `[[store]]` (mass, and `empty_mass_kg` and `fuel_tank` for expendable ones), `[[loadout]]` (store, number on
the rack, rack mass, downloadings) and `[[station]]` (`y_m` above 0 is a left and right pair; `wingtip`; `internal`). ALDER
lists every configuration with its total store mass, lateral mass moment (kg m, right positive) and tags for the items of
3.2.1.2: with and without wingtip stores, single and multiple carriage, downloadings, mixed loading, hung stores, internal
stowed and deployed, symmetric and asymmetric, partial expenditure (fuel tanks: full, half-full forward, half-full aft and
empty, 4.2.1.1.1.1a). It says which items your input cannot produce. A left and right mirror image is listed once, so the
airplane is assumed laterally symmetric. Multiple carriage is counted by number on the rack, not by which position is empty;
if the position matters, analyse each.

Each id is derived from the loading and masses, so a change of input gives new ids, and results for ids that no longer exist
are an error. Your results file is `config_id, flutter_eas_mps, damping_g`; each configuration needs a flutter speed at least
15 percent above the with-stores limit speed and damping g of at least 0.03 (exit 1 on a failure). The others are reported
`UNTESTED` or `INCOMPLETE`; they do not change the exit code, so read the summary. This is the equivalent-airspeed ratio only;
use `mil-flutter` for constant Mach and constant altitude over an envelope.

The number of configurations grows as the product of the station choices. The limit is 5000 (`--max`, at most 100000). Above
it, ALDER refuses. `scope = "symmetric-plus-one"` lists only the symmetric loadings and those that differ on one side of one
station pair; the output says it does **not** cover all combinations.

### What stays outside ALDER (MIL-A-8870C(AS))

ALDER is a workflow tool, not a solver. You bring these results from your own analyses and tests:

- **Flutter solution** (3.1.1, 4.2.1.1): needs unsteady compressible aerodynamics and calculated or measured modes.
- **Transonic aeroelasticity** (3.2.1.5): shock-induced phenomena need transonic CFD or wind-tunnel models.
- **Panel flutter** (3.2.1.4, 4.2.1.1.9): needs local supersonic flow and panel in-plane stress; see AFFDL TR-67-140.
- **Whirl flutter** (3.2.1.7, 4.2.1.1.10): needs propeller or rotor, mount and drive dynamics.
- **Aeroservoelastic analysis** (3.1.1.1): needs the flight control laws; `mil-check` compares margins you computed.
- **Vibroacoustic environment** (4.2.2.1): pressure levels and vibration spectra are your predictions or measurements.

### MIL-A-8870C(AS) and MIL-A-8866C(AS): record and check only

    alder mil-check --vflutter 120 --vl 100 --g 0.04 --surface all-movable --freeplay-deg 0.03 \
        --service-life 6000 --analysis-life 24000 --test-life 12000

ALDER does not compute flutter, divergence or fatigue. `alder mil-check` compares numbers you obtained elsewhere with
the limits of the Navy (AS) versions, each with its clause (values read from the page images): airspeed margin of at
least 15 percent over VL and damping g of at least 0.03 (8870C 3.1.1); gain margin 6 dB and phase margin 60 degrees
(3.1.1.1); total freeplay by surface kind (3.2.1.1.4); and, for fatigue, no defects within 4 service lives by analysis and
2 by full-scale test (8866C 3.3.2). The service life itself is set by the contracting activity (8866C 3.2). The command
exits 1 when any item fails. Check the limits against your program specification.

### MIL-A-8866C(AS) fatigue usage spectrum (`alder mil-spectrum`)

    alder mil-spectrum --landings 2000 --type cb-bc --vpa-kn 120 --taxi-runs 1500 --catapults 600 \
        --arrestments 800 --touch-and-go 300 --gag-cycles 1800 \
        --life-hours 6000 --exceedance examples/mil/maneuver_exceedance_SYNTHETIC.csv \
        --flight-hours 2 --sequence-csv seq.csv --vh-fraction 0.05

ALDER does not predict fatigue life. This command builds the **repeated-load counts** the specification asks the analysis
and test to use, per service life, with the 4-life (analysis) and 2-life (test) multiples of 3.3.2 beside each:

- **3.7.2.1, Table I** sinking-speed distribution per 1000 landings. Non-flared landings (carrier, FCLP, non-flared field) are
  `Vv` and `Vv +- k sigma` for k = 0.31 to 3.10; each `+-` frequency applies to each side (the column sums to 1000). Give `Vv`
  and sigma, or `--type` and `--vpa-kn` for the MIL-A-8863C Table I values. Flared field landings use the 10 to 1 ft/s column.
  The rows the table marks with an asterisk carry drift-landing loads (note 2). A negative `Vv - k sigma` is counted as zero sink.
  `--type flared` always uses the flared column (no `--vpa-kn` needed), as does `landing_type = "flared"` in `mil-test`.
- **3.7.3, Table II** runway-roughness vertical load factors (`1 +- 0.05` to `1 +- 0.75`) per 1000 landings. The table does not say
  whether a count is per sign, so ALDER reports cycles at that amplitude.
- **3.7.3** per taxi run: 2 hard braking, 5 medium braking, 5 turns at 0.4 W, 1 pivot per three runs. **3.7.1** per catapult
  take-off: 2 buffing cycles, tensioning, off-centre release (half right, half left, spotting eccentricity
  half that from the MIL-L-22589 criteria), 10 % at the upper 90-90 tow force.
  **3.7.2.2** arrestments: horizontal component of the hook force at limit load and side 0.6 W for 90 %, at the upper 90-90 force and side 1.0 W for 10 %. **3.7.4** sudden
  extension and extension/retraction cycles. **3.8** pressurization: 20,000 cycles with `--transport`, otherwise twice the landings.
- **3.5 maneuvers**: the contracting activity sets the exceedances, so you supply a CSV of load factor and exceedances per 1000
  flight hours. ALDER turns it into occurrences per band (differences of the exceedance counts), loads each band at its
  **upper** edge (conservative), and with `--sequence-csv` deals the events at random into flights with `--seed` (default 1),
  as 3.3.1 asks for random order consistent with flight-by-flight operation. The band rule and the random dealing are ALDER
  choices, not from the specification. Exceedances must fall as load factor rises.
- **3.6** `--vh-fraction` checks the 4 percent of life at VH at sea level (exit 1 if short).

The result is a usage spectrum, not a life: feed it to your fatigue analysis (MIL-A-8868 is not in ALDER; the
fatigue test programme of MIL-A-8867 is `alder mil-test`, below; crack growth of an assumed flaw is `alder mil-crack`, below). Gust spectra from turbulence PSD (3.6), catapult and arrestment load magnitudes (MIL-A-8863, MIL-STD-2066), the
load-sequence effects and truncation (3.3.1) are not computed. Example numbers are SYNTHETIC.

### MIL-A-8866C(AS) damage tolerance: crack growth (`alder mil-crack`)

    alder mil-crack examples/mil/crack_case_SYNTHETIC.toml examples/mil/crack_spectrum_SYNTHETIC.csv --csv inspection.csv

A linear elastic crack growth **estimate** for metals (3.4.1, 3.4.2.1; read from the page images, printed pp. 4 and 5).
Every material value and the geometry factor are yours; the example files are SYNTHETIC and must not be used as data.

**The requirement.** Crack growth shall not let initial flaws reach critical size at the residual strength requirement load
within one lifetime; the initial flaw is "0.010 inches minimum in metals, and at failure not smaller than 0.25 inches
(surface length)". ALDER reads the last sentence as two floors: the assumed initial flaw is at least 0.010 in, and the
critical flaw at failure must be at least 0.25 in long on the surface. A design whose critical surface length is smaller
does not pass. The sentence does not say which dimension the 0.010 in is; ALDER applies it to the growth dimension `a`
(surface flaw depth, half length of a two-tip through crack), the larger flaw of the two readings. Check this reading with
your acquiring activity.

**Spectrum.** A CSV of one lifetime, applied in the order given and repeated: the header `min_mpa,max_mpa,cycles` or
`min_ksi,max_ksi,cycles` states the unit; `#` lines are comments. Instead of it,
`--sequence seq.csv --stress-per-g-mpa 30 [--ground-stress-mpa -20]` (or `-ksi`) takes the maneuver sequence written by
`alder mil-spectrum --sequence-csv`: stress proportional to load factor, one cycle from 1 g per event and, with a ground
stress, one ground-air-ground cycle per flight from the ground stress to the flight peak. These are ALDER assumptions, and
the sequence holds **maneuvers only**: gust, landing and ground loads are not in it, so a result from it is not for the full usage.

**Case file** (TOML). `[material]`: `name`, `source` (required: where the data come from), `k_unit` with `growth_unit`
(`MPa*sqrt(m)` with `m/cycle` or `mm/cycle`; `ksi*sqrt(in)` with `in/cycle`), `law` (`paris`, `walker`, `forman`), `c`,
`m`, `gamma` (Walker), `forman_kc` (Forman, default the toughness), `threshold_dk` (optional) with `threshold_r` (the stress
ratio it was measured at, default 0), `toughness_kc`,
`yield_mpa` or `yield_ksi`. `[crack]`: `type` (`surface`, `through` with two tips, `edge` with one), `a_over_c` (surface),
`initial_flaw_mm` or `_in` (default 0.010 in), `thickness_mm` or `_in` (optional), `residual_stress_mpa` or `_ksi`, and
`beta` (constant) or `[crack.beta_table]` with `a_mm` or `a_in` and `beta`.

**Model.** `K = beta(a) sigma sqrt(pi a)`. Paris `C dK^m`, Walker `C (dK / (1-R)^(1-gamma))^m`, Forman
`C dK^m / ((1-R) Kc - dK)`. For `R < 0` only the tensile part counts; no growth at or below the threshold. Above
`threshold_r` the threshold is `threshold_dk (1-R) / (1-threshold_r)`, the estimate of DOT/FAA/CT-93/69 equation (3-10)
for ratios not measured; at and below it the given value holds. Fourth-order Runge-Kutta in cycles with the crack growing at most 0.2 percent per step, checked against the
closed-form Paris solution. The critical size is where `K` at the residual strength stress reaches the toughness; a
spectrum stress that fractures the crack earlier ends the life there.

**Result.** Life in lifetimes (up to `--max-lifetimes`, default 20), the critical size and its surface length, PASS or FAIL
for each of the two criteria (exit 1 on FAIL), and with `--csv` the size-against-life table for inspection planning
(ALDER does not set inspection intervals). With a thickness it also says plane strain (`B >= 2.5 (Kc/Fty)^2`), plane
stress (`B <= (Kc/Fty)^2 / pi`) or mixed, a textbook indicator for the identification 3.4.2.1 asks for. A surface flaw
that breaks through the thickness within one lifetime does not pass (NOT SHOWN), because ALDER does not continue it as a through crack: run it
again as one. No extrapolation of the `beta` table.

**Not modelled:** load interaction (overload retardation, underload acceleration), sustained-load and environmental growth,
net-section yielding, `beta` from `a/c` (give `beta` including the shape and free-surface factors; `a/c` is held constant
and used only for the surface length), crack shape change, and the statistical basis of the toughness (yours, ASTM E399).
**Composites (3.4.2.2)** are shown by test (damage up to clearly visible: ultimate load and no growth for one service
lifetime); ALDER computes nothing for them.

### MIL-A-8865B(AS) miscellaneous loads: `alder mil-misc`

```
alder mil-misc <input.toml> [--json <path>]
```

Start from `examples/mil/misc_loads_SYNTHETIC.toml`; give only the sections that apply. All inputs are SI. Every value
was read from the page images of the Navy specification (20 May 1987). As 3.1 says, the loads of 3.2 to 3.4 are
**ultimate** and the rest are **limit**, except the receptacle and slipway loads, which 3.8.2 states as ultimate.

| Clause | Input | What you get |
| --- | --- | --- |
| 3.2.1 crash | `seat_row`, `[[crash_items]]` | Table I longitudinal factor (40/40, 20/20 or 20/10 by airplane and seat), forward and at 20 degrees azimuth, and half of it downward. A fuel tank adds half of the internal fuel. A seat specification factor can replace Table I. |
| 3.2.2 litters | `litters` | 8 g forward, 1.5 g right and left, 4.5 g down, 2 g up on 250 lb |
| 3.3 assisted takeoff | `[[assisted_takeoff]]` | 2.5 x rated thrust forward; 3 W down, 1.5 W up and sideways |
| 3.4 ditching | `[ditching]` | Table II water pressures by fuselage station, the load on each cover, and adjacent areas loaded together |
| 3.5 floors | `n_z`, `[[floors]]` | 75, 100 or 300 n_z psf, with the weight and balance limit if you give it |
| 3.6 control system | `[pilot_controls]` | Table III pilot loads, 75 % per station for dual controls, the crank and lever formula `(1 + R) / 3 x 50` lb (50 to 150 lb) |
| 3.7 tail to wind | `[[tail_to_wind]]` | hinge moment `H = 16.5 c S` for a 70 knot tail wind, the surface load of the triangular pressure and the Table IV conditions |
| 3.8 refuelling | `[refuelling]` | probe loads, tanker hose load, slipway and receptacle ultimate loads |
| 3.9 stores | `external_stores` | 1.5 g on a 180 lb man |
| 3.10 drag parachute | `[parachute]` | steady, 15 degree, shock (1.1 x) and gust cases at V_LF and 1.3 V_SF |

**Estimates.** The probe impact force (from your mast stiffness), the probe gust load (from your normal-force slope) and
the parachute drag (from your Cd S) are ALDER's simple models, labelled as estimates. The 3.10.3 gust is printed as
**2 ft/s EAS**; that is unusually small, so check what your program uses. The 160 degree tanker cone is read as the full
angle. MIL-A-8865B gives no lateral crash factor of its own.

### MIL-A-8860B(AS) general requirements: `alder mil-general`

```
alder mil-general <input.toml> [--json <path>]
```

Start from `examples/mil/general_SYNTHETIC.toml`. From your weight items it gives the design gross weights of 6.3.2
(minimum flying, basic flight, maximum, carrier landing, landplane landing, maximum landing, hoisting), which the other
MIL commands take as inputs. With `[limit_speed]` it gives the landing and takeoff limit speed of 6.3.3.8 (the highest of
1.2 times the fastest speed below 200 ft, 1.2 times the best climb speed and 1.75 V_S). It states the 1.5 ultimate factor
(3.1.3) and checks casting margins (at least 0.33 with "A" values, 3.2.1.1), composite allowables (85 % of the lesser
of average and B value, 3.2.1) and single-failure strength (3.1.10, ALDER's reading: at least 1.0 times limit load).
It exits with status 1 if a check fails.

### MIL-A-8867C(AS) ground tests (`alder mil-test`)

MIL-A-8867C(AS) (10 June 1987) with Amendment 1 (25 March 1993) sets the laboratory tests that prove the structure.
`alder mil-test <program.toml> [--json <out.json>] [--csv <matrix.csv>]` turns your program inputs into the test
programme and checks the results you enter. See `examples/mil/ground_tests_SYNTHETIC.toml`. Exit 1 means a check
failed or the input is wrong.

| Clause | What you get |
| --- | --- |
| 3.4.1 Tables I to IX | static test matrix for the features you declare, with the magnitude of each load (failing, design ultimate, ultimate, max design, limit); features you did not declare are listed |
| 3.3.4.4 | load steps: not above 20 % of limit load up to limit, not above 10 % to ultimate, with check points at 115 % and 150 % |
| 3.3.6.6, 3.3.6.3, 3.3.4.5.1 Figure 2 | pass or fail of the load sustained and the first permanent set; composite strain at 150 % and required failure load `150 % x RT failure strain / environmental allowable` |
| 3.4.3, 3.6.2, 3.7.1.12 | control system proof (design limit), cabin proof (1.33 x maximum operating pressure), cabin static (2.0 x maximum relief pressure) and repeated pressure |
| 3.5 Table X, 3.3.4.7, 3.5.2, 3.5.3 | drop test matrix, sinking speeds from 80 % to 100 % in steps not above 0.5 ft/s, wheel pre-rotation speed, strut recovery and servicing limits, deck obstructions |
| 3.7.1, 3.7.1.6.1, 3.7.1.7 | test hours at scatter factors 2 and 4, inspections every 250 h and 1000 h, nose gear catapult block, empennage dynamic fatigue, two-lifetime and termination checks, teardown |
| 3.7.1.11.1 | 2000 h integral tank leakage qualification, no scatter factor |
| 3.7.1.14, Table XI | repeated landings: at least 1000 drops (1500 for VS, VC, VE) over the most severe 500 landings of a life, fixture landings for the rest of the spectrum, attitude split, gear cycles |
| 3.3.1 | test order and the latest completion date, 30 days before a release |

Loads are **limit** loads except for landing conditions, which have no limit-and-ultimate pair (6.5.3): their "max
design" loads are used as given. Ultimate is your factor times limit (6.5.4, usually 1.5). The specification prints no
loads, pressures, speeds or lives of its own; they are all inputs.

ALDER's readings, printed with the result:

- Only the most critical of Tables IVa to IVd, and of IXa and IXb, goes to failure, and II.f goes only to design
  ultimate when the wing is more critical for II.a. "More critical" is the smaller margin of safety that you give;
  tests with equal margins both go to failure.
  Tables IVc and IVd print their own letter in the list, taken as printing errors.
- Which test is a flight condition (3.3.1b) is ALDER's split; `flight = true` or `false` overrides it.
- Table I.e names a 2.0 W drag load with magnitude design ultimate and does not say whether 2.0 W already holds the
  factor, so ALDER does not apply one to it.
- The scatter factor 2 of 3.7.1 is applied to all repeated landings; 3.7.1.14.2 does not repeat it.

Not computed: design development and pre-production tests (3.2), environment profiles (3.3.4.5), deformation load
(3.3.6.1, observed against MIL-A-8860B 3.1.4), overpressure and gust response, fuel tank sealing and wind tunnel tests (3.4.2, 3.6.1, 3.6.3),
the multivariate drop envelope, and the loads of the repeated-load tests (MIL-A-8866, see `alder mil-spectrum`).
Amendment 1 deletes the structural dynamic (3.8) and dynamic fatigue (3.9) tests in favour of MIL-A-8870C 4.3.

### MIL-A-8861B(AS) rolling cases (3.3.1)

    alder roll aircraft.toml --mil-class VF

Needs `cert_basis = "none"` (on a Part 23 or 25 basis `alder roll` refuses `--mil-class`).
Uses the same strip model as 25.349(a) and needs `[aileron]`. The cases are at the speed of point A, VC and VD (the limit
speed), load factors 0.8 and 1.0 times the positive limit factor (3.3.1.1), 1.0 (3.3.1.2) and, for classes VF, VA and VT,
-1.0. Full lateral control is `max_deflection_va_deg`, when given, from `speeds.va_eas_ms` (the point A speed when not
given) up, and the stop below that speed or everywhere without it: the contract has no deflection for the 60 lb force of
3.3.1 at each speed. Automated flight control systems must use full authority, so leave `max_deflection_va_deg` out.

For each speed and load factor three instants are listed:

| Instant | Lateral control | Roll rate | Airloads on the wing |
| --- | --- | --- | --- |
| initiation | full | zero | aileron |
| steady roll | full, or less to hold 270 deg/s | steady, at most 270 deg/s | aileron minus roll damping |
| check of the roll | full, the other way | still the steady rate | aileron **plus** roll damping |

The check is often the largest, well above the steady roll. ALDER reads "checked by application of the maximum available
displacement" as full control the other way, taken as a step (the 0.1 s stick or 0.3 s wheel application is not stepped
through, which bounds the loads of this model) while the airplane still rolls at its steady rate. At initiation and check
the rolling moment is reacted by the roll inertia (`[directional] ixx_kgm2`, else the mass items), which relieves the wing
root and gives the vertical load factor increment of engines and masses off the centreline. A roll inertia that is too
small is warned: the accelerations are then far too large. The airload increments are also listed without inertia relief,
with the bending at the aileron's inboard station. When the two wings carry different point masses, initiation and check
are run with the aileron down on each side (the steady-roll table lists the right wing only).

When `speeds.vf_eas_ms` is set the 3.3.2 landing-approach roll is added at VF with n = 1.0, with the same three instants
(the roll need not pass 90 degrees of bank, but the steady rate is assumed reached). It uses the clean wing's strips and
the point A loads scaled to VF, so flap airloads are not modelled.

All of it is an estimate: rigid wing, no yawing effects (zero sideslip is assumed held, 3.3.1b), no pitch coupling, and no
combined pitch and roll inputs (3.3.1.3) or demonstration manoeuvres (3.3.1.4). The symmetric part is the wing's point A
case scaled linearly, as for 25.349(a).

### MIL-A-8861B(AS) sideslip and yawing (3.3.3)

    alder yaw aircraft.toml --mil-class VF

Vertical-tail side force from the same rudder model as 25.351 (needs `[rudder]` and `speeds.va_eas_ms`), with n = 1 and
no bank. The clause's VH is your VC and its limit speed VL is your VD. Cases:

| Clause | Pedal force | Speed |
| --- | --- | --- |
| 3.3.3.1 steady sideslip | 300 lb | VA and VD |
| 3.3.3.2 low-speed rudder kick | 300 lb | the largest of VA, 0.6 VC and VF (`vf_eas_ms`) |
| 3.3.3.3 high-speed rudder kick | 180 lb | VC; also VD for classes VF, VA and VT |
| 3.3.3.4 reversed rudder (VF, VA, VT) | 180 lb | VC |

The 300 lb deflection is `deflection_va_deg`; in the steady sideslip at VD it is no more than 1.5 times
`deflection_vc_deg` (hinge moment taken as proportional to deflection). The 180 lb deflection is `deflection_vc_deg` (a
200 lb value, so slightly high). Without `deflection_vc_deg` the faster cases take the deflection of the slower speed or
the stop, which is an upper bound and can be much larger than the pedal force allows. Each rudder kick includes the
clause's recovery: the rudder returned to neutral at the steady sideslip. The 0.2 s control application and recovery are
treated as sudden, which is conservative. The result is an estimate. Flap effects on the fin in the take-off and landing
configurations, the one-engine-out cases (3.3.3.5, 3.3.3.6) and the inertia reaction are not modelled.

### MIL-A-8861B(AS) accelerated pitch manoeuvre (3.2.2)

    alder pitch aircraft.toml --mil-class VT

`pitch --mil-class` and `yaw --mil-class` also work on a contract with a Part 23 or 25 basis. They then print the
military cases only, without the civil ultimate values.

ALDER has no flight-dynamics model, so this is an **estimate** from the linear short-period model (angle of attack and
pitch rate at constant speed, started from trim). It needs `[pitch_control]`, which you fill from your stability and
control data: `max_deflection_deg` (the stops), `cm_delta_per_rad` (positive for the nose-up command), `cm_alpha_per_rad`
(negative), `cm_q_per_rad` (negative, per `q c / 2V`) and, optionally, `cl_alpha_per_rad` and `cl_delta_per_rad`. The pitch
inertia is `longitudinal.iyy_kgm2` or summed from the mass items (an under-estimate, with a warning).

The control movements are those of Figure 3 with `t1` from Table I. No shape passes the target load factor: the
clause asks for a deflection and a hold "just sufficient" (3.2.2b and c).

- (a) The triangle with the deflection that just reaches the load factor, or, when that exceeds the stops, the ramp
  with the stop deflection held for the least time `t2`.
- (b) The ramp held for `t3`: the least `t3` for which a deflection within the stops reaches the load factor within
  `2 t1 + t3`. That is the largest such deflection and the fastest movement; often `t3 = 0`, the same as (a).
- (c) The ramp that runs through minus half the peak and reaches the load factor at that moment. An airplane that
  follows the control quickly reaches its largest load factor **before** the control gets to minus half, and then no
  `t4` and deflection satisfy the clause without passing the target on the way. ALDER then uses the deflection that
  reaches the target, with the least `t4`, and prints **yes, before -d/2**.

The cases follow Figure 2 (3.2.2, printed p. 11): VA at the positive limit (point A), VD (the limit speed VL) at the
positive limit (B) and at the Table I column 4 factor (C), VC (VH) at the negative limit (D) and at the positive limit
(on line AB), for every loading condition (clause 3.2.2c names the maximum-aft CG only). The negative stall corner
(point E) is not flown. The table gives the deflection, the hold time, the load factor reached, the
peak pitch acceleration and `Iyy q'` as a force at the tail arm (only the inertia part; add the balancing load).
"NO (stops)" means the stops cannot reach the load factor in the model. The deflection is the surface deflection:
pilot force and the control system are not modelled, nor 3.2.2e augmented controls. 3.2.2.2 (DLC and thrust
vectoring) is `alder mil-translate`, below.

Two more tables follow. **3.2.2d recovery**: from the moment of the largest load factor of each 3.2.2a case the opposite stop is
applied in 0.2 s (the clause says abrupt and gives no time); the table gives the load factor at the far end (capped at
`K CN_max` when `[aero]` is given, because the linear model has no stall) and the peak pitch acceleration. **3.2.2.1 speed
of point A** (needs `[aero]`): `V_e` by (a) `sqrt(2 n W / (rho0 S K CN_max))` with K of Figure 2 (1.25 to M 0.6) and CN_max taken as
`cl_max_clean`, and by (b) the least speed at which the stop applied in 0.5 s reaches the limit load factor in the model, with the same
stall cap. The clause says V_e is either speed; the table puts both next to your `va_eas_ms`.

### MIL-A-8861B(AS) vertical translation (3.2.2.2): `alder mil-translate`

    alder mil-translate aircraft.toml --mil-class VF --dlc-dcl 0.3 --dlc-dcl-down -0.2 --dlc-x-m 6.0 \
        --tvc-n 20000 --tvc-x-m 9.0

The clause (printed p. 14) asks for strength under an abrupt application of direct lift control (DLC) or vertical thrust
vectoring (TVC) "at load factor up to design, within 0.5 seconds at all speeds up to VH". It gives no method, so this is an
**estimate**. You give the DLC lift coefficient increment (`--dlc-dcl`, `--dlc-dcl-down` negative) and station
(`--dlc-x-m`), and/or the TVC vertical thrust (`--tvc-n`, `--tvc-down-n` negative) and station (`--tvc-x-m`), x aft in the
contract axes; `--ramp-s` is the application time (default and largest 0.5 s). It needs a horizontal tail and uses the class
limit factors (and `--mil-basic-kg`) as `alder pitch` does.

For VS1, VA and VH (the contract VC) and every loading condition ALDER gives: the control force (`qbar S dCL`, or your
thrust); the pitching moment about the CG; the incremental tail load `F (x_cg - x_c) / (x_t - x_cg)` that holds the pitch
attitude (add it to the 1 g balancing load); the incremental load factor instantaneously (`(F + F_tail) / W`, an upper
bound) and at the end of the ramp with the airplane free to heave (`dn tau/t_r (1 - exp(-t_r/tau))`,
`tau = m V / (qbar S CL_alpha)`; `CL_alpha` from `[pitch_control]` or the Helmbold estimate); and `n = 1 + dn` capped at the
design limit factor. Forces are **not** reduced when `n` is capped. A case whose lift lies beyond `K CN_max` (with `[aero]`)
is flagged.

Assumptions: the manoeuvre starts from 1 g level flight; "at load factor up to design" is read as a limit on the load
factor reached (not as a set of starting load factors); the tail holds the attitude instantly. Not modelled: pitch response,
the pitch moment of the heave-induced lift, thrust vectoring axial force, control system dynamics, flexibility, and the
wing and fuselage distribution of these loads.

### MIL-A-8861B(AS) engine-out cases (3.3.3.5, 3.3.3.6)

    alder oei aircraft.toml --mil-class VP

For each propulsor off the centreline the lost thrust times its lateral position is the yawing moment. The lost thrust is the
larger of `thrust_n` (or 0.8 P / V from `power_w` for a propeller) and `max_continuous_thrust_n`. The table gives the vertical-tail force: with the rudder holding the heading
at n = max(2.25, 0.5 n_z) (3.3.3.5); with the rudder neutral until the maximum sideslip (3.3.3.6a); and with the 300 lb
restoring deflection (`deflection_va_deg`) added at that moment (3.3.3.6b). Sideslip per unit yawing moment follows from your
`[rudder]` data (`sideslip_per_deflection`, rudder slope) and the fin arm. The cases are run at VA and VC, and at VMC when
`speeds.vmc_eas_ms` is given below VA: the clauses start at the one-engine-out minimum take-off speed, and a propeller's
lost thrust is largest at the lowest speed (without VMC, power-only engines give a warning). 3.3.3.6 gives the other engines
normal-rated power, and take-off power at speeds up to V_SL, the stalling speed in the landing configuration
(`vs0_eas_ms`; MIL-A-8860B 6.3.3.12). The contract has one rating, so `thrust_n` / `power_w` is taken as the take-off
rating and used at every speed, which is conservative above V_SL; if it is the maximum continuous value, the loads up to
V_SL are too low. A warning says when VMC is not above `vs0_eas_ms`. The result is an estimate: windmilling drag and
slipstream, automatic feathering and reverse thrust, the rolling moment and the other restoring start times between the failure and the
maximum sideslip are not modelled. The wing loads of the pull-out lie inside the Table I envelope and are not repeated.

### MIL-A-8861B(AS) spins (3.4)

    alder spin aircraft.toml --mil-class VT --engines fuselage

Table II gives, for the steep spins (rows 1 to 4, pitch velocity of either sign) and the flat spins (rows 5 to 8), the roll,
pitch and yaw velocities and the load factor. The yaw velocity is 5.0 rad/s for fuselage-mounted engines (VA, VF, VT), 3.5 for
wing-mounted engines and 2.0 for VU and VO. `--engines` sets the mounting; by default engines farther from the centreline than
half the fuselage width count as wing-mounted. For each mass item ALDER computes the attachment load
`m (n g z + w x (w x d))` for every row and reports the governing one. Only the **inertia values** are computed. The clause
asks for net loads, airloads plus inertia, or limits from spin data approved by the acquiring activity: ALDER has no spin
aerodynamics, so add your own airloads. The sign of the yaw velocity (right spin positive) is ALDER's reading, because the table prints the
magnitude once. Classes VS, VW, VR and VP have no spin requirement and are refused.

Seaplanes and amphibians: [water loads](water-loads.md) (`alder water`, 23.521-23.537 and 25.521-25.537).
