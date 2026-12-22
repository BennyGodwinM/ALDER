# Roadmap

The live Gantt chart is rebuilt from GitHub milestones and issues every hour:
**[open the roadmap](../roadmap/)**.

Planned windows are estimates kept in
[`docs/roadmap.toml`](https://github.com/BennyGodwinM/ALDER/blob/main/docs/roadmap.toml).

## Status in the README

The project README shows the same milestone progress as a table. A workflow (`README status`) rewrites
that section hourly and after each merge to `main` (through a pull request it checks and merges
itself), using `scripts/readme_status.py`, the same
milestone dates in `docs/roadmap.toml` and the same GitHub issues as this page.
