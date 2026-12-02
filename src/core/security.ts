/**
 * 应用注入的默认网络策略。最终行为还受覆写、内核运行状态、系统权限与接管范围影响。
 * 加密 DNS 与规则路由降低部分暴露风险；引导解析可能为明文。
 * STUN 域名和端口规则只覆盖相应匹配流量，不等于禁用系统 WebRTC 或保证匿名。
 */

export interface SecurityPolicy {
  /** DNS 策略：配置加密解析器与 respect-rules；保留明文引导解析。 */
  dnsLeakProtection: boolean;
  /** Fake-IP：对适用域名返回映射地址；过滤项仍可能进行真实解析。 */
  fakeIp: boolean;
  /** IPv6：默认关闭。开启后本地 v6 地址可能绕过只接管 v4 的 TUN 直连出去。 */
  ipv6: boolean;
  /** STUN 规则：在规则模式中阻断所列域名与端口，不覆盖所有 WebRTC 路径。 */
  blockWebRtc: boolean;
  /** TUN 严格路由：加强路由约束；效果依赖系统及实际接管范围。 */
  tunStrictRoute: boolean;
  /** 阻断 QUIC：UDP/443 的 QUIC 会绕开部分 HTTP 代理链路。 */
  blockQuic: boolean;
}

/** 默认启用 DNS、Fake-IP、STUN 与严格路由策略；禁用内核 IPv6，不阻断 QUIC。 */
export const DEFAULT_POLICY: SecurityPolicy = {
  dnsLeakProtection: true,
  fakeIp: true,
  ipv6: false,
  blockWebRtc: true,
  tunStrictRoute: true,
  blockQuic: false,
};

export const POLICY_META: Record<
  keyof SecurityPolicy,
  { label: string; desc: string; risk: string }
> = {
  dnsLeakProtection: {
    label: 'DNS 解析策略',
    desc: '配置加密 DNS 与规则路由；引导解析可能为明文',
    risk: '关闭后不再强制 DNS 规则路由与解析器策略',
  },
  fakeIp: {
    label: 'Fake-IP 模式',
    desc: '适用域名使用映射地址，减少本机预解析',
    risk: '关闭后使用真实地址解析，接管效果需另行检查',
  },
  blockWebRtc: {
    label: 'STUN 域名与端口阻断',
    desc: '规则模式阻断常见 STUN 目标，覆盖范围有限',
    risk: '关闭后不再注入这些 STUN 阻断规则',
  },
  ipv6: {
    label: '禁用内核 IPv6',
    desc: '关闭内核 IPv6 解析与连接能力',
    risk: '内核 IPv6 已启用，需检查实际 IPv6 接管范围',
  },
  tunStrictRoute: {
    label: 'TUN 严格路由',
    desc: '加强 TUN 路由约束，效果依赖系统与接管范围',
    risk: '关闭后路由约束减少，需检查实际流量路径',
  },
  blockQuic: {
    label: '阻断 QUIC',
    desc: '拦截 UDP/443',
    risk: '关闭后部分站点会走 QUIC',
  },
};

/** 顶层配置：这些字段订阅里就算写了也会被覆盖。 */
export function buildTopLevel(policy: SecurityPolicy) {
  return {
    ipv6: policy.ipv6,
    'log-level': 'warning',
    'unified-delay': true,
    'tcp-concurrent': false,
    // 不让内核自己联网更新 Geo 数据：国内网络下会长时间卡住启动，
    // 数据由客户端在启动前准备好（见 Rust 侧 ensure_geodata）
    'geo-auto-update': false,
    // 让「当前选中」和 fake-ip 映射在重启后保留，换机场不用重选节点
    profile: {
      'store-selected': true,
      'store-fake-ip': true,
    },
  };
}

