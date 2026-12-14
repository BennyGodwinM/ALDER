# Finite-element load export

`alder fea` turns the wing spanwise loads of every critical V-n case into nodal loads for a
finite-element model.

```
alder fea contract.toml --out fea/ [--format nastran,calculix,abaqus,ansys|all] [--level limit|ultimate]
          [--part wing|fuselage|htail] [--segments 10] [--first-node-id 1001] [--first-set-id 1] [--check-model]
```

stdout prints one tab-separated line per file: format id, path, SHA-256.

## Fuselage (`--part fuselage`)

The fuselage free body from `alder fuselage` is already a set of point loads (wing root reaction, tail load,
every mass item at `n g`). `--part fuselage` applies each at its station on the fuselage axis (y = 0, z = 0) as a
force `Fz` (up positive) and an applied couple `My` (nose-up positive), one load set per symmetric-flight case. Every
set is in equilibrium, so the "root resultant" line in each file is the residual and should be near zero; it is not a
fixed-support reaction, and `--check-model` is refused. Loads are stepped because mass items are point masses. Lateral,
pressure and emergency-landing cases are not exported. Tail loads are not exported separately: the horizontal-tail
load appears in the fuselage sets at the tail attachment.

## Horizontal tail (`--part htail`)

Each horizontal-tail case from `alder tail` becomes one load set on a cantilever stick along the right semi-span (quarter-chord line, `--segments` segments). The semi-span load (half the total, or the loaded side of an unsymmetrical case) is spread in proportion to the local chord and lumped to the nodes by the segment centroid, so the root shear equals the semi-span load and the moment arm is the chord-weighted mean span position. The root node is the fixed support. Torsion about the elastic axis is not applied and the outboard-fin cases are not exported.

## Method

A stick of nodes lies on the wing elastic axis, root to tip (`--segments` segments, default 10).
The load applied at a node is the difference of the section resultants at the node inboard of it
and at the node itself, plus the moment that makes the equivalent loading exact. The stick
therefore reproduces the shear, `Mx` and `My` from `alder loads` at every node, and the sum of
all nodal loads equals the root resultant. The root node is the fixed support of a cantilever
semi-span model and carries no load. Frame: x aft, y right, z up; N, N m, m.

Limits: dihedral is ignored, no drag or axial load is computed, and the cases are symmetric
manoeuvres (the other semi-span carries the mirror load). Components without results get no load.

Node and load-set ids are numbered from `--first-node-id` and `--first-set-id`. To use the loads
on your own model, give those ids to the nodes of your model that lie on the elastic axis, or
transfer the loads to your nodes with your solver's load-mapping tools.

## Formats

| Format | File | Content |
| --- | --- | --- |
| Nastran bulk data (`nastran`) | `alder_fea_nastran.bdf` | Large-field `GRID*`, `FORCE*`, `MOMENT*`, one `SID` per case, case and clause in comments. MYSTRAN-compatible cards. |
| CalculiX (`calculix`) | `alder_fea_calculix.inp` | One `*STEP` per case with `*CLOAD, OP=NEW`; dof 3 = Fz, 4 = Mx, 5 = My. Include it after your model. |
| Abaqus (`abaqus`) | `alder_fea_abaqus.inp` | Same layout in Abaqus keyword syntax (`*Step`, `*Static`, `*Cload`). |
| ANSYS (`ansys`) | `alder_fea_ansys.mac` | APDL: `F,node,FZ|MX|MY,value`, one load step per case (`LSWRITE`). |

`--check-model` adds case control, a beam stick, a material and a root constraint so the file
runs on its own. Its solved root reactions must equal the root resultant printed in each load
set's comment. It is a reaction check, not a structural model.

## In the technical report

`alder report contract.toml --out dir --fea all [--fea-level limit|ultimate]` writes the files
next to the report and lists them, with SHA-256, in section 10. Each file is a record in the run manifest.

## Verification status

Tested in the repository: the nodal loads re-sum to the root and to every interior station
resultant, and the written Nastran text parses back to the same loads.

**CalculiX 2.21:** the `--check-model` deck runs, and the tip deflection of the stick under every
case of the light-twin example agrees with the closed-form cantilever solution for the same
nodal loads within 1 % (`scripts/verify_calculix.py`; run by hand, CalculiX is not in CI). This
checks the force and Mx cards and their signs; torsion (My) is not observable in that check.
Rotational reactions cannot be printed for beams in CalculiX, so reactions are not compared.

**Not verified:** Nastran (MYSTRAN, MSC, NX), Abaqus and ANSYS files have not been run in their solvers.
