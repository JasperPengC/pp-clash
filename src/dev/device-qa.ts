/** Only included by VITE_DEVICE_QA=1. Instrumentation uses synthetic updates in an isolated APK. */
import { api, type AppUpdateInfo } from '../core/api';
import { useApp } from '../store/app';
import type { AppUpdatePhase } from '../domain/app-update';

const offer: AppUpdateInfo = {
  version: '0.3.0', notes: Array.from({ length: 16 }, (_, index) =>
    `## 验证说明 ${index + 1}\n- 这是隔离测试数据。\n- 弹窗需要居中，长说明可滚动，操作按钮保持可达。`).join('\n\n'),
  url: 'https://github.com/JasperPengC/PPClash/releases/download/qa/update.apk', sha256: 'a'.repeat(64),
  releaseUrl: 'https://github.com/JasperPengC/PPClash/releases/tag/qa', publishedAt: '2026-12-01T00:00:00Z', size: 1024 * 1024,
};
api.checkGithubUpdate = async () => offer;
api.downloadAppUpdate = async (_url, _hash, downloadId) => {
  // Drive the actual store transition without downloading or opening an installer.
  await new Promise(resolve => setTimeout(resolve, 1500));
  useApp.setState({ updateProgress: { downloadId, phase: 'verifying', received: offer.size!, total: offer.size!, bytesPerSecond: 0, remainingSeconds: null } });
  return '/qa/synthetic-update.apk';
};
api.openDownloadedUpdate = async () => { throw new Error('隔离验证：模拟安装器无法打开'); };
window.addEventListener('ppclash-ui-qa', (event: Event) => {
  const detail = (event as CustomEvent<{ update?: AppUpdatePhase; theme?: 'light' | 'dark' }>).detail;
  if (detail?.theme) document.documentElement.dataset.theme = detail.theme;
  if (detail?.update) {
    const phase = detail.update;
    useApp.setState({ updateInfo: offer, updatePhase: phase, updateDialogOpen: true, updateDismissed: false,
      checkingUpdate: false, downloadingUpdate: phase === 'downloading' || phase === 'verifying', installingUpdate: false,
      updatePackagePath: phase === 'ready' ? '/qa/synthetic-update.apk' : null,
      updateError: phase === 'failed' ? '隔离验证：下载中断，请重试。' : null, updateFailure: phase === 'failed' ? 'download' : null,
      updateProgress: phase === 'downloading' || phase === 'verifying' ? {
        downloadId: 'dialog-qa', phase, received: phase === 'verifying' ? offer.size! : 524288,
        total: offer.size!, bytesPerSecond: 65536, remainingSeconds: 8,
      } : null,
    });
  }
});
document.documentElement.dataset.deviceQaReady = 'true';
