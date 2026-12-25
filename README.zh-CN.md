# 雾港 SSH

[English](README.en.md) · [快速开始](website/start.md) · [工作台手册](website/manual.md) · [安全与隐私](website/privacy.md)

雾港 SSH 是面向 Windows 的桌面 SSH 客户端。你可以离线试用连接中心、工作台、文件草稿和模型选择。**目前没有官方安装包或自动更新。**

桌面开发版支持直连和单跳 SSH、分别核验跳板机和目标主机的 Ed25519 指纹、多终端、[SFTP 文件管理与 Linux 监控](website/manual.md)。使用本机模型或 HTTPS 接口前，可以逐次检查并授权发送的内容。

仅在获授权的隔离环境中使用测试数据。[Windows x64 构建指南](client/README.md)提供未签名 NSIS 测试包的构建与核验步骤。Windows 托管机已验证凭据库读写、清理和系统 OpenSSH Agent 的会话绑定登录。原生密码窗口仍待单独验收。

## 运行离线样例

使用 Node.js 24、pnpm 12.28.0 和 Edge。在项目根目录执行以下命令。

```powershell
pnpm --dir client install --frozen-lockfile --ignore-scripts
pnpm --dir client fixture
```

打开 http://127.0.0.1:1421/ 。选择样例主机，从详情进入工作台。返回中心会保留终端和文件草稿。刷新窗口会重置样例数据。普通浏览器无法访问桌面主机库。通过 [Tauri 开发入口](client/README.md)启动桌面应用，可在本机保存连接、收藏和单跳关系。地址、用户名等元数据以明文保存在 SQLite 中，请只使用测试数据。

## 验证与协作

见[构建与测试](client/README.md)、[贡献指南](CONTRIBUTING.md)、[安全报告](SECURITY.md)、[路线图](ROADMAP.md)和[变更记录](CHANGELOG.md)。[Apache-2.0](LICENSE) 适用于本项目可授权的原创代码。第三方组件保留各自许可证。
