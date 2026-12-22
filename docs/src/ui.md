# The ALDER app

`alder ui [contract.toml]` starts the app on this computer (127.0.0.1 only) and prints its address. Open it in a browser.

- **Tabs.** Overview, Project, Import, V-n, Load cases, Spanwise, [MIL](ui/mil.md), Report & FEA and Traceability. On an iPad-width window the tabs become a bottom icon bar. Plugins is at the right of the tab bar (in the header on narrow windows).
- **Theme.** The Theme button cycles system, dark and light. The choice is remembered.
- **Status bar.** Shows whether the core is ready, the contract version and the app version.
- **Welcome.** Shown when no project is open. Start with `alder ui <contract.toml>` to open one.

Most screens are placeholders while they are built one at a time; the [plugin manager](plugins/manager.md) is complete.

Charts in the app are drawn as inline SVG by a small shared helper (`ALDER.chart`), so they follow the theme and export as PNG.
