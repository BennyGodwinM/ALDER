# Finite-element load export

`alder fea` turns the wing spanwise loads of every critical V-n case into nodal loads for a
finite-element model.

```
alder fea contract.toml --out fea/ [--format nastran|all] [--level limit|ultimate]
          [--segments 10] [--first-node-id 1001] [--first-set-id 1] [--check-model]
```

stdout prints one tab-separated line per file: format id, path, SHA-256.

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

`--check-model` adds case control, a beam stick, a material and a root constraint so the file
runs on its own. Its solved root reactions must equal the root resultant printed in each load
set's comment. It is a reaction check, not a structural model.

## Verification status

Tested in the repository: the nodal loads re-sum to the root and to every interior station
resultant, and the written Nastran text parses back to the same loads. **Not yet verified:**
the files have not been run in MYSTRAN, MSC Nastran or NX Nastran.
