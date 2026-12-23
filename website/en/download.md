# Downloads and versions

**No release yet.** There are no official installers, prerelease binaries, signatures or download checksums. Developers with a development checkout containing `client/` can [run the offline sample](./start.md).

## Platform status

| Platform | Status |
| --- | --- |
| Windows x64 and WebView2 | First target. The offline sample has launched in Edge and in a WebView2 development build. Installer verification is pending |
| macOS and Linux | Not verified or supported |

## Install, upgrade, roll back and uninstall

There are no desktop installation or upgrade steps yet. The source preview requires no client installer. Close the tab and stop the development process to exit.

Before release, each official asset needs a verified origin, version, SHA-256 and signing status. Isolated testing must cover installation, restart, configuration migration, rollback to a verified version and uninstall. Never test unofficial packages with real credentials. See the [changelog](./changes.md).
