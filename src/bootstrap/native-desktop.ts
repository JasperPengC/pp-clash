import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { primaryRoutingGroup, resolveEffectiveGroup, useApp } from '../store/app';
import { normalizeSubscriptionUrl, sameSubscriptionUrl, subscriptionFileName } from '../core/subscription-source';
import { formatExpire } from '../core/format';
import { APP_VERSION } from '../core/update';
import { countRealNodes } from '../core/subscription';
import { groupLatencyTarget } from '../core/latency';
import { buildProxyDomain } from '../core/proxy-domain';
import type { OutboundMode, Profile } from '../domain/app';

type State = ReturnType<typeof useApp.getState>;
type Task = { node_id: string; target: string };
type Command =
  | { action: 'pinExtension'; id: string; pinned: boolean }
  | { action: 'tool'; page: string; request: number; key?: string }
  | { action: 'elevation'; confirm: boolean }
  | { action: 'start' | 'stop' | 'restart' }
  | { action: 'proxy' | 'tun'; enabled: boolean }
  | { action: 'mode'; mode: OutboundMode }
  | { action: 'import'; request: number; url: string; proxy: boolean }
  | { action: 'importFile' }
  | { action: 'editProfile'; request: number; revision?: string | null; replacement?: string | null; relink?: boolean; id: string; name: string; proxy: boolean; hours: number | null }
  | { action: 'moveProfile'; id: string; direction: -1 | 1 }
  | { action: 'removeProfile'; id: string }
  | { action: 'activate' | 'refresh'; id: string }
  | { action: 'select' | 'fixed'; group: string; node: string }
  | { action: 'publish'; session: string; results: { task: Task; state: { Completed: { latency_ms: number | null } } }[] };

// The same profile may reappear after restore with an identical runtime revision.
// Keep this display generation independent from the host persistence session.
const generation = crypto.randomUUID();
const session = (s: State) => JSON.stringify([generation, s.activeId, s.connectedAt, s.runtimeConfigRevision, s.runtimeConfigTransition, s.kernelPhase]);
const revisions = new WeakMap<Profile, string>();
function profileSummary(p: Profile) {
  if (!revisions.has(p)) revisions.set(p, crypto.randomUUID());
  const { id, name, userinfo, updatedAt, sourceType, useProxy, autoUpdateHours, updateIntervalHours } = p;
  // No URL, absolute path or configuration contents cross the snapshot channel.
  let sourceLabel = '远程订阅';
  if (sourceType === 'file') sourceLabel = subscriptionFileName(p.url) || '待关联本机文件';
  else if (sourceType === 'substore') sourceLabel = p.subStore?.name || 'Sub-Store';
  else if (sourceType === 'collection') sourceLabel = (p.collection?.sources.length ?? 0) + ' 个来源';
  else { try { sourceLabel = new URL(p.url).hostname; } catch { /* legacy source */ } }
  const expiryLabel = userinfo && userinfo.expire > 0 ? formatExpire(userinfo.expire) : undefined;
  const quota = userinfo ? {upload:userinfo.upload ?? 0, download:userinfo.download ?? 0,
    total:userinfo.total ?? 0, expire:userinfo.expire ?? 0} : null;
  return { id, name, userinfo:quota, updatedAt, sourceType, useProxy: !!useProxy, autoUpdateHours, updateIntervalHours,
    revision: revisions.get(p), sourceLabel, expiryLabel };
}
const counts = new WeakMap<Profile, number>();
function count(profile: Profile) {
  if (!counts.has(profile)) counts.set(profile, countRealNodes(profile.raw));
  return counts.get(profile)!;
}

const preview = new WeakMap<Profile, State['groups']>();
function displayGroups(s: State) {
  if (s.runtimeConfigTransition) return [];
  if (s.kernelPhase === 'running') return s.groups;
  const p = s.profiles.find(p => p.id === s.activeId);
  if (!p) return [];
  if (!preview.has(p)) preview.set(p, buildProxyDomain({
    raw: p.raw, runtime: false, profileId: p.id, revision: s.runtimeConfigRevision,
  }).groups);
  return preview.get(p)!;
}

