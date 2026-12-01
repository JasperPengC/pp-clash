import { DEFAULT_LATENCY_URL, GITHUB_LATENCY_URL } from '../core/latency';
import { api, previewMode, type AppUpdateInfo } from '../core/api';
import { UPDATE_REPO } from '../core/update';
import { isAndroid } from '../core/platform';
import { DEFAULT_POLICY } from '../core/security';
import { useApp } from '../store/app';
import { DEFAULT_SETTINGS } from '../domain/settings';
import { currentTextSize } from '../store/text-size';

/**
 * 仅开发环境：浏览器里预览「连接态 / 订阅预览态」。
 *
 *   /?preview=connected  已连接：有分组、有流量曲线
 *   /?preview=ready      已导入订阅但内核未连接：节点页展示订阅原文解析结果
 */

const NODES = [
  { name: '🇯🇵 东京 01', type: 'Trojan', delay: 42 },
  { name: '🇯🇵 东京 02', type: 'Trojan', delay: 68 },
  { name: '🇭🇰 香港 01', type: 'VLESS', delay: 36 },
  { name: '🇭🇰 香港 02', type: 'VLESS', delay: 55 },
  { name: '🇸🇬 新加坡 01', type: 'Hysteria2', delay: 96 },
  { name: '🇺🇸 洛杉矶 01', type: 'Shadowsocks', delay: 168 },
  { name: '🇺🇸 西雅图 01', type: 'Shadowsocks', delay: 212 },
  { name: '🇩🇪 法兰克福 01', type: 'Trojan', delay: 306 },
].map(node => ({ ...node, delaysByTarget: { [DEFAULT_LATENCY_URL]: node.delay, [GITHUB_LATENCY_URL]: node.delay + 20 } }));

/** 一份接近真实机场结构的订阅原文：含分组、含「剩余流量」这类信息节点。 */
const PREVIEW_RAW = `mixed-port: 7890
mode: rule
proxies:
  - {name: "🇯🇵 东京 01", type: trojan, server: jp1.example.com, port: 443, password: p1, sni: jp1.example.com, skip-cert-verify: true}
  - {name: "🇯🇵 东京 02", type: trojan, server: jp2.example.com, port: 443, password: p2, sni: jp2.example.com, skip-cert-verify: true}
  - {name: "🇭🇰 香港 01", type: vless, server: hk1.example.com, port: 443, uuid: u1, network: ws, tls: true}
  - {name: "🇭🇰 香港 02", type: vless, server: hk2.example.com, port: 443, uuid: u2, network: ws, tls: true}
  - {name: "🇸🇬 新加坡 01", type: hysteria2, server: sg1.example.com, port: 443, password: p3}
  - {name: "🇺🇸 洛杉矶 01", type: ss, server: us1.example.com, port: 8388, cipher: aes-256-gcm, password: p4}
  - {name: "🇺🇸 西雅图 01", type: ss, server: us2.example.com, port: 8388, cipher: aes-256-gcm, password: p5}
  - {name: "🇩🇪 法兰克福 01", type: trojan, server: de1.example.com, port: 443, password: p6, sni: de1.example.com, skip-cert-verify: true}
  - {name: "剩余流量：1.91 TB", type: hysteria2, server: info.example.com, port: 443, password: info1}
  - {name: "套餐到期：2027-03-16", type: hysteria2, server: info.example.com, port: 443, password: info2}
proxy-groups:
  - {name: "🚀 节点选择", type: select, proxies: ["♻️ 自动选择", "🇯🇵 东京 01", "🇯🇵 东京 02", "🇭🇰 香港 01", "🇭🇰 香港 02", "🇸🇬 新加坡 01", "🇺🇸 洛杉矶 01", "🇺🇸 西雅图 01", "🇩🇪 法兰克福 01"]}
  - {name: "♻️ 自动选择", type: url-test, url: "https://www.gstatic.com/generate_204", interval: 300, proxies: ["🇯🇵 东京 01", "🇭🇰 香港 01", "🇸🇬 新加坡 01"]}
  - {name: "🌍 国外媒体", type: select, proxies: ["🚀 节点选择", "🇯🇵 东京 02", "🇭🇰 香港 02"]}
`;

