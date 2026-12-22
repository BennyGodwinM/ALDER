# MIL screen

The **MIL** tab of [`alder ui`](../ui.md) runs the MIL-A-886x and JSSG-2006 commands, with the same numbers as the command line. It is in the desktop app and in the [browser version](../web.md). Pick a tool from the list on the right (on a tablet, the list is above the form).

![MIL screen, gear and carrier loads](../images/ui-mil-desktop.png)

| Group | Tool | Route | Command |
| --- | --- | --- | --- |
| Loads | Ground handling | `#/mil/ground` | `alder mil-ground` |
| Loads | Gear & carrier | `#/mil/gear` | `alder mil-gear` |
| Loads | Field roughness | `#/mil/field` | `alder mil-field` |
| Loads | Sink speed | `#/mil/landing` | `alder mil-landing` |
| Loads | Supplementary | `#/mil/supplement` | `alder mil-supplement` |
| Fatigue & flutter | Fatigue spectrum | `#/mil/spectrum` | `alder mil-spectrum` |
| Fatigue & flutter | Flutter boundary | `#/mil/flutter` | `alder mil-flutter` |
| Fatigue & flutter | Balance weights | `#/mil/balance` | `alder mil-balance` |
| Fatigue & flutter | Record checks | `#/mil/check` | `alder mil-check` |
| Program | JSSG-2006 | `#/mil/jssg` | `alder jssg` |

- Each box is one flag of the command. A blank optional box skips the cases that need it, and a note under the results says which.
- **Ground handling**, **Gear & carrier** and **Field roughness** use the open project. It needs a `[gear]` section; the example `light_twin_gear_far23.toml` has one. The other tools need no project.
- For the flutter envelope, the maneuver exceedance table and the JSSG-2006 program file, choose a file or paste its text. **Load example** fills in the SYNTHETIC example (made-up numbers, from `examples/mil` and `examples/jssg`).
- Every table has **Download CSV**. The file holds the unrounded values: forces in newtons where the screen shows kN, and margins as fractions where it shows percent.
- The fatigue spectrum also offers the `--json` record and, if you ask for it, the flight-by-flight sequence CSV. JSSG-2006 offers its `--json` record.

The limits of each method are the same as on the command line and are listed with the results. ALDER computes no flutter and no fatigue life.
