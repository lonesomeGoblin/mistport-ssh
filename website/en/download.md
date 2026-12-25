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

The tests used the same application code with two version numbers and a separate data directory. Setup installs for the current Windows user. Checks covered the executable, packaged licenses and native dependency inventory. If WebView2 is missing, setup displays a message and exits.

The upgrade preserved the host inventory. Setup blocked an in-place downgrade. For rollback, the test closed the app, uninstalled the newer build while keeping data, and reinstalled the verified older test package. Database hashes matched before and after each operation.

**Rollback across database schema versions still needs verification.** For example, older builds cannot read the v4 inventory. Before a test upgrade, finish transfers, save drafts, close all windows and back up the test directory. For recovery, use a separate copy of a backup compatible with the older build and preserve the newer data. Uninstalling leaves Windows credentials in place.

Before release, each official asset needs a verified origin, version, SHA-256 and signing status. Isolated testing must cover installation, restart, configuration migration, rollback to a verified version and uninstall. Never test unofficial packages with real credentials. See the [changelog](./changes.md).
