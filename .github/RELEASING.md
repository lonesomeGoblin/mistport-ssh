# Windows 发行核验 · Windows release verification

**当前没有正式安装包。** 日常推送只到 `develop`。托管机试装使用一次性未签名构建，不上传附件。恢复[受保护的 PR 流程](../CONTRIBUTING.md)并取得审批后，才可推进稳定分支和正式发行。官网只从核实过的稳定版本部署。

**No official installer is available.** Routine pushes go to `develop`. The disposable Windows job tests an unsigned build and uploads no installer. Restore the [protected PR process](../CONTRIBUTING.md) and obtain approval before advancing the stable branch and publishing. Deploy the website from verified stable content only.

## 候选与证据 · Candidates and evidence

1. 记录通过集成验收的 `develop` 完整提交号，冻结 `release/X.Y.Z`。依次核验 `vX.Y.Z-beta.N`、`vX.Y.Z-rc.N`。候选变更后递增序号并重验。预发布须明确标记。核对最终 `main` 与候选差异，再从干净的最终提交重建。禁止移动或覆盖已发布的标签。

   Freeze the tested `develop` SHA on `release/X.Y.Z`. Test `vX.Y.Z-beta.N` before `vX.Y.Z-rc.N`. Mark prereleases and increment the sequence and retest each changed candidate. Review the final `main` diff and rebuild from that clean commit. Never move or overwrite a published tag.

2. 对照版本标签核对 `client/package.json`、`client/src-tauri/Cargo.toml`、锁文件中的本项目版本和 `tauri.conf.json`。版本字段不带前缀 `v`。核实[变更记录](../CHANGELOG.md)、双语说明、安装前提、已知风险和恢复步骤。

   Match the tag without its leading `v` to the client package, Cargo manifest, application entry in the lockfile and Tauri configuration. Review the [changelog](../CHANGELOG.md), both languages, prerequisites, known risks and recovery steps.

3. 按[构建与安装说明](../client/README.md)冻结依赖。保存源提交、构建环境、检查链接、工具摘要、许可、SBOM、签名状态和来源证明。构建、签名、发布和 Pages 使用分离的权限。对最后一次签名之后的确切附件生成 SHA-256 清单，逐个核对文件名和字节数。

   Follow the [frozen build instructions](../client/README.md). Record the source SHA, environment, CI runs, tool digests, licenses, SBOM, signature status and provenance. Separate build, signing, publishing and Pages permissions. Generate the SHA-256 manifest from the final bytes after signing. Check every filename and size.

### 只改应用版本时 · Version-only changes

即使依赖没有变化，更新 `Cargo.lock` 中本项目的版本也会改变文件摘要。生成原生清单之前，先在仓库根目录用已审查的上一版完整提交号 `$reviewedCommit` 检查差异。

Changing the application version in `Cargo.lock` changes the file digest even when every dependency stays the same. Before generating the native inventory, run this from the repository root with the full, previously reviewed commit SHA in `$reviewedCommit`.

```powershell
if ($reviewedCommit -isnot [string] -or $reviewedCommit -cnotmatch '\A[0-9a-f]{40}\z') { throw 'Expected the reviewed commit SHA' }
git diff --no-ext-diff --no-textconv $reviewedCommit -- client/src-tauri/Cargo.lock
if ($LASTEXITCODE) { throw 'Cannot compare Cargo.lock' }
(Get-FileHash -Algorithm SHA256 -LiteralPath client/src-tauri/Cargo.lock -ErrorAction Stop).Hash.ToLowerInvariant()
```

1. 确认差异仅有本地 `mistport-ssh` 条目的一行版本变更。若其他内容变化，先重新审查依赖、来源、校验值和许可。不要直接采纳新摘要。

   Expect a single version line change in the local `mistport-ssh` entry. If anything else changed, review dependencies, sources, checksums and licenses before accepting a new digest.

2. 复核后，将小写十六进制摘要写入 [native_inventory.py](../client/tools/native_inventory.py) 的 `LOCK_SHA`，连同锁文件一起审查。按[客户端构建说明](../client/README.md)重新生成并核对原生清单，确认 CycloneDX 主组件版本、依赖图和许可正文，再执行下方版本核对。

   After verification, update `LOCK_SHA` in [native_inventory.py](../client/tools/native_inventory.py) with the lowercase hex digest and review it alongside the lockfile. Follow the [client build instructions](../client/README.md) to regenerate and verify the native inventory. Check the CycloneDX application version, dependency graph and license texts before the version check below.

### 离线版本核对 · Offline version check

在仓库根目录执行。先按[客户端说明](../client/README.md)生成并复核本次构建的原生清单。将 `$verifiedTag` 设为独立核实的完整版本标签。日常构建省略整个 `--tag` 参数，仍会核对五处版本。脚本同时检查 `tauri.conf.json` 和 `tauri.nsis.conf.json` 中的产品名、应用标识、主程序名和前端目录，防止误用样例配置。请沿用 `productName`、`mainBinaryName` 和 `frontendDist` 的拼写，预检会拒绝这三个字段的短横线别名。

