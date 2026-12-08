import { expect, it } from 'vitest';
import { generateConfig, DEFAULT_RUNTIME } from '../src/core/generator';
import { DEFAULT_POLICY } from '../src/core/security';
import { DEFAULT_SETTINGS } from '../src/domain/settings';
import { runtimeOf } from '../src/application/configuration';

const raw = JSON.stringify({
  proxies: ['A', 'B'].map(name => ({ name, type: 'socks5', server: '127.0.0.1', port: 1080 })),
  'proxy-groups': [
    { name: 'Region', type: 'select', proxies: ['A', 'B'] },
    { name: 'Main', type: 'select', proxies: ['Region', 'B'] },
  ],
  rules: ['DOMAIN-SUFFIX,cloudflare.com,Main', 'MATCH,Main'],
});
const rule = { id: 'current', type: 'DOMAIN-SUFFIX' as const, payload: 'linux.do', target: '__CURRENT__', enabled: true };

it.each(['', 'A', 'old-subscription-node'])('当前节点自动规则在节点为「%s」时跟随主出口', async currentNode => {
  const config = JSON.parse((await generateConfig(raw, DEFAULT_POLICY, {
    ...DEFAULT_RUNTIME, currentNode, customRules: [rule],
  })).config);
  expect(config.rules).toContain('DOMAIN-SUFFIX,linux.do,Main');
  expect(config.rules).toContain('DOMAIN-SUFFIX,cloudflare.com,Main');
});

it('覆写节点占位符不能引用目标订阅以外的节点', async () => {
  const config = JSON.parse((await generateConfig(raw, DEFAULT_POLICY, {
    ...DEFAULT_RUNTIME, currentNode: 'old-subscription-node',
    selectedNodes: { Main: 'Region', Region: 'B' },
  }, [{ mode: 'yaml', text: 'rules: ["DOMAIN,override.test,{{CURRENT_NODE}}"]' }])).config);
  expect(config.rules).toContain('DOMAIN,override.test,B');
});

it('目标订阅没有节点记忆时占位符使用主出口，避免退成直连', async () => {
  const config = JSON.parse((await generateConfig(raw, DEFAULT_POLICY, DEFAULT_RUNTIME,
    [{ mode: 'yaml', text: 'rules: ["DOMAIN,override.test,{{CURRENT_NODE}}"]' }])).config);
  expect(config.rules).toContain('DOMAIN,override.test,Main');
});

it('覆写占位符保留当前订阅有效的实际节点', async () => {
  const config = JSON.parse((await generateConfig(raw, DEFAULT_POLICY, { ...DEFAULT_RUNTIME, currentNode: 'A' },
    [{ mode: 'yaml', text: 'rules: ["DOMAIN,override.test,{{CURRENT_NODE}}"]' }])).config);
  expect(config.rules).toContain('DOMAIN,override.test,A');
});

it('当前实际节点从主出口解析，不能误用排在前面的地区组', () => {
  const runtime = runtimeOf({ activeId: 'p', profiles: [{ id: 'p', name: 'p', raw, url: '', updatedAt: 0,
    userinfo: null, updateIntervalHours: null }], policy: DEFAULT_POLICY,
    settings: DEFAULT_SETTINGS, tunEnabled: false, fixedNodes: {}, selectedNodes: {}, groups: [
      { name: 'Region', type: 'Selector', now: 'A', nodes: [] },
      { name: 'Main', type: 'Selector', now: 'B', nodes: [] },
    ] });
  expect(runtime.currentNode).toBe('B');
});

it('自动规则跟随覆写后的最终主出口', async () => {
  const config = JSON.parse((await generateConfig(raw, DEFAULT_POLICY, {
    ...DEFAULT_RUNTIME, customRules: [rule],
  }, [{ mode: 'yaml', text: 'rules: ["DOMAIN-SUFFIX,cloudflare.com,Region", "MATCH,Region"]' }])).config);
  expect(config.rules).toContain('DOMAIN-SUFFIX,linux.do,Region');
  expect(config.rules).toContain('DOMAIN-SUFFIX,cloudflare.com,Region');
});

it.each([
  ['p', 1, 123, 'ProviderA'],
  ['old', 1, 123, 'Main'],
  ['p', 0, 123, 'Main'],
  ['p', 1, 122, 'Main'],
] as const)('provider证据属于%s / %s / %s时，占位符输出%s', async (profileId, revision, connectedAt, expected) => {
  const source = JSON.stringify({ 'proxy-providers': { P: { type: 'http', url: 'https://provider.invalid/nodes',
    path: './provider.yaml', interval: 3600 } }, 'proxy-groups': [{ name: 'Main', type: 'select', use: ['P'] }],
    rules: ['MATCH,Main'] });
  const runtime = runtimeOf({ activeId: 'p', profiles: [{ id: 'p', name: 'p', raw: source, url: '', updatedAt: 0,
    userinfo: null, updateIntervalHours: null }], policy: DEFAULT_POLICY, settings: DEFAULT_SETTINGS,
    tunEnabled: false, fixedNodes: {}, selectedNodes: {}, groups: [
      { name: 'Main', type: 'Selector', now: 'ProviderA', nodes: [{ name: 'ProviderA', type: 'Socks5', delay: null }] },
    ], proxyRuntime: { profileId, revision, connectedAt, proxies: { ProviderA: { type: 'Socks5' } } },
    runtimeConfigRevision: 1, connectedAt: 123 });
  const config = JSON.parse((await generateConfig(source, DEFAULT_POLICY, runtime,
    [{ mode: 'yaml', text: 'rules: ["DOMAIN,override.test,{{CURRENT_NODE}}"]' }])).config);
  expect(config.rules).toContain(`DOMAIN,override.test,${expected}`);
});

it('显式覆写自动规则时保留用户指定目标', async () => {
  const config = JSON.parse((await generateConfig(raw, DEFAULT_POLICY, {
    ...DEFAULT_RUNTIME, customRules: [rule],
  }, [{ mode: 'yaml', text: 'rules: ["DOMAIN-SUFFIX,linux.do,Main", "MATCH,Region"]' }])).config);
  expect(config.rules).toContain('DOMAIN-SUFFIX,linux.do,Main');
});

it('当前实际节点优先使用已确认的覆写后主出口', () => {
  const runtime = runtimeOf({ activeId: 'p', profiles: [{ id: 'p', name: 'p', raw, url: '', updatedAt: 0,
    userinfo: null, updateIntervalHours: null }], policy: DEFAULT_POLICY, settings: DEFAULT_SETTINGS,
    tunEnabled: false, fixedNodes: {}, selectedNodes: {}, routing: { primary: 'Region', managed: ['Region'] }, groups: [
      { name: 'Main', type: 'Selector', now: 'B', nodes: [] },
      { name: 'Region', type: 'Selector', now: 'A', nodes: [] },
    ] });
  expect(runtime.currentNode).toBe('A');
});

it('覆写给自动IP规则追加no-resolve时仍绑定出口且不残留标记', async () => {
  const result = await generateConfig(raw, DEFAULT_POLICY, { ...DEFAULT_RUNTIME,
    customRules: [{ ...rule, type: 'IP-CIDR', payload: '1.2.3.0/24' }] }, [{ mode: 'js',
      text: 'config.rules = config.rules.map(rule => rule.startsWith("IP-CIDR,") ? rule + ",no-resolve" : rule);' }]);
  expect(JSON.parse(result.config).rules).toContain('IP-CIDR,1.2.3.0/24,Main,no-resolve');
  expect(result.config).not.toContain('__PPCLASH_CURRENT_ROUTE__');
});
