# Wing box margins screen

The **Margins** tab of [`alder ui`](../ui.md) shows the preliminary wing box margins of safety of the open project, with the same numbers as [`alder box`](../box.md). It is in the desktop app and in the [browser version](../web.md).

![Wing box margins screen](../images/ui-margins-desktop.png)

The project needs a `[wing_box]` section and material allowables; without them the screen says what to add. The example `light_twin_wing_box.toml` has both.

- The four figures at the top are the lowest margin of the whole box, the number of negative margins, the number of sections and the load case behind the lowest margin.
- Choose a wing section with the **η** buttons. The screen opens on the section with the lowest margin.
- Each row is one check of one element: the method, the governing load case, the applied and allowable stress and the margin. The rows are sorted with the lowest margin first; **Show all** lists the rest. Margins under 0.15 are marked orange and negative margins red.
- A project with `cert_basis = "none"` uses the limit load factors you entered on the [Load cases screen](cases.md).

This is preliminary sizing with an idealised two-spar box and textbook methods, not a stress substantiation. The assumptions are listed under the table.
