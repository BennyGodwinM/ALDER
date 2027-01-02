# Importing from AVIDES and ORION

Both importers are optional. ALDER runs fully without them: you can write the
[contract file](concepts/data-contract.md) by hand. An importer only produces a contract file;
after that ALDER treats it exactly like one you wrote.

An importer never invents a value. What the source cannot supply is listed as a **gap**, and you
close the gaps in a **supplement** file. `alder validate` is the gate before anything runs.

## AVIDES (available)

AVIDES gives ALDER the sizing result (MTOW, wing area, installed power or thrust), masses, the
component weight buildup, the report-only V-n speeds and the aerodynamic polar. It does not give
positions, CG range, inertias, wing geometry beyond the area, elastic axes, engine layout, gear or
fuselage sections. Those are the gaps.

Two ways to feed the importer:

    # 1. From the files AVIDES writes today
    acd run project.toml --out report/            # writes report/solution.json
    acd loads project.toml --json report/vn.json  # optional: stall, manoeuvre and dive speeds
    alder import avides --project project.toml --solution report/solution.json \
          --vn report/vn.json -o contract.toml

    # 2. From an AVIDES export in the avides-to-alder format (when AVIDES gains an exporter)
    alder import avides export.toml -o contract.toml

The project needs a `[loads]` table with `category` (so ALDER knows the aircraft category), or pass
`--category`. Options: `--supplement file.toml`, `--cert-basis far23 --cert-amendment "Amdt 23-64"`,
`--avides-version 0.2.4`.

Without a supplement the command writes a **draft** and prints one `gap:` line per missing field.
It does not validate yet. Write the missing values in a supplement, which has the same shape as a
contract and is merged over the draft (entries of `surfaces`, `mass.items` and similar are matched by
`name`), then import again:

    alder import avides --project project.toml --solution report/solution.json \
          --supplement supplement.toml -o contract.toml
    alder validate contract.toml

A worked example is in `examples/avides/`: the real AVIDES `light_twin_far23` project and output,
`light_twin_far23.supplement.toml` (every value in it is an estimate or placeholder, labelled), and the
resulting `light_twin_far23.contract.toml`, which is tested against the importer output.

### Choices the importer makes

- **Category**: `ga_normal`, `ga_utility`, `ga_aerobatic`, `transport` and `fighter` map one to one. The
  two AVIDES bomber categories map to `other` and are flagged. These choices are recorded as
  `estimated` in provenance.
- **Certification basis**: not taken from AVIDES. It is `none` unless you pass `--cert-basis` with
  `--cert-amendment`.
- **Load factors**: AVIDES `n_max`/`n_min` are not copied (the contract has none); ALDER derives them
  from the basis. They are shown in a note so you can compare.
- **Masses**: component weights are converted from pounds to kilograms. A negative component (a credit
  in the AVIDES buildup, for example a nose-gear credit) is flagged: merge it
  in your supplement. With no buildup, the empty mass arrives as one lumped item. Fuel and payload are
  added as variable items.
- **Aerodynamics**: polar and CLmax come from AVIDES. If the project uses a drag buildup, the polar is
  not in `solution.json`, so it is left out.
- **Units**: AVIDES projects may be imperial; the files it writes (`solution.json`, V-n JSON) are SI
  already.

## ORION (available for sectional loads)

ORION results are added to a contract you already have, because the CFD export carries no
geometry. The loads go into `aero.sectional`:

    alder import orion export.toml --into contract.toml -o contract_with_cfd.toml
    alder validate contract_with_cfd.toml

The input is the `orion-to-alder` exchange file. Important limits:

- ORION (called StokesFOAM until December 2026) does not write this file yet. Its sectional loads export is planned (requirement ADV-27),
  so for now the file is produced by hand or by a script. An export with only coefficients is refused
  with the reason: the contract holds the lift-curve slope and drag polar, not single-point CL and CD.
- The importer converts normal force per metre of span `n'` to `cl*c/c_ref = n' / (q c_ref)` with
  `q = rho V^2 / 2` from the export, and stores the case CL as `at_cl`.
- The pitching-moment distribution is not mapped yet (it needs the local chord); a note says so.
- It cross-checks the export against itself and the contract: the integral of the distribution over the
  contract span against the stated integral, and the CL from the coefficient file against the CL from
  the total force. A difference over 2 % is printed as a note, not hidden.
- A case that did not converge is recorded as `estimated` in provenance. The surface name must match a
  surface in the contract. Importing again replaces the distribution of the same surface.

Reading raw OpenFOAM files (`forces.dat`, `force.dat`, `forceCoeffs.dat`) directly is not done here:
ORION already reads them, so the exporter belongs there (see the interface-contracts repository).

### The old name

ORION was called StokesFOAM. `alder import stokesfoam` still works as a deprecated alias: it does the
same thing and prints a one-line notice on standard error. Exports written before the rename carry
`producer.tool = "StokesFOAM"` and still import; new exports say `"ORION"`. Any other name is refused
with a message that names both accepted ones. Scripts should move to `alder import orion`.

## Structural modes from a Nastran run

`alder import modes` fills `[[flexible]]` (the modes of `alder gust` and `alder turbulence`) from the print (`.f06`), punch (`.pch`) or OP2 file of a normal-modes run, so you do not type shapes by hand. The [Import screen](ui/import.md) of the app does the same, with a preview.

