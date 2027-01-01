# Analyses screen

The **Analyses** tab of [`alder ui`](../ui.md) runs every load command on the open project, with the same code and the same numbers as the command line. It is in the desktop app and in the [browser version](../web.md).

![Analyses screen](../images/ui-analyses-desktop.png)

An address with a name that is not in the list (`#/analyses/...`) says so.

The list on the right is grouped into flight loads, ground, water and cabin, the MIL-A-886x commands and records. It includes the commands that have no screen of their own, such as water loads, the rear lift truss, residual strength, the Appendix A simplified criteria, design weights, ground tests and deck reactions.

1. Choose an analysis. One with nothing to fill in computes at once.
2. Fill in the inputs. They are the command's flags; `*` marks a required one. Commands that read a file take it from your computer or pasted text, and most offer a SYNTHETIC example with made-up numbers.
3. Select **Compute**. The result shows the clause basis, warnings, tables (each with a CSV download), assumptions and limits. An analysis the project cannot support says which data is missing, with its warnings below. On the desktop, **Stop** ends a long run.

Commands that do not read the project (for example balance weights or crack growth) work with no project open.

## Adding results to the report

**Add to report** computes the analysis and keeps it with your inputs for this project, in this browser. The [Report & FEA screen](report.md) lists what you added and writes it into the technical report. The report already includes every load analysis the contract supports, so you only need to add MIL, JSSG and runs with your own inputs.

The list is stored by the browser, not in the contract. To repeat it from the command line, use an [analyses file](../reports.md).
