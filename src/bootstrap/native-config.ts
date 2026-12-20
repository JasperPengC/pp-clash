import { api, DATA_DIR } from '../core/api';
import { formatBytes } from '../core/format';
import type { AppSettings, DnsNameserverMode } from '../domain/app';
import { useApp } from '../store/app';

export interface Row {
  checked?: boolean;
  editor?: {value:string; input:string; multiline:boolean; save:string; remove?:string; up?:string};
  title: string; detail: string; button?: string; key?: string; input?: string; confirm?: string }
const settings = { autoUpdate: '自动更新订阅', autoFailover: '自动切换故障节点', traySpeed: '托盘显示网速',
  closeToTray: '关闭窗口时驻留托盘', updateCheckOnLaunch: '启动时检查更新', launchAtLogin: '登录时启动',
  stableRouting: '保持当前出口（下次连接生效）', advancedMode: '进阶模式' } as const;
export const toggle = (title: string, detail: string, key: string, on: boolean): Row =>
  ({ title, detail, key, checked: on, button: on ? '关闭' : '开启' });
const themeNames = { system: '跟随系统', light: '浅色', dark: '深色' };
const sizes = { standard: '标准', larger: '较大', large: '大' };
const resolvers: DnsNameserverMode[] = ['auto','cloudflare','google','quad9'];
const geoFiles: Record<string, keyof AppSettings['geoUrls']> = {
  'geoip.dat':'geoip', 'geosite.dat':'geosite', 'geoip.metadb':'mmdb', 'ASN.mmdb':'asn', 'country.mmdb':'country',
};

export async function apply(patch: Partial<AppSettings>) {
  const result = await useApp.getState().applyRuntimeSettings(patch, {
    rollback: { config: true, restart: 'always', exception: true },
  });
  if (result.status === 'failed' || result.status === 'stale') throw Error('配置未生效');
}

export async function settingsRows(key?: string): Promise<Row[]> {
  const { settings: s, updateSettings, restoreBackup } = useApp.getState();
  if (key === 'backup') await api.backupAppState(DATA_DIR);
  if (key === 'folder') await api.openDataDir(DATA_DIR);
  const selectedSize = (Object.keys(sizes) as AppSettings['textSize'][]).find(v => key === 'size:' + v);
  const selectedTheme = (Object.keys(themeNames) as AppSettings['theme'][]).find(v => key === 'theme:' + v);
  if (selectedSize) updateSettings({ textSize: selectedSize });
  if (selectedTheme) updateSettings({ theme: selectedTheme });
  if (key === 'theme') updateSettings({ theme: s.theme === 'dark' ? 'system' : s.theme === 'system' ? 'light' : 'dark' });
  if (key === 'size') updateSettings({ textSize: s.textSize === 'large' ? 'standard' : s.textSize === 'standard' ? 'larger' : 'large' });
  if (key && Object.hasOwn(settings,key)) updateSettings({ [key]: !s[key as keyof typeof settings] });
  if (key?.startsWith('restore:')) {
    const name = key.slice(8);
    if (!(await api.listBackups(DATA_DIR)).some(f => f.name === name)) throw Error('备份不存在');
    await restoreBackup(name);
    location.reload();
    return [];
  }
  const current = useApp.getState().settings;
  const backups = await api.listBackups(DATA_DIR).catch(() => null);
  return [
    { title:'外观', detail:themeNames[current.theme], key:'theme', button:'切换' },
    { title:'文字大小', detail:sizes[current.textSize], key:'size', button:'切换' },
    ...(Object.keys(settings) as (keyof typeof settings)[]).map(k => toggle(settings[k],current[k]?'已开启':'已关闭',k,current[k])),
    { title:'数据目录', detail:'查看本地配置和日志', key:'folder', button:'打开' },
    { title:'本地备份', detail:backups ? '已有 '+backups.length+' 份' : '无法读取备份列表', key:'backup', button:'创建备份' },
    ...(backups ?? []).map(b => ({ title:b.name, detail:formatBytes(b.size), button:'恢复', key:'restore:'+b.name,
      confirm:'恢复将替换当前配置并重新加载应用，建议先创建备份。' })),
  ];
}

export async function dnsRows(key?: string): Promise<Row[]> {
  if (key?.startsWith('dns:')) {
    const dnsNameserver = resolvers.find(v => v === key.slice(4));
    if (dnsNameserver) await apply({ dnsNameserver });
  }
  const config = useApp.getState().settings;
  return [{ title:'解析器 · '+config.dnsNameserver, detail:'监听端口 '+config.dnsPort },
    ...resolvers.map(v => ({ title:v === 'auto' ? '自动' : v, detail:v === config.dnsNameserver ? '使用中' : '应用时将重新载入配置',
      ...(v !== config.dnsNameserver && { key:'dns:'+v, button:'选用' }) }))];
}

export async function resourceRows(page: string, key?: string): Promise<Row[]> {
  const state = useApp.getState();
  const { mixedPort, githubProxy, geoUrls } = state.settings;
  const proxy = githubProxy === 'auto' && state.kernelPhase === 'running' ? 'http://127.0.0.1:'+mixedPort : undefined;
  const mirror = githubProxy && githubProxy !== 'auto' ? githubProxy : undefined;
  if (page === 'kernel') {
    if (key === 'restart') await state.restartKernel(false);
    if (key === 'download') await api.downloadKernelVersion(proxy,mirror);
    const versions = await api.listKernelVersions();
    if (key?.startsWith('select:')) {
      const version = versions.find(v => v.version === key.slice(7));
      if (version) state.updateSettings({ kernelPath:version.builtin ? '' : version.path });
    }
    const info = await api.kernelInfo();
    const selected = useApp.getState().settings.kernelPath;
    return [{ title:info.running ? '内核运行中' : '内核已停止', detail:info.version || info.bundledVersion || '未知版本',
      ...(info.running && { key:'restart', button:'重启' }) },
      { title:'稳定版', detail:'下载后可在下方选用', key:'download', button:'下载最新版' },
      ...versions.map(v => ({ title:v.version+(selected === (v.builtin?'':v.path)?' · 已选用':''), detail:(v.builtin?'内置':'已下载')+'   '+formatBytes(v.size),
        ...(selected === (v.builtin?'':v.path) ? {} : {key:'select:'+v.version,button:'选用'}) }))];
  }
  if (key && Object.hasOwn(geoFiles,key)) {
    const url = geoUrls[geoFiles[key]];
    if (!url) throw Error('没有在线源');
    await api.downloadGeoResource(key,url,proxy,mirror);
  }
  return (await api.listResourceFiles()).map(f=>({title:f.name, detail:f.exists?formatBytes(f.size):'未安装',
    ...(Object.hasOwn(geoFiles,f.name) && geoUrls[geoFiles[f.name]] && {key:f.name,button:'更新'}) }));
}
