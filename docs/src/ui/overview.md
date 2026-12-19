# Project overview

The first screen after a project opens (`alder ui contract.toml`). Everything on it is read from the open contract file by the same code the command line uses; nothing is a sample.

![Project overview](../images/ui-overview.png)

- **Cards.** Contract (errors, warnings or valid), V-n (computed, waiting for contract fixes, or not computed), load cases (computed wing root cases of all cases, from the load cases screen; the loading-condition count until limits are set), and whether a report (`alder_report*` file) sits next to the contract.
- **Workflow.** Contract, V-n, wing root loads and report, each marked done, next, fix or todo, with an Open button to the screen that handles it.
- **Sources.** The native contract, and any AVIDES or ORION import recorded in the contract's provenance.
- **Contract issues.** Every validator error and warning with its field path and the next action.
- **States.** Loading, no project open, contract cannot be read (with the reason), and populated.

Recent activity lists the last git commits that touched the contract file, then the file's modification time. Outside a git repository only the modification time shows.
