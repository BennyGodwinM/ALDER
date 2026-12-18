# Project editor

The **Project** tab edits the contract file directly. It is the same native input model that `alder new` writes, so a project filled in here needs no AVIDES or ORION. Every change is written to the file when you leave a field (Tab or Enter), and nothing is written that would stop the file parsing as a contract.

![Mass and CG](../images/project-mass.png)

## Sections

The list on the left groups the contract tables:

| Section | Tables |
|---|---|
| Identity | `aircraft`, `frame`, `provenance` |
| Mass & CG | `mass.items`, `mass.conditions` |
| Geometry | `surfaces`, `fuselage`, `structure`, `wing_box` |
| Aero | `aero`, `rudder`, `aileron`, `control_surfaces`, `directional`, `longitudinal` |
| Powerplant | `propulsion`, `gear` |
| Limits & speeds | `speeds` |
| Load cases | `angular_conditions`, `flexible`, `plugins` |

The forms are generated from the contract's JSON Schema, so every field the schema has is editable here, with its unit, its description, and a star for a required value. A red count on a section name is the number of validation errors in it.

- **Numbers and choices.** Leave a field empty to remove an optional value (a placeholder shows the default). A required value cannot be cleared.
- **Lists.** Mass items, conditions, surfaces and similar lists are tables; Add and Remove change rows. Lists with many columns open each row as a card. Removing a row asks first.
- **Optional values.** Optional fields that are not set are collapsed under "N optional fields not set"; open it to fill one in. On a narrow (iPad) window the section list becomes a row of chips above the form.
- **Optional tables.** A table that is not in the file shows "Add …"; a present one has Remove.

## Checking

The validator of `alder validate` runs after every edit. The Validation panel lists each issue with its field path and the action to take; choosing one moves focus to the field. A field with an issue shows the message under it (in table cells, as a tooltip). **Validate** reloads the file and checks it again, so it also picks up edits made in a text editor.

## Undo

**Undo** steps back through this session's edits and restores the file's previous text exactly. Comments and layout of a hand-written TOML contract are kept by every edit.

JSON contracts open read-only: edits need a TOML contract.

![Validation](../images/project-validation.png)

![iPad width](../images/project-ipad.png)

Contract: [Data contract](../concepts/data-contract.md).
