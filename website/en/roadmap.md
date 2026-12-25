# Roadmap

This is a planned order of work. Each stage requires testing and security review. Dates are not committed.

| Stage | Current status and next step |
| --- | --- |
| Offline workbench | The offline sample runs in Edge and in a WebView2 development build. Layout, keyboard behavior and resizing remain under review |
| SSH and terminals | Tests covered direct and single-hop login, multiple terminals, key and certificate selection, Windows credential storage and the system Agent. Verify the native password prompt and recovery on real networks |
| SFTP and monitoring | Loopback tests cover writes, draft conflicts and two-way recovery. Linux readings were checked on WSL. Verify physical hosts and GPU readings |
| AI services | Local inference and isolated HTTPS tests cover consent, cancellation and command review. Local inference ran in an installed test build. Verify native credentials and HTTPS in that build |
| Windows release | Tests covered [installation and rollback](./download.md), inventory migration from v1–v3 to v4 and restoring a v3 backup. Verify release installers, signing and downloads |
| Maintenance | Version changes, compatibility and known limitations belong in the [changelog](./changes.md) |
