# Mistport SSH

[简体中文](README.zh-CN.md) · [Quick start](website/en/start.md) · [Workbench](website/en/manual.md) · [Privacy](website/en/privacy.md)

Mistport SSH is a Windows-first desktop SSH client. Try the host directory, workbench, file drafts and model picker offline. **There is no official installer or automatic update yet.**

The desktop development build supports direct and single-hop SSH, separate Ed25519 fingerprint checks for the gateway and destination, multiple terminals, [SFTP and Linux monitoring](website/en/manual.md). Review and authorize each request before sending data to a local model or HTTPS endpoint.

Use synthetic data in an authorized, isolated environment. The [Windows x64 build guide](client/README.md) covers building and checking unsigned NSIS test installers. Disposable Windows runners verified credential storage, retrieval and cleanup, plus session-bound login through the system OpenSSH Agent. The native password prompt still needs a separate test.

## Try the sample workspace

Use Node.js 24, pnpm 12.28.0 and Edge. From the repository root, run

```powershell
pnpm --dir client install --frozen-lockfile --ignore-scripts
pnpm --dir client fixture
```

Open http://127.0.0.1:1421/ and choose a sample host. Returning to the directory preserves tabs and drafts. Reloading resets the sample workspace. A browser cannot access the desktop inventory. Use the [Tauri development instructions](client/README.md) to save profiles, favorites and single-hop routes locally. SQLite stores metadata such as addresses and usernames in plain text. Use test data only.

Read the [build guide](client/README.md), [contribution guide](CONTRIBUTING.md), [security policy](SECURITY.md), [roadmap](ROADMAP.md) and [change log](CHANGELOG.md). Original project code is licensed under [Apache-2.0](LICENSE). Third-party components retain their own licenses.
