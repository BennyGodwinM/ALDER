# Wing box margins screen

The **Margins** tab of [`alder ui`](../ui.md) shows the preliminary wing, tail and fuselage box margins of safety of the open project, with the same numbers as [`alder box`](../box.md). It is in the desktop app and in the [browser version](../web.md).

![Wing box margins screen](../images/ui-margins-desktop.png)

The project needs a `[wing_box]`, `[[tail_boxes]]` or `[fuselage_box]` section and material allowables; without them the screen says what to add. The example `light_twin_wing_box.toml` has all of them.

With more than one box, choose it above the figures; each button shows the lowest margin of its box, and the screen opens on the lowest one. Wing and tail sections are placed by span fraction η, fuselage sections by station x.

- The four figures at the top are the lowest margin of the chosen box, the number of negative margins, the number of sections and the load case behind the lowest margin.
- Choose a section with the **η** (or **x**) buttons. The screen opens on the section with the lowest margin.
- Each row is one check of one element: the method, the governing load case, the applied and allowable stress and the margin. The rows are sorted with the lowest margin first; **Show all** lists the rest. Margins under 0.15 are marked orange and negative margins red.
- A project with `cert_basis = "none"` uses the limits you chose on the [Load cases screen](cases.md#projects-without-a-certification-basis) (your own or MIL-A-8861B(AS) Table I) and states them under the heading. Tail boxes need a civil certification basis.

This is preliminary sizing with idealised boxes and textbook methods, not a stress substantiation. The assumptions are listed under the table.
