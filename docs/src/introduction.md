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

> **Status: v0.2.0 (released 22 Dec 2026)** is the latest release. Several 0.1.0 results were wrong
> and are fixed, so rerun earlier projects (see the CHANGELOG). Each page of this guide marks what
> is implemented and what is planned. See the [roadmap](roadmap.md).
>
> This guide follows `main`, which has corrections and features that are **not yet released**. Several
> change results, some upwards: see **Unreleased** in the [changelog](changelog.md).

## What ships and what is planned

| Area | State |
|---|---|
| Data contract, validator, run manifest, importers (AVIDES, ORION) | Implemented |
| V-n envelope and wing, tail, fuselage, ground, engine, roll, flap and gust loads, 14 CFR Part 23 and Part 25, with clause citations | Implemented (`alder vn`, `loads`, `tail`, `fuselage`, `ground`, `engine`, `roll`, `flaps`, `gust`); a clause-by-clause audit of Subpart C is under way |
| CS-23 and CS-25 (EASA) | Implemented: the loads computed for FAR 23 and 25, with CS paragraphs; CS-23 Amendment 5 and later by the AMC2 route only. See [EASA CS-23 and CS-25](concepts/easa.md) |
| FEA export: Nastran, OptiStruct, CalculiX, Abaqus, ANSYS, CSV | Implemented; the CalculiX, Nastran (MYSTRAN) and Code_Aster runs are checked, Abaqus and ANSYS files are format-checked only. See [FEA export](fea.md) |
| Technical report (PDF, HTML, Markdown, XLSX, CSV, JSON, LaTeX) | Implemented |
| Company and program design-spec plugins | Implemented, including WebAssembly compute and the plugin manager |
| MIL-A-8861B/8863C/8870C/8866C and JSSG-2006 as labelled user-defined cases (Navy versions, partly estimates) | Implemented; see [load cases](concepts/load-cases.md) |
| Control surface loads, flexible and continuous-turbulence gust, wing box margins | Implemented (`controls`, `gust`, `turbulence`, `box`) |
| The app, on the desktop (`alder ui`) and [in the browser](web.md) | Implemented |
| ASTM F3116/F3114 | Not started; program-specific, added as plugins |

Platforms: Windows, macOS, Linux and the browser. iPad has not been checked on real hardware.
