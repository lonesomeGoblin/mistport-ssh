# Security and privacy

## Data in the current preview

| Content | Handling |
| --- | --- |
| Hosts, favorites, file drafts and model settings | The sample session uses memory. Reloading restores initial examples |
| Desktop inventory | SQLite stores addresses, ports, usernames, groups, tags, authentication preferences, favorites, jump routes and the last successful login time locally in plain text. Development uses a separate subdirectory under the same app data directory. [Back up both inventories before uninstalling](./download.md#uninstall-data). The database contains no passwords |
| Theme and cropped background | Stored in the current tab’s session storage. Remove the background to clear the picture |
| Offline sample download folder setting | Displays a name after explicit selection. No remote transfer or file write occurs |
| Sample terminal and chat | Sample text. Switching models sends nothing. Copy buttons change the system clipboard |
| Documentation search | The browser loads a site index on demand and searches it locally |

Keep passwords, API keys, private keys, production logs, personal data and internal addresses out of the preview. Never use a sensitive photo as a background. Remove it before closing the browser and clear site data on shared devices.

## Checking desktop host identities

Double-clicking a host, pressing Enter, choosing **核对主机指纹** or using **保存并核验指纹** initiates a real SSH handshake with a saved direct host or gateway. Use only authorized test servers. The app disconnects without sending a username or credentials. On first use, verify the entire fingerprint through an independent trusted channel. Confirmation stores the Ed25519 algorithm and SHA256 fingerprint in local SQLite by address and port. Cancelling leaves the key untrusted. A change shows both fingerprints and blocks replacement.

## Signing in with the Windows development build

Login is a separate action. A fresh connection checks the pinned key again before authentication. Use isolated test accounts only. Password mode looks for a matching Windows generic credential. **打开凭据窗口** bypasses a saved password. Check the username and destination, then enter a temporary test password only in the system prompt. Saving requires explicit consent, successful authentication and a working terminal. Records start with `MistportSSH:password:v1:` and are scoped to build mode, profile, destination and fingerprint. Other programs running as the same Windows user may read them.

OpenSSH Agent must support session binding and hold exactly one Ed25519 identity. Forwarding is disabled. For a single hop, the gateway resolves the destination and can see its address and port. The client verifies the destination independently inside the forwarded connection. Cancelling that check leaves the accepted gateway fingerprint in place. The destination password is also bound to the gateway identity. The two passwords are saved separately. If the second write fails, the first stays in the Windows credential store.

Routine tests use a loopback service and an in-memory credential substitute. Separate tests on disposable Windows runners wrote, read and removed random credentials. The system OpenSSH Agent started with no identities. The test added one temporary Ed25519 key, bound the login to a verified loopback SSH session, then removed the key and confirmed the list was empty. The native password prompt still needs a separate test.

Choose **私钥** (private key) or **证书** (certificate) in the desktop build. After host verification, choose **选择文件并登录** and select a local OpenSSH Ed25519 private key in the system dialog. Certificate mode also requires a matching OpenSSH user certificate signed by an Ed25519 issuer. Invalid or refused certificates stop login without a plain-key retry. The app uses the passphrase once and saves no path, private key or passphrase. Select the files again for each connection.

The first terminal attachment records the latest login. Renaming or favoriting preserves it. Changing the destination, account, authentication method or jump route clears affected timestamps. Verification alone and additional tabs do not update the time.

Live terminal input goes to the selected host. Returning to the directory keeps the connection open. After disconnecting, output remains visible in the window. The app does not log terminal contents locally. Close the window after testing and handle saved credentials according to your test environment’s rules.

## Terminal and system clipboard {#terminal-clipboard}

**复制终端内容** (Copy terminal contents) can put addresses, usernames and logs that have scrolled off screen on the system clipboard. Avoid this action when the output contains sensitive information. For troubleshooting, share only the excerpts you need and redact them first.

If you see **复制失败** (Copy failed), the clipboard may still hold text from an earlier copy. Check its contents locally before pasting into a remote terminal or a public issue.

## Desktop files and monitoring

The Files view reads directory entries and selected files over the signed-in connection. Saving, renaming and deleting change remote data. Transfers use local files chosen through native dialogs. Downloads create a temporary file in the destination folder. Drafts and the queue stay in memory. Save edits or cancel transfers before exiting.

While visible, Monitor runs a fixed read-only command on a separate SSH channel. It reads Linux resource counters, kernel version, uptime and process names. It omits process arguments and environment variables. The server may log SSH commands and SFTP operations.

## AI services

The desktop development build sends one reviewed message at a time. It never automatically adds history, files or terminal output. Switching models sends nothing. Redaction recognizes only some common credential formats and may mask the rest of a line after a sensitive field. Remove secrets before previewing and review each item. Replies may contain mistakes or malicious instructions.

Local requests go to `http://127.0.0.1:11434/api/chat`. Verify the local service, model source and network behavior. The API requires a public HTTPS domain. Requests bypass system proxies and never follow redirects. Windows credentials are scoped by full endpoint, model name and development or release environment. Removing a model leaves stored credentials in Windows.

## Report a problem

Share only version, environment and sanitized steps in public. Do not post vulnerability details, tokens, keys or raw terminal output. For vulnerabilities, open **Security** in the `lonesomeGoblin/mistport-ssh` repository on GitHub and choose **Report a vulnerability**. Send only redacted details. If the option is missing, ask the maintainer to restore private reporting without disclosing the issue.
