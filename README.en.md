# Mistport SSH

[简体中文](README.zh-CN.md) · [Quick start](website/en/start.md) · [Workbench](website/en/manual.md) · [Privacy](website/en/privacy.md)

Mistport SSH is a Windows-first desktop client in development. Explore the host directory, terminal tabs, file drafts, transfer queue, monitoring layout and model picker with offline sample data. SSH, SFTP, model requests and installers are unavailable. Keep real credentials out of this preview.

## Try the sample workspace

Use Node.js 24, pnpm 12.28.0 and Edge. From the repository root, run

```powershell
pnpm --dir client install --frozen-lockfile --ignore-scripts
pnpm --dir client fixture
```

Open http://127.0.0.1:1421/ and choose a sample host. Returning to the directory preserves tabs and drafts. Reloading resets the sample workspace. The default development server on port 1420 starts with an empty inventory.

Read the [build guide](client/README.md), [contribution guide](CONTRIBUTING.md), [security policy](SECURITY.md), [roadmap](ROADMAP.md) and [change log](CHANGELOG.md). Original project code is licensed under [Apache-2.0](LICENSE). Third-party components retain their own licenses.
