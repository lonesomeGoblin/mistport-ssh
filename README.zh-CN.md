# 雾港 SSH

[English](README.en.md) · [快速开始](website/start.md) · [工作台手册](website/manual.md) · [安全与隐私](website/privacy.md)

Mistport SSH 是面向 Windows 的桌面 SSH 客户端项目。当前可以离线试用连接中心、终端标签、文件草稿、传输队列、监控布局和模型选择。普通桌面开发版可核对直连主机的 Ed25519 指纹，并在单独确认登录后打开多个 SSH 终端。仅限获授权的隔离测试环境。Windows 凭据和 Agent 尚待实机验证。普通桌面开发版已接入 [SFTP 文件操作、传输与 Linux 监控](website/manual.md)。桌面开发版支持逐次授权的本机模型和 HTTPS 对话。暂无安装包。

## 运行离线样例

使用 Node.js 24、pnpm 12.28.0 和 Edge。在项目根目录执行以下命令。

```powershell
pnpm --dir client install --frozen-lockfile --ignore-scripts
pnpm --dir client fixture
```

打开 http://127.0.0.1:1421/ 。选择样例主机，从详情进入工作台。返回中心会保留终端和文件草稿。刷新窗口会重置样例数据。普通浏览器无法访问桌面主机库。通过 [Tauri 开发入口](client/README.md)启动桌面应用，可在本机保存连接、收藏和单跳关系。地址、用户名等元数据以明文保存在 SQLite 中，请只使用测试数据。

## 验证与协作

见[构建与测试](client/README.md)、[贡献指南](CONTRIBUTING.md)、[安全报告](SECURITY.md)、[路线图](ROADMAP.md)和[变更记录](CHANGELOG.md)。[Apache-2.0](LICENSE) 适用于本项目可授权的原创代码。第三方组件保留各自许可证。
