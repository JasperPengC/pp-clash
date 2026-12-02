# 隐私说明

更新日期：2026-12-02。本文说明 PP Clash 官方桌面端与 Android 客户端的数据存储和联网行为。诊断选择与 HTTPS 查询适用于 0.2.6 起的版本，旧版本差异在下文单独列出。第三方修改版和服务请参考其各自说明。

## 设备上的数据

客户端把订阅地址与正文、节点配置、用量信息、节点选择、安全策略、覆写和应用设置保存在本机。运行内核还会使用生成的配置、缓存和分流数据库；Sub-Store 的来源、组合、脚本与处理数据保存在本机服务的数据目录。界面偏好等信息也会写入 WebView 的本地存储。

桌面端数据目录通常为 macOS 的 `~/Library/Application Support/PPClash`、Windows 的 `%APPDATA%\PPClash`，或 Linux 的 `$XDG_DATA_HOME/PPClash`（未设置时为 `~/.local/share/PPClash`）；Android 使用应用私有目录。桌面端可从设置打开数据目录。

订阅、生成配置、普通本地状态备份及日志并非全部加密保存，可能包含可识别个人或访问服务的信息。请保护设备、系统账号和备份，不要将整个数据目录上传到公开仓库。

选择保存 WebDAV 密码或备份口令时，客户端使用 macOS Keychain、Windows Credential Manager、Linux Secret Service 或 Android Keystore。凭据存储不可用时，相关功能可能受限。其他本地文件的存储方式见上文。

## 何时联网、向谁发送

PP Clash 无需注册项目账号，也没有向维护者集中上传订阅、浏览流量或诊断包的内置服务。以下功能会联网，接收方可能按其规则保存请求 IP、时间、请求头等信息。

| 功能与触发条件 | 接收方与涉及的信息 |
| :--- | :--- |
| 导入或更新订阅；启用订阅自动更新 | 用户填写的订阅服务器，接收订阅请求及地址中的鉴权信息；是否经代理取决于对应设置 |
| 代理连接、DNS、规则集与脚本处理 | 用户配置的节点、目标站点、DNS 解析器、规则或脚本来源；处理相应流量、域名或资源请求。Sub-Store 脚本可主动联网和访问本地文件 |
| 启动检查更新（默认启用）、手动检查、下载更新、内核与资源更新 | GitHub API、GitHub 下载服务、更新源或用户指定地址；可能经设置中的 GitHub 下载代理，代理方可获知下载目标与请求来源 |
| 节点测速、连通性检查与故障切换 | 节点测速默认访问 Google 的 `generate_204` 或 GitHub；自动故障切换还会探测 ChatGPT。相关服务接收探测请求，自动故障切换开启后可在后台继续探测 |
| 桌面端首次选择允许自动网络诊断后，已连接时打开概览、路由变化后；或用户手动点击检测 | 未选择时先展示产品内告知，不运行这些可选诊断。选择允许自动检测后，页面激活并稳定约 5 秒才查询出口 IP、IP 归属和 Google、YouTube、GitHub、ChatGPT、Anthropic 的可达性；仅手动模式需点击触发。接收方获知探测请求与请求来源 IP，IP 归属服务还会收到待查询的出口 IP |
| DNS / WebRTC 检测 | DNS 检测解析 `www.apple.com`；WebRTC 检测仅在应用 WebView 内运行。STUN 防护关闭时，候选检测可能访问 Google STUN 服务 |
| WebDAV 连接测试、手动/定时备份及恢复 | 用户指定服务器接收认证信息与必要的目录操作；备份正文在本地用备份口令加密后上传，但服务器仍可见文件名、大小、时间和网络来源 |
| 点击项目文档、发布页等外部链接 | 系统浏览器或外部应用打开对应服务，适用其自身的数据处理规则 |

出口 IP 查询使用 `api.ipify.org` 和 `ifconfig.me`，概览中的 IP 归属查询使用 `ipwho.is`。这两类请求只接受 HTTPS，服务方仍能看到查询内容，并按其规则保留和处理数据。其他 IP 归属功能还可能使用 `ipapi.co`、`api.ip.sb`；实际服务随版本、配置和平台变化。

服务未返回代理、机房或移动网络标记时，相应类型与风险显示“未知”。地区数据不用于推断“住宅 IP”或“低风险”。

**旧版差异：** 0.2.5 及更早的已发布版本可能在连接后打开概览时自动诊断，并通过 HTTP 查询 `ip-api.com`。诊断选择与 HTTPS 查询随 0.2.6 提供，需更新客户端才会生效。

