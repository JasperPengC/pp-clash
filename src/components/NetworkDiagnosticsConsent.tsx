import { useEffect, useId, useRef, useState } from 'react';
import { useApp } from '../store/app';
import { NETWORK_DIAGNOSTICS_NOTICE_VERSION, normalizeNetworkDiagnostics } from '../domain/network-diagnostics';
import { Dialog, DialogBody } from './Dialog';

/** 首次自动展示与手动点击共用告知；关闭弹窗不执行待处理动作。 */
export function useNetworkDiagnosticsConsent(promptWhen = false) {
  const settings = useApp(state => state.settings);
  const mode = normalizeNetworkDiagnostics(settings);
  const [pending, setPending] = useState(false);
  const [execute, setExecute] = useState(false);
  const action = useRef<(() => void) | null>(null);
  const id = useId();
  const open = pending || (promptWhen && mode === 'ask');
  const save = (automatic: boolean) => useApp.getState().updateSettings({
    networkDiagnostics: automatic ? 'automatic' : 'manual',
    networkDiagnosticsNoticeVersion: NETWORK_DIAGNOSTICS_NOTICE_VERSION,
  });
  useEffect(() => {
    if (!execute || mode === 'ask') return;
    const run = action.current; action.current = null; setExecute(false); run?.();
  }, [execute, mode]);
  useEffect(() => () => { action.current = null; }, []);
  const choose = (automatic: boolean) => { save(automatic); setPending(false); setExecute(!!action.current); };
  const dismiss = () => { action.current = null; setExecute(false); save(false); setPending(false); };
  const request = (run: () => void) => {
    if (normalizeNetworkDiagnostics(useApp.getState().settings) !== 'ask') { run(); return; }
    action.current = run; setPending(true);
  };
  const setAutomatic = (automatic: boolean) => {
    if (automatic && normalizeNetworkDiagnostics(useApp.getState().settings) === 'ask') {
      action.current = null; setPending(true);
    } else save(automatic);
  };
  const dialog = <Dialog className="network-diagnostics-dialog" open={open} labelledBy={`${id}-title`} describedBy={`${id}-description`} onDismiss={dismiss}>
    <header><h2 id={`${id}-title`}>网络诊断与隐私</h2></header>
    <DialogBody>
      <div id={`${id}-description`} className="network-diagnostics-notice">
        <p>网络诊断用于确认出口 IP、服务连通性和 DNS / WebRTC 接管情况。你可以仅手动检测，也可以允许连接后在概览中自动检测。</p>
        <p>检测会访问 api.ipify.org、ifconfig.me、ipwho.is，以及 Google、YouTube、GitHub、OpenAI 和 Anthropic。对方可以看到探测请求和请求来源 IP；ipwho.is 还会收到待查询的出口 IP。出口 IP 与归属查询使用 HTTPS。</p>
        <p>DNS 检测会解析 www.apple.com；关闭 STUN 防护时，WebRTC 检测还可能访问 Google STUN 服务。请求是否经代理取决于实际路由，服务方的数据处理规则各自适用。</p>
        <p>选择仅保存在本机。关闭自动诊断不影响代理连接、本机日志或手动导出诊断包；更新检查、订阅更新、节点测速和故障切换由各自设置控制。可在设置中随时关闭自动诊断。</p>
      </div>
    </DialogBody>
    <footer className="modal-actions">
      <button type="button" className="btn" onClick={() => choose(false)}>仅手动检测</button>
      <button type="button" className="btn" onClick={() => choose(true)}>允许自动检测</button>
    </footer>
  </Dialog>;
  return { mode, request, setAutomatic, dialog };
}
