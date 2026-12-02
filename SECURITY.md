# 安全报告

更新日期：2026-12-02。

## 报告入口与当前限制

官方仓库为 [JasperPengC/pp-clash](https://github.com/JasperPengC/pp-clash)，安全状态与已公开公告见[仓库 Security 页面](https://github.com/JasperPengC/pp-clash/security)。2026-12-02 已通过 GitHub API 核实仓库私密漏洞报告为启用状态，可使用[私密漏洞报告入口](https://github.com/JasperPengC/pp-clash/security/advisories/new)。本文件不公布专用私密报告邮箱，维护者通知送达与响应时效不作未验证承诺。

如果发现可能被利用的漏洞、凭据泄露或隐私问题，请勿在公开 Issue、PR、评论、讨论区或附件中发布利用步骤、真实订阅、令牌、密钥、个人数据或完整诊断包。确认适用的报告与披露要求后，通过上述私密入口提交必要信息。如果 GitHub 未显示“Report a vulnerability”或入口不可用，可在[官方 Issue](https://github.com/JasperPengC/pp-clash/issues)仅提供不含利用细节与敏感信息的简短概述，请维护者建立合适的非公开沟通渠道；在渠道明确前保留详细材料，不通过公开回复传递。

## 报告内容

在确认非公开渠道后，提供受影响版本、平台/架构、问题类型、影响范围、使用虚构数据的最小复现，以及可行的缓解措施。发现泄露凭据时应先在对应服务撤销或轮换，勿为证明问题而使用他人的账号或访问他人数据。

一般故障与功能建议请使用[贡献指南](CONTRIBUTING.md)中的公开技术反馈流程。维护者会按可获得的信息评估报告，但目前不承诺固定响应时限、漏洞赏金或所有历史版本的安全维护。

## 漏洞处置与披露

收到报告后，维护者应核实受影响版本、危害及范围；属于上游组件的问题应通知对应提供者，并评估修复、缓解及受影响用户通知。保留必要的报告接收和处置记录，限制无关人员访问，不在公开变更说明中复制凭据或个人数据。

适用法律要求的漏洞报告、补救和用户通知，不因本页未承诺服务时限或双方约定保密而免除。非公开沟通与境外平台也不自动满足所有披露、报告或跨境要求；传递尚未公开的漏洞细节前，应核实接收方和适用规则，必要时先取得专业意见。技术修复与后续公开说明应协调进行，避免提前发布可直接利用的细节。

## 防护范围

DNS、STUN、TUN 和 WebRTC 检测依赖实际运行配置、系统权限与接管范围。规则模式中的端口阻断不能等同于关闭系统或浏览器的 WebRTC；应用内检测不能证明其他应用和全部网络路径均无泄漏。隐私与外部诊断请求见 [PRIVACY.md](PRIVACY.md)。

## English summary

Private vulnerability reporting was verified as enabled through the GitHub API on 2026-12-02. Use the official repository's private reporting entry after checking applicable disclosure requirements. No dedicated private email is published here and notification delivery has not been verified. Do not post exploit details, credentials or sensitive diagnostics publicly. If the private entry is unavailable, send only a non-sensitive summary in an official issue and request a suitable private channel; retain details until that channel is established. There is no guaranteed response time, bounty or maintenance commitment for every historical version.