默认 DNS 策略使用腾讯/阿里 DoH、Cloudflare/Google 加密解析器，并使用 `223.5.5.5` 进行引导解析；引导解析可能为明文。自定义 DNS、规则与覆写可改变接收方和路由。加密 DNS 不会向解析器隐藏查询内容，也不代表所有请求必然经代理。

订阅、资源和自定义更新地址允许使用 HTTP。使用这类地址时，请求内容、地址中的令牌及返回数据可能被通信链路上的第三方读取或修改。请优先使用可信来源的 HTTPS 地址。

上述服务可能在你所在国家或地区以外处理数据。选择前请了解相应服务的数据处理规则；关闭自动网络诊断只控制该功能。

## 日志和诊断包

应用与内核在本机记录错误、运行状态及日志。原始日志可能含域名、IP、路径、节点名称或服务返回的内容。客户端没有自动向维护者上传诊断包的功能。

桌面端手动导出的诊断包包括系统、架构、版本、进程与路径、系统代理和端口状态，以及脱敏后的状态文件和部分日志。

导出时会删除订阅与覆写正文，替换已识别的凭据、敏感日志行和 URL。自动脱敏可能遗漏内容，路径中的用户名、节点名称和 IP 也可能保留。**分享前请解包检查并删除敏感信息，不要直接上传到公开 Issue。**

## 控制、保留与删除

启动检查更新、订阅自动更新、自动故障切换和定时 WebDAV 备份都有各自的开关。

桌面端“自动网络诊断”的行为如下：

- 初次使用或迁移旧设置后，自动诊断默认关闭。首次检测前说明接收方、用途和涉及的信息，供用户选择“仅手动检测”或“允许自动检测”。关闭提示会取消这次待执行检测。
- 选择保存在本机。之后可在设置中关闭自动检测，手动检测仍可使用。
- Android 概览目前没有自动诊断功能。节点测速、更新、订阅和 WebDAV 使用各自的入口与设置。

关闭自动诊断会取消未开始的检测，已发送的请求无法撤回。代理、DNS、本机日志、诊断包导出及其他联网功能仍按各自设置运行。未连接时，连接诊断不会运行。

删除订阅或修改设置会影响当前状态，历史备份、日志、Sub-Store 数据、平台凭据和 WebDAV 远端副本需要分别处理。日志有滚动机制，但其他本地文件没有统一过期时间。清理前请先停止连接并退出应用，再按平台方式删除应用数据、相关凭据及自行保存的导出文件；远端副本按自己的 WebDAV 服务规则删除。卸载后，部分桌面数据、系统凭据和远端备份可能仍会保留。

不要在反馈中提交真实个人信息。隐私疑问可通过[项目 Issue](https://github.com/JasperPengC/pp-clash/issues)提交不含敏感信息的说明；涉及漏洞或凭据泄露时先阅读[安全报告](SECURITY.md)。第三方服务器的数据访问、删除与保留问题需联系对应服务方。

## 项目反馈

项目由 GitHub 账号 [JasperPengC](https://github.com/JasperPengC) 维护，`pp-clash-org` 提供项目展示入口。通过 GitHub 提交 Issue、PR 或安全报告时，你的账号信息和提交内容会由 GitHub 处理，并由有权限的维护者用于回复、排查和修复。公开 Issue、PR 及评论可被其他人查看和复制。

请只提交排查所需的信息。如需更正或删除已提交的个人信息，可编辑自己的内容，并通过原反馈渠道联系维护者；请勿为申请删除再次公开敏感内容。GitHub 的记录、缓存和第三方副本受相应平台的保留与删除规则影响。

## English summary

Subscriptions, configuration, Sub-Store data and logs are stored locally; ordinary files and backups are not all encrypted. Features contact subscription servers, proxy/DNS providers, GitHub or configured mirrors, diagnostic services and your WebDAV server. Automatic failover also probes ChatGPT. Since 0.2.6, desktop diagnostics ask before the first test, offer manual or automatic mode, and have a settings toggle. Exit-IP and overview IP metadata queries require HTTPS; missing risk indicators remain unknown. Version 0.2.5 and earlier published releases may run automatic diagnostics and query `ip-api.com` over HTTP. Subscription, resource and custom update URLs may also use HTTP; use trusted HTTPS sources where available. Third-party services may process data outside your country or region. Other network features have separate controls.

No built-in service centrally uploads subscriptions, browsing traffic or diagnostic bundles to maintainers. GitHub feedback is processed by GitHub and reviewed by authorized project maintainers; public posts can be copied by others. The project is maintained by the GitHub account JasperPengC. Contact the maintainers through the original feedback channel to request correction or deletion without reposting sensitive data. Review exported diagnostics after automatic redaction. When deleting data, include backups, credentials and remote copies.
