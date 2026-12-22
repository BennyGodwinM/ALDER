# Releases and updates

## Where to get ALDER

Every release is on the [Releases page](https://github.com/BennyGodwinM/ALDER/releases). Each one lists what changed (the CHANGELOG section for that version) and attaches:

| Platform | Asset |
|---|---|
| Windows (x64) | `alder-vX.Y.Z-x86_64-pc-windows-msvc.zip` |
| macOS (Apple silicon) | `alder-vX.Y.Z-aarch64-apple-darwin.tar.gz` |
| macOS (Intel) | `alder-vX.Y.Z-x86_64-apple-darwin.tar.gz` |
| Linux (x64) | `alder-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz` |

`SHA256SUMS` lists the checksum of every asset. The browser version is not a release asset: the Pages workflow publishes it from `main` at <https://bennygodwinm.github.io/ALDER/app/>.

## Update check

The app compares its own version with the latest release, shows the release notes, and installs only after you accept. Stable builds are never offered pre-releases, drafts are ignored, and the download is verified against `SHA256SUMS` before it is installed.

Status: the version comparison, release parsing, the in-app dialog and the install step (download, checksum check, replace, restart) are in place for `alder ui`. See [the update dialog](src/ui/update.md).

From the command line you can try the logic today:

```
curl -s https://api.github.com/repos/BennyGodwinM/ALDER/releases/latest | alder --check-update
```

Pass a Rust target triple as an argument to choose which asset is matched; the default is the platform the binary was built for.

## How the update flow is verified

The `UI verify` workflow (`.github/workflows/ui-verify.yml`, scripts in `tools/ui-verify`) runs on the Windows runner (macOS is not checked for now). It does the update twice with a debug build of the current code labelled version 0.0.1, clicking "Update and restart" in Chromium each time:

- **Local release.** A newer build is served from a local server with its `SHA256SUMS`.
- **Real release.** The latest release is downloaded from GitHub by the app itself, and the installed program must be byte for byte the one in that release's zip.

Both check that the binary was replaced and that the page returns on the new version with the same project open, from folders and file names containing `&`, `%`, `^`, spaces and parentheses. The workflow also loads every screen in Chromium and WebKit at desktop size and at iPad Pro size, fails on console errors or sideways scrolling on the iPad viewport, checks that Stop on the gust screen reaches the server, and uploads the screenshots as a build artifact.

Not covered: code signing (releases are unsigned until a certificate is configured, see `RELEASING.md`, so Windows SmartScreen and macOS Gatekeeper may warn), a release build as the program being updated (only release builds refuse other download addresses; the download code is the same), networks that need a proxy for the download, and real iPad hardware (WebKit at iPad size is an engine and layout check, not Safari on iPadOS).

**Updating from 0.1.0 on Windows:** 0.1.0 restarts itself in a way that can leave the browser page on "Loading…" after the update. The update itself is installed; close ALDER and start `alder ui` again.
