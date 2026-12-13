# Releases and updates

## Where to get ALDER

Every release is on the [Releases page](https://github.com/BennyGodwinM/ALDER/releases). Each one lists what changed (the CHANGELOG section for that version) and attaches:

| Platform | Asset |
|---|---|
| Windows (x64) | `alder-vX.Y.Z-x86_64-pc-windows-msvc.zip` |
| macOS (Apple silicon) | `alder-vX.Y.Z-aarch64-apple-darwin.tar.gz` |
| macOS (Intel) | `alder-vX.Y.Z-x86_64-apple-darwin.tar.gz` |
| Linux (x64) | `alder-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz` |

`SHA256SUMS` lists the checksum of every asset. iPad and web use the WebAssembly build, which ships once the web front end exists (not yet available).

## Update check

The app compares its own version with the latest release, shows the release notes, and installs only after you accept. Stable builds are never offered pre-releases, drafts are ignored, and the download is verified against `SHA256SUMS` before it is installed.

Status: the version comparison and release parsing are in place and tested (`alder-core::update`). The desktop installer step and the in-app dialog arrive with the first app shell (M1).

From the command line you can try the logic today:

```
curl -s https://api.github.com/repos/BennyGodwinM/ALDER/releases/latest | alder --check-update
```

Pass a Rust target triple as an argument to choose which asset is matched; the default is the platform the binary was built for.
