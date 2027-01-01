# Gust and turbulence screen

The **Gust & turbulence** tab of [`alder ui`](../ui.md) runs the 14 CFR 25.341 dynamic analyses on the open project, with the same numbers as `alder gust` and `alder turbulence`. It is in the desktop app and in the [browser version](../web.md). It needs `cert_basis = "far25"`; any other project shows the problem and the next step instead of results.

![Gust and turbulence screen, desktop](../images/ui-gust-desktop.png)

The analyses are slow (about 10 to 30 seconds on the flexible transport example; nacelle loads about two minutes), so nothing is computed until you press **Run analysis**. While it runs the screen shows the elapsed time and a **Stop** button. Stop ends the computation: in the browser version the run is in its own worker thread, and the desktop app tells its local server to abandon it (closing or reloading the page does the same). The choices are locked until the run ends or you stop it. Your choices are kept for the session.

- **Method.** *Discrete gust 25.341(a)* (1-cosine gust, gradient distances 30 to 350 ft) or *Continuous turbulence 25.341(b)* (von Karman spectrum, limit increment = design U-sigma times A-bar).
- **Axis.** *Vertical* uses the symmetric wing model (with the tail when the project has `[longitudinal]`); *Lateral* uses the sway, yaw and roll model with the vertical tail and wing.
- **Unsteady lift.** On (default) uses indicial lift growth and the gust penetration delay along the span; off uses quasi-steady strip lift, which runs in a second or two.
- **Correlated loads** (vertical). Adds the table of loads that go with each quantity at its limit (AC 25.341-1 6.3.2.3).
- **Compare with discrete gust** (vertical turbulence). Adds the discrete gust value and names which case governs each quantity.
- **Case** (lateral discrete gust). *Standard*, *Multi-axis 25.341(c)* (0.85 times the root sum of squares of the vertical and lateral results), *Round-the-clock* (one gust at any angle) or *Nacelle loads 25.341(c)* (six forces and moments at each wing engine, with the governing gust or turbulence case and the 25.371 gyroscopic moments; each table says whether the engines move on flexible mounts (`mount_modes`) or are rigid).

Results are grouped by loading condition and design point. The flexible results show the flexible and rigid limit increments side by side with their ratio; the largest ratio is marked. The rigid-heave closed-form table for the vertical gust follows, with the preliminary n up and n down. Warnings and the assumptions (the modes may be synthetic placeholders; the model is wing-only with 2D indicial lift; this is not a compliance method) are listed under the results, and the time the run took is shown in the summary.

When the project has `[[high_lift.speed_devices]]`, every run also repeats the analysis with each device extended (25.373(a)), up to the device's maximum speed (point DD). Each device and loading condition gets its own table with the increment, the 1 g value and the two limit totals. The run takes longer, roughly once more per device. Multi-axis and round-the-clock results are for the clean airplane only.

In the browser version the run takes roughly 1.4 times as long as on the desktop (Chromium, flexible transport example: vertical gust 15 s, vertical turbulence 20 s, lateral multi-axis 34 s, lateral turbulence 2 s). Keep the tab open until the result appears.
