import type { RuleEditState } from '../domain/rules';
import type { CustomRule } from '../domain/app';
import yaml from 'js-yaml';
import { routingPolicy, type RoutingPolicy } from './routing-policy';
import { auditSubscription, type Finding } from './audit';
import { runJsOverride } from './js-sandbox';
import { auditFinalConfig, validateConfigExposure } from './config-security';
import { stripInfoNodes } from './subscription';
import {
  buildDns,
  buildGuardRules,
  buildSniffer,
  buildTopLevel,
  buildTun,
  type SecurityPolicy,
} from './security';

export interface RuntimeOptions {
  mixedPort: number;
  controllerPort: number;
  controllerSecret: string;
  geoDataMode?: 'db' | 'dat';
  geoAutoUpdate?: boolean;
  geoUpdateInterval?: number;
  geoUrls?: {
    geoip?: string;
    geosite?: string;
    mmdb?: string;
    asn?: string;
    country?: string;
  };
  tunEnabled: boolean;
  mode: 'rule' | 'global' | 'direct';
  /** 允许局域网连接；默认关闭。 */
  allowLan?: boolean;
  /** 内核 DNS 监听端口，默认 1053。 */
  dnsPort?: number;
  /** 额外监听端口；0 表示关闭。 */
  socksPort?: number;
  httpPort?: number;
  redirPort?: number;
  bindAddress?: string;
  authUser?: string;
  authPass?: string;
  /** DNS 服务器模式与自定义地址。 */
  dnsNameserver?: 'auto' | 'cloudflare' | 'google' | 'quad9' | 'custom';
  dnsCustom?: string;
  /** 嗅探开关。 */
  snifferEnabled?: boolean;
  snifferOverrideDestination?: boolean;
  /** 自定义规则：插在内置防护规则之后、订阅规则之前。 */
  customRules?: CustomRule[];
  /** 当前实际使用的节点名；供覆写占位符使用，自动规则跟随主出口。 */
  currentNode?: string;
  /** 来自当前订阅与运行会话的控制器成员证据，允许 provider 动态节点。 */
  currentNodeConfirmed?: boolean;
  /** 当前订阅明确固定的 Selector 选择，在 TUN 启动接管前生效。 */
  fixedNodes?: Record<string, string>;
  /** 当前订阅已确认的手动选择；无效记忆跳过，不固定自动策略。 */
  selectedNodes?: Record<string, string>;
  /** 将延迟驱动的自动选择组交给保守健康检查控制，保持当前出口。 */
  stableRouting?: boolean;
}

export type { RuleEditState } from '../domain/rules';
/** 应用订阅规则编辑：排序、启停、目标覆盖。防护规则和自定义规则不参与。 */
function applyRuleEdits(rules: string[], edits?: RuleEditState): string[] {
  if (!edits) return rules;
  const seen = new Set<number>();
  const order: number[] = [];
  for (const i of edits.order) {
    if (Number.isInteger(i) && i >= 0 && i < rules.length && !seen.has(i)) {
      seen.add(i);
      order.push(i);
    }
  }
  for (let i = 0; i < rules.length; i += 1) {
    if (!seen.has(i)) order.push(i);
  }

  const out: string[] = [];
  for (const index of order) {
    const edit = edits.edits[index];
    if (edit?.enabled === false) continue;
    let rule = rules[index];
    const target = edit?.target?.trim();
    if (target) {
      const parts = rule.split(',').map((p) => p.trim());
      if (parts[0] === 'MATCH') {
        rule = `MATCH,${target}`;
      } else if (parts.length >= 3) {
        parts[2] = target;
        rule = parts.join(',');
      }
    }
    out.push(rule);
  }
  return out;
}

export interface OverrideInput {
  mode: 'yaml' | 'js';
  text: string;
  /** 仅用于报错定位。 */
  name?: string;
}

export const DEFAULT_RUNTIME: RuntimeOptions = {
  mixedPort: 7890,
  controllerPort: 9090,
  controllerSecret: '',
  tunEnabled: false,
  mode: 'rule',
};

export interface ConfigStats {
  proxyCount: number;
  groupCount: number;
  ruleCount: number;
  guardRuleCount: number;
}

export interface GeneratedConfig {
  routing: RoutingPolicy;
  /** 最终交给内核的配置文本（JSON，YAML 超集）。 */
  config: string;
  stats: ConfigStats;
  audit: Finding[];
}

type Dict = Record<string, unknown>;

