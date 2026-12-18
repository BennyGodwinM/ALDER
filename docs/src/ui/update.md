# Update dialog

Click the version at the right of the status bar ("Check for updates"). ALDER asks GitHub for the latest release only when you do this; nothing is checked in the background and nothing about your project is sent.

If a newer version exists, the dialog shows its release notes (the CHANGELOG section) and three choices: **Skip this version** (remembered in this browser), **Later**, and **Download**, which opens the asset for your platform. Compare the download with `SHA256SUMS` from the release before installing. This build does not install the update itself yet. If GitHub cannot be reached, the dialog says so and offers the Releases page. Escape closes the dialog.

The same check is available from the command line: `curl -s https://api.github.com/repos/BennyGodwinM/ALDER/releases/latest | alder --check-update`.
