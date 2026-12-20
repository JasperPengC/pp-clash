import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { api, DATA_DIR } from '../core/api';
import { settingsRows } from '../bootstrap/native-config';
import { saveProfile, snapshot, connectDesktop } from '../bootstrap/native-desktop';
import { useApp } from '../store/app';

// The isolated host confines all persistence commands to its temporary fixture directory.
const step = (name: string) => invoke('smoke_step', { step: name });
async function checkFixture() {
  await useApp.getState().hydrate();
  const state = useApp.getState();
  const profile = snapshot(state).profiles[0];
  if (!state.persistenceSession || profile?.id !== 'legacy' || state.settings.customRules[0]?.payload !== 'test.invalid'
      || state.settings.overrides[0]?.text !== 'rules: []') throw Error('Legacy settings did not load');
  const previous = sessionStorage.getItem('restoring');
  if (previous) {
    if (profile.name !== '已编辑' || profile.autoUpdateHours !== 48 || state.settings.textSize !== 'large') throw Error('Restore mismatch');
    const rejected = await api.saveAppState('{}', DATA_DIR, previous).then(() => false, () => true);
    if (!rejected) throw Error('Old session accepted');
    await step('restored');
    return true;
  }
  if (state.settings.textSize !== 'larger') throw Error('Legacy text size mismatch');
  const error = await saveProfile({ action:'editProfile', request:1, id:profile.id, revision:profile.revision,
    name:'已编辑', proxy:false, hours:48 });
  if (error) throw Error(error);
  await settingsRows('size:large');
  const backup = (await settingsRows('backup')).find(row => row.key?.startsWith('restore:'));
  if (!backup?.key) throw Error('Backup not created');
  await settingsRows('size:standard');
  const changed = JSON.parse((await api.loadAppState(DATA_DIR))!);
  if (changed.settings.textSize !== 'standard') throw Error('Change not saved');
  // Keep the real GPUI window open through the WebView reload. Wait for the
  // window to request its settings before replacing the fixture on disk.
  await listen<[number, {action:string;page?:string}]>('native://command', ({payload:[, command]}) => {
    if (command.action !== 'tool' || command.page !== 'settings' || sessionStorage.getItem('restoring')) return;
    sessionStorage.setItem('restoring', state.persistenceSession!);
    void settingsRows(backup.key).catch(() => step('failed'));
  });
  await connectDesktop();
  return false;
}
async function run() {
  if (!await checkFixture()) return;
  const nodes = Array.from({ length: 2000 }, (_, i) => ({ name: '测试/' + i, delay: null, type: 'test' }));
  const profiles = Array.from({ length: 120 }, (_, i) => ({ id: String(i), name: '订阅 ' + i,
    url: '', raw: '', userinfo: null, updatedAt: 0, updateIntervalHours: null }));
  useApp.setState({ profiles, activeId: '0', persistenceFrozen: true, kernelPhase: 'running',
    profileRefreshErrors: Object.fromEntries(profiles.map(p => [p.id, '长错误'.repeat(200)])),
    groups: [{ name: '代理', type: 'Selector', now: nodes[0].name, nodes }] });
  await listen<number>('native://disconnected', e => { if (e.payload === 1) void step('reopen'); });
  await listen<number>('native://connected', e => {
    if (e.payload === 2) setTimeout(() => void step('done'), 1600);
  });
  await listen<[number, {action:string;page?:string}]>('native://command', ({payload:[id, command]}) => {
    if (id === 1 && command.action === 'tool' && command.page === 'settings') void step('window-reloaded');
  });
  const stop = useApp.subscribe(s => {
    if (s.groups[0].nodes.every((n, i) => n.delay === i + 1)) {
      stop();
      void step('close');
    }
  });
  await connectDesktop();
}
void run().catch(error => step('failed: ' + String(error)));
export default function DesktopSmoke() { return null; }
