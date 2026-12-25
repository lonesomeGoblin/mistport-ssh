# Mistport SSH

[简体中文](README.zh-CN.md) · [Quick start](website/en/start.md) · [Workbench](website/en/manual.md) · [Privacy](website/en/privacy.md)

Mistport SSH is a Windows-first desktop client in development. Explore the host directory, terminal tabs, file drafts, transfer queue, monitoring layout and model picker with offline sample data. The desktop development build checks Ed25519 host keys and opens multiple SSH terminals after separate login confirmation. Use only authorized, isolated test hosts. Native Windows credentials and Agent integration still need end-to-end verification. The desktop development build includes [SFTP files, transfers and Linux monitoring](website/en/manual.md). The desktop development build supports local and HTTPS chat with per-request consent. Installers are pending.

## Try the sample workspace

Use Node.js 24, pnpm 12.28.0 and Edge. From the repository root, run

```powershell
pnpm --dir client install --frozen-lockfile --ignore-scripts
pnpm --dir client fixture
```

Open http://127.0.0.1:1421/ and choose a sample host. Returning to the directory preserves tabs and drafts. Reloading resets the sample workspace. A browser cannot access the desktop inventory. Use the [Tauri development instructions](client/README.md) to save profiles, favorites and single-hop routes locally. SQLite stores metadata such as addresses and usernames in plain text. Use test data only.

Read the [build guide](client/README.md), [contribution guide](CONTRIBUTING.md), [security policy](SECURITY.md), [roadmap](ROADMAP.md) and [change log](CHANGELOG.md). Original project code is licensed under [Apache-2.0](LICENSE). Third-party components retain their own licenses.
