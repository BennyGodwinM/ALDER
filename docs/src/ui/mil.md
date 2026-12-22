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
| Loads | Vertical translation | `#/mil/translate` | `alder mil-translate` |
| Fatigue | Fatigue spectrum | `#/mil/spectrum` | `alder mil-spectrum` |
| Fatigue | Crack growth | `#/mil/crack` | `alder mil-crack` |
| Flutter & vibration | Flutter boundary | `#/mil/flutter` | `alder mil-flutter` |
| Flutter & vibration | Balance weights | `#/mil/balance` | `alder mil-balance` |
| Flutter & vibration | Divergence | `#/mil/divergence` | `alder mil-divergence` |
| Flutter & vibration | Store carriage | `#/mil/stores` | `alder mil-stores` |
| Flutter & vibration | Exposure times | `#/mil/exposure` | `alder mil-exposure` |
| Flutter & vibration | Sonic fatigue | `#/mil/sonic` | `alder mil-sonic` |
| Records | Record checks | `#/mil/check` | `alder mil-check` |
| Records | JSSG-2006 | `#/mil/jssg` | `alder jssg` |

- Each box is one flag of the command, or one of its input files. A blank optional box skips the cases that need it, and a note under the results says which.
- **Ground handling**, **Gear & carrier**, **Field roughness** and **Vertical translation** use the open project. The first three need a `[gear]` section; the example `light_twin_gear_far23.toml` has one. The other tools need no project.
- For a file input, choose a file or paste its text. **Load example** fills in the SYNTHETIC example (made-up numbers, from `examples/mil` and `examples/jssg`). A file too long to show in the box (a long maneuver sequence) is still used.
- **Crack growth** takes a stress spectrum or a maneuver sequence with a stress per g, not both. To go from a sequence example to your own, load the flight sequence CSV of **Fatigue spectrum** (up to 16 MB). The screen does not start a run of more than 50 million spectrum rows times lifetimes; ask for fewer lifetimes or use the command line.
- **Store carriage** shows at most 500 configurations, those with results first. **Download all configurations CSV** has every one, in the listing's order; its ids are what your results file names.
- **Exposure times** takes one flight condition per line, as `name=hours` (one `--condition` each).
- Pass, fail, incomplete and not shown are written in the result tables where the command reports them.
- Every table has **Download CSV**. The file holds the unrounded values: forces in newtons where the screen shows kN, and margins as fractions where it shows percent.
- The fatigue spectrum also offers the `--json` record and, if you ask for it, the flight-by-flight sequence CSV. JSSG-2006 offers its `--json` record, and crack growth the inspection data of `--csv` (size against life).

The limits of each method are the same as on the command line and are listed with the results. ALDER computes no flutter and no fatigue life; crack growth, divergence, sonic fatigue and vertical translation are estimates from your data.
