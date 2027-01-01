# Report & FEA export

The **Report & FEA** tab writes the technical report and the finite-element load decks for the open project. It runs the same code as `alder report` and `alder fea`, so the files are identical to the command-line files.

![Report and FEA export screen](../images/ui-report-desktop.png)

## Technical report

1. Choose a format: PDF, HTML, Markdown or Excel.
2. Check the section list. It is built from the real report, so a section with no results still appears and says "Pending. Not computed" inside the report.
3. Optionally fill in **Title**, **Author** and **Date** (the `--title`, `--author` and `--date` of `alder report`). Blank means the command line default: a title from the aircraft name, and placeholders for author and date (the report never reads the clock).
4. Choose the output folder (default: `alder_out` next to the contract) and select **Generate report**.

While it works the screen shows the elapsed time. Projects with `[[flexible]]` modes run the dynamic gust and turbulence analyses, which can take a minute or more.

The screen lists each file written with its size and SHA-256 and links to it. The run manifest (`alder_report_manifest.json`) is written with the report so every number stays traceable. If some inputs are estimated or digitised, the screen says so and the report labels every result that depends on them.

The report includes every load analysis the contract supports, as `alder report` does. Runs you added on the [Analyses screen](analyses.md) are listed on this screen and written too.

## Projects without a certification basis

With `cert_basis = "none"` the report and the FEA export use the limits chosen on the [Load cases screen](cases.md#projects-without-a-certification-basis), and the report card says which: your own values or MIL-A-8861B(AS) Table I. The report states them too, as [`alder report` with the same flags](../reports.md#contracts-without-a-certification-basis) does. With nothing chosen, the report can still be written, its V-n and load sections say "Pending. Not computed", and FEA export is off. Tail loads are computed for civil certification bases only.

## FEA export

1. Choose one or more targets: Nastran BDF, Abaqus INP, ANSYS APDL, OptiStruct FEM, CalculiX INP, CSV table.
2. Choose the part (wing root on the elastic axis, horizontal tail, fuselage) and the load level (limit, or ultimate = limit × the ultimate factor). A part the contract cannot support is greyed out and the screen names what is missing.
3. Optionally add the check model (root fixed) used to verify the decks in a solver.
4. Optionally open **Numbering and mesh**: beam segments (default 10), first node id (1001) and first load set id (1), the `--segments`, `--first-node-id` and `--first-set-id` of `alder fea`, with the same ranges (segments 1 to 1000, ids 1 to 90 000 000).
5. Select **Export**.

The load set is the critical cases of the part (the count is shown). Targets marked `*` (Abaqus, ANSYS, OptiStruct) are checked for static equivalence to the loads only; they were not run in those solvers.
The CSV table has one row per node per load case (`alder_fea_loads.csv`) and no solver reads it, so it has no solver caveat.

## States

- **Loading**: "Loading report status…".
- **No project**: asks you to start with `alder ui <contract.toml>`.
- **Error**: the contract does not parse or validate; the message names the problem and the next step.
- **Ready**: as above. Errors from an export (unwritable folder, a folder path that is a file, no target chosen) appear next to the field.

On iPad widths the two cards stack and the tab bar is at the bottom.

![iPad layout](../images/ui-report-ipad.png)

"Open last" is the list of files from the last export; only those files can be opened from the page.
