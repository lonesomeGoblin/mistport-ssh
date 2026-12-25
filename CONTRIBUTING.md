# 贡献指南 · Contributing

请先阅读[行为准则](CODE_OF_CONDUCT.md)和[安全报告流程](SECURITY.md)。报告缺陷时附环境、版本、最短复现步骤、预期与实际结果，删除地址、凭据、文件正文和身份信息。

Read the [code of conduct](CODE_OF_CONDUCT.md) and [security policy](SECURITY.md). Include the version, environment, shortest reproducer and expected and observed behavior. Remove identifiers, addresses, credentials and file contents.

## 当前流程 · Current process

日常变更暂由维护者直接提交并快进推送到 `develop`。暂停发起及合并 PR。外部贡献者可先通过 Issue 讨论需求，安全问题仍走私密报告渠道。请勿向 `main` 或 `release/*` 直接推送。

Maintainers currently commit to `develop` and push fast-forward updates. Opening and merging pull requests is paused. Please discuss contributions in issues and report vulnerabilities privately. Keep `main` and `release/*` protected.

1. 获取最新远端引用，核对分支、领先与落后、提交范围、作者和完整差异。按单一目的提交，标题和正文使用中文。遇到分叉先协调，不强推。
2. 保留许可、敏感信息、独立审查、功能及视觉验收要求。推送前运行受影响的检查。推送后核对远端 SHA 和对应 CI，未运行或跳过的检查不能算通过。
3. 遇到关键失败暂停相关推送或后续交付，复现、修复并重新验证。已推送的错误通过新提交修复或回退。禁止重写历史、删除受保护分支或移动版本标签。

Fetch first and verify the exact commits and final diff. Use focused commits with Chinese titles and bodies. Preserve licensing, privacy, independent reviews, functional tests and visual gates. Check the remote SHA and applicable CI after pushing. Resolve divergence before proceeding. Stop affected delivery on failure and correct published changes with a new commit.

[Windows 发行核验 · Windows release verification](.github/RELEASING.md)

## 恢复 PR 时的限制 · Rules for resuming pull requests

恢复时先在 GitHub 将 `develop` 重新纳入与 `main`、`release/*` 相同的 PR 规则。核验实际生效的规则，确认没有保护空档，再移除多余的过渡规则并更新本节和项目指令。保留 [PR 模板](.github/pull_request_template.md) 和现有检查工作流。

Before reopening PRs, restore the same PR rules for `develop` as for `main` and `release/*`. Verify the effective rules before removing redundant protections. Update this guide and the project instructions. Keep the [PR template](.github/pull_request_template.md) and CI workflows.

| 保留项 · Safeguard | 恢复后要求 · Required configuration |
| --- | --- |
| 分支 · Branches | `main`, `develop`, `release/*` 禁止删除、强推及绕过 · No deletion, force pushes or bypass actors |
| 审批 · Reviews | 至少 1 人批准，最新推送须由推送者以外的人批准，新提交使旧批准失效 · One approval, approval of the latest push by someone else, dismiss stale approvals |
| 特殊审批 · Attribution | 保留无法归属变更的额外审批要求，无固定审查团队或强制代码所有者审批 · Require extra approval for unattributed changes, no fixed reviewer team or mandatory code owner approval |
| 合并 · Merge | 解决全部讨论，通过适用检查，复核模拟合并结果。允许 merge 或 squash · Resolve threads, pass applicable checks and verify the merge result. Allow merge and squash |
| 标签 · Tags | `v*` 禁止删除、移动及强推 · Prevent deletion, updates and force pushes |

### PR 分支流程 · Branch flow for pull requests

1. 从最新 develop 建立 feature/、fix/、docs/ 或 chore/ 短分支，按单一目的提交中文标题和正文。常规 PR 以 develop 为目标。From develop, create a focused short branch. Use Chinese commit messages and target develop.
2. 按目标分支中已有的客户端和网站脚本进行检查，附复现命令、测试结果和未覆盖项。Run the client and website checks available on the target branch. Include commands, results and coverage gaps.
3. 说明数据、权限、依赖和回滚影响。变更依赖、工作流、认证、更新或权限须独立复审。Explain data access, permissions, dependencies and rollback. Changes to dependencies, workflows, authentication, updates or permissions require independent review.
4. 仅提交有权按 Apache-2.0 许可的材料。不要提交个人配置、主机记录或密钥。Only submit material you can license under Apache-2.0. Exclude personal settings, host histories and secrets.

维护方先静态审阅外部变更，再在无密钥隔离环境验证。正式发行通过 release/ 或 hotfix/ PR 进入 main，核对最终提交和校验文件后创建受保护的版本标签，并回流 develop。

Maintainers review external changes before running them in a secret-free sandbox. Releases and hotfixes enter main by PR. Verify the final commit and checksums before tagging, then merge the changes back into develop.
