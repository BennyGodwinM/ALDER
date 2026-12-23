# Import screen

> **Status: implemented.** Design mockup 02. Needs `alder ui <contract.toml>` (an open project).

ALDER works fully without importers; the contract is filled in directly. This screen adds optional
adapters that read a file and put its values into the open contract. It runs the same code as
`alder import avides`, `orion`, `mass` and `modes`.

![The Import screen with a dry run of a normal-modes import](../images/ui-import-mass-modes.png)

## Use

1. Pick the adapter: **AVIDES** (sizing, configuration, mass and CG; an AVIDES exchange file, `.toml` or `.json`), **ORION**
   (aero coefficients and sectional loads; an `orion-to-alder` exchange file, `.json` or `.toml`),
   **Mass item list** or **Nastran normal modes** (both below).
   Type the path of the file, or choose **Browse…** to pick it.
2. **Dry run** shows the preview and writes nothing. **Import** shows the same preview with
   **Apply N changes**.
3. The preview lists every contract field the import changes: the current value, the incoming
   value, the unit, and the action (*new*, *replaces current*, *removed*, *not provided, keep*).
   Fields that already match are not listed. Importer notes, missing values (gaps) and the contract's
   validation messages are shown at the right.
4. **Apply** writes the merged contract. The previous file is first copied next to it as
   `<name>.before-import-<time>`. Comments in the contract file are not kept in the new file; the
   backup has them.

![Dry run of an AVIDES import](../images/ui-import-dry-run.png)

## Rules

- Imports never invent values. AVIDES items are matched to yours by **name**; an AVIDES item with a
  different name is added as a new item, and without a position it leaves a gap.
- If the merged result is not a complete contract, or the contract changed after the preview,
  Apply is disabled or refused and the message names the next step.
- Your certification basis, amendment and schema version are never overwritten by AVIDES, which
  does not state them.
- ORION loads, mass items and normal modes are added to an existing contract, so they need an open
  project. Without one the AVIDES preview still works, but cannot be applied.
- A preview is held in memory for the session only; nothing is uploaded anywhere.

## Mass item list

The same as `alder import mass`: a CSV file of mass items (UTF-8, SI units) into `[[mass.items]]`.
The columns are listed in [Weight and balance](../weight-balance.md).

- **Replace them** (the default) puts the list in place of the items in the contract. The preview
  marks every value that goes away as *removed*.
- **Keep them and add the list** is `--append`.

If a loading or another entry names an item that the list no longer has, the preview shows the
validation error before you apply. The **Import CSV** button of the [Weight screen](weight.md) does
the same replacement directly, keeps the comments of the contract file, and can be undone.

## Nastran normal modes

The same as `alder import modes`: the modes of a `.f06`, `.pch` or `.op2` file into `[[flexible]]`.
The file is read by its extension. The **node list** is the node map of the command (`--nodes`): one
`grid eta` pair per line. See [Structural modes from a Nastran run](../importers.md#structural-modes-from-a-nastran-run)
for what the run must print and how symmetric and antisymmetric modes are told apart.

| Field | Command line option |
|---|---|
| Loading condition | `--condition` |
| Surface | `--surface` |
| Highest frequency, Hz | `--fmax` |
| Damping ratio | `--damping` |
| Antisymmetric modes | `--antisymmetric` |
| Mode shape component | `--component` |
| Mass scale (generalised mass factor) | `--mass-scale` |
| Generalised mass, kg (OP2 and punch) | `--generalised-mass` |
| Most modes to keep | `--max-modes` |

The last five are under **More options**. An entry with the same condition, surface and symmetry is
replaced. A problem with a file or a value is shown under its field. With no generalised mass given, an OP2 takes
the one in its eigenvalue table when it has one; the preview says which value was used.

A file chosen with **Browse…** can be up to 20 MB, as can a file given by path. Use the command
line for a larger OP2. In the [browser version](../web.md) choose the files with **Browse…**.

## AVIDES options

The AVIDES card has the same options as `alder import avides`:

- **Exchange file** or **Project + solution**. The second reads the files AVIDES writes today: the
  project `.toml`, `solution.json` from `acd run`, and optionally the V-n JSON from
  `acd loads --json`. If the project has no `[loads] category`, enter an aircraft category.
- **Certification basis** and **Amendment**. "Keep current" leaves your contract's basis alone
  (AVIDES does not state one); choosing a basis replaces it and is shown in the preview.
- **Supplement file**: a TOML or JSON file of values the export cannot supply (positions,
  propulsion, ...). It is merged over the import by name and recorded in provenance as `estimated`
  unless it states its own provenance. Use it to close the gaps listed at the right.

![Project plus solution import with a supplement and a chosen certification basis](../images/ui-import-native.png)

The example in the picture merges an AVIDES import into an unrelated example contract, so
validation errors are shown at the right; in your own project they are the real result.
