# 贡献指南 · Contributing

请先阅读[行为准则](CODE_OF_CONDUCT.md)和[安全报告流程](SECURITY.md)。报告缺陷时附环境、版本、最短复现步骤、预期与实际结果，删除地址、凭据、文件正文和身份信息。

Read the [code of conduct](CODE_OF_CONDUCT.md) and [security policy](SECURITY.md). Include the version, environment, shortest reproducer and expected and observed behavior. Remove identifiers, addresses, credentials and file contents.

## 变更流程 · Change process

1. 从最新 develop 建立 feature/、fix/、docs/ 或 chore/ 短分支，按单一目的提交中文标题和正文。常规 PR 以 develop 为目标。From develop, create a focused short branch. Use Chinese commit messages and target develop.
2. 按目标分支中已有的客户端和网站脚本进行检查，附复现命令、测试结果和未覆盖项。Run the client and website checks available on the target branch. Include commands, results and coverage gaps.
3. 说明数据、权限、依赖和回滚影响。变更依赖、工作流、认证、更新或权限须独立复审。Explain data access, permissions, dependencies and rollback. Changes to dependencies, workflows, authentication, updates or permissions require independent review.
4. 仅提交有权按 Apache-2.0 许可的材料。不要提交个人配置、主机记录或密钥。Only submit material you can license under Apache-2.0. Exclude personal settings, host histories and secrets.

维护方先静态审阅外部变更，再在无密钥隔离环境验证。正式发行通过 release/ 或 hotfix/ PR 进入 main，核对最终提交和校验文件后创建受保护的版本标签，并回流 develop。

Maintainers review external changes before running them in a secret-free sandbox. Releases and hotfixes enter main by PR. Verify the final commit and checksums before tagging, then merge the changes back into develop.
