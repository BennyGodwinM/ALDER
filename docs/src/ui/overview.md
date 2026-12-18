# Project overview

The first screen after a project opens (`alder ui contract.toml`). Everything on it is read from the open contract file by the same code the command line uses; nothing is a sample.

![Project overview](../images/ui-overview.png)

- **Cards.** Contract (errors, warnings or valid), V-n (computed, waiting for contract fixes, or not computed), number of loading conditions ALDER derives from the mass items, and whether a report (`alder_report*` file) sits next to the contract.
- **Workflow.** Contract, V-n, wing root loads and report, each marked done, next, fix or todo, with an Open button to the screen that handles it.
- **Sources.** The native contract, and any AVIDES or ORION import recorded in the contract's provenance.
- **Contract issues.** Every validator error and warning with its field path and the next action.
- **States.** Loading, no project open, contract cannot be read (with the reason), and populated.

The recent-activity list shows only the contract file's modification time for now; a change history is not recorded yet.
