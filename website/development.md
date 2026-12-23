# 开发指南

使用 Node.js 24、pnpm 12.28.0 和本机 Edge。客户端与文档站分别维护锁文件。以下命令在源码根目录运行，不需要主机凭据。

## 客户端

客户端源码尚未公开。以下命令仅适用于包含 `client/` 的开发预览源码，构建文档站可直接跳到下一节。

```powershell
pnpm --dir client install --frozen-lockfile --ignore-scripts
pnpm --dir client check
pnpm --dir client test
pnpm --dir client build:fixture
pnpm --dir client build
```

`build:fixture` 输出可离线检查的 Web 样例。普通 `build` 生成 Web 资源，不生成 Windows 安装包。浏览器端到端验证还需要 Edge。修改界面时同时核对键盘、焦点、响应式断点和两种构建的隔离。

## 文档站

```powershell
pnpm --dir website install --frozen-lockfile --ignore-scripts
pnpm --dir website check
pnpm --dir website build
pnpm --dir website test
pnpm --dir website test:browser
```

用 `pnpm --dir website preview` 检查静态输出。打开命令所示地址下的 `/mistport-ssh/`。文档以中文为根语言，英文在 `en/`，两个目录使用对应的文件名。修改后检查语言切换、搜索结果、页面锚点、手机宽度和深浅主题。

## 贡献边界

每项修改保持独立，并记录环境、复现步骤和验证结果。不要提交个人配置、凭据、私有主机或含真实数据的截图。依赖、脚本和发布流程变更需要专项审查。
