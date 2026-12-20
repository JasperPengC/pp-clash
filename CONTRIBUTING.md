# 贡献指南

欢迎提交可复现的技术故障、功能建议、代码、测试和文档修正。提交前请阅读[项目政策](PROJECT_POLICY.md)、[隐私说明](PRIVACY.md)和[安全报告](SECURITY.md)。

## 技术反馈

- 使用对应 Issue 模板，说明应用版本、平台/架构、操作步骤、预期与实际结果，以及必要的最小复现。
- 优先用虚构节点和占位域名构造配置。不要附真实订阅 URL、令牌、UUID、密码、节点凭据、个人访问记录、未经检查的日志或诊断包。
- 疑似安全漏洞、凭据泄露和可利用细节按 [SECURITY.md](SECURITY.md) 处理，不在公开 Issue、PR 或评论中披露。
- 节点或订阅服务的推广内容，以及明确用于违法活动的请求，按[项目政策](PROJECT_POLICY.md)处理。

## Pull Request

围绕一个具体问题提交，解释触发条件、修改后的行为和实际验证结果。保留现有配置兼容性与许可证声明；引入依赖或复制代码时说明来源及许可。涉及用户数据和联网行为时同步更新隐私说明。

本地先使用现有环境运行适合改动范围的检查，常用入口为 `npm test`、`npm run build`，发布检查见 `bash scripts/ci.sh preflight`。不要把真实配置、密钥、构建缓存、内部审阅记录或设备数据提交到仓库。不需要为了提交反馈开启自己的代理或提供真实订阅。

项目采用 [AGPL-3.0-only](LICENSE)，第三方组件使用各自的许可证。

## 原生桌面开发

在现有前端和 Tauri 构建环境中安装 Rust 1.100.0（可用 `rustup toolchain install 1.100.0`），执行 `npm ci`。原生界面使用 `crates/desktop-gpui`，调度与消息类型在 `crates/app-core`。可用 `PPCLASH_GPUI_TOOLCHAIN` 指定本机兼容工具链。

- `npm run app` 构建 GPUI 并启动桌面宿主。发布程序带 `--classic` 可直接打开原有窗口。组合订阅、WebDAV 和其他高级编辑可从原生页的管理入口打开兼容窗口。
- `npm run desktop:test` 运行核心及窗口模型单元测试。`npm run desktop:smoke` 使用临时数据目录、本机模拟控制器和虚构订阅检查备份恢复、会话隔离、2,000 个节点测速、关窗和重新打开。此命令生成的测试前端仅供调试，发布时需重新构建前端。
- Windows 上执行 `npm run bundle -- --bundles nsis` 会编译两个进程并包含同目录的 `ppclash-desktop.exe`。直接调用 `tauri build` 会跳过原生界面的构建和打包。

主窗口通过继承的标准管道与宿主通信，现有数据目录、迁移逻辑、备份和配置事务由宿主统一管理。Ctrl K 打开命令面板，Ctrl B 折叠侧栏，Ctrl F 在当前列表查找。macOS 对应 Command。扩展中心登记内置功能，Sub-Store 继续由宿主管理独立进程。扩展的侧栏偏好只保存在本机界面存储中。

### 界面回归

在「设置与备份 → 界面显示」切换标准、较大、大。三档文字沿用 `src/styles/tokens.css` 的九类字号。修改时同步检查小窗里的订阅配额、错误按钮和节点名称。

```sh
cargo +1.100.0 build --locked --manifest-path crates/desktop-gpui/Cargo.toml --features visual-test --target-dir crates/desktop-gpui/target
node scripts/preview-gpui.mjs --larger
node scripts/preview-gpui.mjs --compact --dark --simple
```

预览使用虚构数据，截图写入 `.cache/` 并覆盖同名图片。默认标准字号，`--larger` 为较大，`--large` 为大。`--compact` 使用 840 × 580 窗口和大字号，`--simple` 隐藏进阶入口。

Windows 运行 `python scripts/test-window-chrome.py` 可操作独立的调试窗口，检查三档文字、主题、订阅编辑、子组导航和标题栏按钮。使用上面的截图构建时可添加 `--capture` 保存编辑器截图。验证打包产物时可将解包后的 `ppclash-desktop.exe` 路径作为唯一参数。

## 发版流程

1. 确认各处应用版本一致，运行 `bash scripts/ci.sh preflight`，将发版改动合并到 `main`。
2. 为已合并的发版提交创建并推送与 `package.json` 版本一致的 `vX.Y.Z` 标签。例如应用版本为 `0.2.6` 时，标签为 `v0.2.6`。
3. 标签推送是应用正式发版的唯一入口。GitHub Actions 在 [Release 工作流](.github/workflows/release.yml)中检查标签和提交，构建各平台安装包与对应源码，并在产物和校验值全部验证通过后发布 GitHub Release。安装包、源码、许可材料和校验清单由工作流一并上传。

如果构建遇到临时故障，可在原标签的 Actions 运行中重试失败的任务。需要独立验收时，使用 [CI 工作流](.github/workflows/ci.yml)。

## Release process

Run `bash scripts/ci.sh preflight` and merge the release changes into `main`. Create and push a `vX.Y.Z` tag at that commit, matching the version in `package.json`. This triggers the [Release workflow](.github/workflows/release.yml), which builds and verifies the installers, corresponding source, licenses, and checksums, then publishes them together. For a transient build failure, rerun the failed jobs in the original tag run. Use the [CI workflow](.github/workflows/ci.yml) for standalone checks.

## English summary

Technical bug reports, feature requests and focused pull requests are welcome. Use synthetic examples and report actual validation. Do not post credentials, real subscriptions, browsing records or unreviewed diagnostics. Follow the security policy for vulnerabilities. Promotion, sales, referrals and sponsorship conditional on promotion are outside this project's collaboration scope. Existing open-source license rights remain unchanged.
