# Update dialog

Click the version at the right of the status bar ("Check for updates"). ALDER asks GitHub for the latest release only when you do this; nothing is checked in the background and nothing about your project is sent.

If a newer version exists, the dialog shows its release notes (the CHANGELOG section) and three choices: **Skip this version** (remembered in this browser), **Later**, and **Update and restart**.

**Update and restart** downloads the asset for your platform from this project's GitHub releases, looks its SHA-256 up in the release's `SHA256SUMS` and compares them, unpacks the program, runs it once with `--version` to confirm it is the release you were offered, replaces the running ALDER and starts the new one on the same address with the same project; the page reloads by itself. On Windows the new copy runs in a console window of its own, and closing that window stops ALDER. A download that does not match its checksum is discarded and nothing is changed. Cancel stops the download. Your project files are never touched. The checksum protects against a damaged or swapped download, not against a compromised release; the packages are not code-signed yet. If your platform has no asset, or the update fails, the dialog names the problem and links the release page so you can install by hand. If ALDER cannot replace itself (for example it is installed where you cannot write), it says so and changes nothing.

If the page ever stays on **Loading…** for more than 20 seconds it says so: reload it, and if that does not help close ALDER and start it again. Updating from 0.1.0 on Windows to 0.2.0 can end that way (the new version is installed); later releases close the old version's connections when they take over.

If GitHub cannot be reached, the dialog says so and offers the Releases page. Escape closes the dialog.

The same check is available from the command line: `curl -s https://api.github.com/repos/BennyGodwinM/ALDER/releases/latest | alder --check-update`.
