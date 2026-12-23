# ALDER in the browser

The web version runs the same app as `alder ui` entirely inside your browser. There is no server and nothing to install: the engine is compiled to WebAssembly, and a service worker answers the page's requests from it.

Open it at **<https://bennygodwinm.github.io/ALDER/app/>**.

## What stays where

- **Nothing is uploaded.** Contract files, plugins, results and reports live in your browser's storage (IndexedDB). The site only serves the program files.
- **It works offline** after the first visit: the browser keeps a copy of the program. With a connection you always get the version the site serves; without one, or if the site does not answer within 8 seconds, the kept copy starts.
- Storage belongs to this browser profile and this address. Download your contract file and reports to keep a copy; clearing site data in the browser deletes your projects. The welcome screen has a **Clear everything stored here** button.

## Opening a project

On the welcome screen, drop a contract `.toml` file on the box or choose one, or pick one of the built-in examples (fictional aircraft). **New project** creates a file from a template under `/projects/`. Everything else works as described in [The ALDER app](ui.md): V-n diagram, load cases, spanwise loads, dynamic gust and turbulence (the example "Transport with flexible modes"), report and FEA export (files download to your computer), traceability and plugins (install a `.alderplugin` package from your computer).

## Differences from the desktop app

| | Desktop (`alder ui`) | Web |
|---|---|---|
| Files | Paths on your disk | Stored in the browser; open by upload |
| Import (AVIDES, ORION, mass list, normal modes) | Reads files by path or files you choose | Choose the exported files from your computer (open or create a project first, then use the Import screen) |
| Saving | The contract file is on your disk | **Save contract** in the header writes the contract back to the file you opened (Chrome and Edge; a new project or an example asks where to save). Safari and Firefox download a copy. Each exported report or FEA file has a **Download** button |
| Memory and file size | Your computer's memory | The browser's limit per tab; the examples peak under 10 MB. A run that does not fit stops with a message. Files over 20 MB are refused |
| Updates | In-app update dialog | Always the version the page serves; reload to get a new one |
| Speed | Native | WebAssembly: every screen's request takes about 5 to 35 ms on the transport example (report export about 1.5 times the native time). Flexible gust and turbulence take longer: see [Gust and turbulence](ui/gust.md) |

Needs a current Chrome, Edge, Firefox or Safari. Where service workers are missing (some private windows and in-app browsers, lockdown modes, plain http) the page runs the engine itself: the header says **online only**, ALDER needs a connection to load, and two tabs open at once each keep their own copy of your projects, so use one. Not verified on real iPad hardware; the automated check runs WebKit at iPad Pro size.

## How it is built and checked

`scripts/build-web.sh` builds the `alder-web` crate for `wasm32-wasip1` and copies it with `web/sw.js`, the page for browsers without service workers (`web/nosw.js`) and a vendored WASI shim into `site/app/`. With `WASM_OPT` set (CI installs binaryen) the engine is also run through `wasm-opt`, about 10 % smaller before compression. The Pages workflow publishes it with the guide. The `UI verify` workflow loads the built site in Chromium and WebKit (desktop and iPad Pro size), opens an example, visits every screen, uploads a contract, exports a report and reloads to check the project is kept. In Chromium it also stops the service worker, cuts the network and checks that ALDER starts again.
