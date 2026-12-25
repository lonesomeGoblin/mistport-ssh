# 变更记录 · Changelog

## 尚未发行 · Unreleased

- 新增 Windows 优先的 Vue 客户端、主机目录、离线工作台与独立样例构建。Added a Windows-first Vue interface with a host directory, workbench and separate offline sample build.
- 桌面主机库可保存连接配置、收藏和单跳关系，阻止过期写入。The desktop inventory persists profiles, favorites and single-hop routes and rejects stale edits.
- 新增中英文开发手册与本地全文搜索。Added bilingual preview guides and local search.
- 普通桌面版可核对直连主机的 Ed25519 指纹，密钥变化时阻断。Desktop users can verify Ed25519 host identities. Changed keys are blocked.
- Windows 开发版支持直连登录和多终端。Windows 托管机已验证凭据库读写、清理和系统 OpenSSH Agent 的会话绑定登录。原生密码窗口仍待单独验收。
- The Windows development build supports direct SSH login and multiple terminals. Disposable Windows runners verified credential storage, retrieval and cleanup, plus session-bound login through the system OpenSSH Agent. The native password prompt still needs a separate test.
- 首个终端接管后在本机记录最近登录时间，主机库事务迁移至 v3。The first terminal attachment records the latest login locally. The inventory migrates to schema v3 in a transaction.
- 主机库 v4 增加 OpenSSH Ed25519 私钥与用户证书登录。Inventory v4 adds OpenSSH Ed25519 key and user certificate login.
- 单跳登录分别核验跳板机和目标主机，转发失败后不会直连。Single-hop login verifies the gateway and destination separately. Failed forwarding never triggers a direct connection.
- 连接中断后可从只读终端重新核验并登录，输入不会重放。Reconnect from a read-only terminal without replaying input.
- 桌面开发版支持 SFTP v3 文件管理、文本冲突保护、进程内续传和只读 Linux 监控。The desktop development build adds SFTP v3, text conflict checks, in-process transfer recovery and read-only Linux monitoring.
- 桌面开发版支持本机与 HTTPS 模型、逐次脱敏预览、取消请求和终端命令复核。The desktop development build adds local and HTTPS chat, redacted previews, cancellation and per-command confirmation.
- 新增 Windows x64 当前用户安装测试与随包许可核验，包含原生依赖清单。Added per-user Windows x64 installation tests and checks for packaged notices and the native dependency inventory.
- 尚无官方安装包或自动更新。No official installers or automatic updates are available.
