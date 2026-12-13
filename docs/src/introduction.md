# ALDER

**Airframe Loads, Design Envelopes and Reporting.**

ALDER turns an aircraft definition and aerodynamics into consistent, traceable structural loads for
**primary airframe structure**.

ALDER is **standalone**: you can enter the aircraft, mass and aerodynamic inputs directly and get
results with no other tool installed. If you also use
[AVIDES](https://github.com/BennyGodwinM/AVIDES) (sizing, configuration, mass) or
[StokesFOAM](https://github.com/BennyGodwinM/StokesFOAM) (aerodynamics), ALDER can import from them,
but it never requires them.

It is a workflow tool, not a solver. It wraps existing tools, and for every result it records the
inputs, the tool versions and the regulation clause behind it, so a number can always be traced back.

> **Status: pre-alpha (milestone M0, the data contract).** This guide describes what ships today and
> what is planned, and marks which is which. See the [roadmap](roadmap.md).

## What is planned

| Milestone | Version | Delivers |
|---|---|---|
| M0 | 0.0.x | Data contract between AVIDES, StokesFOAM and ALDER |
| M1 | 0.1.0 | V-n envelope per CS/FAR 23 and 25, wing root shear, bending and torque per critical case, with clause citations |
| M2 | 0.2.0 | FEA export (neutral nodal-load model, Nastran BDF, CalculiX) and margins |
| M3 | 0.3.0 | Empennage and control surfaces |

Platforms: Windows, macOS, iPad and web.
