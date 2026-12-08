## 0.2.7 更新

- 修复系统代理或 TUN 运行时切换订阅失败：新配置不再引用上一订阅的节点，切换过程中的旧分组轮询不会污染目标订阅。
- “当前节点（自动）”分流规则跟随最终主出口，连接前也使用代理分组；手动切换节点或故障转移后自动跟随，避免主站与验证请求因旧规则走不同出口。
- 修复覆写中 `{{CURRENT_NODE}}` 对旧节点和 provider 动态节点的识别，保留同一运行会话已确认的有效节点，切换订阅后使用目标订阅的选择记忆。
- 修复启动读取节点后误报固定恢复失败，以及节点证据更新导致订阅刷新被静默取消；订阅内容未变化时，热更新也能正常完成。
- 自动 IP 规则经覆写追加 `no-resolve` 后仍正确绑定出口，避免留下内部占位符。
- 配置生成器改为按需加载，保持桌面初始加载在既定包体预算内。
- 更新下载支持断点续传，大安装包在服务器支持时最多四路分片下载；网络中断保留进度，服务器不支持分片时回退普通下载，完整包仍须通过 SHA-256 校验。
- 侧栏更新状态卡片与内核卡片统一宽度和圆角，保持紧凑高度与单行文字，下载进度条贴近底部；修复删除订阅弹窗按钮越界，统一桌面弹窗操作区的右对齐、按钮间距和内边距。

## 0.2.6 更新

- 桌面端首次执行网络诊断前，会说明哪些数据会发给第三方。默认关闭自动诊断，可选择仅手动检测或允许自动检测，之后可随时在设置中关闭。
- 桌面端的出口 IP 和 IP 归属查询使用 HTTPS。查询服务没有返回网络类型或风险信息时，界面显示未知。
- 安装包包含第三方许可与署名，发布页同时提供对应源码、重建说明及其校验材料。

## 0.2.5 更新

- 更新窗口展示完整发布说明、下载进度、速度与校验状态；收起后继续下载，安装失败可重试。
- 统一弹窗的可视区域居中、安全边距和内容滚动，适配手机横屏与软件键盘，保持操作按钮可达。
- 桌面更新按本机 CPU 架构选择安装包，避免下载其他架构的版本；下载完成后校验 SHA-256，再由用户确认安装。
- README 增加开源项目的用途与来源说明。

## 0.2.4 更新

- 内置完整 Sub-Store 服务，支持订阅组合、处理脚本、结果预览、导出与应用；处理失败时显示对应步骤和原因。
- 新增 WebDAV 加密备份与跨设备恢复，覆盖订阅、节点选择、覆写和 Sub-Store 数据，支持备份历史与恢复预览。
- Android 接入完整 Sub-Store 运行时、Keystore 凭据存储、分流资源更新和后台备份任务；修复 VPN 停止与重新连接时的监听器和旧请求处理。
- 统一页面表单、按钮、间距和说明；批量选择默认收起，点击“批量操作”后显示。备份服务器密码和备份口令改为密码输入。
- 修复 macOS 关窗后的重新打开行为，调整 Android 系统导航栏安全区、软件键盘弹层和小屏概览布局。

## 下载安装

在本页下方的 **Assets** 中，根据操作系统和处理器架构选择安装包：

| 平台 | 架构 | 安装包 |
| :--- | :--- | :--- |
| macOS · Intel | x86_64 | `.dmg` |
| macOS · Apple 芯片 | aarch64（ARM64） | `.dmg` |
| Windows · x64 | amd64 | `-setup.exe` |
| Windows · ARM64 | arm64 | `-setup.exe` |
| Linux · x64 | amd64 | `.deb`、`.rpm`、`.AppImage` |
| Linux · ARM64 | arm64 | `.deb`、`.rpm`、`.AppImage` |
| Android · ARM64 | arm64-v8a | `.apk` |
| Android · x64 | x86_64 | `.apk` |

每个安装包均内置对应架构的 mihomo 内核。发布时 `SHA256SUMS` 覆盖安装包与下列独立交付附件：

- `PP_Clash-<版本>-corresponding-source.tar.gz`：应用、上游修改、锁定依赖源码与重建说明。
- `PP_Clash-<版本>-source-manifest.json`：版本、源提交、来源和逐文件摘要。
- `PP_Clash-<版本>-licenses.zip`：各组件许可证、版权与声明文本。

