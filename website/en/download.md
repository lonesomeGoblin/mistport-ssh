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

Setup installs the test build in an isolated directory for the current Windows user. Checks covered the executable, bundled licenses and native dependency inventory. Setup checks the registered WebView2 version. If it finds no valid entry, interactive setup asks you to install the runtime and exits. Silent setup stops without a prompt.

Upgrading and rolling back between two builds of the same code preserved the inventory. A separate test used two different source revisions. The older build created a v3 inventory. The newer build migrated it to v4 on first launch. Here v3 and v4 refer to database formats.

### Choose a setup option

**Back up before clicking Next to upgrade or roll back.** Save drafts, finish transfers and exit the app. Follow the backup steps below for the installed version. The test installer offers different choices depending on that version.

- **Reinstalling the same version** selects **Add/Reinstall components** by default. The other option uninstalls the app.
- **Upgrading** selects **Uninstall before installing** by default. If you have no backup yet, click **Cancel** on this page. In testing, cancellation preserved the installation record and the hashes of the app and uninstaller.
- **Rolling back** disables **Do not uninstall**. The older installer cannot overwrite the newer build in place. Back up the newer data separately, uninstall the newer build and install the verified older test package.

### Keep your inventory when uninstalling {#uninstall-data}

The uninstaller may ask you to choose a language first. To keep the host inventory, leave the **Delete the application data** checkbox clear. It is unchecked by default in the test builds. An older build may still be unable to read the newer inventory.

**Close both the installed app and the development build. Keep backups outside the app data directory.** The default Windows installation uses `%LOCALAPPDATA%\io.github.lonesomegoblin.mistport-ssh`. Check the directory name if your test build has a different application identifier.

- The installed app uses `profiles.sqlite3` in this directory. A development build with the same identifier uses `development\profiles.sqlite3`.
- Selecting the checkbox and confirming removal clears the entire app data directory. This can remove profiles, trust records, the development subdirectory and any backups or downloads stored inside.
- The uninstall script also attempts to remove the roaming directory `%APPDATA%\io.github.lonesomegoblin.mistport-ssh`. Keep backups in a protected location outside both directories.

In both isolated tests, selecting the checkbox and clicking **Cancel** preserved the inventory. In the first test, the host list was empty after confirming deletion and reinstalling. Restoring a copy of the same-version backup with the app closed brought back the test host on both subsequent launches. In the second test, confirming deletion also removed an empty test inventory placed in the development subdirectory. Neither test launched the development build or put data in the roaming directory.

### If you cancel an upgrade

- **Before removal**, click **Cancel** in the uninstall confirmation window. When you return to the setup options, click **Cancel** again. The older build still launched in testing.
- **After removal**, cancelling on the new installation folder page does not bring back the older build. If the new build has not been installed and the inventory has not been migrated, back up the retained data first. Reinstall from the verified original installer, then launch the app and check the host list.

Both tests used two builds of the same code with data deletion left unchecked. After reinstallation, the single offline test profile was still present and the inventory file had the same checksum.

### When an older build cannot open the inventory

**Back up before upgrading.** Finish transfers, save drafts and close every window. Copy the entire test data directory and record the application version. Protect the backup because it contains hostnames, account names and trust records.

1. If the older build reports that it cannot read the inventory, exit and preserve the newer data directory separately.
2. Restore a copy of the pre-upgrade backup compatible with the older build. Keep the original backup. The copy will lack any profiles and trust decisions made after the upgrade.
3. Restart and check the hosts, favorites, recent logins and fingerprints. Uninstalling leaves [Windows credentials](./privacy.md) intact. Verify the destination and account before connecting. Select and confirm the download folder again before transferring files to it.
4. To return to the newer build, exit the older one and save any changes made during the rollback separately. Install the matching newer build. Before launching it, restore a copy of its saved backup. The two backups do not merge automatically.

**If you have no compatible backup, stop the restore.** Keep the existing data and use a verified build that can read its format. Do not delete the inventory or edit the database version number.

**Recovery example.** The older build saved two profiles and one trusted host key. After upgrading, the tester added a third host, verified its fingerprint and signed in with a private key. The older build refused to open the v4 inventory and left its hash unchanged. Restoring the v3 backup brought back the original two profiles. After upgrading again and restoring the saved v4 copy, the inventory held all three profiles, two trusted host keys and one successful login.

Separate installation tests covered upgrades from v1, v2 and v3 inventories to v4. Recovering the older format requires a matching backup. Reverse schema migration is unsupported.

Before release, each official asset needs a verified origin, version, SHA-256 and signing status. Isolated testing must cover installation, restart, configuration migration, rollback to a verified version and uninstall. Never test unofficial packages with real credentials. See the [changelog](./changes.md).
