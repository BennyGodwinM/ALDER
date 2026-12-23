# V-n diagram screen

The V-n tab draws the flight envelope of the open project: load factor n against equivalent airspeed, from the same calculation as `alder vn` (14 CFR Part 23 or 25 by the project's certification basis, or the pinned company plugin).

![The V-n screen, dark theme, point G selected](../images/ui-vn.png)

## What you see

- **Condition selector.** One loading condition at a time (for example full load, no fuel, no payload), or **All** to overlay every condition's envelope and compare them.
- **Summary tiles.** Limit n+ and n−, VA, VD, and which kind of point governs the highest load factor (manoeuvre or gust).
- **Chart.** The envelope is the shaded area. Blue points are manoeuvre points, orange points are gust points, and orange dashed lines are the gust lines. Select a point with the mouse, a tap, or Tab then Enter.
- **Side panel.** For the selected point: speed, load factor, clauses, and the working (the point's description, Δn = n − 1 for gust points, and the weight, wing loading and stall speed of the condition). The "Open in Traceability" link goes to the traceability screen.
- **Tables.** "Points as a table" lists every point as text, and "Assumptions" lists what the calculation assumes. Warnings from the calculation appear above the tiles.
- **Export PNG** saves the chart in the current theme.

![The V-n screen, light theme](../images/ui-vn-light.png)

## States

Loading shows "Loading the V-n diagram…". With no project open the screen says it is empty and points to Import. A project with certification basis `none` has no regulation limits: choose them on the [Load cases screen](cases.md#projects-without-a-certification-basis), your own values (no clause applied) or MIL-A-8861B(AS) Table I (the MIL clauses are cited), and the diagram is drawn from them. The choice is kept for the browser session. If the project cannot be read, fails validation, or the calculation fails, an error names the problem and the fix.

The data comes from `GET /api/vn` on the local server. Values are not estimated by the screen: it only draws what the core returns.
