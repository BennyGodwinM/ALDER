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

Three levels, from strongest to weakest. No third-party solver is run by the tests in the repository.

### 1. Solver run (CalculiX only)

**CalculiX 2.21:** the `--check-model` deck runs, and the tip deflection of the stick under every
case of the light-twin example agrees with the closed-form cantilever solution for the same
nodal loads within 1 % (`scripts/verify_calculix.py`; run by hand, CalculiX is not in CI). This
checks the force and Mx cards and their signs; torsion (My) is not observable in that check.
Rotational reactions cannot be printed for beams in CalculiX, so reactions are not compared.

**Nastran (MYSTRAN, MSC, NX), Abaqus and ANSYS files have not been run in their solvers.** Nothing below changes that.

### 2. Structural checks (`alder_fea::check`, run by `cargo test`, no solver)

Each exported file, with and without `--check-model`, for the wing, horizontal tail and fuselage models, is
read back by a checker in `crates/alder-fea/src/check.rs` and must give no problem. Negative tests change one
thing in a good file (a shifted field, a dangling id, a missing continuation line and so on) and require the
checker to name it.

| Format | Checked |
| --- | --- |
| Nastran bulk data | Every non-comment line at most 80 columns, ASCII, no tabs. Large-field cards (`GRID*`, `FORCE*`, `MOMENT*`) have the `*` name, 16-character fields in columns 9-24, 25-40, 41-56, 57-72, nothing in the continuation field (73-80), and exactly one continuation line starting `*` with columns 2-8 blank. Fixed-field cards (`CBAR`, `PBAR`, `MAT1`, `SPC1`) have 8-character fields. Each field has the type the card needs (integer, real with a decimal point or exponent, component digits) and no space inside a field. Unknown cards are refused. GRID ids and element ids are unique; every `FORCE`/`MOMENT` node, `CBAR` grid, `CBAR` property (PBAR), `PBAR` material (MAT1), `SPC1` grid, `LOAD =` set and `SPC =` set exists; load-set ids equal the model's; `FORCE` acts along z and `MOMENT` about x or y with unit direction. With `--check-model`: `ID`, `SOL`, `CEND`, `BEGIN BULK` in order, one `SUBCASE` per set numbered 1..n, `ENDDATA` present. Without it, `ENDDATA` must be absent (the file is an include). Comment lines are not length-checked: Nastran ignores them. |
| CalculiX and Abaqus `.inp` | Keywords are only those ALDER writes for that dialect (`*NODE PRINT` is CalculiX only; `*OUTPUT`, `*NODE OUTPUT` Abaqus only). Required parameters present (`TYPE`, `ELSET`, `NAME`, `NSET`, `MATERIAL`, `SECTION`, `OP=NEW`). Data lines have the right count and type for the keyword, dofs are 1-6 (loads 3-5), `*BOUNDARY` first dof not above last. `*STEP` is closed by `*END STEP`, never nested, `*CLOAD` and output requests only inside a step, model data not inside a step. Node and element ids unique; elements, `*BOUNDARY`, `*NSET` and `*CLOAD` reference nodes that exist; `*BEAM SECTION` refers to an element set and a material that are defined; a node set is defined before the output request that uses it. Abaqus step names are unique, at most 80 letters, digits or underscores, starting with a letter (this is ALDER's conservative rule, not a copy of Abaqus'). Data lines at most 132 characters (CalculiX) or 256 (Abaqus). |
| ANSYS APDL | Only the commands ALDER writes (`/PREP7`, `ET`, `MP`, `SECTYPE`, `SECDATA`, `N`, `E`, `D`, `FINISH`, `/SOLU`, `ANTYPE`, `FDELE`, `F`, `LSWRITE`, `LSSOLVE`), each with the argument count and types its form needs. Ordering: `ET`, section and all three `MP` before `E`; `FINISH` before `/SOLU`; `ANTYPE` before `LSWRITE`. Nodes unique; `E` and `D` refer to defined nodes; `F` labels `FZ`/`MX`/`MY` on nodes of the model; `LSWRITE` numbers are 1..n in order; no `F` left after the last `LSWRITE`; `LSSOLVE,1,n` solves every step. Command lines at most 132 characters; the longer header comments are not checked. |

**Round trip.** The loads are parsed back out of the text and compared with the model: per load set, the same
nodes, the same dofs and the same values to a relative 1e-8 (the writers keep 10 significant digits). Where the file carries
node coordinates (Nastran always, `--check-model` for the others) the resultant about the root is recomputed from the file
and compared with the model's. The existing tests also check that the model re-sums to the root and station resultants of `alder loads`.
Two hand-worked tests (a two-node model with Fz = 1000 N and Mx = -500 N m) fix the exact column positions and number text.

### 3. What the structural checks do not show

They are ALDER's reading of the cards and keywords it writes, not a copy of any solver's input reader. A file that passes
can still be refused by Nastran, Abaqus or ANSYS (for example for a version-specific rule, an option ALDER does not know
about, or a name restriction not listed above), and a file that fails the check might be accepted. They do not check that
the physics is right (signs, dof conventions of Nastran, Abaqus and ANSYS beyond what the CalculiX run covers, torsion),
that the load maps onto your model, or that a solver reproduces the reactions. The `--check-model` decks for Nastran,
Abaqus and ANSYS have never been solved. Until you run them, treat those three formats as unverified.