Windows 发行构建只允许基础配置和显式指定的 NSIS 配置。Tauri 可能自动合并平台配置，使安装包指向样例前端。预检会拒绝 `client/src-tauri/` 下的 `tauri.windows.conf.json`、`tauri.windows.conf.json5` 和 `Tauri.windows.toml`，忽略文件名大小写。发现这些文件时，先核实来源并在干净检出中重新构建。单独存在的 `tauri.fixture.conf.json` 不会触发此检查。

另查 NSIS 配置是否明确限定当前用户、禁止覆盖降级、跳过运行时安装，并引用非空的 `./installer-hooks.nsh`。预检会拒绝钩子文件缺失、为空或为符号链接的情况。钩子行为、额外的命令行覆盖和最终包内容需另行核查。

Run from the repository root after generating and checking the current [native inventory](../client/README.md). Set `$verifiedTag` to the independently verified full tag. Omit `--tag` for routine builds to check all five versions. The script also checks the product name, application identifier, binary name and frontend directory in `tauri.conf.json` and `tauri.nsis.conf.json` to catch accidental use of fixture settings. Use `productName`, `mainBinaryName` and `frontendDist` exactly as written. The check rejects their kebab-case aliases.

Windows release builds use only the base configuration and the explicit NSIS override. Tauri can merge a platform file automatically, potentially selecting the fixture frontend. Preflight rejects `tauri.windows.conf.json`, `tauri.windows.conf.json5` and `Tauri.windows.toml` in `client/src-tauri/` regardless of case. Investigate their origin and rebuild from a clean checkout. The separate `tauri.fixture.conf.json` file alone does not trigger this check.

The NSIS configuration must explicitly select current-user installation, block in-place downgrades, skip runtime installation and reference a nonempty `./installer-hooks.nsh`. Preflight rejects a missing, empty or symlinked hook file. Verify hook behavior, extra CLI overrides and the final package separately.

```powershell
python -I -B client/tools/release_version.py --tag $verifiedTag
if ($LASTEXITCODE) { throw 'Release version check failed' }
```

指定标签时只接受与构建版本一致的 beta、rc 或正式标签。日常构建可使用 dev 和 alpha 版本，两者均不能作为发行标签通过此项。标签指向、签名和附件字节仍须独立核实。

With a tag, the check accepts matching beta, rc and stable versions only. Routine checks accept dev and alpha builds. Neither qualifies as a release tag. Verify the tagged commit, signature and final file bytes separately.

## 实机验收 · Installed checks

仅用获授权的隔离桌面、合成账户和专用文件。每行记录版本、环境、操作、预期、实际、证据及未覆盖项。勿上传凭据、私有主机、对话、文件内容或未脱敏的桌面截图。

Use authorized, isolated desktops, synthetic accounts and dedicated files. For each row record the build, environment, steps, expected and observed results, evidence and gaps. Keep secrets, private endpoints, conversations, file contents and raw desktop captures out of public reports.

| 项目 | 验收操作 | Checks |
| --- | --- | --- |
| R01 | 直连与单跳，四种认证、系统口令窗口、指纹变化、拒绝、超时、重复和取消。失败不留会话或更新成功时间 | Direct and single-hop login, four methods, native prompts, changed keys, denial, timeout, duplicate attempts and cancellation. Leave no session behind and preserve prior success times on failure |
| R02 | 中文输入与回显、窗口尺寸、多终端隔离、断线重连不重放、退出清理 | Check Chinese input and echo, resizing, PTY isolation, reconnect without replay and cleanup |
| R03 | 在专用目录列举、增删和改名，双向传输核对哈希，保存后重读。验证权限、二进制、大文件、并发编辑和失败保稿 | List, create, rename and delete in a dedicated directory. Compare hashes after upload and download. Read back saves and test permissions, binary and large files, concurrent edits and draft recovery |
| R04 | 跨主机同名、暂停、断开、续传、版本变化、空间不足、取消及残留文件。对照目标机监控采样 | Check identical names across hosts, pause, disconnect, resume, version changes, low space, cancellation and leftovers. Compare metrics with samples from the host |
| R05 | 本机模型与测试 API 分别验证授权、拒绝、取消、超时、切换不发送。插入不执行，逐条核对目标与命令。日志、截图和数据库无明文密钥 | Exercise local and API consent, refusal, cancellation and timeout. Switching sends nothing. Insertion never runs a command. Confirm each target and command. Check logs, captures and databases for plaintext secrets |
| R06 | 在安装版 WebView2 验证页面和交互，检查新装、重启、升级、回滚、卸载、配置与凭据引用、目录授权和退出清理。确认生产包无样例入口 | Verify installed WebView2 pages and interactions, fresh install, restart, upgrade, rollback, removal, profiles, credential references, directory grants, cleanup and absence of fixture entry points |

