# Spanwise loads screen

The **Spanwise** tab of [`alder ui`](../ui.md) plots shear, bending moment and torque along the wing semi-span for the critical cases of the open project. It shows the same numbers as `alder loads`, computed when the screen opens.

![Spanwise screen, desktop](../images/ui-spanwise-desktop.png)

- **Quantity tabs.** Shear, Bending and Torque choose the large chart. The other two stay below it on wide windows; on an iPad-width window only the large chart is shown.
- **Case.** The default is the governing case for the chosen quantity (the largest absolute root value). Pick any critical case from the list, with its clause.
- **Envelope.** The checkbox adds the maximum and minimum over all cases as dashed lines.
- **Markers.** Dashed orange lines mark engines and gear legs that are off the centreline, at their semi-span station.
- **Component breakdown.** The side panel lists the root shear and bending contribution of each source (wing aerodynamic lift, section pitching moment, wing structure, engines, fuel and so on). The rows add up to the net root load.
- **Critical cases.** The table under the charts gives the maximum and minimum root shear, bending and torsion, each with the case it comes from.

Loads are **limit loads** on the right wing; ultimate is the stated factor times limit. Where point masses differ between the wings, the left wing has its own entries in the case list, marked `(left wing)`, and the governing case is chosen from both sides. Bending is the moment about the axis across the elastic axis, torque is about the elastic axis, positive nose-up.

The aero distribution is labelled on the screen: *Schrenk estimate, not CFD* (or *Weissinger lifting-surface estimate, not CFD* with `aero.span_loading = "weissinger"`) unless the project carries imported sectional loads (from ORION or AVL), which are then scaled to the wing lift. See [the span loading method](../concepts/load-cases.md#swept-or-twisted-wings-the-span-loading-method). Warnings from the V-n and wing-load calculation and the assumptions are listed in the side panel.

If no project is open, the project cannot be read, or it has errors, the screen shows the problem and the next step instead of charts. Projects with `cert_basis = "none"` use the limit load factors entered on the [Load cases](../ui.md) screen; until they are entered, this screen says so and links there.

![Spanwise screen, iPad width](../images/ui-spanwise-ipad.png)
