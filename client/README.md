# 客户端开发与验证 · Client checks

在项目根目录执行。运行环境为 Windows x64、Node.js 24、pnpm 12.28.0 与 Edge。浏览器验收使用全新上下文和本机回环地址。首次下载依赖需要网络。

Run from the repository root on Windows x64 with Node.js 24, pnpm 12.28.0 and Edge. The first dependency install needs network access.

```powershell
pnpm --dir client install --frozen-lockfile --ignore-scripts
pnpm --dir client run format
pnpm --dir client run check
pnpm --dir client run coverage
pnpm --dir client run build:fixture
pnpm --dir client run behavior
pnpm --dir client exec node tests/capture-cancel.mjs
pnpm --dir client run scenes "$env:TEMP\mistport-$([guid]::NewGuid())"
pnpm --dir client run build
pnpm --dir client run production
pnpm --dir client exec node tests/live-terminal.mjs
```

样例服务使用 127.0.0.1:1421 和独立应用标识，产物写入 `dist-fixture`。普通开发服务使用 127.0.0.1:1420，产物写入 `dist`。仅通过浏览器使用这两个页面时，均无法访问本机 SSH 服务。单元覆盖率不含浏览器测试。截图驱动只采集候选图，原始基准与精确比对由维护方分开核验。

The sample server uses port 1421 and writes to `dist-fixture`. The default server uses port 1420 and writes to `dist`. Both bind to loopback. Coverage reflects the unit suite. Scene capture collects candidates only. Maintainers verify pixel parity against a separate approved baseline.

每张静态图使用全新 Edge 进程。D01–D05 与 W01–W10 在软件绘制下禁用局部重绘。S01 使用默认软件绘制，在空白初始状态真实点击「主题」。两侧使用相同配置，固定后连续运行两轮，每轮独立检查全部原图尺寸和 RGB 零差异。不得从不同轮次选图。

Each scene starts a fresh Edge process with software rendering. The directory and workbench use full rasterization. The settings drawer uses default rasterization after clicking the theme button. Both sides use the same preset for each scene. Each of two consecutive runs must match every original image exactly.

静态采集按冷启动对齐详情过渡。首次展开从 49.955 ms 起每 33.28 ms 采样，后续展开等待末态。该时间线能复现裁剪边缘的文本绘制。S01 在原型和客户端都将隐藏设置页签指示器的冷启动过渡暂停在 100 ms 进度，点击「主题」时恢复，等全部有限过渡结束后截图。100 ms 指动画进度，页面加载到点击的实际耗时可以不同。两处均为复现时序，历史帧时间未知。闪烁光标与队列高光在 849 ms 对齐。正常速度的交互另测。仅维护者用 `node client/tests/reference.mjs <run-directory>`，须先验证私有输入与动作清单。脚本逐项打开该目录下按清单生成的 `reference/<id>.html`，除 S01 通过 D01 初始页真实点击主题外，沿用原型导出的同步点击，另运行 `reference/interaction.html`。不要加载外部提供的页面或清单。

Static captures use a common cold-start timeline. In S01 both drivers pause the hidden settings tab indicator 100 ms into its transition, resume it on the theme button click, then wait for all finite transitions to finish. The offset measures animation progress. Original frame times are unknown. Run the normal-speed behavior suite separately. The optional reference driver requires a verified local export and its reviewed manifest, both kept outside public source control.

分发前端产物时应同时保留构建生成的 `THIRD-PARTY.txt` 和 `THIRD-PARTY-css-render.txt`。后者收录三个 css-render 包在 npm 归档中缺失的上游许可正文。原生依赖的分发清单另行核验。

Ship both third-party notice files with the web assets. The supplement includes the upstream license for the three css-render packages. Native dependency notices require a separate review.

### 终端输入 · Terminal input

