# The ALDER app

`alder ui [contract.toml]` starts the app on this computer (127.0.0.1 only) and prints its address. Open it in a browser.

- **Tabs.** Overview, Project, Import, Weight, V-n, Load cases, [Analyses](ui/analyses.md), Margins, Spanwise, Gust & turbulence, [MIL](ui/mil.md), Report & FEA and Traceability. On an iPad-width window the tabs become a bottom icon bar. Plugins is at the right of the tab bar (in the header on narrow windows).
- **Theme.** The Theme button cycles system, dark and light. The choice is remembered.
- **Status bar.** Shows whether the core is ready, the contract version and the app version.
- **Welcome.** Shown when no project is open. Start with `alder ui <contract.toml>` to open one.

Each screen has its own page in this guide; plugins are covered by the [plugin manager](plugins/manager.md).
The same app also runs [in the browser](web.md). Every load command is on the
[Analyses screen](ui/analyses.md), and every `alder import` source is on the
[Import screen](ui/import.md).

Charts in the app are drawn as inline SVG by a small shared helper (`ALDER.chart`), so they follow the theme and export as PNG.
