# Solver output from pyNastran's test models

Real Nastran output files, copied from [pyNastran](https://github.com/SteveDoyle2/pyNastran) `models/`
at commit `d184509975fd04cfd68e934128d25b9daa1fe413`, under its BSD 3-clause licence
(`LICENSE-pyNastran.md`). ALDER did not run these: they are the only MSC and NX Nastran output it is
tested on.

| File | Source in `models/` | Written by |
| --- | --- | --- |
| `msc_modes.op2` | `sol_101_elements/mode_solid_shell_bar.op2` | MSC Nastran (2005, per the F06) |
| `msc_modes_excerpt.f06` | lines 280-490 of `sol_101_elements/mode_solid_shell_bar.f06` | same run |
| `msc_beam_modes.op2` | `beam_modes/beam_modes_m1.op2` | MSC Nastran |
| `nx_beam_modes_excerpt.f06` | lines 422-665 of `beam_modes/beam_modes.f06` | Simcenter (NX) Nastran 2019 |
