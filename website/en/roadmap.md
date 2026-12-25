# Roadmap

This is a planned order of work. Each stage requires testing and security review. Dates are not committed.

| Stage | Current status and next step |
| --- | --- |
| Offline workbench | The offline sample runs in Edge and in a WebView2 development build. Layout, keyboard behavior and resizing remain under review |
| SSH and terminals | Isolated tests covered direct connections, a single jump host, multiple terminals and the Windows key and certificate pickers. Verify native credentials, the system Agent and recovery on real networks |
| SFTP and monitoring | Loopback tests cover writes, draft conflicts and two-way recovery. Linux readings were checked on WSL. Verify physical hosts and GPU readings |
| AI services | Local inference and isolated HTTPS tests cover consent, cancellation and command review. Local inference ran in an installed test build. Verify native credentials and HTTPS in that build |
| Windows release | [Installation and rollback tests](./download.md) used two versions of the same code. Verify schema migration, signing and official assets |
| Maintenance | Version changes, compatibility and known limitations belong in the [changelog](./changes.md) |
