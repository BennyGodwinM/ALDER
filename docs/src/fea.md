# Finite-element load export

`alder fea` turns the wing spanwise loads of every critical V-n case into nodal loads for a
finite-element model.

```
alder fea contract.toml --out fea/ [--format nastran,optistruct,calculix,abaqus,ansys|all] [--level limit|ultimate]
          [--part wing|fuselage|htail] [--segments 10] [--first-node-id 1001] [--first-set-id 1] [--check-model]
```

stdout prints one tab-separated line per file: format id, path, SHA-256.

A contract with `cert_basis = "none"` also needs the limit load factors: `--n-pos <n> --n-neg <n>` (and optionally `--n-vd-neg`, `--ude-vc`, `--ude-vd`), or `--mil-class <VF|VT|VO|VU|VS|VP>` with an optional `--mil-basic-kg` for MIL-A-8861B(AS) Table I, as for [`alder report`](reports.md#contracts-without-a-certification-basis).

## Fuselage (`--part fuselage`)

The fuselage free body from `alder fuselage` is already a set of point loads (wing root reaction, tail load,
every mass item at `n g`). `--part fuselage` applies each at its station on the fuselage axis (y = 0, z = 0) as a
force `Fz` (up positive) and an applied couple `My` (nose-up positive), one load set per symmetric-flight case. Every
set is in equilibrium, so the "root resultant" line in each file is the residual and should be near zero; it is not a
fixed-support reaction. `--check-model` fixes the nose station only so a solver can run the file; its reaction is that residual. Loads are stepped because mass items are point masses. Lateral,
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
| Nastran bulk data (`nastran`) | `alder_fea_nastran.bdf` | Large-field `GRID*`, `FORCE*`, `MOMENT*`, one `SID` per case, case and clause in comments. A case with no load on the wing holds one zero `FORCE`, so that its set exists. MYSTRAN-compatible cards. |
| OptiStruct (`optistruct`) | `alder_fea_optistruct.fem` | The same large-field `GRID*`, `FORCE*`, `MOMENT*` cards as the Nastran file (OptiStruct reads Nastran bulk data). With `--check-model` the output request is OptiStruct's `SPCFORCES`. Not run in OptiStruct (see below). |
| CSV (`csv`) | `alder_fea_loads.csv` | A table: `set_id,case,condition,clause,level,node_id,x_m,y_m,z_m,fz_n,mx_nm,my_nm`, one row per node per load set (the root with zero loads), RFC 4180 quoting, numbers to 10 digits. Ignores `--check-model`. For spreadsheets and scripts. |
| CalculiX (`calculix`) | `alder_fea_calculix.inp` | One `*STEP` per case with `*CLOAD, OP=NEW`; dof 3 = Fz, 4 = Mx, 5 = My. Include it after your model. |
| Abaqus (`abaqus`) | `alder_fea_abaqus.inp` | Same layout in Abaqus keyword syntax (`*Step`, `*Static`, `*Cload`). Step names are cut to Abaqus' 80 characters. With `--check-model` the root reactions also go to the `.dat` file (`*Node Print`). |
| ANSYS (`ansys`) | `alder_fea_ansys.mac` | APDL: `F,node,FZ|MX|MY,value`, one load step per case (`LSWRITE`). Every step states every loaded node and component (zero where a case has none), so nothing carries over between steps. Each step starts with `FDELE,ALL,ALL`, which also deletes nodal forces you applied yourself. With `--check-model` the root reactions are written to `alder_reactions.csv`. |

`--check-model` adds case control, a beam stick, a material and a root constraint so the file
runs on its own. Its solved root reactions must equal the root resultant printed in each load
set's comment. It is a reaction check, not a structural model.

A last run on all the example aircraft (2027-01-01: MYSTRAN 18.0.0, CalculiX 2.21, Code_Aster 18.2.1) solved the
wing, horizontal-tail and fuselage check decks of every example that has them. A balanced fuselage set states a
resultant of zero; its solved reaction is solver round-off and is accepted up to 1e-4 of the largest nodal load.

## In the technical report

`alder report contract.toml --out dir --fea all [--fea-level limit|ultimate]` writes the files
next to the report and lists them, with SHA-256, in section 12. Each file is a record in the run manifest.
With a `--results` file that already holds V-n results, `--fea` writes nothing and says so: run `alder fea`.

## Verification status

**ANSYS and Abaqus themselves have never read these files.** No licence was available. What has been done instead is listed below, strongest first. `cargo test` runs no third-party software; the checks in section 1 and 2 are scripts in `scripts/`, run by the optional `FEA solvers` workflow (not a required check) or by hand.

### 1. Solver runs (open-source solvers)

| Solver | Deck | What was run and compared | Result |
| --- | --- | --- | --- |
| **MYSTRAN 18.0.0** (Nastran-compatible) | Nastran `--check-model`, wing, htail, fuselage, light twin (23) and transport (25) | `scripts/verify_mystran.py`: SOL 101 solves every load set; the SPC reaction at the root (shear, Mx, My) is compared with `alder loads --json` (wing, independent) or with the resultant stated in the deck (htail, fuselage) | 43 wing cases, 79 htail cases and 44 fuselage cases agree to within 0.001 % |
| **CalculiX 2.21** | CalculiX `--check-model`, wing | `scripts/verify_calculix.py`: root FZ, MX and MY of every case against the deck (see below), tip deflection against the closed-form cantilever | reactions within 0.001 %, deflection (stick straightened, see below) within 1 % |
| **CalculiX 2.21, nonlinear** | same, with `*STEP, NLGEOM` | `scripts/verify_calculix.py --nlgeom` | converges for every case |
| **CalculiX 2.21** | Abaqus `--check-model`, wing, htail, fuselage | `scripts/verify_calculix.py` on the Abaqus file (keywords upper-cased, step names dropped, the Abaqus output requests swapped for CalculiX prints): root FZ, MX and MY of every step, plus tip deflection for the wing. It fails if CalculiX reports a card it did not understand | every step passes: FZ, MX and MY within 0.001 % for wing and htail and 0.02 % for the fuselage. This checks that a second solver reads the Abaqus keywords and loads; it does not show that Abaqus accepts them |
| **Code_Aster 18.1.8** (conda-forge) | CalculiX `--check-model` (nodes and loads re-read into an Aster beam model) | `scripts/verify_aster.py`: linear `POU_D_T` beam, tip deflection against the closed form | within 0.1 % of the closed form of the swept stick |

The MYSTRAN run found one defect, now fixed: the horizontal-tail model dropped the share of the semi-span load that fell
on the fixed root node, so the reaction was 6 % below the stated load. The root node now carries its share.

CalculiX prints no moment reactions for beams and leaves a load on a restrained node out of its reaction, so the script replaces the fixed root by three short arms with pinned ends and takes FZ, MX and MY from the forces there.

**CalculiX and couples on an inclined beam.** CalculiX 2.21 applies a moment (`*CLOAD` dof 4 or 5) on a node of a beam that is inclined to the global axes with a spurious cross component of about the tangent of the inclination: on a test beam at 0.028 rad, 1000 N m about x also gives 28 N m about y. The wing decks have couples and a swept stick, so their reactions are solved with the stick straightened (every x set to the root's) and MY is compared with the value for that geometry, worked out from the deck's loads. The tip deflection is solved on the straightened stick for the same reason (except with `--nlgeom`, where the torsion-dominated E cases are 4.1 % off on the swept one). MYSTRAN solves the same loads on the swept stick exactly. If you apply ALDER's couples to beam nodes of your own swept model in CalculiX, check the root moments.

### 2. The ANSYS deck read by Ansys's own library

`scripts/verify_ansys.py` reads the APDL file with [PyMAPDL](https://github.com/ansys/pymapdl) 0.74.1, the MIT-licensed Python library Ansys publishes, which needs no ANSYS installation. Its converter parses every command, and each one is bound to the signature of the matching method, generated from the Ansys command reference. Unknown commands, extra arguments and lines that go missing fail. The loads are then replayed with MAPDL's documented defaults (a repeated `F` replaces, `FDELE` deletes) and compared with the CSV export and, for the wing, with `alder loads`. The wing run also plants six faults in the deck and requires each to be reported. Decks checked: wing, htail and fuselage with `--check-model`, and wing and htail without.

PyMAPDL is not the MAPDL solver. It does not show that MAPDL runs the file, that the element settings are accepted, or that the `/POST1` reaction output works.

### 3. Structural checks (`alder_fea::check`, run by `cargo test`, no solver)

Each exported file, with and without `--check-model`, for the wing, horizontal tail and fuselage models, is
read back by a checker in `crates/alder-fea/src/check.rs` and must give no problem. Negative tests change one
thing in a good file (a shifted field, a dangling id, a missing continuation line and so on) and require the
checker to name it.

| Format | Checked |
| --- | --- |
| Nastran bulk data | Every non-comment line at most 80 columns, ASCII, no tabs. Large-field cards (`GRID*`, `FORCE*`, `MOMENT*`) have the `*` name, 16-character fields in columns 9-24, 25-40, 41-56, 57-72, nothing in the continuation field (73-80), and exactly one continuation line starting `*` with columns 2-8 blank. Fixed-field cards (`CBAR`, `PBAR`, `MAT1`, `SPC1`) have 8-character fields. Each field has the type the card needs (integer, real with a decimal point or exponent, component digits) and no space inside a field. Unknown cards are refused. GRID ids and element ids are unique; every `FORCE`/`MOMENT` node, `CBAR` grid, `CBAR` property (PBAR), `PBAR` material (MAT1), `SPC1` grid, `LOAD =` set and `SPC =` set exists; load-set ids equal the model's; `FORCE` acts along z and `MOMENT` about x or y with unit direction. With `--check-model`: `ID`, `SOL`, `CEND`, `BEGIN BULK` in order, one `SUBCASE` per set numbered 1..n, `ENDDATA` present. Without it, `ENDDATA` must be absent (the file is an include). Comment lines are not length-checked: Nastran ignores them. |
| CalculiX and Abaqus `.inp` | Keywords are only those ALDER writes for that dialect (`*OUTPUT`, `*NODE OUTPUT` Abaqus only; `*NODE PRINT` asks for `RF`, plus `RM` in Abaqus). Required parameters present (`TYPE`, `ELSET`, `NAME`, `NSET`, `MATERIAL`, `SECTION`, `OP=NEW`). Data lines have the right count and type for the keyword, dofs are 1-6 (loads 3-5), `*BOUNDARY` first dof not above last. `*STEP` is closed by `*END STEP`, never nested, `*CLOAD` and output requests only inside a step, model data not inside a step. Node and element ids unique; elements, `*BOUNDARY`, `*NSET` and `*CLOAD` reference nodes that exist; `*BEAM SECTION` refers to an element set and a material that are defined; a node set is defined before the output request that uses it. Abaqus step names are unique, at most 80 letters, digits or underscores, starting with a letter (this is ALDER's conservative rule, not a copy of Abaqus'). Data lines at most 132 characters (CalculiX) or 256 (Abaqus). |
| CSV | The header is exact; every row has 12 fields; set and node ids are whole numbers and exist in the model; numbers are finite; node coordinates and the level equal the model's; every node appears once in every set; loads and the resultant about the root are read back and compared with the model like the other formats. |
| ANSYS APDL | Only the commands ALDER writes (`/PREP7`, `ET`, `MP`, `SECTYPE`, `SECDATA`, `N`, `E`, `D`, `FINISH`, `/SOLU`, `ANTYPE`, `FDELE`, `F`, `LSWRITE`, `LSSOLVE`, and the `/POST1` reaction output), each with the argument count and types its form needs. Every load step states the same nodes and components, and none twice. Ordering: `ET`, section and all three `MP` before `E`; `FINISH` before `/SOLU`; `ANTYPE` before `LSWRITE`. Nodes unique; `E` and `D` refer to defined nodes; `F` labels `FZ`/`MX`/`MY` on nodes of the model; `LSWRITE` numbers are 1..n in order; no `F` left after the last `LSWRITE`; `LSSOLVE,1,n` solves every step. Command lines at most 132 characters; the longer header comments are not checked. |

**Round trip.** The loads are parsed back out of the text and compared with the model: per load set, the same
nodes, the same dofs and the same values to a relative 1e-8 (the writers keep 10 significant digits). Where the file carries
node coordinates (Nastran always, `--check-model` for the others) the resultant about the root is recomputed from the file
and compared with the model's. The existing tests also check that the model re-sums to the root and station resultants of `alder loads`.
Two hand-worked tests (a two-node model with Fz = 1000 N and Mx = -500 N m) fix the exact column positions and number text.

### 4. The Nastran and OptiStruct decks read by pyNastran

`scripts/verify_pynastran.py decks` reads each deck with [pyNastran](https://github.com/SteveDoyle2/pyNastran) 1.4.1 (BSD), a widely used reader of MSC and NX Nastran files, once with its MSC rules and once with its NX rules. Every id is cross-referenced (grids, `CBAR`, `PBAR`, `MAT1`, `SPC`, load sets and the subcases that select them), and pyNastran itself sums the forces and moments of each load set about the root: they equal the resultant stated in the deck for the wing, horizontal-tail and fuselage decks, with and without `--check-model`. The OptiStruct deck is read the same way, as Nastran bulk data.

pyNastran is not MSC, NX or OptiStruct. It shows that an independent reading of the card layout gives ALDER's loads, not that those solvers accept the file.

### 5. What none of this shows

The checks above are ALDER's, CalculiX's, PyMAPDL's and pyNastran's reading of the cards and keywords, not the input readers of Abaqus, ANSYS, MSC or NX Nastran or OptiStruct. A file that passes can still be refused (a version-specific rule, an element or option default, a name restriction), and none of it checks that the loads map onto your model. For Abaqus, two pages of the vendor documentation were also compared with the deck ([input syntax rules](https://docs.software.vt.edu/abaqusv2025/English/SIMACAEMODRefMap/simamod-c-inputsyntax.htm), [nodal output variables](https://docs.software.vt.edu/abaqusv2025/English/SIMACAEOUTRefMap/simaout-c-std-nodalvariables.htm)), not every keyword page. Root moments of the Abaqus wing deck have been computed (in CalculiX) only with the stick straightened.

**Not verified:** Abaqus and ANSYS have not run these files. Nastran has been run in MYSTRAN, not in MSC or NX. OptiStruct has not been run: its file shares every card with the Nastran file that MYSTRAN solved and pyNastran read, and differs only in the comment header and the `SPCFORCES` request. Code_Aster geometric nonlinearity (`POU_D_T_GD`) did not run: the tangent matrix was singular on this model, cause not found. All runs use a stick of arbitrary properties, not a structural model of your aircraft.

## Checking the files in Abaqus or ANSYS

If you have a licence, this takes a few minutes and closes the gap. Make the check decks from any contract (the repository example is used here), run them, and compare.

```
alder fea examples/light_twin_far23.toml --out check --format abaqus,ansys --check-model
cd check
```

Abaqus/Standard (11 nodes):

```
abaqus job=alder_fea_abaqus input=alder_fea_abaqus.inp interactive
python ../scripts/check_reactions.py alder_fea_abaqus.inp alder_fea_abaqus.dat
```

ANSYS Mechanical APDL, in batch (the executable is named for the release, for example `ansys252`):

```
ansys252 -b -i alder_fea_ansys.mac -o ansys.out
python ../scripts/check_reactions.py alder_fea_ansys.mac alder_reactions.csv
```

`check_reactions.py` needs only Python. It compares the root reaction FZ, MX and MY of every load step with the resultant stated in the deck. Read the solver log as well: any warning about an ALDER line is a finding. Please report the solver version, the warnings and the script's output, and attach the `.dat` or `.csv` file, on [issue 85](https://github.com/BennyGodwinM/ALDER/issues/85). The script's Abaqus reader follows the documented table layout and has never seen real Abaqus output. Repeat with `--part htail` and `--part fuselage` to cover the other models.

Free editions exist but are not used by ALDER's CI, and their terms restrict who may run them. The [Abaqus Learning Edition](https://www.3ds.com/edu/education/students/solutions/abaqus-le) is offered for personal and educational use (Windows, up to 1,000 nodes, free 3DEXPERIENCE account). Ansys' [academic terms](https://ansys.synopsys.com/academic/terms-and-conditions) do not allow commercial activity. Read the current terms before using either for this.
