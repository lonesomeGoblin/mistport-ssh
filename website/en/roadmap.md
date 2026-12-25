# Roadmap

This is a planned order of work. Each stage requires testing and security review. Dates are not committed.

| Stage | Current status and next step |
| --- | --- |
| Offline workbench | The offline sample runs in Edge and in a WebView2 development build. Layout, keyboard behavior and resizing remain under review |
| SSH and terminals | Direct host verification and multiple terminals passed loopback tests. Key, certificate and single-hop login are implemented. Verify the Windows file picker, credentials, Agent and recovery after network loss |
| SFTP and monitoring | Verify remote writes, conflict-safe drafts, transfer recovery and live metrics |
| AI services | Verify consent, cancellation and command confirmation for local and API models |
| Windows release | Validate installation, upgrade, rollback and official assets |
| Maintenance | Version changes, compatibility and known limitations belong in the [changelog](./changes.md) |
