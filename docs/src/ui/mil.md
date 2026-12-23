# MIL screen

The **MIL** tab of [`alder ui`](../ui.md) runs the MIL-A-886x and JSSG-2006 commands, with the same numbers as the command line. It is in the desktop app and in the [browser version](../web.md). Pick a tool from the list on the right (on a tablet, the list is above the form).

![MIL screen, gear and carrier loads](../images/ui-mil-desktop.png)

The list on the right has every MIL-A-886x command, JSSG-2006 and the record checks, in four groups. A tool's page is `#/mil/` plus the command without `mil-`, for example `#/mil/hoist` for `alder mil-hoist` (`#/mil/oei`, `#/mil/spin` and `#/mil/jssg` for those three).

| Group | Tools |
| --- | --- |
| Flight and gust | Design weights (`mil-general`), gust formulas (`mil-gust`), flight conditions (`mil-flight`), design CG limits (`mil-cg`), **vertical translation**, engine-out fin loads (`oei`), spin inertia loads (`spin`), miscellaneous loads (`mil-misc`) |
| Ground and carrier | **Ground handling**, **gear and carrier**, **field roughness**, **sink speed** (`mil-landing`), **supplementary** (`mil-supplement`), landing impact conditions (`mil-multivariate`), drop test (`mil-drop`), over-rotation (`mil-bumper`), emergency hoisting (`mil-hoist`), deck reactions, ski loads, barricade straps, gear retraction, arresting hook |
| Fatigue, flutter and test | **Fatigue spectrum**, **crack growth**, **flutter boundary**, **balance weights**, **divergence**, **store carriage**, **exposure times**, **sonic fatigue**, ground test programme (`mil-test`) |
| Records | **Record checks** (`mil-check`), **JSSG-2006** (`jssg`) |

The tools in bold have their own page layout, described below. The others use the same form and results as the [Analyses screen](analyses.md). Every tool has **Add to report**: it computes the tool with what you filled in and lists it on the [Report & FEA screen](report.md), and the list on the right marks it "report". Sideslip, pitch and rolling cases to MIL-A-8861B(AS) are on the [Load cases screen](cases.md) and the [Analyses screen](analyses.md).

- Each box is one flag of the command, or one of its input files. A blank optional box skips the cases that need it, and a note under the results says which.
- **Ground handling** takes other jack points one per line, as `name=static load in newtons` (one `--jack-point` each).
- **Ground handling**, **Gear & carrier**, **Field roughness** and **Vertical translation** use the open project. The first three need a `[gear]` section; the example `light_twin_gear_far23.toml` has one. Of the other bold tools, none needs a project.
- For a file input, choose a file or paste its text. **Load example** fills in the SYNTHETIC example (made-up numbers, from `examples/mil` and `examples/jssg`). A file too long to show in the box (a long maneuver sequence) is still used.
- **Crack growth** takes a stress spectrum or a maneuver sequence with a stress per g, not both. To go from a sequence example to your own, load the flight sequence CSV of **Fatigue spectrum** (up to 16 MB). The screen does not start a run of more than 50 million spectrum rows times lifetimes; ask for fewer lifetimes or use the command line.
- **Store carriage** shows at most 500 configurations, those with results first. **Download all configurations CSV** has every one, in the listing's order; its ids are what your results file names.
- **Exposure times** takes one flight condition per line, as `name=hours` (one `--condition` each).
- Pass, fail, incomplete and not shown are written in the result tables where the command reports them.
- Every table has **Download CSV**. The file holds the unrounded values: forces in newtons where the screen shows kN, and margins as fractions where it shows percent.
- The fatigue spectrum also offers the `--json` record and, if you ask for it, the flight-by-flight sequence CSV. JSSG-2006 offers its `--json` record, and crack growth the inspection data of `--csv` (size against life).

The limits of each method are the same as on the command line and are listed with the results. ALDER computes no flutter and no fatigue life; crack growth, divergence, sonic fatigue and vertical translation are estimates from your data.
