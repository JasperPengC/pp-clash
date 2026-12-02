<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/readme/logo-dark.svg">
    <img src="assets/readme/logo-light.svg" width="76" height="76" alt="PP Clash">
  </picture>
</p>

<h1 align="center">PP Clash</h1>

<p align="center">跨平台 mihomo 客户端，支持 macOS、Windows、Linux 和 Android。</p>
<p align="center"><a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a></p>

<p align="center">
  <a href="https://github.com/JasperPengC/pp-clash/releases/latest"><img src="https://img.shields.io/github/v/release/JasperPengC/pp-clash?display_name=tag&style=flat-square&label=最新版本" alt="最新版本"></a>
  <a href="https://github.com/JasperPengC/pp-clash/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/JasperPengC/pp-clash/release.yml?style=flat-square&label=Release%20构建" alt="Release 构建状态"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/JasperPengC/pp-clash?style=flat-square" alt="AGPL-3.0-only 许可证"></a>
</p>

<p align="center"><a href="#下载安装"><strong>下载安装</strong></a> · <a href="#功能">功能</a> · <a href="#android">Android</a> · <a href="#反馈与文档">反馈与文档</a> · <a href="#构建与发布">构建</a></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/readme/showcase-dark.webp">
    <img src="assets/readme/showcase-light.webp" width="1120" alt="PP Clash 0.2.4 桌面与 Android 概览，展示 Sub-Store 入口、当前节点和流量曲线">
  </picture>
</p>

<p align="center"><sub>桌面与 Android 界面 · 0.2.4 开发预览，使用演示数据与绘制的设备外框。</sub></p>

## 下载安装