const PREVIEW_PROFILE = {
  id: 'preview-profile',
  name: 'Example Air',
  url: 'https://example.com/subscribe?token=demo',
  raw: PREVIEW_RAW,
  updatedAt: Date.now() - 1000 * 60 * 42,
  userinfo: {
    upload: 8_921_017_230,
    download: 36_608_187_967,
    total: 2_147_483_648_000,
    expire: 1_805_204_537,
  },
  updateIntervalHours: 24,
};

const AUDIT = [
  {
    code: 'PLAINTEXT_DNS',
    severity: 'high' as const,
    message:
      'DNS 解析器里有 2 个明文地址（223.5.5.5、114.114.114.114），境外域名会被本地明文解析',
  },
  {
    code: 'FALLBACK_SET',
    severity: 'high' as const,
    message:
      'fallback 里还有 3 个解析器，它们会和 nameserver 并发查询，等于每个域名都多问一遍',
  },
  {
    code: 'NO_RESPECT_RULES',
    severity: 'high' as const,
    message: '未开启 respect-rules，DNS 查询不会跟随代理规则',
  },
  {
    code: 'IPV6_ENABLED',
    severity: 'medium' as const,
    message: '开启了 IPv6，本地 v6 地址可能绕过只接管 v4 的 TUN',
  },
];

export function applyPreviewIfRequested() {
  if (!previewMode) return;
  const mode = new URLSearchParams(window.location.search).get('preview');
  const connected = mode !== 'ready';
  const large = new URLSearchParams(window.location.search).get('fixtures') === 'large';
  const profile = large ? { ...PREVIEW_PROFILE, raw: `${PREVIEW_RAW}rules:\n${Array.from({ length: 10000 }, (_, i) => `  - DOMAIN,site-${i}.invalid,DIRECT`).join('\n')}\n` } : PREVIEW_PROFILE;
  const theme = new URLSearchParams(window.location.search).get('theme');
  if (theme === 'light' || theme === 'dark') document.documentElement.dataset.theme = theme;

  useApp.setState({
    settings: {
      ...DEFAULT_SETTINGS,
      textSize: currentTextSize(),
      advancedMode: true,
      customRules: large ? Array.from({ length: 10000 }, (_, i) => ({ id: `large-${i}`, type: 'DOMAIN' as const, payload: `custom-${i}.invalid`, target: 'DIRECT', enabled: true })) : [
        { id: 'r1', type: 'DOMAIN-SUFFIX', payload: 'openai.com', target: '__CURRENT__', enabled: true },
        { id: 'r2', type: 'MATCH', payload: '', target: '__CURRENT__', enabled: false },
      ],
      overrides: [
        {
          id: 'preview-dns',
          name: 'DNS 覆写',
          mode: 'yaml',
          enabled: true,
          text: 'dns:\n  nameserver:\n    - https://dns.google/dns-query\n',
        },
        {
          id: 'preview-log',
          name: '调试日志',
          mode: 'js',
          enabled: false,
          text: 'config["log-level"] = "debug";\nreturn config;\n',
        },
      ],
    },
    policy: { ...DEFAULT_POLICY, blockQuic: true },
    profiles: new URLSearchParams(window.location.search).get('fixtures') === 'layout'
      ? [PREVIEW_PROFILE, ...['备用线路', '长名称订阅 · 新加坡与日本专线', '家庭网络', '旅行备用', '本地配置'].map((name, index) => ({
          ...PREVIEW_PROFILE, id: `layout-profile-${index}`, name,
          url: `https://${index === 1 ? 'long-subscription-domain.example' : `backup-${index}.example`}/subscribe`,
          sourceType: index === 4 ? 'file' as const : 'url' as const,
          updatedAt: Date.now() - (index + 1) * 3600_000,
          userinfo: index === 3 ? null : { upload: 0, download: ([51.94, 2.9, 7.38, 0, 12][index]) * 1024 ** 3, total: ([200, 150, 100, 0, 0][index]) * 1024 ** 3, expire: index === 2 ? 0 : 1_805_204_537 },
        }))]
      : [profile],
    activeId: PREVIEW_PROFILE.id,
    stats: { proxyCount: 8, groupCount: 3, ruleCount: 245, guardRuleCount: 5 },
    audit: AUDIT,
    configPath: '/Users/preview/Library/Application Support/PPClash/config.yaml',
    dataDir: '/Users/preview/Library/Application Support/PPClash',
    ...(connected
      ? {
          kernelPhase: 'running' as const,
          connectedAt: Date.now() - 1000 * 60 * 42,
          sysProxyEnabled: false,
          tunEnabled: true,
          groups: [
            {
              name: '🚀 节点选择',
              type: 'Selector',
              now: NODES[0].name,
              nodes: NODES,
            },
            {
              name: '♻️ 自动选择',
              type: 'URLTest',
              now: NODES[2].name,
              nodes: NODES.slice(0, 4),
            },
            {
              name: '🌍 国外媒体',
              type: 'Selector',
              now: NODES[1].name,
              nodes: NODES.slice(0, 6),
            },
          ],
        }
      : {
          kernelPhase: 'stopped' as const,
          sysProxyEnabled: false,
          tunEnabled: false,
          groups: [],
        }),
  });
  applyUpdatePreview();
}

