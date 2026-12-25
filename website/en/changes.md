# Changelog

## In development · Unreleased

- The directory includes groups, search, favorites and host details.
- The desktop app saves profiles and single-hop routes locally. After a conflicting edit, the list refreshes and the form retains the unsaved draft.
- Sample workspaces provide terminal tabs, file drafts, monitoring, a download queue and a model chooser.
- Four themes, accent colors and background cropping are available.
- The desktop app supports direct and single-hop SSH. It checks gateway and destination fingerprints separately and blocks changed keys.
- The Windows development build opens multiple live terminals after separate login confirmation. Disposable Windows runners verified credential storage, retrieval and cleanup, plus session-bound login through the system OpenSSH Agent. The native password prompt still needs a separate test.
- The terminal now repaints the blinking block cursor at each color change to reduce idle CPU usage.
- Inventory schema v4 adds key and certificate authentication with native file selection on each login. It stores the latest login only after the first terminal attaches. Older builds cannot open it. Close the app and back up the test directory before upgrading.
- The desktop build adds [SFTP and Linux monitoring](./manual.md). After a disconnect, sign in again to resume a transfer after offset and content checks.
- The desktop development build adds [per-request model consent](./manual.md) and terminal command review.
- Windows x64 development builds add per-user installation and checks for bundled notices. See the [local installation tests](./download.md).

No official installer is available. Testers with preview source can follow the [quick start](./start.md) to try the isolated sample. See the [roadmap](./roadmap.md) for upcoming checks.
