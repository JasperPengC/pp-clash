import App from '../App';
import { useApp } from '../store/app';

// 主窗口拥有业务状态；小面板只消费快照，不初始化主 store。
void useApp.getState().hydrate().then(async () => {
  if ('__TAURI_INTERNALS__' in window) await (await import('./native-desktop')).connectDesktop();
}).catch(async () => {
  useApp.getState().notify('error', '初始化失败，请检查应用数据和桌面组件');
  if ('__TAURI_INTERNALS__' in window) {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('show_advanced').catch(() => {});
  }
});
if (import.meta.env.DEV) {
  void import('../dev/preview').then(module => module.applyPreviewIfRequested());
}

export default App;
