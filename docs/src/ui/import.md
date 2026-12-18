# Import screen

> **Status: implemented.** Design mockup 02. Needs `alder ui <contract.toml>` (an open project).

ALDER works fully without importers; the contract is filled in directly. This screen adds optional
adapters that read an export file and merge it into the open contract. It runs the same code as
`alder import avides` and `alder import orion`.

![The Import screen after an ORION import was previewed](../images/ui-import-preview.png)

## Use

1. Pick the adapter: **AVIDES** (sizing, configuration, mass and CG; an AVIDES exchange file, `.toml` or `.json`) or **ORION**
   (aero coefficients and sectional loads; an `orion-to-alder` exchange file, `.json` or `.toml`).
   Type the path of the file, or choose **Browse…** to pick it.
2. **Dry run** shows the preview and writes nothing. **Import** shows the same preview with
   **Apply N changes**.
3. The preview lists every contract field the import changes: the current value, the incoming
   value, the unit, and the action (*new*, *replaces current*, *not provided, keep*). Fields that
   already match are not listed. Importer notes, missing values (gaps) and the contract's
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
- ORION loads are added to an existing contract, so ORION needs an open project. Without one the
  AVIDES preview still works, but cannot be applied.
- A preview is held in memory for the session only; nothing is uploaded anywhere.

## Not yet in this screen

AVIDES native project plus solution import, `--supplement` files, and choosing the certification
basis. Use `alder import avides --help` for those.
