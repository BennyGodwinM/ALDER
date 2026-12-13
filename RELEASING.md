# Releasing

Versions are tied to milestones: M1 ships 0.1.0, M2 0.2.0, and so on.

1. Move the **Unreleased** entries in `CHANGELOG.md` under a new `## [x.y.z] - date` heading.
2. Bump `[workspace.package] version` in `Cargo.toml` to `x.y.z` in the same PR.
3. Merge to `main`. The release workflow sees the new version, tags `vx.y.z`, builds assets
   (Windows, macOS, Linux; web build once it exists) and publishes a GitHub release whose notes are
   that CHANGELOG section.

Notes come from `scripts/release-notes.sh`; a release without a `## [x.y.z]` CHANGELOG section fails before anything is built, and the PR check `release-check` catches that at review time. If a release run fails midway, re-run it: nothing is tagged until every build has succeeded. See [docs/releases-and-updates.md](docs/releases-and-updates.md).

The app checks the latest release, shows its notes and updates on accept (from M1).