GitHub 自动提供的 `Source code (zip/tar.gz)` 仅为应用仓库快照，不能代替上述对应源码交付。具体内容与外部工具链要求见[源码说明](https://github.com/JasperPengC/pp-clash/blob/main/SOURCE_CODE.md)和附件中的 `REBUILD.md`。

历史版本的补充材料放在各自发布页，原安装包、签名和摘要保持原样。

0.2.5 的 13 个候选包均已通过版本、架构、资源与完整清单校验。macOS Intel 和 Linux x64 通过正式包应用启动检查；Windows x64 与 Linux 双架构的包内 Node.js/Sub-Store 业务检查通过，其中 Linux ARM64 使用 QEMU。完整 Windows 应用界面验收尚待完成；Apple 芯片和 Windows ARM64 尚无目标设备运行证据，Linux ARM64 尚无物理设备测试。

0.2.5 的弹窗横竖屏、深浅主题、真实键盘和旋转专项已在 Android ARM64 真机验证；更新状态交互专项使用隔离模拟数据。正式 Android 0.2.4 → 0.2.5 已在 x86_64 模拟器中通过真实应用入口与系统安装器完成覆盖升级，订阅和设置均保留；正式 APK 上的弹窗与真实键盘检查通过。真实 HTTPS 下载、进度与 SHA-256 校验，以及错误校验值、降级和外部路径拒绝检查通过。Android 7.0 与 16 KiB 内存页设备目前只有构建和静态检查；后台备份已有无 Activity 的任务执行证据，系统杀进程后由系统调度唤醒仍待验证。

## macOS 首次打开

打开 `.dmg`，将 **PP Clash** 拖入 **Applications**，然后从“应用程序”中启动。

需要 macOS 13.5 或更高版本。

当前安装包使用本地签名，尚未完成 Apple 公证。如果系统阻止打开，请在“系统设置 → 隐私与安全性”中找到 PP Clash，选择“仍要打开”。

如果仍提示“已损坏”或无法验证，先确认安装包来自本仓库并完成下方的 SHA-256 校验，再在终端执行：

```bash
xattr -rd com.apple.quarantine "/Applications/PP Clash.app"
```

如果应用不在 `/Applications`，请替换为实际路径。该命令仅移除 PP Clash 的下载隔离标记。

## Windows 安装

运行与处理器架构匹配的 `-setup.exe`，按安装向导完成安装；更新前请先退出正在运行的 PP Clash。

Windows x64 选择 `amd64`，Windows ARM 设备选择 `arm64`。如系统提示无法验证发布者，请先确认安装包来源并核对 SHA-256。

## Linux 安装

Debian / Ubuntu 系列选择 `.deb`，Fedora 等使用 RPM 的发行版选择 `.rpm`；也可以使用 `.AppImage`。

运行 AppImage 前，为下载的文件添加执行权限：

```bash
chmod +x PP_Clash-*.AppImage
```

Linux 需要 WebKitGTK 4.1 和 Ayatana AppIndicator，具体软件包名称因发行版而异。AppImage 仍使用系统提供的 GTK 和 WebKitGTK 库，并非完全独立的运行环境。

## Android 安装

支持 Android 7.0 及以上的 64 位设备。大多数手机选择文件名带 `arm64-v8a` 的 `.apk`；x86_64 设备选择 `x86_64`。`.aab` 用于应用分发，不能直接点击安装。

打开 APK，按系统提示允许本次安装。导入订阅后，点击概览页的连接按钮，并允许系统 VPN 请求。更新请使用相同签名渠道的安装包，以保留订阅和设置。

此前分发的本地测试包与正式版签名不同，无法直接覆盖。请先保存订阅链接和配置，再移除测试版安装正式版；后续正式版更新可覆盖安装。

## 备份与脚本

WebDAV 服务器密码与备份口令分别设置。恢复加密备份需要原备份口令，请妥善保存。

Sub-Store 处理脚本在本地 Node.js 服务中运行，具有文件和网络访问能力，请只运行可信来源的脚本。

## 首次使用

1. 导入自己的订阅链接或本地配置文件。
2. 选择订阅与节点。桌面端按需开启系统代理或 TUN；Android 点击连接并授权 VPN。
3. 桌面端需要接管 UDP 流量时使用 TUN；仅开启系统代理不会接管 UDP。

## 文件校验

下载所需安装包及 `SHA256SUMS`，放在同一目录中。macOS / Linux 可运行以下命令计算安装包的 SHA-256，并与清单中对应文件的值核对：

```bash
# macOS
shasum -a 256 "安装包文件名"

# Linux
sha256sum "安装包文件名"
```

Windows PowerShell：

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath "安装包文件名"
```

将示例中的“安装包文件名”替换为实际下载的文件名。校验值不一致时，请勿安装，并重新下载。

## 文档与反馈

[项目政策](https://github.com/JasperPengC/pp-clash/blob/main/PROJECT_POLICY.md) · [隐私说明](https://github.com/JasperPengC/pp-clash/blob/main/PRIVACY.md) · [安全报告](https://github.com/JasperPengC/pp-clash/blob/main/SECURITY.md)

反馈问题时请注明版本、系统和复现步骤，并移除订阅链接、凭据与访问记录。
