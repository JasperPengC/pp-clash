# 安全报告

更新日期：2026-12-02。

## 如何报告

发现安全漏洞、凭据泄露或隐私问题，请使用 GitHub 的[私密漏洞报告](https://github.com/JasperPengC/pp-clash/security/advisories/new)。已公开的安全公告见[仓库 Security 页面](https://github.com/JasperPengC/pp-clash/security)。

请勿在公开 Issue、PR、评论或附件中发布利用步骤、真实订阅、令牌、密钥、个人数据或完整诊断包。

如果私密入口不可用，请在[官方 Issue](https://github.com/JasperPengC/pp-clash/issues)留下不含敏感信息的简短概述，请维护者提供私密沟通方式。详细材料等渠道确认后再发送。

## 报告内容

通过私密渠道提供：

- 应用版本、操作系统和处理器架构。
- 问题现象、影响范围及使用虚构数据的复现步骤。
- 已知的临时解决办法或修复建议。

凭据泄露时，请先在对应服务撤销或更换凭据。复现时使用自己的测试账号和数据。

一般故障和功能建议按[贡献指南](CONTRIBUTING.md)提交。项目目前没有漏洞赏金计划，也没有固定响应时限或覆盖全部历史版本的维护计划。

## 漏洞处置与披露

维护者收到报告后，应核实受影响版本和范围，评估修复或缓解方案，并通知受影响用户。上游组件的问题应同步给对应维护者。处理记录只保留必要信息并限制访问，公开说明中删除凭据和个人数据。

报告、补救、用户通知及披露按适用规定处理。发送未公开漏洞细节前，先核对接收方及披露、跨境要求；有疑问时寻求专业意见。与维护者协调修复和公开说明的时间，避免提前公开可直接利用的细节。

## 防护范围

DNS、STUN、TUN 和 WebRTC 检测取决于当前配置、系统权限和流量接管范围。端口规则不会关闭系统或其他应用的 WebRTC；应用内检测只覆盖本次测试。外部诊断请求及数据处理见[隐私说明](PRIVACY.md)。

## English summary

Use the repository's private vulnerability reporting form. Include the affected version, platform, impact and a minimal reproduction with test data. Keep exploit details, credentials and diagnostics out of public issues. If private reporting is unavailable, open an issue with a non-sensitive summary and request a private channel. Follow applicable reporting and disclosure requirements, and coordinate publication with the fix. The project has no bounty program, fixed response time or maintenance plan covering every historical release.
