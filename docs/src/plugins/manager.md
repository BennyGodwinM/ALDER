# Plugin manager

> **Status: implemented (first version).** Design mockups 18 and 19. Needs a browser; ALDER has
> no native window yet, so the screen is served by the program itself.

`alder ui [contract.toml] [--port N] [--open]` starts a small web server on `127.0.0.1` and prints
its address. Open it in any browser. With a contract file the manager works on that project; without
one it works on your own and your organisation's plugin folders only.

![The Plugins screen: installed plugins, trust, source, project use, and parameter overrides](../images/plugins-manager.png)

## What you can do

- **See what is installed.** Plugins are listed from the project's `plugins/` folder, the folders
  in `ALDER_PLUGIN_PATH` (organisation) and `~/.alder/plugins` (yours). Each row shows the trust
  state (signed by a trusted key, signed by an unknown key, unsigned, invalid), the source folder
  and whether the project uses it. "Pinned" means the contract has a `[[plugins]]` entry for that
  version; "Hash mismatch" means the installed content no longer matches the pinned `sha256`.
- **Install a `.alderplugin` file.** "Install plugin…" opens a file chooser. ALDER unpacks the
  package into a scratch folder with the same checks as `alder plugin install` (no unsafe paths,
  size caps), validates it, runs its golden tests and checks the signature, then shows the result
  before anything is installed (second screenshot). You choose where it goes: this project, your
  plugins, or the organisation folder. A plugin that fails validation, or that your trust policy
  (`require_signed`) refuses, cannot be installed.
- **Use it in this project.** "Use in this project" adds `[[plugins]]` with the version and the
  content hash to the contract. "Stop using" removes it. Your comments and layout in the contract
  file are kept.
- **Override parameters.** Pinned plugins list their parameters with the allowed range. A value
  outside the range is refused with the range in the message. "Reset to default" removes the
  override. Every edit is checked by the contract parser before it is written.
- **Update.** When another version of a pinned plugin is installed, "Use version X in this
  project" switches the pin to it (install the new version first, it is added alongside). Parameter
  overrides carry over where the new version has the parameter and the value is in its range; the
  message names any that did not.
- **Remove.** "Remove this version" deletes the plugin folder from your plugins or the project's
  plugin folder after a confirmation. It is refused while the project uses that version, and for
  the organisation folder, which its administrator owns.

![Install screen: validation result, trust warning and install location](../images/plugins-install.png)

## JSON contracts

Using, stopping use of, switching version of and overriding parameters of a plugin also work when the
project contract is a `.json` file. A JSON file is rewritten with its keys sorted alphabetically and
two-space indentation (the values are unchanged); a TOML file keeps its comments and layout. In both cases the edit
is parsed as a contract before it is written, and nothing is written if that fails.

## Click-through test

`NODE_PATH=$(npm root -g) node scripts/ui_e2e_plugins.js target/release/alder shots/` drives the manager in
headless Chromium: it installs two versions of the example plugin, uses one, overrides a parameter (and
checks the range message), switches to the other version, removes the old one and checks the contract file.
It needs Node and Playwright and is not part of CI.

## Plugins that run code

A plugin with a WebAssembly `compute` module (Tier 3 of the [design](design.md)) shows a warning
row "Runs code" when you inspect the package. After installing, select it: the side panel lists
each module with its source file, inputs, outputs and limits. "Use in this project" stays
disabled until you choose "Review and approve code…" and confirm. The approval covers that plugin
id, version and content hash only, and "Withdraw approval" removes it. It is the same approval as
`alder plugin approve` (`~/.alder/approved_compute.toml`).

## What it does not do yet

- The other screens in the mockups (V-n, load cases, spanwise, report) are not part of this
  interface yet; use the command line for those.
- Not verified on Mac, iPad or a hosted web build. The manager is plain HTML and JavaScript over a
  local JSON interface, so it should move to those targets, but only Linux was run.

## Safety

The server listens on the loopback address only. It refuses requests whose `Host` header is not
`127.0.0.1` or `localhost` on its own port, and every change needs a per-run token that only the
page it serves contains, so another web page cannot drive it. Plugin text is shown as text, never
as HTML. Nothing here runs plugin code.