/** 仅开发预览：与真实更新共用状态流程，下载和安装由本地模拟数据驱动。 */
function applyUpdatePreview() {
  const params = new URLSearchParams(window.location.search);
  const phase = params.get('update');
  if (!phase) return;
  const unknown = phase === 'unknown';
  const size = 68_157_440;
  const offer: AppUpdateInfo = {
    version: '0.3.0', publishedAt: '2026-11-30T08:00:00Z', size,
    url: `https://github.com/${UPDATE_REPO}/releases/download/v0.3.0/${isAndroid ? 'update.apk' : 'update.dmg'}`,
    sha256: 'a'.repeat(64), releaseUrl: `https://github.com/${UPDATE_REPO}/releases`,
    notes: `这是界面预览数据，用于查看更新流程。\n\n## 更新体验\n- 完整更新说明可在应用内阅读。\n- 下载时显示进度、速度和预计剩余时间。\n- 收起窗口后继续下载，可随时回来查看。\n- 安装包校验完成后，由你确认安装。\n\n## 移动端\n- 顶部保留更新状态入口。\n- 更新说明居中展示，长内容在弹窗内滚动。\n- 返回键收起弹窗，下载任务继续。\n\n## 修复与改进\n- 下载中断和校验失败可以重新下载。\n- 系统未能打开安装器时，可直接重试安装。\n- 未知安装包大小时显示已下载字节。\n\n${params.get('notes') === 'long' ? Array.from({ length: 12 }, (_, index) => `### 改进 ${index + 1}\n- 调整更新状态显示，保留明确的操作入口。\n- 改善窄屏阅读，按钮与说明分别展示。`).join('\n\n') : ''}`,
  };
  const pause = (ms: number) => new Promise<void>(resolve => setTimeout(resolve, ms));
  api.checkGithubUpdate = async () => { await pause(600); return offer; };
  api.downloadAppUpdate = async (_url, _hash, downloadId) => {
    const progress = (value: number, state = 'downloading') => window.dispatchEvent(new CustomEvent('ppclash-preview-update-progress', {
      detail: { downloadId, phase: state, received: Math.floor(size * value / 100), total: unknown ? null : size },
    }));
    for (let value = 0; value <= 100; value += 5) { progress(value); await pause(300); }
    progress(100, 'verifying'); await pause(1200);
    return `/preview/updates/${isAndroid ? 'update.apk' : 'update.dmg'}`;
  };
  api.openDownloadedUpdate = async () => {
    await pause(500);
    useApp.getState().notify('info', '预览：安装器打开流程已演示');
  };
  const ready = phase === 'ready' || phase === 'install-failed';
  useApp.setState({ updateInfo: phase === 'none' ? null : offer,
    updatePhase: ready ? phase === 'install-failed' ? 'failed' : 'ready' : phase === 'failed' ? 'failed' : phase === 'none' ? 'idle' : 'available',
    updatePackagePath: ready ? `/preview/updates/${isAndroid ? 'update.apk' : 'update.dmg'}` : null,
    updateError: phase === 'failed' ? '下载中断，请重新下载。' : phase === 'install-failed' ? '无法打开安装器，请重试。' : null,
    updateFailure: phase === 'failed' ? 'download' : phase === 'install-failed' ? 'install' : null,
    updateDialogOpen: params.get('updateDialog') === '1',
  });
  if (phase === 'downloading' || unknown) void useApp.getState().downloadUpdate();
}
