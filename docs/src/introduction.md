# ALDER

**Airframe Loads, Design Envelopes and Reporting.**

ALDER turns an aircraft definition and aerodynamics into consistent, traceable structural loads for
**primary airframe structure**.

ALDER is **standalone**: you can enter the aircraft, mass and aerodynamic inputs directly and get
results with no other tool installed. If you also use
[AVIDES](https://github.com/BennyGodwinM/AVIDES) (sizing, configuration, mass) or
ORION (formerly StokesFOAM) (aerodynamics), ALDER can import from them,
but it never requires them.

It is a workflow tool, not a solver. It wraps existing tools, and for every result it records the
inputs, the tool versions and the regulation clause behind it, so a number can always be traced back.

> **Status: v0.1.0 (released 20 Dec 2026).** The data contract, V-n and load engines, FEA export,
> technical report, importers, plugin system and the local app (`alder ui`) are released; M2 (0.2.0)
> and M3 (0.3.0) are under way. Each page of this guide marks what is implemented and what is planned.
> See the [roadmap](roadmap.md).

## What ships and what is planned

| Area | State |
|---|---|
| Data contract, validator, run manifest, importers (AVIDES, ORION) | Implemented |
| V-n envelope and wing, tail, fuselage, ground, engine, roll, flap and gust loads, CS/FAR 23 and 25, with clause citations | Implemented (`alder vn`, `loads`, `tail`, `fuselage`, `ground`, `engine`, `roll`, `flaps`, `gust`) |
| FEA export: Nastran, CalculiX, Abaqus, ANSYS | Implemented; the CalculiX, Nastran (MYSTRAN) and Code_Aster runs are checked, Abaqus and ANSYS files are format-checked only. See [FEA export](fea.md) |
| Technical report (PDF, HTML, Markdown, XLSX, CSV, JSON, LaTeX) | Implemented |
| Company and program design-spec plugins | Implemented, including WebAssembly compute and the plugin manager |
| MIL-A-8861B/8863C/8870C/8866C and JSSG-2006 as labelled user-defined cases (Navy versions, partly estimates) | Implemented; see [load cases](concepts/load-cases.md) |
| Control surface loads, flexible and continuous-turbulence gust, wing box margins | Implemented (`controls`, `gust`, `turbulence`, `box`) |
| ASTM F3116/F3114 | Not started; program-specific, added as plugins |

Platforms: Windows, macOS, Linux and, planned, iPad and web.
