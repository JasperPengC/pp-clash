# 隐私说明

更新日期：2026-12-02。适用于本仓库当前 PP Clash 桌面端与 Android 客户端；第三方修改版及第三方服务可能另有行为。以下诊断选择与 HTTPS 查询描述对应本次修改后的源码，已有发布的旧安装包不会因本文件更新而自动获得这些改动。

## 设备上的数据

客户端把订阅地址与正文、节点配置、用量信息、节点选择、安全策略、覆写和应用设置保存在本机。运行内核还会使用生成的配置、缓存和分流数据库；Sub-Store 的来源、组合、脚本与处理数据保存在本机服务的数据目录。界面偏好等信息也会写入 WebView 的本地存储。

桌面端数据目录通常为 macOS 的 `~/Library/Application Support/PPClash`、Windows 的 `%APPDATA%\PPClash`，或 Linux 的 `$XDG_DATA_HOME/PPClash`（未设置时为 `~/.local/share/PPClash`）；Android 使用应用私有目录。桌面端可从设置打开数据目录。

订阅、生成配置、普通本地状态备份及日志并非全部加密保存，可能包含可识别个人或访问服务的信息。请保护设备、系统账号和备份，不要将整个数据目录上传到公开仓库。

WebDAV 密码与备份加密口令在选择保存时，通过平台凭据存储保存：macOS Keychain、Windows Credential Manager、Linux Secret Service 或 Android Keystore。凭据存储不可用时功能可能受限；这不代表其他应用数据也已加密。

## 何时联网、向谁发送

客户端没有项目账号系统，当前代码未设置向维护者集中上传订阅、浏览流量或诊断包的服务。应用仍会按以下功能联网；接收方可能依据自己的规则保存请求 IP、时间、请求头和其他必要信息。

| 功能与触发条件 | 接收方与涉及的信息 |
| :--- | :--- |
| 导入或更新订阅；启用订阅自动更新 | 用户填写的订阅服务器，接收订阅请求及地址中的鉴权信息；是否经代理取决于对应设置 |
| 代理连接、DNS、规则集与脚本处理 | 用户配置的节点、目标站点、DNS 解析器、规则或脚本来源；处理相应流量、域名或资源请求。Sub-Store 脚本可主动联网和访问本地文件 |
| 启动检查更新（默认启用）、手动检查、下载更新、内核与资源更新 | GitHub API、GitHub 下载服务、更新源或用户指定地址；可能经设置中的 GitHub 下载代理，代理方可获知下载目标与请求来源 |
| 节点测速、连通性检查与故障切换 | 测试目标默认包括 Google 的 `generate_204` 和 GitHub；相关服务接收探测请求。自动故障切换开启后可在后台继续探测 |
| 桌面端首次选择允许自动网络诊断后，已连接时打开概览、路由变化后；或用户手动点击检测 | 未选择时先展示产品内告知，不运行这些可选诊断。选择允许自动检测后，页面激活并稳定约 5 秒才查询出口 IP、IP 归属和 Google、YouTube、GitHub、ChatGPT、Anthropic 的可达性；仅手动模式需点击触发。接收方获知探测请求与请求来源 IP，IP 归属服务还会收到待查询的出口 IP |
| DNS / WebRTC 检测 | DNS 检测解析 `www.apple.com`；WebRTC 检测仅在应用 WebView 内运行。STUN 防护关闭时，候选检测可能访问 Google STUN 服务 |
| WebDAV 连接测试、手动/定时备份及恢复 | 用户指定服务器接收认证信息与必要的目录操作；备份正文在本地用备份口令加密后上传，但服务器仍可见文件名、大小、时间和网络来源 |
| 点击项目文档、发布页等外部链接 | 系统浏览器或外部应用打开对应服务，适用其自身的数据处理规则 |

