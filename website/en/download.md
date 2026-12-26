# Downloads and versions

**No release yet.** There are no official installers, prerelease binaries, signatures or download checksums. Developers with a development checkout containing `client/` can [run the offline sample](./start.md).

## Platform status

| Platform | Status |
| --- | --- |
| Windows x64 and WebView2 | Unsigned local test builds passed installation, restart, upgrade and rollback checks. Setup requires the Evergreen WebView2 Runtime |
| macOS and Linux | Not verified or supported |

## Install, upgrade, roll back and uninstall

To explore the interface, [run the offline sample](./start.md). Close the tab and stop the development process to exit.

### What the local tests covered

Setup installs the test build in an isolated directory for the current Windows user. Checks covered the executable, bundled licenses and native dependency inventory. If WebView2 is missing, setup displays a message and exits.

Upgrading and rolling back between two builds of the same code preserved the inventory. A separate test used two different source revisions. The older build created a v3 inventory. The newer build migrated it to v4 on first launch. Here v3 and v4 refer to database formats.

Setup blocks in-place downgrades. Before rolling back, save drafts, finish transfers and exit the app. Back up the newer data separately. Uninstall the newer build while keeping its data, then install the verified older test package.

### When an older build cannot open the inventory

**Back up before upgrading.** Finish transfers, save drafts and close every window. Copy the entire test data directory and record the application version. Protect the backup because it contains hostnames, account names and trust records.

1. If the older build reports that it cannot read the inventory, exit and preserve the newer data directory separately.
2. Restore a copy of the pre-upgrade backup compatible with the older build. Keep the original backup. The copy will lack any profiles and trust decisions made after the upgrade.
3. Restart and check the hosts, favorites, recent logins and fingerprints. Uninstalling leaves Windows credentials intact. Verify the destination and account before connecting.
4. To return to the newer build, exit the older one and save any changes made during the rollback separately. Install the matching newer build. Before launching it, restore a copy of its saved backup. The two backups do not merge automatically.

**If you have no compatible backup, stop the restore.** Keep the existing data and use a verified build that can read its format. Do not delete the inventory or edit the database version number.

**Recovery example.** The older build saved two profiles and one trusted host key. After upgrading, the tester added a third host, verified its fingerprint and signed in with a private key. The older build refused to open the v4 inventory and left its hash unchanged. Restoring the v3 backup brought back the original two profiles. After upgrading again and restoring the saved v4 copy, the inventory held all three profiles, two trusted host keys and one successful login.

Separate installation tests covered upgrades from v1, v2 and v3 inventories to v4. Recovering the older format requires a matching backup. Reverse schema migration is unsupported.

Before release, each official asset needs a verified origin, version, SHA-256 and signing status. Isolated testing must cover installation, restart, configuration migration, rollback to a verified version and uninstall. Never test unofficial packages with real credentials. See the [changelog](./changes.md).
