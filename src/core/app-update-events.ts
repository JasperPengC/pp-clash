import { listen } from '@tauri-apps/api/event';
import { isTauri, previewMode } from './api';
import { isUpdateProgress, type AppUpdateProgress } from '../domain/app-update';

export async function listenAppUpdateProgress(receive: (progress: AppUpdateProgress) => void): Promise<() => void> {
  if (previewMode) {
    const handler = (event: Event) => {
      const payload = (event as CustomEvent<unknown>).detail;
      if (isUpdateProgress(payload)) receive(payload);
    };
    window.addEventListener('ppclash-preview-update-progress', handler);
    return () => window.removeEventListener('ppclash-preview-update-progress', handler);
  }
  if (!isTauri) return () => {};
  return listen<unknown>('app-update://progress', ({ payload }) => {
    if (isUpdateProgress(payload)) receive(payload);
  });
}
