import { useId } from 'react';
import { useApp } from '../store/app';
import { api } from '../core/api';
import { APP_VERSION, UPDATE_REPO } from '../core/update';
import { formatBytes, formatSpeed } from '../core/format';
import { updatePercent, updatePhaseLabel } from '../domain/app-update';
import { Dialog, DialogBody } from './Dialog';
import { ReleaseNotes } from './ReleaseNotes';
import { IconAlert, IconCheck, IconChevronRight, IconDownload, IconRefresh, IconX } from './icons';
import '../styles/app-update.css';

function UpdateProgressBar({ small = false }: { small?: boolean }) {
  const progress = useApp(state => state.updateProgress);
  const phase = useApp(state => state.updatePhase);
  const percent = phase === 'verifying' ? null : updatePercent(progress);
  return <div className={`app-update-progress${small ? ' is-small' : ''}`} role="progressbar"
    aria-label={phase === 'verifying' ? '安装包校验进度' : '更新包下载进度'}
    aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent ?? undefined}
    data-indeterminate={percent === null || undefined}>
    <span style={percent === null ? undefined : { width: `${percent}%` }} />
  </div>;
}

export function UpdateStatusButton({ mobile = false }: { mobile?: boolean }) {
  const info = useApp(state => state.updateInfo);
  const phase = useApp(state => state.updatePhase);
  const failure = useApp(state => state.updateFailure);
  const progress = useApp(state => state.updateProgress);
  const dismissed = useApp(state => state.updateDismissed);
  const show = useApp(state => state.showUpdate);
  if ((!info && phase === 'idle') || (!mobile && phase === 'available' && !dismissed)) return null;
  const percent = phase === 'downloading' ? updatePercent(progress) : null;
  const label = updatePhaseLabel(phase, failure);
  const mobileLabel = phase === 'available' ? '更新' : phase === 'ready' ? '可安装' : phase === 'downloading' ? '下载'
    : phase === 'verifying' ? '校验中' : phase === 'checking' ? '检查中' : phase === 'failed' ? '未完成' : '更新';
  return <button type="button" className={`app-update-status${mobile ? ' is-mobile' : ''}`}
    data-phase={phase} aria-label={`${label}${percent === null ? '' : `，${percent}%`}，查看更新`} onClick={show}>
    <span className="app-update-status-label"><IconDownload size={14} /><span className="app-update-status-text">{mobile ? mobileLabel : phase === 'downloading' ? '下载更新' : label}</span>
      {percent !== null && <span className="app-update-number">{percent}%</span>}
      {phase === 'available' && <i className="app-update-dot" aria-hidden="true" />}
    </span>
    {!mobile && (phase === 'downloading' || phase === 'verifying') && <UpdateProgressBar small />}
  </button>;
}

export function AppUpdateNotice() {
  const info = useApp(state => state.updateInfo);
  const phase = useApp(state => state.updatePhase);
  const failure = useApp(state => state.updateFailure);
  const dismissed = useApp(state => state.updateDismissed);
  const show = useApp(state => state.showUpdate);
  const dismiss = useApp(state => state.dismissUpdate);
  if (!info || dismissed) return null;
  const available = phase === 'available';
  return <div className="app-update-notice" role="status" data-phase={phase}>
    <span className="app-update-notice-icon"><IconDownload size={15} /></span>
    <div className="app-update-notice-copy"><strong>{available ? `PP Clash ${info.version} 可用` : updatePhaseLabel(phase, failure)}</strong>
      <span>{available ? '查看本次更新说明，由你决定何时安装' : phase === 'downloading' ? '收起后仍可查看下载进度' : `PP Clash ${info.version}`}</span></div>
    <button type="button" className="app-update-text-button" onClick={show}>{available ? '查看更新' : phase === 'downloading' || phase === 'verifying' ? '查看进度' : '查看详情'}</button>
    <button type="button" className="icon-btn app-update-close" aria-label="收起更新提示" onClick={dismiss}><IconX size={14} /></button>
  </div>;
}

