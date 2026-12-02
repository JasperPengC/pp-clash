export type NetworkDiagnosticsMode = 'ask' | 'manual' | 'automatic';
export const NETWORK_DIAGNOSTICS_NOTICE_VERSION = 1;

/** 旧设置和未知值不能作为已知情选择使用。 */
export function normalizeNetworkDiagnostics(settings: {
  networkDiagnostics?: unknown; networkDiagnosticsNoticeVersion?: unknown;
}): NetworkDiagnosticsMode {
  if (settings.networkDiagnosticsNoticeVersion !== NETWORK_DIAGNOSTICS_NOTICE_VERSION) return 'ask';
  return settings.networkDiagnostics === 'automatic' || settings.networkDiagnostics === 'manual'
    ? settings.networkDiagnostics : 'ask';
}
