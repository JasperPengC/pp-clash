// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { listen } from '@tauri-apps/api/event';
import { api } from '../src/core/api';
import { useApp } from '../src/store/app';

vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('../src/core/api', async original => {
  const actual = await original<typeof import('../src/core/api')>();
  return { ...actual, isTauri: true, api: { ...actual.api,
    checkGithubUpdate: vi.fn(), downloadAppUpdate: vi.fn(), openDownloadedUpdate: vi.fn(),
  } };
});
const initial = useApp.getInitialState();
const offer = { version: '0.3.0', notes: '## 改进\n- 更新下载体验', url: 'https://github.com/example/app/releases/download/v0.3.0/app.dmg', sha256: 'a'.repeat(64) };
const dispose = vi.fn();
let progress: (event: { payload: unknown }) => void;
beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(listen).mockImplementation(async (_name, handler) => { progress = handler; return dispose; });
  useApp.setState({ ...initial, persistenceFrozen: true, updateInfo: offer });
});
afterEach(() => useApp.setState(initial));
function download() {
  let resolve!: (path: string) => void;
  vi.mocked(api.downloadAppUpdate).mockImplementation(() => new Promise<string>(done => { resolve = done; }));
  const pending = useApp.getState().downloadUpdate();
  return { pending, finish: (path = '/cache/updates/update.dmg') => resolve(path) };
}

it('关闭正在下载的更新提示保留更新信息，下载完成后仍可安装', async () => {
  const job = download();
  await vi.waitFor(() => expect(api.downloadAppUpdate).toHaveBeenCalled());
  useApp.getState().dismissUpdate();
  expect(useApp.getState().updateInfo).toEqual(offer);
  expect(useApp.getState()).toMatchObject({ updateDismissed: true, downloadingUpdate: true });
  job.finish(); await job.pending;
  expect(useApp.getState()).toMatchObject({ updatePhase: 'ready', updatePackagePath: '/cache/updates/update.dmg' });
});

it('下载成功仅准备安装包，用户主动安装后才打开安装器', async () => {
  vi.mocked(api.downloadAppUpdate).mockResolvedValue('/cache/updates/update.dmg');
  await useApp.getState().downloadUpdate();
  expect(api.openDownloadedUpdate).not.toHaveBeenCalled();
  expect(useApp.getState()).toMatchObject({ updatePhase: 'ready', downloadingUpdate: false, updateError: null });
  await useApp.getState().installUpdate();
  expect(api.openDownloadedUpdate).toHaveBeenCalledWith('/cache/updates/update.dmg');
  expect(useApp.getState().updatePhase).toBe('installer-opened');
});

it('只接受当前下载任务的进度，并分别展示下载和校验阶段', async () => {
  const job = download();
  await vi.waitFor(() => expect(api.downloadAppUpdate).toHaveBeenCalled());
  expect(useApp.getState().updatePhase).toBe('downloading');
  const downloadId = (vi.mocked(api.downloadAppUpdate).mock.calls[0] as unknown[])[2];
  progress({ payload: { downloadId: 'another-window', phase: 'downloading', received: 500, total: 1000 } });
  expect(useApp.getState().updateProgress?.received).toBe(0);
  progress({ payload: { downloadId, phase: 'downloading', received: 250, total: 1000 } });
  expect(useApp.getState().updateProgress).toMatchObject({ received: 250, total: 1000 });
  progress({ payload: { downloadId, phase: 'verifying', received: 1000, total: 1000 } });
  expect(useApp.getState().updatePhase).toBe('verifying');
  job.finish(); await job.pending;
  expect(dispose).toHaveBeenCalledTimes(1);
});

it('下载失败保留可重试的错误，清除安装文件并释放监听', async () => {
  vi.mocked(api.downloadAppUpdate).mockRejectedValue(new Error('校验失败'));
  await useApp.getState().downloadUpdate();
  expect(useApp.getState()).toMatchObject({ updatePhase: 'failed', updateFailure: 'download', updateError: '校验失败', updatePackagePath: null, downloadingUpdate: false });
  expect(dispose).toHaveBeenCalledTimes(1);
});

it('续传速度只计算本次传输字节，分片回退可以重置文件进度', async () => {
  const now = vi.spyOn(Date, 'now').mockReturnValue(1000);
  try {
    const job = download();
    await vi.waitFor(() => expect(api.downloadAppUpdate).toHaveBeenCalled());
    const downloadId = vi.mocked(api.downloadAppUpdate).mock.calls[0][2];
    progress({ payload: { downloadId, phase: 'downloading', received: 600, total: 1000, transferred: 0 } });
    expect(useApp.getState().updateProgress?.bytesPerSecond).toBe(0);
    now.mockReturnValue(2000);
    progress({ payload: { downloadId, phase: 'downloading', received: 700, total: 1000, transferred: 100 } });
    expect(useApp.getState().updateProgress).toMatchObject({ received: 700, bytesPerSecond: 100, remainingSeconds: 3 });
    progress({ payload: { downloadId, phase: 'downloading', received: 0, total: 1000, transferred: 101 } });
    expect(useApp.getState().updateProgress?.received).toBe(0);
    progress({ payload: { downloadId, phase: 'downloading', received: 700, total: 1000, transferred: 100 } });
    expect(useApp.getState().updateProgress?.received).toBe(0);
    job.finish(); await job.pending;
  } finally { now.mockRestore(); }
});

it('安装失败保留已校验文件，可重试安装而不重复下载', async () => {
  vi.mocked(api.downloadAppUpdate).mockResolvedValue('/cache/updates/update.dmg');
  vi.mocked(api.openDownloadedUpdate).mockRejectedValueOnce(new Error('权限不足')).mockResolvedValueOnce(undefined);
  await useApp.getState().downloadUpdate();
  expect(useApp.getState().updatePhase).toBe('ready');
  await useApp.getState().installUpdate();
  expect(useApp.getState()).toMatchObject({ updatePhase: 'failed', updateFailure: 'install', updateError: '权限不足', updatePackagePath: '/cache/updates/update.dmg' });
  await useApp.getState().installUpdate();
  expect(useApp.getState().updatePhase).toBe('installer-opened');
  expect(api.downloadAppUpdate).toHaveBeenCalledTimes(1);
});

it('无法监听进度时不发起不可追踪的下载，错误可重试', async () => {
  vi.mocked(listen).mockRejectedValue(new Error('监听失败'));
  await useApp.getState().downloadUpdate();
  expect(api.downloadAppUpdate).not.toHaveBeenCalled();
  expect(useApp.getState()).toMatchObject({ updatePhase: 'failed', updateError: '监听失败', downloadingUpdate: false });
});

it('缺少校验信息时拒绝下载并解释原因', async () => {
  useApp.setState({ updateInfo: { ...offer, sha256: null } });
  await useApp.getState().downloadUpdate();
  expect(api.downloadAppUpdate).not.toHaveBeenCalled();
  expect(useApp.getState().updatePhase).toBe('failed');
  expect(useApp.getState().updateError).toMatch(/校验|sha256/i);
});