当前内置出口 IP 服务包括 `api.ipify.org` 和 `ifconfig.me`；概览中的 IP 归属使用 `ipwho.is`。这两类查询仅使用 HTTPS，并拒绝向 HTTP 降级，不再使用 `ip-api.com` 的明文接口。HTTPS 不向服务方隐藏查询内容，也不决定第三方的数据保留与处理方式；服务未提供代理、机房和移动网络标记时，类型与风险显示未知，不从地区数据推断“住宅 IP”或“低风险”。其他 IP 归属功能还可能使用 `ipapi.co`、`api.ip.sb`。服务清单及实际请求会随版本、配置和平台变化。

历史 0.2.5 安装包仍可能在已连接概览中自动诊断，并通过 HTTP 查询 `ip-api.com`；本次改动需随新构建安装后生效。历史行为见该版本源码与对应说明。

默认 DNS 策略使用腾讯/阿里 DoH、Cloudflare/Google 加密解析器，并使用 `223.5.5.5` 进行引导解析；引导解析可能为明文。自定义 DNS、规则与覆写可改变接收方和路由。加密 DNS 不会向解析器隐藏查询内容，也不代表所有请求必然经代理。

## 日志和诊断包

应用与内核在本机记录错误、运行状态及日志。原始日志可能含域名、IP、路径、节点名称或服务返回的内容。客户端没有自动向维护者上传诊断包的功能。

桌面端手动导出诊断包时，会收集系统/架构、版本、进程与路径、系统代理和端口状态、脱敏状态文件及部分日志。导出逻辑会删除订阅与覆写正文等字段，替换已识别凭据、敏感字段日志行和 URL，但不能保证识别所有形式的敏感内容。系统用户名可能出现在路径中，节点名称和 IP 等也可能保留。**分享前请解包检查、进一步删除不必要信息；不要直接把诊断包贴到公开 Issue。**

## 控制、保留与删除

可以关闭启动检查更新、订阅自动更新、自动故障切换和定时 WebDAV 备份。桌面设置中的“自动网络诊断”独立控制上述概览诊断：初次使用或旧设置迁移后默认未选择，首次触发先说明第三方、用途和涉及信息，提供“仅手动检测”与“允许自动检测”两种选择；关闭提示不开始待执行检测。选择保存在本机应用设置中，后续可随时关闭自动检测，仍可手动检测。当前 Android 概览没有此自动诊断功能，不展示无实际作用的诊断开关；Android 的节点测速、更新、订阅与 WebDAV 按各自入口和设置运行。

关闭自动诊断会取消未开始的检测并停止后续派发；已经发送的请求无法撤回。关闭此开关不停止代理、DNS 正常解析、本机日志、手动诊断包导出，也不替代更新、订阅、节点测速、故障切换和 WebDAV 的各自开关。未连接时，相应连接诊断不会运行。

删除订阅或修改设置会影响当前状态，历史备份、日志、Sub-Store 数据、平台凭据和 WebDAV 远端副本需要分别处理。日志有滚动机制，但并非所有本地文件均设有统一过期时间。需要彻底清理时，请先停止连接并退出应用，再按平台方式删除应用数据、相关凭据及自行保存的导出文件；远端副本按自己的 WebDAV 服务规则删除。卸载应用不保证清除所有桌面数据、系统凭据或远端备份。

不要在反馈中提交真实个人信息。隐私疑问可通过[项目 Issue](https://github.com/JasperPengC/pp-clash/issues)提交不含敏感信息的说明；涉及漏洞或凭据泄露时先阅读[安全报告](SECURITY.md)。第三方服务器的数据访问、删除与保留问题需联系对应服务方。

## English summary

Subscriptions, configuration, Sub-Store data and logs are stored locally; ordinary local files and backups are not all encrypted. Features contact subscription servers, proxy/DNS providers, GitHub or configured mirrors, diagnostic services and your WebDAV server. The revised source asks before optional diagnostics, offers manual or automatic mode, and provides a settings toggle. Exit-IP and IP metadata queries require HTTPS; missing risk indicators remain unknown. These changes take effect after installing a new build; historical 0.2.5 binaries may still automatically query `ip-api.com` over HTTP. Other network features have separate controls. There is no built-in service that centrally uploads subscriptions, browsing traffic or diagnostic bundles to maintainers. Exported diagnostics use best-effort redaction and must be reviewed before sharing. Deletion must also cover backups, credentials and remote copies.