默认 Edge 测试验证重音键事件、中文组合输入、文本拖放拦截和伪造粘贴拒绝。额外的 Ctrl+C/V 测试只运行在 Playwright 独立的 Chrome Headless Shell 中，使用进程内剪贴板。首次运行需要下载配套的测试浏览器。它验证普通粘贴、括号粘贴、UTF-8 字节上限及危险字符拦截。安装版的 Windows 剪贴板另由下文的一次性托管机验证。实体键盘和系统输入法仍需在隔离桌面上验证。

The default Edge run checks dead-key events, Chinese composition, blocked text drops and synthetic paste rejection. The additional Ctrl+C/V test uses the in-memory clipboard in Playwright’s standalone Chrome Headless Shell. It checks plain and bracketed paste, UTF-8 byte limits and rejected characters. The disposable runner described below checks the installed app’s Windows clipboard separately. Verify physical keyboards and system input methods on an isolated desktop.

```powershell
pnpm --dir client exec playwright-core install --only-shell chromium
pnpm --dir client exec node tests/live-terminal.mjs --isolated-clipboard
```

## Windows 桌面开发 · Desktop development

需 Rust MSVC 工具链、C++ Build Tools、Windows SDK 和 WebView2。先检查 [Tauri 前置条件](https://v2.tauri.app/start/prerequisites/)。仅有开发测试包，不分发开发二进制。Do not distribute development binaries. Use distinct Cargo output trees for the two modes.

```powershell
cargo fmt --manifest-path client/src-tauri/Cargo.toml --check
cargo clippy --manifest-path client/src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path client/src-tauri/Cargo.toml --locked
pnpm --dir client exec tauri dev
```

Windows 下的 `cargo test` 还需 Node.js 24 和 PowerShell 7（`pwsh.exe`）。HTTPS 模型测试在回环地址启动临时服务，仅测试客户端信任内存证书。它使用合成凭据，验证授权、脱敏、证书和域名校验、重定向拒绝、取消和超时。它不修改系统信任库，不访问个人凭据或外部模型。原生输入窗口和已安装客户端连接外部服务仍需单独验收。

On Windows, `cargo test` also requires Node.js 24 and PowerShell 7 (`pwsh.exe`). The HTTPS model test runs a loopback server with an in-memory certificate trusted only by the test client. It uses synthetic credentials to check consent, redaction, certificate and hostname verification, redirect rejection, cancellation and timeout. It leaves system trust unchanged and uses no personal credentials or external models. Native dialogs and installed-client access to external services require separate verification.

普通桌面版将主机名、地址、用户名、分组、标签、认证方式、收藏和单跳关系以明文保存在应用本地数据目录的 `profiles.sqlite3`。Tauri 开发服务单独使用 `development/profiles.sqlite3`。直连可选密码、私钥、SSH Agent 或用户证书。请使用 `lab.example.invalid` 等测试地址。若其他窗口抢先保存，当前编辑不会覆盖新版。关闭表单会丢弃草稿。请先复制未保存的修改，再重新打开核对最新配置。单独打开 1420 网页无法访问主机库，样例也没有主机库权限。

Desktop profiles contain plain-text metadata in `profiles.sqlite3` under the local app data directory. Tauri development uses a separate `development/profiles.sqlite3`. Use test addresses only. Direct connections support passwords, key files, SSH Agent and user certificates. After a conflicting edit, copy any unsaved changes before reopening the form to review the refreshed record. Neither a standalone browser nor the fixture has inventory access.

普通桌面版选择「核对主机指纹」或「保存并核验指纹」、双击或按 Enter 会向已保存的直连地址或跳板机发起真实 SSH 握手并断开。只在获准的测试主机上使用。首次使用需经独立可信渠道逐字核对完整 SHA256 指纹。确认后本机 SQLite 按地址和端口保存算法与指纹。密钥变化会阻止继续。当前支持 Ed25519，跳板配置不会绕过跳板直连。首次打开旧版主机库会事务性升级至 v4，旧版程序无法打开升级后的库。测试前请先退出应用，备份独立测试目录。如需回退，在另一目录使用备份和旧版程序。

In the standard desktop build, double-clicking a host, pressing Enter or choosing **核对主机指纹** or **保存并核验指纹** starts a real SSH handshake and disconnects before login. Use only an authorized test server. Confirm the entire SHA256 fingerprint independently before accepting. The local database pins the Ed25519 identity by address and port. Changes are blocked. Jump profiles never fall back to a direct connection. Before opening an older database, close the app and back up the test directory. Opening upgrades v1 through v3 to schema v4 in a transaction. For rollback use a separate copy of the backup with the old build.

退出上述开发进程后，在单独的 PowerShell 窗口运行样例模式。Run the fixture in another shell after stopping the default client.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'mistport-fixture-target'
pnpm --dir client exec tauri dev --config src-tauri/tauri.fixture.conf.json
```

`unconfig@7.5.0` 发布的声明文件引用未定义的 `Args[0]`。锁定补丁仅将该参数还原为实现所用的可选布尔值。上游修正后重新验证并移除。The lockfile pins a declaration-only fix for the optional boolean parameter of `load(force = false)`. Runtime code is unchanged.


## 登录测试 · SSH login tests

仅在授权的隔离 Windows 测试环境操作。核验后可退出，或确认登录并在新的连接上再次校验密钥。密码模式默认查找匹配的 Windows 凭据，选择「打开凭据窗口」可跳过已有记录。仅在原生窗口输入临时测试密码。主动勾选保存且认证和首个终端均成功后，才向 Windows 凭据管理器写入通用凭据。名称以 `MistportSSH:password:v1:` 开头，按开发模式、配置、登录目标和已核验指纹隔离。当前 Windows 用户下的其他程序可能读取该项。Agent 模式要求本机 OpenSSH Agent 支持会话绑定，且仅有一个 Ed25519 身份。不开启转发。

首个终端接管成功时，系统在本机 SQLite 记录最近一次登录时间。收藏或改名保留时间，改绑主机、端口、用户、认证方式或跳板会清除关联时间。只核验指纹、取消登录或点击「＋」增开终端不会刷新时间。修改后可在连接中心查看最近登录日期，悬停查看本机时间。返回连接中心会保留连接，断开后仍可查看当前窗口中的历史输出。常规测试使用临时回环 SSH 服务和内存凭据替身。系统凭据窗口需单独验收。

### 通过一台跳板机连接

1. 在连接中心新建并保存可直连的测试跳板机，例如 `gate.example.invalid`。确认管理员已允许它向目标地址和端口转发 TCP。
2. 新建目标主机，例如 `target.example.invalid`。在「高级 → 跳板机」选择刚保存的连接，点击「保存并核验指纹」。先独立核对跳板机的完整指纹。
3. 核对两端的用户名、端口和认证方式，点击「通过跳板机登录」。首次访问目标时，还要独立核对目标指纹。任一端指纹变更都应停止并联系管理员。
4. 连接成功后，状态栏显示「SSH 单跳」。只有目标主机打开终端并更新最近登录时间。若转发失败，请检查跳板机的解析和转发权限。客户端不会尝试直连目标。

Use an authorized, isolated Windows test environment. After verification, exit or confirm login. The fresh connection checks the pinned key again. **打开凭据窗口** bypasses an existing password record. Enter temporary test passwords only in the native prompt. Saving requires explicit consent, authentication and a working terminal. Generic Windows credentials use the prefix `MistportSSH:password:v1:` and are scoped to the build mode, profile, login destination and verified fingerprint. Other programs running as the same Windows user may read them. OpenSSH Agent must support session binding and hold exactly one Ed25519 identity. Forwarding is disabled.

When the first terminal attaches, SQLite records the last login time locally. Renaming or favoriting preserves it. Changing the host, port, user, authentication method or jump route clears affected timestamps. Verification alone, cancellation before attachment and opening a second terminal with **+** do not update it. Hover over a date in the directory to see local time. Returning to the directory keeps the connection open. Disconnecting leaves read-only output in the window. Ordinary tests use a loopback SSH server and an in-memory credential substitute. Native prompts require a separate check.

### Connect through one jump host

1. Save a directly reachable test gateway such as `gate.example.invalid`. Ask its administrator to confirm that TCP forwarding to the destination and port is allowed.
2. Create a destination such as `target.example.invalid`. Select the gateway under **高级 → 跳板机** (Advanced → Jump host). Choose **保存并核验指纹** (Save and verify). Independently verify the gateway fingerprint first.
3. Check both usernames, ports and sign-in methods. Choose **通过跳板机登录** (Sign in via jump host). Verify the destination fingerprint independently on first use. Stop and contact the administrator if either fingerprint changes.
4. The status bar shows **SSH 单跳**. Only the destination gets a terminal and a last-login timestamp. If forwarding fails, check name resolution and forwarding permissions on the gateway. The client never retries the destination directly.


Windows 原生缓冲区测试在内存中使用随机值，验证切换跳板、API 地址、模型或构建模式后原保存授权失效，并用一次性口令解锁临时加密私钥。测试不打开系统凭据窗口。隔离 Agent 测试用内存通道和回环服务器验证会话绑定、拒绝分支和单身份签名。均不访问现有凭据、系统 Agent 或用户密钥。

Windows tests pack and unpack random credentials in memory. They check that changing the jump route, API endpoint, model or build mode invalidates consent to save, and unlock a temporary encrypted key with a one-time passphrase. They do not open the system credential dialog. Agent tests use a private in-memory stream and loopback server to check session binding, rejection and single-identity signing. They never access existing credentials, the system Agent or user keys.

仅维护者向 `develop` 推送时，Windows 托管检查另行启用 `hosted-vault-test` 和 `hosted-agent-test`。凭据库独立测试在随机测试命名空间内写入 SSH 和 API 两条凭据，验证更新与删除互不影响，再逐条确认已清理。迁移测试用合成 v3 主机库和独立随机命名空间，分别保存直连跳板和经跳板访问目标的凭据。升级到 v4、修改收藏并重开后，核对两条凭据、账号与指纹隔离以及最终清理。该项不启动安装版。Agent 测试要求一次性主机的 OpenSSH Agent 已停止、程序签名有效。启动后先确认没有身份，再添加临时 Ed25519 身份，向已核验的回环服务执行会话绑定登录。测试仅移除此身份，再次核对空列表，并恢复服务状态。请勿在个人电脑启用这些测试或模拟托管环境变量。

另一个验收用例用独立的随机测试名称保存合成 API 密钥。发送前撤销和重复确认均不会读取密钥，更换地址或模型不会复用旧密钥。有效授权只向回环 HTTPS 服务发送一次脱敏请求。只有该测试客户端信任临时证书。测试不打开系统输入窗口，结束后删除记录并查空。

Only owner pushes to `develop` run the additional `hosted-vault-test` and `hosted-agent-test` checks on disposable Windows runners. The standalone vault check uses a random test namespace for separate SSH and API records. It verifies that updating and deleting the SSH record leaves the API record intact, then checks that both records are gone. A separate migration check seeds two credentials in a random namespace for a synthetic v3 inventory, one for the gateway and one for the destination through it. It checks both records after upgrading to v4 and reopening after a favorite change, tests account and host key isolation, and verifies cleanup. This check does not launch the installed app. The Agent check requires a stopped, signed OpenSSH service. It verifies an empty identity list before loading a temporary Ed25519 identity, signs in to a pinned loopback server with session binding, removes only the test identity and verifies the list is empty again. The workflow restores the service state. Keep both features disabled on personal machines and never emulate the hosted environment.

A separate check stores a synthetic API key in a random test namespace. Cancelling before sending or reusing an approval skips the credential lookup. Changing the endpoint or model prevents reuse. One valid approval sends one redacted request to a loopback HTTPS server. Only the test client trusts its temporary certificate. The check never opens a system prompt and verifies removal of the record.


## Windows x64 安装验收 · Installer verification

### Windows 原生依赖 · Native dependencies

仅 NSIS 构建另需 Python 3.11+（命令 `python`），使用标准库。先用 `cargo fetch --locked --manifest-path client/src-tauri/Cargo.toml` 准备默认 crates.io 缓存。把以下原始归档按表中名称保存到同一独立目录，不要解压或执行。用环境变量 `MISTPORT_ARCHIVES` 指向该目录。打包前自动离线生成清单。普通开发与样例构建不依赖这些输入。

For NSIS only, install Python 3.11+ as `python` and populate the default crates.io cache with the locked fetch above. Save the following archives unchanged in one separate directory using the listed names. Set `MISTPORT_ARCHIVES` to that directory. The bundle hook builds the inventory offline using the Python standard library. Ordinary development and fixture builds skip this step.

| 归档 · Archive | SHA-256 |
| --- | --- |
| [WebView2.1.0.3800.47.nupkg](https://www.nuget.org/api/v2/package/Microsoft.Web.WebView2/1.0.3800.47) | `56c9f26bdd07916a2d1949fb58a5c7e434dfa1173577dca879206050c4e718db` |
| [nsis-3.13.zip](https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip) | `ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8` |
| [nsis_tauri_utils.zip](https://github.com/tauri-apps/nsis-tauri-utils/releases/download/nsis_tauri_utils-v0.6.1/nsis_tauri_utils.zip) | `83aede92017ac290a7f2bd606b01950cab2c0e88093d5f2dc9d2ae83bd94db96` |

```powershell
$env:MISTPORT_ARCHIVES = Read-Host 'Archive directory'
python -I -B client/tools/native_inventory.py
python -I -B client/tools/native_inventory.py --check
python -I -B client/tests/test_native_inventory.py
```

在 `client/src-tauri/target/notices` 生成 `THIRD-PARTY-native.txt` 和 `native.cdx.json`，安装后位于 `licenses`。清单采用 CycloneDX 1.6，包含 Windows x64 的 Cargo 解析图（含构建和测试）、内嵌 SQLite、静态 WebView2 加载器及 NSIS 和插件。归档和加载器须逐项校验 SHA-256。清单不覆盖前端、操作系统和编译器运行库，不能证明实际使用的全部工具或二进制来源。锁文件、平台或安装工具变化后应重新审查来源、许可和归档，核对实际打包工具与构建记录。

The two files under `client/src-tauri/target/notices` install into `licenses`. The CycloneDX 1.6 inventory covers the Windows x64 Cargo graph including build and test packages, bundled SQLite, the WebView2 static loader, NSIS and its plugin. Hashes identify crate archives, SQLite source, the static library and installer tool archives respectively. Web assets, OS and compiler runtimes are outside scope. Recheck actual tools and provenance separately. Review licenses and sources whenever the lockfile, target or bundler changes.

维护者推送触发 Windows 客户端检查时，工作流从 NuGet 和 Tauri 官方发布地址下载上表三份归档，校验哈希后读取许可。随后离线重建并比对清单，运行清单测试。此步骤不执行归档中的程序，也不上传安装包。

On maintainer pushes that trigger Windows client checks, CI downloads the three archives from NuGet and the Tauri project releases. It checks each digest before reading license entries, reproduces the inventory offline, compares the files and runs the inventory tests. This step runs no programs from the archives and publishes no installer.

缺失许可正文的包使用已核对的补充来源。下列对应关系仅适用于当前锁文件。

The current lockfile uses these supplements for crates missing license texts.

- `alloc-stdlib` uses the [upstream BSD text](https://github.com/dropbox/rust-alloc-no-stdlib/blob/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE), also shipped by `alloc-no-stdlib`.
- `delegate` uses its Apache-2.0 option. `pageant`, `russh`, `russh-cryptovec` and `russh-util` use the same standard Apache text.
- `selectors` uses the MPL-2.0 text shipped by `cssparser`. The notice index links each exact crate source including MPL-covered code.
- WebView2 Rust bindings use the identical MIT license from the locked [bindings and sys](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE) and [macros](https://github.com/wravery/webview2-rs/blob/dffa41a8a46d3f5565eefbff2de57d38d399f158/LICENSE) revisions. The Microsoft SDK license and notices accompany the matched loader separately.

维护者向 `develop` 推送并触发客户端检查时，一次性 Windows 托管机在全新目录构建未签名的 x64 测试包。工作流复查工具、清单和生产前端，在临时目录静默安装，比对程序和五个许可与清单文件。

一次性托管机采用管理员会话。首次登录验收在启动期间为 `mistport-ssh.exe` 临时设置 WebView2 的 HKLM 应用专属参数和独立数据目录。若已有同名或通配设置，立即停止。检查回环监听归属后，在登录前移除并核对这两项临时值。请勿在个人电脑运行这套托管脚本。

Windows 无障碍测试分五步进行。

1. 保存虚构的离线配置，正常退出再启动，核对未连接状态、零终端、配置回读、空指纹和空登录历史。
2. 新建回环连接，核对临时服务的完整指纹，信任后取消登录。测试在绑定新配置、随机端口和已核验密钥的空凭据项中预置随机密码。重启后使用该密码登录。首次登录时，测试核对 WebView2 监听端口和窗口归属后，向一次性 Windows 剪贴板写入固定中文并在终端粘贴，使用「更多操作 → 复制终端内容」回贴单行响应，再检查多行粘贴被拦截及后续按键。服务端逐字节核对普通输入和括号粘贴标记，只返回固定文本，不运行命令。结束时清空测试剪贴板。
3. 使用同一提交构建的较高版本测试包原地升级，确认覆盖降级被拒绝。回环服务核对保存的密码后，第一次拒绝登录，第二次延迟 25 秒答复。分别核对认证失败和 20 秒登录超时提示。两次均应返回连接中心，终端数为零，主机库、上次成功时间和凭据保持不变。重启后再次登录。卸载高版本并装回基准包后，第三次用同一凭据登录。每次切换检查安装文件、注册信息及主机库哈希，每次成功登录须新建一个终端并更新成功时间。
4. 更换服务密钥再启动，客户端须阻断连接，原指纹和登录时间保持不变。测试删除临时凭据并复查。
5. 在独立回环连接中选择 SSH Agent，核对指纹并登录。临时服务须验证唯一测试身份的签名，安装版须打开一个终端并记录成功时间。核对原有配置和信任不变，定向移除测试身份并恢复 Agent 服务状态。

首次安装每个测试版本时，工作流在对应构建目录中一次性记录原始程序和卸载器的 SHA-256。升级前、拒绝降级后、卸载前及回滚重装时均复查，记录缺失或不符即停止。该检查只能发现两次核对之间的内容变化，不能证明首次安装时卸载器的来源。卸载后核对程序已移除、主机库哈希未变。工作流记录安装包 SHA-256，不上传安装包。常规检查的第二份测试包只调整 Tauri 安装版本，沿用原始源码、Cargo 版本与依赖清单。

维护者向 `develop` 推送的改动涉及[跨提交工作流](../.github/workflows/cross-revision.yml)、安装切换脚本或安装版密码登录测试时，另在一次性 Windows 环境复用上述检查。基准包来自固定提交 ce1c141，升级包来自本次推送，回装使用同一基准包。两版分开编译，检查依赖、安装策略和资源是否一致。更改清单或安装策略前须重新审查基准。原生凭据输入与保存授权、数据库格式迁移和正式候选另行验收。

For owner pushes to `develop` that trigger client checks, a disposable Windows runner builds an unsigned x64 package in a fresh directory. It rechecks the tools, inventory and production frontend, installs silently into a temporary directory and compares the executable and five license and inventory files.

The disposable runner uses an administrator session. During startup for the first login, the test sets temporary WebView2 options under HKLM for `mistport-ssh.exe` only, including a dedicated data folder. An existing application or wildcard value stops the test. After confirming the loopback listener owner, the test removes both values and checks their absence before login. Do not run this hosted test on a personal workstation.

Windows UI Automation then exercises the following sequence.

1. Save a synthetic offline profile and restart normally. Verify the offline state, zero terminals, restored profile and empty trust and login history.
2. Create a loopback connection, verify the full fingerprint against the temporary server, trust it and cancel login. Seed a random password in the empty vault entry bound to the new profile, random port and verified key. Restart and sign in with that password. On the first login, verify the loopback WebView2 listener belongs to the installed window. Paste fixed Chinese text from the disposable Windows clipboard, copy the terminal’s single-line response from the menu and paste it back. Check that multiline paste is blocked and the next keystroke arrives. The peer verifies the bytes and bracketed paste delimiters without executing commands. Clear the test clipboard on exit.
3. Upgrade in place with a higher test version from the same commit, then verify an in-place downgrade is blocked. On two separate launches the loopback peer verifies the saved password, first refusing access and then delaying its reply for 25 seconds. Check the refusal message and the client's 20-second login timeout. Return to the directory with zero terminals and verify the inventory, last successful login and credential are unchanged after each failure. Restart and sign in again. Uninstall the higher version, reinstall the baseline and sign in a third time with the same credential. Check installed files, registry entries and the inventory digest across transitions. Each successful login must open a new terminal and advance the last successful login time.
4. Rotate the server key and restart. Require the client to block access without changing the previous fingerprint or login time. Delete the temporary credential and verify its removal.
5. Select SSH Agent for a separate loopback profile, verify the fingerprint and sign in. Require a verified signature from the sole temporary identity, one terminal and a recorded login time. Check existing profiles and trust, remove only the test identity and restore the Agent service state.

When each test version is first installed, CI records the SHA-256 digests of the original executable and the uninstaller once in that build’s directory. It rechecks them before upgrading, after a rejected downgrade, before uninstalling and on rollback. A missing or mismatched record stops the test. This detects changes between checks and does not establish the initial uninstaller’s provenance. After uninstall, CI checks that the executable is gone and the inventory digest is unchanged. It logs the installer SHA-256 without uploading the package. In the regular check, the second test package changes only the Tauri installation version. Both share the same sources, Cargo version and dependency inventory.

Owner pushes to `develop` that change the [cross-revision workflow](../.github/workflows/cross-revision.yml), package transition script or installed password login test also run these checks on a separate disposable Windows runner. The baseline and rollback use the same package from pinned commit ce1c141. The upgrade uses the pushed revision. The builds use separate target directories and must agree on dependencies, installation policy and resources. Review the baseline again before changing manifests or installation policy. Native prompts, consent to save, database format migrations and release candidates require separate tests.

### 打包与安装 · Build and install

在已安装 WebView2 Evergreen 的干净 Windows 测试账户中构建。先按上表准备三份归档，设置 `MISTPORT_ARCHIVES`，并为打包指定独立的 Cargo 目标目录。普通 Cargo、开发服务器和样例构建不依赖安装器缓存。

NSIS 构建会重建前端并生成许可。打包前，脚本从已校验的 NSIS 和插件归档准备 `$env:CARGO_TARGET_DIR\.tauri`，逐文件比对工具和插件的两份副本。已有缓存如含链接、文件缺失、内容变化或多余项，构建会中止。保留异常目录以便核查，换用新的空目标目录再试。不要与其他进程共享可写构建目录。该检查只覆盖打包前的文件状态。以下仅用于本地测试，尚无签名或正式发布。

Build under a clean Windows test account with the Evergreen WebView2 Runtime installed. Prepare the three archives listed above, set `MISTPORT_ARCHIVES` and use a dedicated Cargo target directory. Ordinary Cargo, development and fixture builds do not need the installer cache.

The NSIS build rebuilds the frontend and generates notices. Before packaging, the script prepares `$env:CARGO_TARGET_DIR\.tauri` from the verified NSIS and plugin archives. It compares each tool and both copies of the plugin files. Linked, missing, modified or unexpected entries stop the build. Preserve a mismatched cache for review and retry with a fresh target directory. Use a private writable build directory because the check covers only the files present at preflight. This local build is unsigned. No public release is available.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'mistport-installer-target'
pnpm --dir client exec tauri build --bundles nsis --config src-tauri/tauri.nsis.conf.json '--' --frozen
Get-FileHash -Algorithm SHA256 -Path "$env:CARGO_TARGET_DIR/release/bundle/nsis/*-setup.exe"
```

核验安装包来源和哈希。仅在无现有会话和数据的测试用户下安装。当前用户安装，缺少 WebView2 时中止。关闭应用后，将实际安装目录传入下方命令。检查工具要求未签名安装目录中只有主程序、非空卸载器与 `licenses` 目录。该目录只应包含五份随包资源。检查工具会独立核对打包配置中的来源和安装路径，防止项目许可、第三方声明和原生依赖清单错位。它拒绝额外文件、目录链接及带额外硬链接的已安装文件，逐字节核对 NSIS 标记之外的程序内容及五份资源。它不验证卸载器内容或安装后的并发改动。签名会改变二进制，分发前还需单独核验原生依赖许可与签名状态。

Verify the source and digest before running setup in a disposable account. Setup targets the current user and requires WebView2. Close the app, then substitute the actual installation directory below. The unsigned installation must contain only the app, a nonempty uninstaller and a `licenses` directory with exactly five resources. The check independently verifies the configured source and destination of each license, notice and native SBOM. It rejects unexpected entries, linked directories and additional hard links to installed files. It compares the app bytes except for the Tauri NSIS marker and verifies all five resources. It does not authenticate the uninstaller or guard against concurrent changes. Signing changes executable bytes. Native notices and signing status require separate checks before distribution.

```powershell
$installation = Join-Path $env:LOCALAPPDATA 'Mistport SSH'
node client/tests/installed-bundle.mjs "$env:CARGO_TARGET_DIR/release/mistport-ssh.exe" "$installation/mistport-ssh.exe"
```

升级前结束传输并保存草稿，退出所有实例，备份测试用户的应用数据目录。用新版本安装器升级，重启核对主机、指纹与凭据范围。禁止覆盖降级。回滚时先退出并卸载新版，保留数据，核验旧包再安装。若数据库版本不同，在独立目录使用升级前备份，勿覆盖新数据。卸载器不清理 Windows 凭据。

Before upgrading, finish transfers, save drafts, exit every instance and back up the test account’s app data. Run the newer installer. Restart and verify profiles, fingerprints and credential scope. In-place downgrades are blocked. To roll back, exit and uninstall the newer version while keeping data, verify the previous installer and reinstall. For an incompatible schema, use a separate copy of the earlier backup. Preserve the newer data. Uninstalling leaves Windows credentials intact.

## 文件认证 · File authentication

在普通桌面版选择「私钥」或「证书」。核验主机后，点击「选择文件并登录」，在系统窗口选择本地 OpenSSH Ed25519 私钥。证书模式还须选择匹配的 OpenSSH 用户证书，签发密钥须为 Ed25519。证书未通过校验或遭服务器拒绝时，连接终止。客户端不会改用普通密钥重试。加密私钥的口令仅本次使用，应用不保存路径、私钥或口令。每次连接都要重新选择。

仅读取本地固定或可移动盘上的普通文件，单个文件最多 256 KiB，拒绝重解析路径。加密文件支持 bcrypt 1–256 轮、盐最多 64 字节。超出限制会拒绝读取。原生文件选择器与口令窗口组合尚待实机复验。

Choose **私钥** (private key) or **证书** (certificate) in the desktop build. After host verification, choose **选择文件并登录** and select a local OpenSSH Ed25519 private key in the system dialog. Certificate mode also requires a matching OpenSSH user certificate signed by an Ed25519 issuer. Invalid or refused certificates stop login without a plain-key retry. The app uses the passphrase once and saves no path, private key or passphrase. Select the files again for each connection.

Select regular files up to 256 KiB on a local fixed or removable drive. Reparse paths are rejected. Encrypted files support bcrypt with 1–256 rounds and salts up to 64 bytes. Files outside these limits are rejected. End-to-end testing of the native file picker and passphrase dialog is pending.