function ruleIdentity(value: unknown): string | undefined {
  if (typeof value !== 'string') return undefined;
  const text = value.trim();
  if (!text) return undefined;
  const separator = text.indexOf(',');
  const type = (separator < 0 ? text : text.slice(0, separator)).trim().toUpperCase();
  if (type === 'MATCH' || type === 'FINAL') return 'MATCH';
  if (separator < 0) return type;
  const signature = text.slice(0, text.lastIndexOf(',')).trim();
  return type.startsWith('DOMAIN') ? signature.toLowerCase() : signature;
}

function arrayIdentity(value: unknown, key: string): string | undefined {
  if (key === 'rules') return ruleIdentity(value);
  if (value && typeof value === 'object' && !Array.isArray(value)) {
    const name = (value as Dict).name;
    if (typeof name === 'string' && name.trim()) return `name:${name}`;
  }
  if (value === null || ['string', 'number', 'boolean'].includes(typeof value)) {
    return `value:${JSON.stringify(value)}`;
  }
  return undefined;
}

function mergeArray(base: unknown[], patch: unknown[], key: string): unknown[] {
  const out = [...base];
  for (const item of patch) {
    const identity = arrayIdentity(item, key);
    const index = identity === undefined
      ? -1
      : out.findIndex(existing => arrayIdentity(existing, key) === identity);
    if (index >= 0) {
      out[index] = item;
      continue;
    }
    if (identity === undefined && out.some(existing => JSON.stringify(existing) === JSON.stringify(item))) continue;
    if (key === 'rules' && typeof item === 'string') {
      const fallback = out.findIndex(rule => typeof rule === 'string' && /^(MATCH|FINAL)\s*,/i.test(rule.trim()));
      out.splice(fallback < 0 ? out.length : fallback, 0, item);
    } else {
      out.push(item);
    }
  }
  return out;
}

function deepMerge<T>(base: T, patch: unknown, key = ''): T {
  if (Array.isArray(patch)) {
    return mergeArray(Array.isArray(base) ? base : [], patch, key) as unknown as T;
  }
  if (patch && typeof patch === 'object') {
    const out: Dict = {
      ...(base && typeof base === 'object' && !Array.isArray(base)
        ? (base as Dict)
        : {}),
    };
    for (const [key, value] of Object.entries(patch as Dict)) {
      out[key] = deepMerge(out[key], value, key);
    }
    return out as T;
  }
  return (patch === undefined ? base : patch) as T;
}

function mergeJsResult(base: Dict, result: Dict): Dict {
  const merged = deepMerge(base, result);
  for (const key of Object.keys(base)) {
    if (!Object.prototype.hasOwnProperty.call(result, key)) delete merged[key];
  }
  return merged;
}

function asDict(v: unknown): Dict {
  return v && typeof v === 'object' && !Array.isArray(v) ? (v as Dict) : {};
}

function asArray(v: unknown): unknown[] {
  return Array.isArray(v) ? v : [];
}

/**
 * 把「订阅内容」和「内置安全策略」合成最终交给内核的配置。
 *
 * 合并规则只有一条：**订阅说了算的部分只有节点和业务规则，其余全部由应用决定。**
 * 订阅自带的 dns / tun / sniffer / profile / ipv6 会被整体丢弃，
 * 因为它们是最常见的泄漏来源，而不是用户需要调的东西。
 */
