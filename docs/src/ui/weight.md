# Weight and balance screen

The **Weight** tab of [`alder ui`](../ui.md) shows the loading conditions of the open project, with the same numbers as [`alder wb`](../weight-balance.md). It is in the desktop app and in the [browser version](../web.md).

![Weight and balance screen](../images/ui-weight-desktop.png)

The example `light_twin_wb_far23.toml` has named loadings and a CG envelope.

- **Envelope** plots mass against centre of gravity with the forward and aft limits. Numbered points are your loadings, with a dashed line for fuel burn. Squares are the limit cases ALDER adds, circles the combinations it derives from the variable items. The table below lists mass, CG, inertias and the envelope status of every condition.
- Select a point or a row to see its mass properties and the variable items it carries. Limit cases that no loading of the items can reach are listed there too.
- **Mass items** lists every item with its position and how it is spread.
- **Distributions** shows the spread mass along one wing semi-span and the mass along the fuselage for one condition. These feed inertia relief.
- **Add loading**, **Edit loading** and **Delete loading** change `[[mass.loadings]]` in the project file. **Undo** takes the last change back.
- **Import CSV** replaces all mass items with a [CSV list](../weight-balance.md), after you confirm. Named loadings refer to items by name, so a file that drops one of those names stops the calculation until you fix it or undo.

The envelope itself and single items are edited on the [Project editor](project.md). Lateral CG limits and tank CG shift are not covered.