在[最新 Release](https://github.com/JasperPengC/pp-clash/releases/latest) 下载对应安装包，也可以查看[版本更新记录](https://github.com/JasperPengC/pp-clash/releases)。

| 平台 | 安装包 |
| :--- | :--- |
| macOS · Intel | `.dmg` · x86_64 |
| macOS · Apple 芯片 | `.dmg` · aarch64 |
| Windows | `.exe` · amd64 / arm64 |
| Linux | `.deb`、`.rpm`、`.AppImage` |
| Android | `.apk` · arm64-v8a / x86_64 |

macOS 需要 13.5 或更高版本，Android 需要 7.0 或更高版本及 64 位设备。Windows 和 Linux 均提供 x64、ARM64 安装包。

### 首次使用

1. 安装后，导入自己的订阅或本地配置。
2. 选择节点，按需测试延迟。
3. 桌面端开启系统代理或 TUN；Android 点击连接，并允许系统 VPN 授权。

<details>
<summary>平台安装说明</summary>

- **macOS：** 当前安装包使用本地签名，尚未完成 Apple 公证。若系统阻止打开，在“系统设置 → 隐私与安全性”中找到 PP Clash，选择“仍要打开”。
- **Linux：** 需要 WebKitGTK 4.1 和 Ayatana AppIndicator。AppImage 也会使用系统的 GTK 和 WebKitGTK 库。
- **Android：** 覆盖升级需要使用相同证书签名的安装包。本地测试 APK 与正式版证书不同，切换前请先备份订阅和配置。

</details>

<details>
<summary>已验证环境与兼容性</summary>

以下是已有运行和升级验证记录；构建成功不代表已在所有目标设备上验证。

| 环境 | 已验证内容 |
| :--- | :--- |
| macOS Intel、Linux x64 | 0.2.5 安装包应用启动 |
| Windows x64、Linux x64 / ARM64 | 0.2.5 包内 Node.js / Sub-Store 服务；Linux ARM64 使用 QEMU |
| Android ARM64 | Android 13 真机运行，4 KiB 内存页 |
| Android x86_64 | Android 15 模拟器运行，4 KiB 内存页；正式版 0.2.4 → 0.2.5 覆盖升级，订阅与设置保留 |

完整 Windows 应用界面、Apple 芯片及 Windows ARM64 设备运行、Linux ARM64 真机仍待验证。Android 7.0 和 16 KiB 内存页设备已做构建与对齐检查，尚无运行验证。

</details>

## 功能

| 功能 | 说明 |
| :--- | :--- |
| 订阅与节点 | 导入订阅或配置，查看用量、到期时间与延迟，记住上次选择的节点。 |
| Sub-Store | 合并订阅、筛选和重命名节点、运行处理脚本，预览后导出或应用。 |
| 连接与分流 | 查看实时流量、活动连接、规则、DNS 和日志，切换规则、全局或直连模式。 |
| WebDAV 备份 | 加密备份订阅、节点选择、覆写和 Sub-Store 数据，恢复前查看备份内容。 |
| 桌面操作 | 菜单栏快捷面板、内核版本管理、YAML / JavaScript 覆写编辑。 |
| 应用更新 | 查看发布说明、下载进度与校验状态；桌面端按架构匹配安装包，收起窗口后继续下载。 |

桌面与 Android 均支持浅色、深色及跟随系统主题，并可管理分流资源。Sub-Store 的多选操作在“批量操作”中开启。

WebDAV 服务器密码和备份加密口令分别设置。请保存好备份口令，恢复时需要使用。

## Android

手机版提供节点切换、延迟测试、流量查看和订阅管理，也支持 Sub-Store、WebDAV 加密备份与分流资源更新。分流数据库随应用内置，凭据通过 Android Keystore 保存。

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/readme/android-dark.webp">
    <img src="assets/readme/android-light.webp" width="520" alt="PP Clash 0.2.4 Android 概览与订阅管理">
  </picture>
</p>

<p align="center"><sub>Android 概览与订阅管理 · 0.2.4 开发预览，使用演示数据。</sub></p>

<a id="安全防护"></a>

## 网络与隐私

- **DNS 与 STUN：** 默认使用加密 DNS、按规则解析和 Fake-IP，并关闭 IPv6；引导 DNS 可能使用明文。规则模式会阻断部分 STUN 端口。覆写可改变最终配置，桌面安全页面可查看当前设置。
- **流量接管：** 桌面系统代理不接管 UDP，需要通过 TUN 接管；Android 使用系统 VPN。STUN 端口规则不会关闭其他应用的 WebRTC，应用内检测结果也只覆盖当前检测范围。
- **网络诊断：** 自 0.2.6 起，桌面端自动诊断默认关闭，首次检测前会说明第三方请求。启动检查更新可在设置中关闭。请求对象与数据用途见[隐私说明](PRIVACY.md)。
- **处理脚本：** Sub-Store 脚本在本地 Node.js 服务中运行，能访问文件和网络，请只运行可信来源的脚本。

<a id="项目边界与反馈"></a>

## 反馈与文档

遇到问题或有功能建议，可以[提交 Issue](https://github.com/JasperPengC/pp-clash/issues)，附上应用版本、系统和复现步骤。安全漏洞请按[安全报告](SECURITY.md)通过私密渠道提交。

分享日志、截图或诊断包前，请检查并删除订阅地址、令牌、账号和访问记录。诊断包在本地导出，自动脱敏后仍需人工检查。

[项目政策](PROJECT_POLICY.md) · [隐私说明](PRIVACY.md) · [贡献指南](CONTRIBUTING.md) · [安全报告](SECURITY.md) · [源码与重建](SOURCE_CODE.md)

<a id="构建与发布检查"></a>

## 构建与发布

工具链：Node.js 24.18.0、Go 1.27.4、Rust 1.100.0、JDK 17。

发布前检查：

```sh
bash scripts/ci.sh preflight
```

将改动合入 `main`，再推送与应用版本一致的 `vX.Y.Z` 标签。GitHub Actions 会构建、校验并一起发布安装包、对应源码和许可材料。完整步骤见[发版流程](CONTRIBUTING.md#发版流程)。

<details>
<summary>构建依赖与校验</summary>

预检覆盖版本、公开文件、敏感信息、工作流及离线构建测试。CI 从固定源码和依赖锁重建 Sub-Store 引擎，桌面测试与安装包按目标架构准备 Node.js。

Android 构建从[产物锁文件](scripts/sub-store/android-runtime-artifacts-lock.json)下载已验证的 ARM64 与 x86_64 Node.js 运行时。下载和缓存恢复后检查构建输入、资源摘要、ELF、API 级别及 16 KiB 对齐；正式包另行校验签名证书。

更新 Node.js 依赖时，使用独立的 [Android Node 运行时工作流](.github/workflows/android-runtime.yml)从固定源码构建。运行时依赖以预发布形式提供，应用的最新正式版入口保持指向客户端。

</details>

## 开源项目

PP Clash 基于 Tauri、Rust、React 和 TypeScript 构建。感谢以下项目的作者与贡献者。

| 项目 | 在 PP Clash 中的用途 |
| :--- | :--- |
| [mihomo](https://github.com/MetaCubeX/mihomo) | 代理内核、分流、DNS 与 TUN 网络能力 |
| [Sub-Store](https://github.com/sub-store-org/Sub-Store) | 本地订阅处理、组合与格式转换 |
| [MetaCubeX/meta-rules-dat](https://github.com/MetaCubeX/meta-rules-dat) | 随应用内置的 GeoIP、GeoSite 等分流数据库 |
| [Node.js](https://github.com/nodejs/node) | 桌面端与 Android 本地 Sub-Store 服务的运行时 |
| [Tauri](https://github.com/tauri-apps/tauri) | 原生应用框架与平台能力集成 |
| [React](https://github.com/react/react) | 应用界面 |
| [Phosphor Icons](https://github.com/phosphor-icons/core) | 界面图标 |

## 许可

项目采用 [AGPL-3.0-only](LICENSE) 许可证。第三方许可证与适配说明见[第三方声明](THIRD_PARTY_NOTICES.md)，各版本的源码附件与重建方法见[源码说明](SOURCE_CODE.md)。