export async function generateConfig(
  subscriptionYaml: string,
  policy: SecurityPolicy,
  runtime: RuntimeOptions = DEFAULT_RUNTIME,
  overrides?: OverrideInput[],
  ruleEdits?: RuleEditState
): Promise<GeneratedConfig> {
  const doc = asDict(yaml.load(subscriptionYaml));

  // 订阅里可能混着「剩余流量 / 套餐到期」这类信息节点，生成配置前剔掉
  const { proxies, groups } = stripInfoNodes(
    asArray(doc.proxies),
    asArray(doc['proxy-groups'])
  );
  const providers = asDict(doc['proxy-providers']);
  const subscriptionRules = applyRuleEdits(
    asArray(doc.rules).map(String),
    ruleEdits
  );

  const primary = routingPolicy(groups as Array<{ name: string; type: string; proxies?: string[] }>, subscriptionRules).primary;
  const targets = new Set(['DIRECT', 'REJECT', 'REJECT-DROP',
    ...proxies.map(value => String(asDict(value).name)), ...groups.map(value => String(asDict(value).name))]);
  // 切换订阅或更新移除节点时，旧运行快照不能成为新配置的规则目标。
  let currentNode = runtime.currentNode && (targets.has(runtime.currentNode) || runtime.currentNodeConfirmed) ? runtime.currentNode : '';
  if (!currentNode) {
    let name = primary;
    const visited = new Set<string>();
    while (name && !visited.has(name)) {
      visited.add(name);
      const group = groups.map(asDict).find(g => g.name === name);
      if (!group) { currentNode = name; break; }
      const selection = runtime.fixedNodes?.[name] ?? runtime.selectedNodes?.[name];
      const selectable = group.type === 'select' || (runtime.stableRouting && ['url-test', 'fallback'].includes(String(group.type)));
      if (!selectable || !selection || !asArray(group.proxies).includes(selection)
        || ['filter', 'exclude-filter', 'exclude-type'].some(key => Boolean(group[key]))) break;
      name = selection;
    }
  }
  currentNode ||= primary || 'DIRECT';
  // 延迟到覆写后绑定主出口；显式覆写同一规则时仍可替换此自动目标。
  const currentRoute = '__PPCLASH_CURRENT_ROUTE__';

  const guardRules = buildGuardRules(policy);

  let config: Dict = {
    // 安全策略负责的顶层字段
    ...buildTopLevel(policy),

    // 应用自己的运行时设置
    'mixed-port': runtime.mixedPort,
    // 没有认证凭据时不允许局域网暴露代理端口
    'allow-lan': Boolean(runtime.allowLan && runtime.authUser && runtime.authPass),
    'find-process-mode': 'always',
    'socks-port': runtime.socksPort ?? 0,
    'port': runtime.httpPort ?? 0,
    'redir-port': runtime.redirPort ?? 0,
    'bind-address': runtime.bindAddress || '127.0.0.1',
    mode: runtime.mode,
    'log-level': 'warning',
    'external-controller': `127.0.0.1:${runtime.controllerPort}`,
    ...(runtime.controllerSecret ? { secret: runtime.controllerSecret } : {}),
    'geodata-mode': runtime.geoDataMode === 'dat',
    'geo-auto-update': runtime.geoAutoUpdate ?? false,
    'geo-update-interval': runtime.geoUpdateInterval ?? 24,
    ...(runtime.geoUrls
      ? {
          'geox-url': {
            geoip: runtime.geoUrls.geoip,
            geosite: runtime.geoUrls.geosite,
            mmdb: runtime.geoUrls.mmdb,
            asn: runtime.geoUrls.asn,
          },
        }
      : {}),

    // 安全策略负责的子系统
    dns: buildDns(policy, runtime.dnsPort ?? 1053),
    tun: buildTun(policy, runtime.tunEnabled),
    sniffer: runtime.snifferEnabled ? buildSniffer() : { enable: false },

    // 订阅负责的部分
    ...(proxies.length ? { proxies } : {}),
    ...(groups.length ? { 'proxy-groups': groups } : {}),
    ...(Object.keys(providers).length ? { 'proxy-providers': providers } : {}),

    // 登录敏感站点的固定出口优先，其次才是防护与订阅规则
    rules: [
      ...guardRules,
      ...(runtime.customRules ?? [])
        .filter((r) => r.enabled)
        .map((r) => {
          const target =
            r.target === '__CURRENT__' ? currentRoute : r.target;
          return r.type === 'MATCH' ? `MATCH,${target}` : `${r.type},${r.payload},${target}`;
        }),
      ...subscriptionRules,
    ],
  };

  if (runtime.authUser && runtime.authPass) {
    config.authentication = [`${runtime.authUser}:${runtime.authPass}`];
  }

  // 自定义 DNS 服务器：放在安全策略的 nameserver 前面，保留其余策略字段
  if (runtime.dnsNameserver && runtime.dnsNameserver !== 'auto') {
    const presets: Record<string, string[]> = {
      cloudflare: ['https://1.1.1.1/dns-query', 'https://dns.cloudflare.com/dns-query'],
      google: ['https://dns.google/dns-query'],
      quad9: ['https://dns.quad9.net/dns-query'],
    };
    const custom =
      runtime.dnsNameserver === 'custom'
        ? [runtime.dnsCustom ?? ''].filter((v) => v.trim()).map((v) => v.trim())
        : presets[runtime.dnsNameserver] ?? [];
    if (custom.length > 0) {
      const dns = config.dns as Dict;
      const existing = Array.isArray(dns.nameserver) ? (dns.nameserver as unknown[]) : [];
      dns.nameserver = [...custom, ...existing];
    }
  }

  // 嗅探：从 HTTP/TLS 握手提取域名，减少纯 IP 连接匹配不到规则的概率
  if (runtime.snifferEnabled) {
    config.sniffer = {
      ...buildSniffer(),
      'override-destination': Boolean(runtime.snifferOverrideDestination),
    };
  }

  // 进阶覆写：对象按键合并，数组按条目身份追加或替换冲突项。
  for (const override of overrides ?? []) {
    if (!override.text.trim()) continue;
    const text = override.text.replace(
      /\{\{CURRENT_NODE\}\}/g,
      currentNode
    );
    if (override.mode === 'js') {
      try {
        const previous = JSON.parse(JSON.stringify(config)) as Dict;
        const result = await runJsOverride(config, text);
        config = mergeJsResult(previous, result);
      } catch (e) {
        const name = override.name || '未命名';
        throw new Error(`JS 覆写「${name}」失败：${(e as Error).message}`);
      }
    } else {
      try {
        const patch = yaml.load(text);
        if (patch && typeof patch === 'object') {
          config = deepMerge(config, patch);
        }
      } catch (e) {
        console.warn('[PPClash] YAML 覆写解析失败，已忽略', e);
      }
    }
  }

  const finalGroups = asArray(config['proxy-groups']).map(asDict);
  const plan = routingPolicy(finalGroups as Array<{ name: string; type: string; proxies?: string[] }>, asArray(config.rules).map(String));
  config.rules = asArray(config.rules).map(value => {
    return String(value).split(',').map(part => part.trim() === currentRoute ? (plan.primary || currentNode) : part).join(',');
  });
  if (runtime.stableRouting) {
    config['proxy-groups'] = asArray(config['proxy-groups']).map(value => {
      const group = { ...asDict(value) };
      if (plan.managed.includes(String(group.name)) && (group.type === 'url-test' || group.type === 'fallback')) {
        group.type = 'select';
        for (const key of ['url', 'interval', 'tolerance', 'lazy', 'expected-status']) delete group[key];
      }
      return group;
    });
    // 独立自动组/负载均衡仍需要 provider 健康检查，不能为了省资源破坏其恢复能力。
    const unmanagedAuto = finalGroups.some(g => ['url-test', 'fallback', 'load-balance'].includes(String(g.type)) && !plan.managed.includes(String(g.name)));
    for (const provider of unmanagedAuto ? [] : Object.values(asDict(config['proxy-providers']))) {
      const p = asDict(provider);
      if (p['health-check']) p['health-check'] = { ...asDict(p['health-check']), enable: false };
    }
  }

  const selectedGroups = asArray(config['proxy-groups']).map(asDict);
  for (const [name, node] of Object.entries(runtime.selectedNodes ?? {})) {
    const group = selectedGroups.find(g => g.name === name);
    if (group?.type === 'select' && asArray(group.proxies).includes(node)
      && !['filter', 'exclude-filter', 'exclude-type'].some(key => Boolean(group[key]))) {
      group['default-selected'] = node;
    }
  }
  let hasFixedSelection = false;
  for (const [name, node] of Object.entries(runtime.fixedNodes ?? {})) {
    const group = selectedGroups.find(g => g.name === name);
    // 动态 provider/过滤器不能在生成时证明此节点会进入启动分组；TUN 必须先拒绝。
    const safe = group?.type === 'select' && asArray(group.proxies).includes(node)
      && !selectedGroups.some(candidate => candidate.name === node)
      && !['filter', 'exclude-filter', 'exclude-type'].some(key => Boolean(group[key]));
    if (!safe) {
      if (runtime.tunEnabled) throw new Error(`固定分组「${name}」无法在 TUN 启动前确认节点，请取消固定或改用系统代理后重新选择`);
      continue;
    }
    group.proxies = [node, ...asArray(group.proxies).filter(value => value !== node)];
    group['default-selected'] = node;
    hasFixedSelection = true;
  }
  if (hasFixedSelection || runtime.selectedNodes !== undefined) {
    // 选择缓存不按订阅隔离，不能覆盖应用显式固定的启动选择。
    config.profile = { ...asDict(config.profile), 'store-selected': false };
  }

  validateConfigExposure(config);
  return {
    // mihomo 的配置解析器是 YAML 解析器，而 JSON 是 YAML 的子集，
    // 所以直接输出 JSON：序列化可靠，不用自己写 YAML emitter 处理各种转义。
    config: JSON.stringify(config, null, 2),
    routing: plan,
    stats: {
      proxyCount: proxies.length,
      groupCount: groups.length,
      ruleCount: subscriptionRules.length,
      guardRuleCount: guardRules.length,
    },
    audit: [...auditSubscription(subscriptionYaml), ...auditFinalConfig(config, policy, runtime.tunEnabled)],
  };
}

/** 解析订阅里的节点名，用于体检报告和 UI 预览。 */
export function listProxyNames(subscriptionYaml: string): string[] {
  try {
    const doc = asDict(yaml.load(subscriptionYaml));
    return asArray(doc.proxies)
      .map((p) => String(asDict(p).name ?? ''))
      .filter(Boolean);
  } catch {
    return [];
  }
}