const extensionKey = 'ppclash.native.hiddenExtensions';
function hiddenExtensions(): string[] {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(extensionKey) ?? '[]');
    if (Array.isArray(value)) return value.filter((id): id is string => typeof id === 'string');
  } catch { /* Unavailable storage uses the default layout. */ }
  return [];
}
export function snapshot(s: State) {
  const running = s.kernelPhase === 'running' && !s.runtimeConfigTransition;
  const primary = running ? primaryRoutingGroup(s) : undefined;
  const groups = primary?.name === 'GLOBAL' ? [primary, ...s.groups.filter(g => g.name !== 'GLOBAL')] : displayGroups(s);
  const route = primary && resolveEffectiveGroup(groups, primary.name);
  return {
    generation, elevationPrompt: s.elevationPrompt, appVersion: APP_VERSION, updateAvailable: !!s.updateInfo, advancedMode: s.settings.advancedMode,
    routeGroup: route?.name ?? null,
    hiddenExtensions: hiddenExtensions(),
    phase: s.kernelPhase, connectedAt: s.connectedAt, session: session(s), activeId: s.activeId,
    profiles: s.profiles.map(profileSummary),
    counts: Object.fromEntries(s.profiles.map(p => [p.id, count(p)])),
    groups: groups.map(g => {
      const target = groupLatencyTarget(g.name);
      return {
      name: g.name, type: g.type, now: g.now || null, manual: g.type === 'Selector', total: g.nodes.length,
      nodes: g.nodes.map(n => ({ name: n.name, type: n.type || '', selected: g.now === n.name,
        delay: n.delaysByTarget?.[target] ?? null })),
      };
    }),
    theme: s.settings.theme, textSize: s.settings.textSize,
    mode: s.settings.mode, mixedPort: s.settings.mixedPort, sysProxy: s.sysProxyEnabled, tun: s.tunEnabled,
    busy: s.elevationBusy || s.restoredStatePending || s.busy || s.policyApplying || s.activatingProfile || s.runtimeConfigTransition || s.restoringBackup || s.importing,
    refreshing: s.refreshingIds, errors: s.profileRefreshErrors, fixed: s.fixedNodes[s.activeId ?? ''] ?? {},
    notice: s.toast?.text ?? s.kernelError,
  };
}

const send = (connection: number, event: object) => invoke<void>('native_event', { connection, event });
async function chooseConfigFile() {
  const { open } = await import('@tauri-apps/plugin-dialog');
  return open({ multiple: false, directory: false,
    filters: [{ name: 'Clash / mihomo', extensions: ['yaml', 'yml', 'json'] }] });
}

export async function saveProfile(c: Extract<Command, {action: 'editProfile' | 'import'}>): Promise<string | null> {
  const s = useApp.getState();
  if (s.busy || s.importing || s.persistenceFrozen || s.activatingProfile) return '操作进行中，请稍后再试';
  if (c.action === 'import') {
    if (await s.importProfile(c.url, c.proxy)) return null;
    return useApp.getState().toast?.text ?? '导入未完成，请检查订阅来源';
  }
  const p = s.profiles.find(p => p.id === c.id);
  if (!p || !c.revision || revisions.get(p) !== c.revision) return '订阅已变化，请重新打开编辑';
  if (s.refreshingIds.includes(c.id)) return '正在更新，请稍后重试';
  if (!c.name.trim()) return '请填写订阅名称';
  const patch: Partial<Profile> = { name: c.name.trim(), autoUpdateHours: c.hours };
  if (p.sourceType === 'file') {
    if (c.relink) {
      const path = await chooseConfigFile();
      if (!path) return '已取消选择，原文件未变更';
      if (useApp.getState().profiles.some(q => q.id !== p.id && q.sourceType === 'file' && q.url === path)) return '此文件已添加';
      patch.url = path;
    }
  } else if (!p.sourceType || p.sourceType === 'url') {
    patch.useProxy = c.proxy;
    if (c.replacement?.trim()) {
      try { patch.url = normalizeSubscriptionUrl(c.replacement); }
      catch { return '请输入有效的 HTTP 或 HTTPS 订阅链接'; }
      if (s.profiles.some(q => q.id !== p.id && q.sourceType !== 'file' && sameSubscriptionUrl(q.url, patch.url!))) return '此订阅链接已添加';
    }
  }
  const latest = useApp.getState();
  if (latest.profiles.find(q => q.id === p.id) !== p || latest.refreshingIds.includes(c.id) || latest.busy ||
      latest.importing || latest.activatingProfile || latest.persistenceFrozen) return '订阅已变化，请重新打开编辑';
  latest.updateProfile(p.id, patch);
  return null;
}

