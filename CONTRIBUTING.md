# 贡献指南

欢迎提交可复现的技术故障、功能建议、代码、测试和文档修正。提交前请阅读[项目政策](PROJECT_POLICY.md)、[隐私说明](PRIVACY.md)和[安全报告](SECURITY.md)。

## 技术反馈

- 使用对应 Issue 模板，说明应用版本、平台/架构、操作步骤、预期与实际结果，以及必要的最小复现。
- 优先用虚构节点和占位域名构造配置。不要附真实订阅 URL、令牌、UUID、密码、节点凭据、个人访问记录、未经检查的日志或诊断包。
- 疑似安全漏洞、凭据泄露和可利用细节按 [SECURITY.md](SECURITY.md) 处理，不在公开 Issue、PR 或评论中披露。
- 本项目不处理节点购买、订阅销售、服务推荐、广告、邀请码、返利、推广赞助或导流请求；相关内容可能被关闭或移除。
- 不提交为具体违法活动提供帮助的定制、排障或部署请求。维护者处理相关反馈时保留必要的处置记录；涉嫌违法或侵权的问题按实际事实与适用法律处理。

## Pull Request

围绕一个具体问题提交，解释触发条件、修改后的行为和实际验证结果。保留现有配置兼容性与许可证声明；引入依赖或复制代码时说明来源及许可。涉及用户数据和联网行为时同步更新隐私说明。

本地先使用现有环境运行适合改动范围的检查，常用入口为 `npm test`、`npm run build`，发布检查见 `bash scripts/ci.sh preflight`。不要把真实配置、密钥、构建缓存、内部审阅记录或设备数据提交到仓库。不需要为了提交反馈开启自己的代理或提供真实订阅。

本项目依 [AGPL-3.0-only](LICENSE) 发布，第三方组件依各自许可证提供。维护和内容管理规则不为开源许可追加商业、地域或用途限制。

## 发版流程

1. 确认各处应用版本一致，运行 `bash scripts/ci.sh preflight`，将发版改动合并到 `main`。
2. 为已合并的发版提交创建并推送与 `package.json` 版本一致的 `vX.Y.Z` 标签。例如应用版本为 `0.2.6` 时，标签为 `v0.2.6`。
3. 标签推送是应用正式发版的唯一入口。GitHub Actions 在 [Release 工作流](.github/workflows/release.yml)中检查标签和提交，构建各平台安装包与对应源码，并在产物和校验值全部验证通过后发布 GitHub Release。安装包、源码、许可材料和校验清单由工作流一并上传。

如果构建遇到临时故障，可在原标签的 Actions 运行中重试失败的任务。需要独立验收时，使用 [CI 工作流](.github/workflows/ci.yml)。

## Release process

Run `bash scripts/ci.sh preflight` and merge the release changes into `main`. Create and push a `vX.Y.Z` tag at that commit, matching the version in `package.json`. This triggers the [Release workflow](.github/workflows/release.yml), which builds and verifies the installers, corresponding source, licenses, and checksums, then publishes them together. For a transient build failure, rerun the failed jobs in the original tag run. Use the [CI workflow](.github/workflows/ci.yml) for standalone checks.

## English summary

Technical bug reports, feature requests and focused pull requests are welcome. Use synthetic examples and report actual validation. Do not post credentials, real subscriptions, browsing records or unreviewed diagnostics. Follow the security policy for vulnerabilities. Promotion, sales, referrals and sponsorship conditional on promotion are outside this project's collaboration scope. Existing open-source license rights remain unchanged.
