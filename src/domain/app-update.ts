export type AppUpdatePhase = 'idle' | 'checking' | 'available' | 'downloading' | 'verifying' | 'ready' | 'failed' | 'installer-opened';
export type AppUpdateFailure = 'check' | 'download' | 'install' | null;

export interface AppUpdateProgress {
  downloadId: string;
  phase: 'downloading' | 'verifying';
  received: number;
  total: number | null;
  /** 本次任务实际传输字节，续传缓存不计入速度。 */
  transferred?: number;
}

export interface UpdateProgress extends AppUpdateProgress {
  bytesPerSecond: number;
  remainingSeconds: number | null;
}

export function updatePercent(progress: Pick<AppUpdateProgress, 'received' | 'total'> | null): number | null {
  if (!progress?.total || !Number.isFinite(progress.total) || progress.total <= 0) return null;
  return Math.min(100, Math.max(0, Math.floor(progress.received / progress.total * 100)));
}

export function isUpdateProgress(value: unknown): value is AppUpdateProgress {
  if (!value || typeof value !== 'object') return false;
  const progress = value as Partial<AppUpdateProgress>;
  return typeof progress.downloadId === 'string'
    && (progress.phase === 'downloading' || progress.phase === 'verifying')
    && typeof progress.received === 'number' && Number.isFinite(progress.received) && progress.received >= 0
    && (progress.transferred === undefined || (typeof progress.transferred === 'number' && Number.isFinite(progress.transferred) && progress.transferred >= 0))
    && (progress.total === null || (typeof progress.total === 'number' && Number.isFinite(progress.total) && progress.total >= progress.received));
}

export function updatePhaseLabel(phase: AppUpdatePhase, failure: AppUpdateFailure = null): string {
  switch (phase) {
    case 'checking': return '正在检查更新';
    case 'downloading': return '正在下载更新';
    case 'verifying': return '正在校验安装包';
    case 'ready': return '安装包已准备好';
    case 'installer-opened': return '已打开安装器';
    case 'failed': return failure === 'install' ? '无法打开安装器' : failure === 'check' ? '检查更新失败' : '下载未完成';
    case 'available': return '发现新版本';
    default: return '检查更新';
  }
}