function DownloadStatus() {
  const info = useApp(state => state.updateInfo);
  const phase = useApp(state => state.updatePhase);
  const failure = useApp(state => state.updateFailure);
  const error = useApp(state => state.updateError);
  const progress = useApp(state => state.updateProgress);
  const percent = updatePercent(progress);
  const hash = /^[a-f\d]{64}$/i.test(info?.sha256 ?? '');
  const active = phase === 'downloading' || phase === 'verifying';
  const Icon = phase === 'failed' ? IconAlert : phase === 'ready' || phase === 'installer-opened' ? IconCheck : phase === 'checking' ? IconRefresh : IconDownload;
  let detail = hash ? '支持断点续传，下载后校验安装包完整性。' : '发布包缺少有效的校验信息，请前往发布页查看。';
  if (phase === 'downloading') {
    const bytes = progress ? formatBytes(progress.received) : '0 B';
    const size = progress?.total ? ` / ${formatBytes(progress.total)}` : '';
    const speed = progress?.bytesPerSecond ? ` · ${formatSpeed(progress.bytesPerSecond)}` : '';
    const remaining = progress?.remainingSeconds == null ? '' : ` · 约 ${progress.remainingSeconds < 60 ? `${progress.remainingSeconds} 秒` : `${Math.ceil(progress.remainingSeconds / 60)} 分钟`}`;
    detail = `${bytes}${size}${speed}${remaining}`;
  } else if (phase === 'verifying') detail = '下载已完成，正在核对 SHA-256，请稍候。';
  else if (phase === 'ready') detail = 'SHA-256 校验通过，可以打开安装器。';
  else if (phase === 'installer-opened') detail = '请在系统安装器中确认；如未出现窗口，可以再次打开。';
  else if (phase === 'failed') detail = error || '更新未完成，请重试。';
  else if (phase === 'checking') detail = '正在获取版本与更新说明…';
  else if (phase === 'idle') detail = useApp.getState().updateCheckedAt ? '已是最新版本。' : '从 GitHub Releases 检查新版本。';
  return <section className="app-update-download" data-phase={phase} role={phase === 'failed' ? 'alert' : 'status'}>
    <div className="app-update-download-top"><strong><Icon size={15} />{phase === 'available' ? '准备下载' : updatePhaseLabel(phase, failure)}</strong>
      <span className="app-update-number">{phase === 'downloading' && percent !== null ? `${percent}%` : info?.size ? formatBytes(info.size) : ''}</span></div>
    {active && <UpdateProgressBar />}
    <p className="app-update-download-detail">{detail}</p>
  </section>;
}

export function AppUpdateDialog({ mobile = false }: { mobile?: boolean }) {
  const id = useId();
  const open = useApp(state => state.updateDialogOpen);
  const info = useApp(state => state.updateInfo);
  const phase = useApp(state => state.updatePhase);
  const failure = useApp(state => state.updateFailure);
  const installing = useApp(state => state.installingUpdate);
  const path = useApp(state => state.updatePackagePath);
  const close = useApp(state => state.closeUpdate);
  const dismiss = useApp(state => state.dismissUpdate);
  const download = useApp(state => state.downloadUpdate);
  const install = useApp(state => state.installUpdate);
  const check = useApp(state => state.checkUpdate);
  const busy = phase === 'checking' || phase === 'downloading' || phase === 'verifying' || installing;
  const hash = /^[a-f\d]{64}$/i.test(info?.sha256 ?? '');
  const installAction = !!path && (phase === 'ready' || phase === 'installer-opened' || failure === 'install');
  const label = installing ? '正在打开…' : installAction ? failure === 'install' ? '重试安装' : phase === 'installer-opened' ? '再次打开安装器' : '打开安装器'
    : phase === 'checking' ? '检查中…' : phase === 'downloading' ? '下载中…' : phase === 'verifying' ? '校验中…'
    : failure === 'download' ? '重新下载' : !info ? '重新检查' : '下载更新';
  const published = info?.publishedAt ? new Date(info.publishedAt) : null;
  const date = published && Number.isFinite(published.getTime()) ? published.toLocaleDateString('zh-CN') : null;
  const links = { release: info?.releaseUrl?.startsWith('https://github.com/') ? info.releaseUrl : `https://github.com/${UPDATE_REPO}/releases`, repo: `https://github.com/${UPDATE_REPO}` };
  const openLink = (url: string) => void api.openExternalUrl(url).catch(() => useApp.getState().notify('error', '无法打开链接，请稍后重试'));
  return <Dialog open={open} labelledBy={`${id}-title`} describedBy={`${id}-meta`} onDismiss={close}
    className={`app-update-dialog${mobile ? ' is-mobile' : ''}`}>
    <header className="app-update-dialog-head"><h2 id={`${id}-title`}>应用更新</h2>
      <button className="icon-btn app-update-close" type="button" aria-label="收起更新窗口" onClick={close}><IconX size={16} /></button></header>
    <div className="app-update-release-heading"><div><div className="app-update-release-version">PP Clash {info?.version ?? APP_VERSION}</div>
      <p id={`${id}-meta`}>当前版本 {APP_VERSION}{date ? ` · ${date} 发布` : ''}</p></div>
      {info && <span className="app-update-release-badge">{phase === 'ready' ? '可安装' : phase === 'failed' ? '未完成' : '新版本'}</span>}</div>
    <DialogBody className="app-update-dialog-body">
      {info && <ReleaseNotes notes={info.notes} />}
      <div className="app-update-links"><button type="button" onClick={() => openLink(links.release)}>发布页<IconChevronRight size={12} /></button>
        <button type="button" onClick={() => openLink(links.repo)}>GitHub 仓库<IconChevronRight size={12} /></button></div>
    </DialogBody>
    <div className="app-update-download-wrap"><DownloadStatus /></div>
    <footer className="app-update-dialog-footer"><span>{phase === 'downloading' ? '收起后继续下载' : phase === 'verifying' ? '收起后继续校验' : installAction ? '建议先保存当前工作' : '由你确认安装'}</span>
      <div className="app-update-actions dialog-actions"><button type="button" className="btn" onClick={dismiss}>{busy ? '收起窗口' : installAction ? '稍后安装' : '稍后再说'}</button>
        <button type="button" className="btn btn-primary" disabled={busy || (!!info && !hash && !installAction)}
          onClick={() => void (installAction ? install() : info ? download() : check(false))}>
          {installAction ? <IconCheck size={14} /> : <IconDownload size={14} />}{label}</button></div></footer>
  </Dialog>;
}
