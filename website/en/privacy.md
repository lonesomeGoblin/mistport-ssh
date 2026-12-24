# Security and privacy

## Data in the current preview

| Content | Handling |
| --- | --- |
| Hosts, favorites, file drafts and model settings | The sample session uses memory. Reloading restores initial examples |
| Desktop inventory | SQLite stores addresses, ports, usernames, groups, tags, authentication preferences, favorites and jump routes locally in plain text. Development uses a separate directory. Credential entry is unavailable |
| Theme and cropped background | Stored in the current tab’s session storage. Remove the background to clear the picture |
| Download folder | Displays a name after explicit selection. No remote transfer or file write occurs |
| Terminal and chat | Sample text. Switching models sends nothing. Copy buttons change the system clipboard |
| Documentation search | The browser loads a site index on demand and searches it locally |

Keep passwords, API keys, private keys, production logs, personal data and internal addresses out of the preview. Never use a sensitive photo as a background. Remove it before closing the browser and clear site data on shared devices.

## Checking desktop host identities

Double-clicking a host, pressing Enter, choosing **核对主机指纹** or using **保存并核验指纹** initiates a real SSH handshake with a saved direct host. Use only authorized test servers. The app disconnects without sending a username or credentials. On first use, verify the entire fingerprint through an independent trusted channel. Confirmation stores the Ed25519 algorithm and SHA256 fingerprint in local SQLite by address and port. Cancelling leaves the key untrusted. A change shows both fingerprints and blocks replacement.

## Requirements for live services

SSH login is not available. First use will require verifying the destination, port, algorithm and host fingerprint. A jump host and destination need separate checks. A changed fingerprint must block the connection pending verification over a trusted channel. Deleting the old record does not verify the change. Passwords and key passphrases must use the system credential store.

Live AI services are also unavailable. Before release, the client must show the destination and redacted content before sending. Changing models must send nothing. Insertion must omit the trailing newline. Each execution must require confirmation of the target, complete command and risk. Model output can contain mistakes or malicious instructions.

## Report a problem

Share only version, environment and sanitized steps in public. Do not post vulnerability details, tokens, keys or raw terminal output. For vulnerabilities, open **Security** in the `lonesomeGoblin/mistport-ssh` repository on GitHub and choose **Report a vulnerability**. Send only redacted details. If the option is missing, ask the maintainer to restore private reporting without disclosing the issue.
