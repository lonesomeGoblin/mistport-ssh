# Quick start

The offline sample requires a development checkout containing `client/`. If the directory is missing, check the `develop` branch for source availability. Use Windows x64, Edge, Node.js 24 and pnpm 12.28.0. Without a checkout, read the [workbench guide](./manual.md) and [release status](./download.md).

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

The offline sample does not authenticate or show real fingerprints. In the standard desktop app, **核对主机指纹** starts a real SSH handshake with the saved direct host. Use only authorized test servers. Verify the entire fingerprint independently on first use. Return to the directory or choose **登录并打开终端** (Sign in and open terminal) for password or SSH Agent login. Enter temporary test passwords only in the Windows prompt. For key or certificate login choose **选择文件并登录** (Select files and sign in), then select a local test key and the required user certificate when prompted. Use **+** for a second terminal. Returning to the directory keeps the connection open. Choose **断开连接** (Disconnect) when finished. Stop and investigate any change. See [security and privacy](./privacy.md).

### Connect through one jump host

1. Save a directly reachable test gateway such as `gate.example.invalid`. Ask its administrator to confirm that TCP forwarding to the destination and port is allowed.
2. Create a destination such as `target.example.invalid`. Select the gateway under **高级 → 跳板机** (Advanced → Jump host). Choose **保存并核验指纹** (Save and verify). Independently verify the gateway fingerprint first.
3. Check both usernames, ports and sign-in methods. Choose **通过跳板机登录** (Sign in via jump host). Verify the destination fingerprint independently on first use. Stop and contact the administrator if either fingerprint changes.
4. The status bar shows **SSH 单跳**. Only the destination gets a terminal and a last-login timestamp. If forwarding fails, check name resolution and forwarding permissions on the gateway. The client never retries the destination directly.
