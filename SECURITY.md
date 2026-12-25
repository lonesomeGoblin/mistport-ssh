# 安全报告 · Security reports

项目尚未发布受支持的正式版本。请只用虚构数据和隔离测试目录。不要在公开 Issue、评论或 PR 中发布漏洞复现细节、主机名、凭据或原始日志。

如仓库 Security 页面提供 **Report a vulnerability**，请通过该私密入口提交影响范围、版本、脱敏复现步骤和修复建议。未显示该入口时，请只请求维护者开通私密渠道，保留技术细节。发现凭据泄露时请由凭据所有者及时撤销并轮换。

维护方将私下评估影响、隔离受影响的流程、验证修复与回归后再协调披露。未经授权请勿测试他人主机或服务。

There is no supported release yet. Use synthetic data and isolated directories. Keep exploit details, hostnames, secrets and raw logs out of public issues, comments and pull requests.

When **Report a vulnerability** is available under Security, privately submit the affected version, impact, a sanitized reproducer and any proposed fix. If unavailable, ask maintainers to enable private reporting without sharing technical details. Credential owners should revoke and rotate exposed credentials promptly.

Maintainers assess impact privately, isolate affected workflows and coordinate disclosure after a verified fix. Test only systems you are authorized to use.

## 依赖检查 · Dependency checks

维护者向 `develop`、`main` 或 `release/*` 推送 Rust 清单、锁文件或审计脚本及工作流变更时，Windows 任务使用固定版本的 [cargo-audit](https://github.com/rustsec/rustsec/releases/tag/cargo-audit/v0.23.0) 检查完整锁文件。核对下载归档和程序的 SHA-256 后才执行。漏洞、警告、未解决的索引查询错误或扫描数量不符都会阻止检查通过。请在私有环境复核失败原因。检查只反映运行时已公开的公告和撤回状态。

Owner pushes to `develop`, `main` and `release/*` trigger RustSec checks when the Rust manifest, lockfile or audit workflow and script change. The Windows job checks the SHA-256 digests of the pinned archive and executable before scanning the entire lockfile. Findings, warnings, unresolved index errors and incomplete package counts fail the check. Investigate privately. Results reflect published advisories and withdrawal status at scan time.
