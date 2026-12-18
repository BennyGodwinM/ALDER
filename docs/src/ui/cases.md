# Load cases screen

Open it from the **Load cases** tab of `alder ui <contract.toml>`. It lists the wing root load cases ALDER computes for the project, the clause each one comes from, and the cases that govern each root quantity.

![Load cases, dark](../images/ui-cases-dark.png)

## What you see

- **Cases table.** One row per case: label (mass condition / V-n point), load factor n, equivalent airspeed, mass condition, the root quantities the case governs, and the regulation clause. By default only the governing cases show (marked with an orange bar); *Show all* lists every case. Select a row, or press Enter on it, to see its shear, bending moment and torsion in the detail panel.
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

With `cert_basis = "none"` no regulation supplies the limit load factors, so the screen asks for them: positive and negative n (required), n at VD on the negative side, and the derived gust velocities at VC and VD (optional). A bad entry is explained next to its field and focus moves to the first one. The values are kept for the browser session, **Change limits** reopens the form, and the cases are labelled *user-defined* instead of citing a clause. It is the same computation as `alder loads <contract> --n-pos N --n-neg N`.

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
| Landing gear | Ground reactions per gear leg and case | `alder ground` |
| Engine mounts | Torque, side loads and gyroscopic moments | `alder engine` |
| Components | Each wing root component's share of the governing cases | `alder loads` (per-component breakdown) |

Every row carries its clause. A scope that needs a section the contract lacks (for example `[fuselage]`) shows the problem and the fix instead of an empty table. Limit loads, as computed by `alder-core`; nothing is sample data.

![Fuselage scope](../images/ui-cases-fuselage.png)

![Controls scope](../images/ui-cases-controls.png)
