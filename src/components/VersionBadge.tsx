import { useApp } from '../store/app';
import { APP_VERSION } from '../core/update';
import { Spinner } from './ui';
import { updatePercent, updatePhaseLabel } from '../domain/app-update';

/**
 * 默认是低调的纯文本版本号；悬浮时变成胶囊，并提示可检查更新。
 * 不建议在版本号前加 v，避免和 GitHub tag 混淆。
 */
export function VersionBadge({ className = '' }: { className?: string }) {
  const checking = useApp((s) => s.checkingUpdate);
  const updateInfo = useApp((s) => s.updateInfo);
  const phase = useApp(s => s.updatePhase);
  const failure = useApp(s => s.updateFailure);
  const progress = useApp(s => s.updateProgress);
  const percent = phase === 'downloading' ? updatePercent(progress) : null;
  const label = updateInfo || phase === 'failed' ? `${updatePhaseLabel(phase, failure)}${percent === null ? '' : `，${percent}%`}，查看更新` : '检查更新';

  return (
    <button
      type="button"
      className={`version-badge${updateInfo ? ' has-update' : ''}${className ? ` ${className}` : ''}`}
      data-tip={label}
      aria-label={label}
      onClick={() => useApp.getState().showUpdate()}
    >
      {checking ? <Spinner small /> : <span>{percent === null ? APP_VERSION : `${percent}%`}</span>}
      {updateInfo && <i className="version-dot" aria-hidden="true" />}
    </button>
  );
}