export async function dispatch(c: Command, connection: number) {
  const s = useApp.getState();
  const current = (key: string) => {
    const state = useApp.getState();
    return state.kernelPhase === 'running' && !state.runtimeConfigTransition && session(state) === key;
  };
  switch (c.action) {
    case 'pinExtension': {
      const hidden = new Set(hiddenExtensions());
      if (c.pinned) hidden.delete(c.id); else hidden.add(c.id);
      localStorage.setItem(extensionKey, JSON.stringify([...hidden]));
      return send(connection, { event: 'state', data: snapshot(s) });
    }
    case 'tool': {
      const { page, request, key } = c;
      try {
        const rows = await (await import('./native-tools')).toolRows(page, key);
        return send(connection, { event: 'tool', page, request, rows });
      } catch (cause) {
        const { EditorError } = await import('./native-editors');
        const error = cause instanceof EditorError ? cause.message : '操作失败，请检查配置及内核状态后重试';
        return send(connection, { event: 'tool', page, request, rows: [], error });
      }
    }
    case 'elevation':
      if (!s.elevationPrompt || s.elevationBusy) return;
      return c.confirm ? s.confirmElevation() : s.cancelElevation();
    case 'start': return s.startKernel();
    case 'stop': return s.disconnect();
    case 'restart': return s.restartKernel(false);
    case 'proxy': return s.toggleSystemProxy(c.enabled);
    case 'tun': return s.setTun(c.enabled);
    case 'mode': return s.changeOutboundMode(c.mode);
    case 'importFile': {
      const path = await chooseConfigFile();
      if (path) return s.importProfileFile(path);
      return;
    }
    case 'import': case 'editProfile': {
      const error = await saveProfile(c).catch(() => '保存失败，请检查订阅后重试');
      return send(connection, {event:'profileResult', request:c.request, error});
    }
    case 'removeProfile':
      if (!s.busy && !s.refreshingIds.includes(c.id)) await s.removeProfile(c.id);
      return;
    case 'moveProfile': return s.moveProfile(c.id, c.direction);
    case 'activate': return s.activate(c.id);
    case 'refresh': return s.refreshProfile(c.id);
    case 'select': return s.selectNode(c.group, c.node);
    case 'fixed': return s.toggleFixedNode(c.group, c.node);
    case 'publish':
      if (current(c.session)) s.publishDelayBatch(c.results.map(({ task, state }) => ({
        node: task.node_id, target: task.target, delay: state.Completed.latency_ms,
      })));
  }
}

// Traffic samples, logging and unrelated store updates must not serialize all nodes.
export function changed(a: State, b: State) {
  return a.elevationPrompt !== b.elevationPrompt || a.elevationBusy !== b.elevationBusy || a.restoredStatePending !== b.restoredStatePending ||
    a.groups !== b.groups || a.routing !== b.routing || a.updateInfo !== b.updateInfo || a.profiles !== b.profiles || a.settings !== b.settings ||
    a.sysProxyEnabled !== b.sysProxyEnabled || a.tunEnabled !== b.tunEnabled ||
    a.policyApplying !== b.policyApplying || a.busy !== b.busy || a.activatingProfile !== b.activatingProfile || a.restoringBackup !== b.restoringBackup ||
    a.importing !== b.importing || a.refreshingIds !== b.refreshingIds || a.profileRefreshErrors !== b.profileRefreshErrors ||
    a.fixedNodes !== b.fixedNodes || a.toast !== b.toast || a.kernelError !== b.kernelError || session(a) !== session(b);
}

export async function connectDesktop() {
  // Native probes already updated the visible model. Avoid a full snapshot for
  // the same batch echoed into the compatibility store.
  let echo = false;
  let connection: number | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let writing = false, dirty = false;
  const publish = async () => {
    timer = undefined;
    if (!connection || writing) return;
    const id = connection;
    writing = true;
    dirty = false;
    try {
      await send(id, { event: 'state', data: snapshot(useApp.getState()) });
    } catch {
      if (id === connection) await invoke('show_advanced').catch(() => {});
    } finally {
      writing = false;
      if (dirty && timer === undefined) timer = setTimeout(publish, 90);
    }
  };
  const attach = (id: number) => {
    connection = id;
    dirty = true;
    clearTimeout(timer);
    void publish();
  };
  const listeners = await Promise.all([
    listen<number>('native://connected', e => attach(e.payload)),
    listen<number>('native://disconnected', e => { if (connection === e.payload) connection = null; }),
    listen<[number, Command]>('native://command', ({ payload: [id, command] }) => {
      if (id !== connection) return;
      echo = command.action === 'publish';
      const result = dispatch(command, id);
      echo = false;
      void result.catch(() => send(id, { event: 'failure', message: '操作未完成，请重试' }).catch(() => {}));
    }),
  ]);
  const id = await invoke<number | null>('native_ready');
  if (!id) { listeners.forEach(stop => stop()); return; }
  const unsubscribe = useApp.subscribe((state, before) => {
    if (!connection || echo) return;
    if (!changed(state, before)) return;
    dirty = true;
    if (timer === undefined && !writing) timer = setTimeout(publish, 90);
  });
  attach(id);
  return () => { unsubscribe(); listeners.forEach(stop => stop()); clearTimeout(timer); };
}
