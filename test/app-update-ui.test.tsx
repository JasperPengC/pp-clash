// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { AppUpdateDialog, AppUpdateNotice, UpdateStatusButton } from '../src/components/AppUpdate';
import { VersionBadge } from '../src/components/VersionBadge';
import { api } from '../src/core/api';
import { useApp } from '../src/store/app';

vi.mock('../src/core/api', async original => {
  const actual = await original<typeof import('../src/core/api')>();
  return { ...actual, isTauri: true, api: { ...actual.api, openExternalUrl: vi.fn(), openDownloadedUpdate: vi.fn() } };
});
const initial = useApp.getInitialState();
const offer = { version: '0.3.0', notes: '## 更新体验\n- 保留下载进度\n- 由用户确认安装\n\n<script>alert(1)</script>\n\n最后一条说明', url: 'https://github.com/example/app/releases/download/v0.3.0/app.dmg', sha256: 'a'.repeat(64), releaseUrl: 'https://github.com/example/app/releases/tag/v0.3.0', size: 1000 };
let host: HTMLDivElement;
let root: Root;
beforeEach(() => {
  (globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  vi.resetAllMocks();
  useApp.setState({ ...initial, persistenceFrozen: true, updateInfo: offer, updatePhase: 'available' });
  host = document.createElement('div'); document.body.append(host); root = createRoot(host);
});
afterEach(async () => { await act(async () => root.unmount()); host.remove(); useApp.setState(initial); });
async function mount(mobile = false) {
  await act(async () => root.render(<><AppUpdateNotice /><VersionBadge /><UpdateStatusButton mobile={mobile} /><AppUpdateDialog mobile={mobile} /></>));
}
async function click(label: string) {
  const button = [...document.querySelectorAll<HTMLButtonElement>('button')].find(button => button.textContent?.trim() === label || button.getAttribute('aria-label') === label);
  expect(button, `缺少按钮 ${label}`).toBeTruthy();
  await act(async () => button!.click());
}

it('查看更新打开可读的完整说明弹窗，链接不会误指向安装包', async () => {
  await mount(); await click('查看更新');
  const dialog = document.querySelector('[role="dialog"]')!;
  expect(dialog.textContent).toContain('最后一条说明');
  expect(dialog.querySelector('h3')?.textContent).toBe('更新体验');
  expect(dialog.querySelectorAll('li')).toHaveLength(2);
  expect(dialog.querySelector('script')).toBeNull();
  expect(api.openExternalUrl).not.toHaveBeenCalled();
  const links = [...dialog.querySelectorAll('button')].map(button => button.textContent?.trim());
  expect(links).toContain('发布页'); expect(links).toContain('GitHub 仓库');
});

it('收起下载面板后版本入口保留百分比，并可重新打开', async () => {
  useApp.setState({ updatePhase: 'downloading', downloadingUpdate: true, updateDialogOpen: true,
    updateProgress: { downloadId: 'job', phase: 'downloading', received: 250, total: 1000, bytesPerSecond: 100, remainingSeconds: 8 } });
  await mount();
  expect(document.querySelector('[role="progressbar"]')?.getAttribute('aria-valuenow')).toBe('25');
  await click('收起更新窗口');
  expect(document.querySelector('[role="dialog"]')).toBeNull();
  const badge = host.querySelector<HTMLButtonElement>('.version-badge')!;
  expect(badge.getAttribute('aria-label')).toContain('25%');
  await act(async () => badge.click());
  expect(document.querySelector('[role="dialog"]')?.textContent).toContain('25%');
});

it('未知总大小只显示已下载字节，不伪造百分比', async () => {
  useApp.setState({ updatePhase: 'downloading', downloadingUpdate: true, updateDialogOpen: true,
    updateProgress: { downloadId: 'job', phase: 'downloading', received: 250, total: null, bytesPerSecond: 100, remainingSeconds: null } });
  await mount(true);
  expect(document.querySelector('[role="progressbar"]')?.hasAttribute('aria-valuenow')).toBe(false);
  expect(document.querySelector('[role="dialog"]')?.textContent).toContain('250 B');
  expect(document.querySelector('[role="dialog"]')?.textContent).not.toContain('NaN');
});

it('手机更新面板可由返回键关闭，焦点返回状态入口', async () => {
  useApp.setState({ updatePhase: 'ready', updatePackagePath: '/cache/update.apk' });
  await mount(true);
  const opener = host.querySelector<HTMLButtonElement>('.app-update-status')!;
  await act(async () => { opener.focus(); opener.click(); });
  expect(document.querySelector('[role="dialog"]')?.textContent).toContain('打开安装器');
  await act(async () => document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })));
  expect(document.querySelector('[role="dialog"]')).toBeNull();
  expect(document.activeElement).toBe(opener);
});

it('安装按钮仅在用户点击时打开已校验安装包', async () => {
  useApp.setState({ updatePhase: 'ready', updatePackagePath: '/cache/update.apk', updateDialogOpen: true });
  await mount(true);
  expect(api.openDownloadedUpdate).not.toHaveBeenCalled();
  await click('打开安装器');
  expect(api.openDownloadedUpdate).toHaveBeenCalledWith('/cache/update.apk');
  expect(document.querySelector('[role="dialog"]')?.textContent).toContain('已打开安装器');
});

it('没有有效校验信息时禁用下载，发布入口仍可使用', async () => {
  useApp.setState({ updateInfo: { ...offer, sha256: null }, updateDialogOpen: true });
  await mount(true);
  const download = [...document.querySelectorAll<HTMLButtonElement>('button')].find(button => button.textContent?.trim() === '下载更新')!;
  expect(download.disabled).toBe(true);
  expect(document.querySelector('[role="dialog"]')?.textContent).toContain('校验信息');
  await click('发布页');
  expect(api.openExternalUrl).toHaveBeenCalledWith(offer.releaseUrl);
});
