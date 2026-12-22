# Releasing

Versions follow releases; M1 shipped 0.1.0, and later milestone work can ship in any later version.

1. Move the **Unreleased** entries in `CHANGELOG.md` under a new `## [x.y.z] - date` heading.
2. Bump `[workspace.package] version` in `Cargo.toml` to `x.y.z` in the same PR.
3. Merge to `main`. The release workflow sees the new version, tags `vx.y.z`, builds assets
   (Windows, macOS, Linux; web build once it exists) and publishes a GitHub release whose notes are
   that CHANGELOG section.

Notes come from `scripts/release-notes.sh`; a release without a `## [x.y.z]` CHANGELOG section fails before anything is built, and the PR check `release-check` catches that at review time. If a release run fails midway, re-run it: nothing is tagged until every build has succeeded. See [docs/releases-and-updates.md](docs/releases-and-updates.md).

The app checks the latest release, shows its notes and updates on accept (from M1).

## Signing the Windows binary

Releases are unsigned until a certificate is configured in the repository's Actions secrets. The
release workflow then signs `alder.exe` before packaging and fails if the signature is not trusted
and timestamped. Set up **one** of these:

| Method | Secrets | Variables |
|---|---|---|
| Azure Artifact Signing | `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` | `AZURE_SIGNING_ENDPOINT`, `AZURE_SIGNING_ACCOUNT`, `AZURE_CERTIFICATE_PROFILE` |
| Certificate file (`.pfx`) | `WINDOWS_CERTIFICATE_BASE64`, `WINDOWS_CERTIFICATE_PASSWORD` | none |

Microsoft [lists Azure Artifact Signing](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
as open to organisations in the USA, Canada, the EU and the UK and to individuals in the USA and
Canada. Certificates issued since June 2023 keep their private key in hardware, so a newly bought one
usually cannot be exported to a `.pfx` file.

The `Sign check` workflow tests the `.pfx` script with a self-signed certificate. The Azure step has
not been run, because there is no account yet. macOS notarisation is not set up.