export function buildDns(policy: SecurityPolicy, dnsPort = 1053) {
  if (!policy.dnsLeakProtection) {
    // 关闭该策略时仍使用 DoH；此分支不写 respect-rules、Fake-IP 和域名分流策略。
    return {
      enable: true,
      ipv6: policy.ipv6,
      'enhanced-mode': 'normal',
      nameserver: ['https://doh.pub/dns-query', 'https://dns.alidns.com/dns-query'],
    };
  }

  const outbound = ['tls://1.1.1.1:853', 'https://1.1.1.1/dns-query', 'https://8.8.8.8/dns-query'];

  return {
    enable: true,
    ipv6: policy.ipv6,
    'enhanced-mode': policy.fakeIp ? 'fake-ip' : 'redir-host',
    ...(policy.fakeIp ? { 'fake-ip-range': '198.18.0.1/16' } : {}),
    listen: `127.0.0.1:${dnsPort}`,
    // DoH 走 QUIC 会经 UDP 通道抖动，且部分网络直接掐 QUIC
    'prefer-h3': false,
    // DNS 查询遵循运行规则；是否经代理取决于实际命中与出口。
    'respect-rules': true,
    // 用于引导解析，查询可能以明文发送；不能承诺所有 DNS 均加密。
    'default-nameserver': ['223.5.5.5'],
    // 节点域名单独解析，避免解析节点时依赖尚未建立的代理。
    'proxy-server-nameserver': ['https://doh.pub/dns-query', 'https://dns.alidns.com/dns-query'],
    // 只放 IP 形式的境外加密解析器。这里绝不能出现明文国内 DNS：
    // mihomo 对 nameserver 是逐项并发查询的，任何明文项都会为每个域名发一次明文查询。
    nameserver: outbound,
    // 必须显式写空数组。不写某键 ≠ 清空它，订阅的值会原样保留。
    fallback: [],
    // nameserver-policy 首个命中即返回，所以顺序就是优先级。
    // !cn 必须排在 cn 前面：geosite:cn 会把部分境外域名误判成国内，拿到污染 IP。
    'nameserver-policy': {
      'geosite:geolocation-!cn': outbound,
      'geosite:cn,private': ['https://doh.pub/dns-query', 'https://dns.alidns.com/dns-query'],
    },
    'fake-ip-filter': [
      '+.lan',
      '+.local',
      '+.example.com',
      '+.invalid',
      '+.test',
      'time.*.com',
      'ntp.*.com',
      '+.pool.ntp.org',
      'localhost.ptlogin2.qq.com',
    ],
  };
}

export function buildTun(policy: SecurityPolicy, enable: boolean) {
  return {
    enable,
    // darwin 上 gvisor 会让 TUN 起不来（missing interface address），必须用 mixed
    stack: 'mixed',
    'auto-route': true,
    'auto-detect-interface': true,
    'strict-route': policy.tunStrictRoute,
    'dns-hijack': ['any:53'],
    mtu: 1500,
  };
}

export function buildSniffer() {
  return {
    enable: true,
    'parse-pure-ip': true,
    'force-dns-mapping': true,
    'override-destination': false,
    sniff: {
      HTTP: { ports: [80, 443], 'override-destination': false },
      TLS: { ports: [443] },
      QUIC: { ports: [443] },
    },
    'skip-domain': ['+.push.apple.com'],
  };
}

/** 优先注入的 STUN / QUIC 规则；只影响规则模式中实际匹配的流量。 */
export function buildGuardRules(policy: SecurityPolicy): string[] {
  const rules: string[] = [];

  if (policy.blockWebRtc) {
    rules.push(
      'DOMAIN-KEYWORD,stun,REJECT-DROP',
      'DST-PORT,3478-3479,REJECT-DROP',
      'DST-PORT,5349-5350,REJECT-DROP',
      'DST-PORT,19302-19309,REJECT-DROP',
      'DOMAIN-SUFFIX,turn.twilio.com,REJECT-DROP'
    );
  }

  if (policy.blockQuic) {
    // 只掐 UDP/443。写成 DST-PORT,443 会把所有 HTTPS 一起断掉。
    rules.push('AND,((NETWORK,UDP),(DST-PORT,443)),REJECT-DROP');
  }

  return rules;
}