```
alder import modes wing.f06 --nodes wing_nodes.txt --into contract.toml -o contract_modes.toml \
    --condition MTOW --max-modes 6
```

- **Run:** SOL 103 with `DISPLACEMENT(PRINT) = ALL` (or the grids of the elastic axis): ALDER uses the generalised mass printed in the eigenvalue table together with the eigenvectors exactly as printed, so do not rescale the shapes. Give a run with one subcase.
- **Node map** (`wing_nodes.txt`): one `grid eta` pair per line, `#` starts a comment. `eta` is 0 at the root and 1 at the tip; the grids lie on the elastic axis.
- **Component:** `T3` (vertical) by default. Use `--component T2` for the lateral bending of a fin (with `--surface` and `--antisymmetric`).
- **Wing torsion:** off unless you ask for it. `--twist R2 --length-unit m` (or `cm`, `mm`, `in`, `ft`: the length unit of the finite element model) adds `twist_rad_per_m` from the rotation of the same grids. The rotation must be **nose up positive**: `R2` for a model with x aft, y right and z up (the right-hand rule about y), `-R2` when x points forward with z up; `R1` if the span runs along x. The rotations are in the grids' displacement coordinate system, as the translations are; it must be aligned with the aircraft axes, not swept with the wing. The grids must be those of a beam model or follow the whole section (RBE3): solid elements have no rotations, and the rotation of a single skin or spar grid of a shell model is not the twist of the section. The value is divided by the length unit, because ALDER reads the printed displacements as metres per unit of modal coordinate (`--mass-scale` still converts the mass unit, for example 1000 for a t-mm model). With `--twist` a mode that only twists is kept, and the two sides are compared in twist as well. Check the sign on your model: a swept-back wing's first bending mode that moves the tip up has a negative (nose-down) twist.
- **Symmetric or antisymmetric:** `alder gust` uses the symmetric wing modes, `alder gust --lateral` the antisymmetric ones (`--antisymmetric`). A full-airplane model holds both, so add the left-side grid at the same station as a third column of the node map (`grid eta left_grid`, right-side grid first; a grid on the plane of symmetry is its own left-side grid). Each mode is then classified by comparing the two sides (for `T2` a symmetric mode has opposite signs), only the kind you ask for is kept, and its shape is the mean of the two sides. A mode that is neither, to within 10 % in amplitude, is skipped with a note. Without the third column every mode is taken as the kind you ask for, which is right for a half model with that boundary condition and for a fin.
- **Mass:** ALDER needs the generalised mass of the **whole airplane** (both wings), because its strips carry the lift of both wings. Keep the default (`--mass-scale 1`) for a full-airplane model. For a half model with a symmetry or antisymmetry boundary condition use `--mass-scale 2`. Earlier versions of this page said `0.5` for a full model: that was wrong and halves the modal mass, so re-import if you followed it.
- **Dropped:** modes below `--fmin` (default 0.5 Hz, rigid body), above `--fmax`, and modes with no displacement on the mapped grids.
- **Punch:** a `.pch` or `.punch` file (`DISPLACEMENT(PUNCH) = ALL`, real output, SORT1 order). It holds no generalised mass: give it with `--generalised-mass` as for the OP2. MYSTRAN 18.0 writes a punch file and then deletes it at the end of the run, so use its F06 or OP2.
- **OP2:** a `.op2` file (32-bit little-endian, single precision, `PARAM,POST,-1`, eigenvector tables `OUGV1`, or `BOUGV1` when there is no `OUGV1`) is read when the file name ends in `.op2`. The generalised mass comes from the file's eigenvalue table (`LAMA`) when it has one; `--generalised-mass` replaces it. MYSTRAN writes no `LAMA` and some MSC and NX runs have none: ALDER then uses `--generalised-mass` (default 1, right only for mass-normalised shapes) and says so. MYSTRAN writes eigenvectors to the OP2 only with `DISP(PLOT) = ALL` and `PARAM,POST,-1`. Other OP2 layouts are refused with a message, not guessed.
- **Verification:** MYSTRAN 18.0 F06, punch and OP2 layouts were checked on a real SOL 103 run of a 10-element cantilever bar (`crates/alder-core/tests/data/`): punch and OP2 agree with the F06, and the first bending frequency is 0.5 % below Euler-Bernoulli (a coarse lumped-mass model). MSC Nastran punch files (versions 2013.1, 2018.1 and 2019, 19 runs) agree with the F06 or OP2 of the same run in every component of every grid, and the rotations of an MSC OP2 follow the right-hand rule along a cantilever. Those files are not in this repository (their projects are LGPL or carry no licence): `scripts/fetch_nastran_modes.sh` downloads them and the test `import_modes_external` compares them. No NX Nastran punch or OP2 file of a normal-modes run with its F06 was compared. The MSC and NX Nastran F06 and the MSC OP2 layouts are checked on real solver output that ships with [pyNastran](https://github.com/SteveDoyle2/pyNastran) (copies in `crates/alder-core/tests/data/pynastran/`); `scripts/verify_pynastran.py modes` compares ALDER's shapes, frequencies and generalised masses with pyNastran's reading on a wider set of those files. Those are a few runs of particular solver versions, so compare one mode frequency with your model. OptiStruct output has not been tested.
