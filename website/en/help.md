# FAQ and troubleshooting

The **offline sample** uses demo data. The **desktop development build** can change remote files, send terminal input and contact model services. Use the desktop steps only in an authorized, isolated environment.

## Why are the nine sample hosts missing?

For the development server, run `pnpm --dir client fixture` to enable sample data. Normal builds do not fall back to examples on connection failure. Reopen the local address from the [quick start](./start.md).

## Why does search return nothing?

Search runs inside the current group. Select **全部连接** (All connections), press **Ctrl + K** and enter `nginx`. If the host appears, check the previous group, tags or favorite status.

## Why didn’t a terminal open after signing in through a jump host?

If you see **服务器没有确认终端或 Shell 请求。** (The server did not confirm the terminal or shell request), the destination has authenticated your account, but the client could not open an interactive terminal. Select **返回连接中心** (Return to the connection center) and check the destination and account. Ask the administrator to confirm that the account can request a pseudoterminal (PTY) and start an interactive shell. Then double-click the destination to retry.

If you select **取消连接** (Cancel connection) while waiting for terminal confirmation or the request times out, **上次连接** (Last connection) stays unchanged. The client keeps both fingerprints you explicitly trusted. If either changes on retry, stop and verify it independently.

## Why is there only one terminal for this host?

Reopening a connected host selects its first live tab. Select **+** beside the tabs to add a terminal. In the offline sample, **断开连接** (Disconnect) removes all tabs for that host. In the desktop development build, it ends all live terminals for that host and keeps their output read-only.

## Where did the tree or AI panel go?

In narrow windows, select **文件** (Files) in the center and navigate the list. Use **AI 助手** (AI assistant) in the title bar to toggle the panel. After widening the window, double-click a divider to restore its default width.

## Why is a saved file missing?

- In the **offline sample**, Save updates memory only. Reloading discards edits. The queue simulates transfers.
- In the **desktop development build**, Ctrl + S attempts to save to the remote host. Check the remote path under the original host and account. For a local copy, right-click the file, select **下载** (Download), then check **传输队列** (Transfer queue) and the location you chose in the system dialog.
- If a write conflicts or its outcome is uncertain, keep the draft and [compare the remote contents](./manual.md) before retrying. Quitting discards in-memory drafts.

## Why is my new password or API key still rejected?

- For an **SSH password**, return to the connection center and check the fingerprint again. If it has changed, stop and verify it independently. At login, select **打开凭据窗口** (Open credential dialog) to skip the saved password. For a jump connection, check the destination and account in each prompt.
- For an **encrypted private key**, select the matching key again and check its public key fingerprint in the dialog before entering the passphrase. Each connection requires a fresh entry.
- For an **API key**, check the endpoint, model and outgoing message. Select **本次重新输入 API 密钥** (Enter the API key again), then **授权并发送** (Authorize and send). Keep the username `API-Key` in the Windows dialog. Changing the endpoint or model invalidates the original consent to save.

Enter credentials only in the system dialog. Cancelling or failing to save may leave the old entry in place. See [credential storage](./privacy.md).

## Should I resend a timed-out model request?

First check whether the service processed or charged for the request. The 90-second deadline starts after approval and includes time spent entering credentials. Cancellation or timeout stops the client from waiting. It does not retry automatically. If the two-minute approval preview expired before sending, open it again and review the message and destination before deciding whether to send.

## Why can’t I run a command from a reply?

If you see **仅可在原终端使用此命令**, return to the connected terminal where you asked the question. A new terminal on the same host cannot take its place. Multiline commands have no execution action.

**插入终端** (Insert) fills a draft. Check the target host, prompt, pending input and full command. Choose **核对执行** (Review), then **确认发送并回车** (Send with Enter) only if you intend to run it. Switching terminals clears the pending command.

## The page will not open, or preferences are lost

Check that the development process is running. If the port is occupied, identify the other process before taking action. Check that session storage is enabled and remove large backgrounds. For a report, include OS version, Edge version, zoom and reproduction steps. Follow the [privacy guide](./privacy.md).