### 同一补丁号的升级和回装 · Upgrades within one patch version

托管测试会递增补丁号。发行验收还要保留相同的 `X.Y.Z`，按候选序号测试升级，例如 `beta.9 → beta.10 → rc.1 → 正式版`。这些序号仅为排序示例。使用已核实的安装包，在每次升级后重启，核对安装登记、程序、五份许可和清单文件、离线配置及上次成功时间。逐个尝试用先前版本覆盖当前版本，确认安装器拒绝降级且安装与数据未变。回装须先退出并卸载新版，按下方恢复步骤核验旧版与匹配的备份。

Hosted tests increment the patch number. For release verification, also keep `X.Y.Z` fixed and test candidate ordering, for example `beta.9 → beta.10 → rc.1 → stable`. The numbers illustrate ordering only. With verified installers, restart after each upgrade and check the installed version, executable, five license and inventory files, offline profile and last successful login time. Try each earlier installer over the current version. Require rejection with both installation and data unchanged. For rollback, exit and uninstall the newer version first, then follow the recovery instructions below to verify the earlier build and matching backup.

## 下载后复查 · Verify a download

从项目官方 Release 下载附件到独立本地目录。通过可信来源核对标签对应的提交和附件来源证明。以下 PowerShell 片段只读检查声明已签名的 x64 安装包。先将 `$installerPath` 设为完整文件路径，`$expectedVersion` 设为已核实的版本字符串，`$expectedSha256` 设为独立核实的清单值。请勿用待查文件自身生成期望值。

Download the asset from the official project Release into a dedicated local directory. Verify the tag, commit and artifact provenance through a trusted channel. For a package advertised as signed, set `$installerPath` to its full path, `$expectedVersion` to the verified version string and `$expectedSha256` to the independently verified manifest value. Never derive the expected hash from the download being checked. This PowerShell check does not run the installer.

```powershell
$ErrorActionPreference = 'Stop'
$file = Get-Item -LiteralPath $installerPath -Force
if ($file.PSIsContainer -or $file.Length -le 0 -or
    $file.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { throw 'Expected a local installer file' }
if ($expectedSha256 -notmatch '\A[0-9a-fA-F]{64}\z') { throw 'Expected a SHA-256 digest' }
$actual = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash
if ($actual -ne $expectedSha256) { throw 'Installer SHA-256 mismatch' }
$info = $file.VersionInfo
if ($file.Name -cne "Mistport SSH_${expectedVersion}_x64-setup.exe" -or
    $info.ProductName -cne 'Mistport SSH' -or $info.FileVersion -cne $expectedVersion -or
    $info.ProductVersion -cne $expectedVersion) { throw 'Installer version or product mismatch' }
$signature = Get-AuthenticodeSignature -LiteralPath $file.FullName
[pscustomobject]@{
  Version = $info.ProductVersion
  Bytes = $file.Length
  SHA256 = $actual
  Status = $signature.Status
  Publisher = $signature.SignerCertificate.Subject
}
if ($signature.Status -ne 'Valid') { throw 'No valid signature. Stop before installation.' }
```

还须独立核实发布者和签名证书，核对最终来源证明。未签名测试包会在最后一步停止。证书缺失时如实标注，禁用未经签名验证的更新。发现不符时暂停分发，隔离附件并[私下报告](../SECURITY.md)。

Independently verify the publisher, signing certificate and final provenance. Unsigned test builds stop at the last check. Disclose missing signatures and keep unverified updates disabled. Isolate mismatches, pause distribution and [report privately](../SECURITY.md).

## 发布与恢复 · Publication and recovery

- 用实际下载的附件重跑 R06，重新核验安装、启动、重启、升级、配置兼容、回滚和卸载，核对两个语言的版本、下载地址、摘要和说明。通过独立部署任务验证 Pages 子路径、资源、搜索、移动端与 404。保留上次可用部署。
- 回滚前结束传输并退出，保留新版数据。按[备份恢复步骤](../website/download.md)使用匹配的旧版和备份副本。问题修复从受影响的稳定基线出发，发布新补丁，回流到 `develop` 和受影响的候选分支。

- Repeat R06 with the downloaded asset, including installation, startup, restart, upgrade, configuration compatibility, rollback and removal. Match versions, links, digests and notes in both languages. Use a separate Pages deployment job and verify the subpath, assets, search, mobile layout and 404 page. Retain the previous good deployment.
- Finish transfers and exit before rollback. Preserve the new data. Follow the [backup recovery guide](../website/en/download.md) with the matching previous build and a copy of its backup. Ship fixes from the affected stable baseline as a new patch and merge them back into `develop` and affected candidates.
