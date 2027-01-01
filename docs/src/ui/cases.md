# Load cases screen

Open it from the **Load cases** tab of `alder ui <contract.toml>`. It lists the wing root load cases ALDER computes for the project, the clause each one comes from, and the cases that govern each root quantity.

![Load cases, dark](../images/ui-cases-dark.png)

## What you see

- **Cases table.** One row per case: label (mass condition / V-n point), load factor n, equivalent airspeed, mass condition, the root quantities the case governs, and the regulation clause. By default only the governing cases show (marked with an orange bar); *Show all* lists every case. Select a row, or press Enter on it, to see its shear, bending moment and torsion in the detail panel. Where point masses differ between the wings, a case has a second row marked `(left wing)` with the left wing's loads; the case count counts it once.
- **Critical-case table.** The largest and smallest limit shear, bending moment and torsion at the wing root, each with the case that produces it. Ultimate loads are the limit values times the ultimate factor shown below the table.
- **Other cases.** Ground, tail, engine mount, control surface, fuselage (and, for Part 25, dynamic gust) cases are computed by their own commands. The screen names each command. They are not part of the wing root run.
- **Warnings.** Input warnings (for example an estimated `cm_ac`, or a cert amendment that defers to a consensus standard) appear above the table.

![Load cases, light](../images/ui-cases-light.png)

The values are the same numbers `alder loads` prints: the screen calls `alder-core` on the project file each time it opens. Nothing on it is sample data.

## States

- **Loading:** "Loading load cases…".
- **Empty:** no project is open, or the V-n diagram has no governing points. The text says how to open a project.
- **Error:** the contract cannot be read or fails validation. Each issue names the problem and the fix.
- **Populated:** the tables above.

## Projects without a certification basis

With `cert_basis = "none"` no regulation supplies the limit load factors, so the screen asks **where the limits come from**. Nothing is chosen for you.

| Choice | Inputs | Same as | Cases cite |
| --- | --- | --- | --- |
| My own values | positive and negative n (required), n at VD on the negative side, derived gust velocities at VC and VD (optional) | `alder loads <contract> --n-pos N --n-neg N` | *user-defined* |
| MIL-A-8861B(AS) Table I | airplane class (required), basic flight design gross mass in kg (blank: MTOW) | `alder loads <contract> --mil-class VU --mil-basic-kg KG` | the MIL-A-8861B(AS) clause |

The ranges are those of the flags. A bad entry is explained next to its field and focus moves to the first one. The limits used are stated above the results, with **Change limits** to reopen the form. The choice is kept for the browser session and is also used by the V-n, Spanwise, Margins and [Report](report.md) screens. Table I is the Navy (AS) version; the assumptions (VH = VC, VL = VD, gust velocities of 3.5.1, the constant n·W rule above the basic mass) are those of [`alder vn --mil-class`](../reports.md#contracts-without-a-certification-basis). Tail, control surface, landing gear and engine mount cases need a civil certification basis; those scopes say so.

![Limit load factors form](../images/ui-cases-limits.png)

![Load cases on iPad width](../images/ui-cases-ipad.png)

## Other scopes

The list on the left switches the scope (the address changes to `#/cases/<scope>`, so Back works):

| Scope | Shows | Same as |
| --- | --- | --- |
| Wing | Wing root cases and the critical-case table | `alder loads` |
| Tail surfaces | Horizontal and vertical tail cases: balancing, increment, total | `alder tail` |
| Fuselage | Flight cases (shear, bending, torsion) and emergency landing items | `alder fuselage` |
| Controls | Ground gust hinge moments and pilot forces | `alder controls` |
| Landing gear | Ground reactions per gear leg and case, and the inertia load factor n used | `alder ground [--n-inertia]` |
| Engine mounts | Torque, side loads and gyroscopic moments, condition A n and the piston torque factor | `alder engine [--cylinders]` |
| Components | Each wing root component's share of the governing cases | `alder loads` (per-component breakdown) |

Two scopes take an input. Type it, then **Compute**:

- **Landing gear, Inertia load factor n (drop test).** Blank: estimated from the gear stroke. The table note says which n was used. On a Part 23 path a value below 2.67 is raised to 2.67.
- **Engine mounts, Engine cylinders (reciprocating).** Sets the 23.361(c) piston torque factor (2 or fewer ×4, 3 ×3, 4 ×2, 5 or more ×1.33). Blank: 4 assumed, with a warning. The field shows only where the factor applies: a piston engine, on a basis other than Part 25.

Both are kept for the browser session, for the open project only, and are also on the [Analyses screen](analyses.md). They are not carried to the report.

Every row carries its clause. A scope that needs a section the contract lacks (for example `[fuselage]`) shows the problem and the fix instead of an empty table. Limit loads, as computed by `alder-core`; nothing is sample data.

![Fuselage scope](../images/ui-cases-fuselage.png)

![Controls scope](../images/ui-cases-controls.png)

## Manoeuvres

Under **Manoeuvres** the same list has one view per manoeuvre command (`#/cases/flaps`, `/roll`, `/yaw`, `/pitch`, `/oei`, `/spin`). Each calls the same `alder-core` functions as the command, with the same defaults and checks.

| View | Inputs | Same as |
| --- | --- | --- |
| Flaps | none | `alder flaps` |
| Rolling | Rules: certification basis (optional aileron span and deflection for 23.349(b)) or MIL-A-8861B(AS) (aircraft class, basic mass optional) | `alder roll`, `--aileron`, `--mil-class --mil-basic-kg` |
| Yaw (sideslip) | Aircraft class | `alder yaw --mil-class` |
| Pitch | Aircraft class, basic mass (optional) | `alder pitch --mil-class --mil-basic-kg` |
| Engine out | Aircraft class, basic mass (optional) | `alder oei --mil-class --mil-basic-kg` |
| Spin | Aircraft class, basic mass (optional), engine position (from the project, wing or fuselage) | `alder spin --mil-class --mil-basic-kg --engines` |

The Rolling view also shows the root loads balanced by roll inertia (23.347(a), 25.349) and the aileron torsion increment; on Part 25 it adds the 25.349(a)(1) maximum angular acceleration cases and the load factor increments of outboard masses.

Yaw, pitch, engine out and spin are MIL-A-8861B(AS) only. The aircraft class has no default: choose it, then **Compute**. The basic mass sets the constant n·W rule above it and is one value for the Rolling, Pitch, Engine out and Spin views; blank, Rolling takes MTOW and the others leave the rule off, as the commands do. The inputs are kept for the browser session. The MIL rolling cases need `cert_basis = "none"`; on a project with a certification basis the view says so.

Below the tables are the warnings (those of the contract check are folded together), what is not modelled, and the assumptions. A missing section (`[rudder]`, `[aileron]`, `[pitch_control]`, VF, `cl_max_landing` and so on) is shown as an error with what to add.

![Rolling view, dark](../images/ui-cases-rolling-desktop.png)
