# Quick start

Client source is pending publication. These steps apply to testers who already have the development preview. You need a source tree containing `client/`. Use Windows x64, Edge, Node.js 24 and pnpm 12.28.0. Without a checkout, read the [workbench guide](./manual.md) and [release status](./download.md).

::: warning Use sample data only
Do not enter real hosts, keys, passwords or API credentials. A green indicator and terminal output in this preview do not establish an SSH connection.
:::

## Start locally

Run these commands in PowerShell at the project root. The initial dependency installation needs network access.

```powershell
pnpm --dir client install --frozen-lockfile --ignore-scripts
pnpm --dir client fixture
```

Open the local address printed by the command in Edge. The directory should list nine sample hosts. Keep the local process running. You can disconnect from the internet after startup. The client interface is currently in Chinese.

## Open your first sample host

1. Press **Ctrl + K** and enter `web`.
2. Click the first result. Review the username, authentication method and route on the right. The star only toggles favorites.
3. Select **连接并打开终端** (Connect and open terminal). The workbench opens with one terminal tab.
4. Select **← 连接中心** (Directory). Open the same host again to reuse its tab.

Select **断开连接** (Disconnect) to end all sample terminals for that host. To stop the preview, close the browser tab and press **Ctrl + C** in PowerShell. No desktop application was installed.

## Add a profile

Choose **新建连接** (New connection). Use `lab-a`, `lab.example.invalid` and `demo` for the name, host and username. The port defaults to 22 and must be an integer from 1 to 65535. Choose SSH Agent to avoid entering a password. **保存** (Save) keeps the directory open. **保存并连接** (Save and connect) opens the sample workbench. Names must be unique regardless of case. Reloading discards the new profile.

## Authentication, jump hosts and fingerprints

The form shows password, private key, SSH Agent and certificate modes. Certificate mode needs a certificate path and a key selection. Review sample fields only. Do not select real key files. Open the details for the sample database host found by searching for `db` to inspect a single-hop route. Cycles and nested hops are disallowed.

The preview does not authenticate or show real fingerprints. For future live connections, verify the fingerprint of each jump host and destination through a trusted channel before first use. Stop and investigate any change. See [security and privacy](./privacy.md).
