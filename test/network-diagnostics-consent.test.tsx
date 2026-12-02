// @vitest-environment happy-dom
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useNetworkDiagnosticsConsent } from '../src/components/NetworkDiagnosticsConsent';
import { normalizeNetworkDiagnostics, NETWORK_DIAGNOSTICS_NOTICE_VERSION } from '../src/domain/network-diagnostics';
import { DEFAULT_SETTINGS, useApp } from '../src/store/app';

vi.mock('../src/core/api', () => ({ isTauri: false, api: {} }));
let root: Root; let host: HTMLDivElement;
const detect = vi.fn();
beforeEach(() => {
  (globalThis as any).IS_REACT_ACT_ENVIRONMENT = true;
  vi.clearAllMocks(); vi.useFakeTimers();
  useApp.setState({ ...useApp.getInitialState(), settings: { ...DEFAULT_SETTINGS },
    updateSettings: patch => useApp.setState(state => ({ settings: { ...state.settings, ...patch } })),
  });
  host = document.createElement('div'); document.body.append(host); root = createRoot(host);
});
afterEach(async () => { await act(async () => root.unmount()); host.remove(); vi.useRealTimers(); });
function View({ prompt = false }) {
  const consent = useNetworkDiagnosticsConsent(prompt);
  return createElement('div', {},
    createElement('button', { onClick: () => consent.request(detect) }, '手动检测'),
    createElement('button', { onClick: () => consent.setAutomatic(true) }, '开启自动检测'),
    createElement('button', { onClick: () => consent.setAutomatic(false) }, '关闭自动检测'),
    consent.dialog);
}
const click = async (name: string) => {
  const button = [...document.querySelectorAll<HTMLButtonElement>('button')].find(node => node.textContent === name);
  expect(button, name).toBeDefined();
  await act(async () => button!.click());
};

it.each([{}, { networkDiagnostics: true }, { networkDiagnostics: 'automatic' },
  { networkDiagnostics: 'automatic', networkDiagnosticsNoticeVersion: 0 },
  { networkDiagnostics: 'invalid', networkDiagnosticsNoticeVersion: 1 },
])('缺失、损坏或旧版选择要求重新告知：%j', settings => {
  expect(normalizeNetworkDiagnostics(settings as any)).toBe('ask');
});

it('首次自动触发只展示告知，选择仅手动不会发起检测，选择被保存', async () => {
  await act(async () => root.render(createElement(View, { prompt: true })));
  const dialog = document.querySelector('[role="dialog"]');
  expect(dialog?.textContent).toContain('ipwho.is');
  expect(dialog?.textContent).toContain('DNS');
  expect(dialog?.textContent).toContain('请求来源 IP');
  expect(detect).not.toHaveBeenCalled();
  await click('仅手动检测');
  expect(useApp.getState().settings).toMatchObject({ networkDiagnostics: 'manual', networkDiagnosticsNoticeVersion: NETWORK_DIAGNOSTICS_NOTICE_VERSION });
  expect(detect).not.toHaveBeenCalled();
  await act(async () => vi.advanceTimersByTimeAsync(300));
  expect(document.querySelector('[role="dialog"]')).toBeNull();
  await act(async () => root.render(createElement(View, { prompt: true })));
  expect(document.querySelector('[role="dialog"]')).toBeNull();
});

it('首次手动点击先告知，选择后只执行一次，以后点击无需重复告知', async () => {
  await act(async () => root.render(createElement(View)));
  await click('手动检测');
  expect(detect).not.toHaveBeenCalled();
  await click('仅手动检测');
  expect(detect).toHaveBeenCalledTimes(1);
  await act(async () => vi.advanceTimersByTimeAsync(300));
  await click('手动检测');
  expect(detect).toHaveBeenCalledTimes(2);
  expect(document.querySelector('[role="dialog"]')).toBeNull();
});

it('Escape 保持仅手动且取消待执行检测，重新打开不会自动执行旧动作', async () => {
  await act(async () => root.render(createElement(View)));
  await click('手动检测');
  await act(async () => document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })));
  expect(detect).not.toHaveBeenCalled();
  expect(normalizeNetworkDiagnostics(useApp.getState().settings)).toBe('manual');
  await act(async () => vi.advanceTimersByTimeAsync(300));
  await click('开启自动检测');
  expect(normalizeNetworkDiagnostics(useApp.getState().settings)).toBe('automatic');
  expect(detect).not.toHaveBeenCalled();
  await click('关闭自动检测');
  expect(normalizeNetworkDiagnostics(useApp.getState().settings)).toBe('manual');
});

it('首次开启开关也需告知，拒绝后开关保持关闭', async () => {
  await act(async () => root.render(createElement(View)));
  await click('开启自动检测');
  expect(normalizeNetworkDiagnostics(useApp.getState().settings)).toBe('ask');
  await click('仅手动检测');
  expect(normalizeNetworkDiagnostics(useApp.getState().settings)).toBe('manual');
  expect(detect).not.toHaveBeenCalled();
});
