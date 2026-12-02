import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';

it('IP 质量查询只使用 HTTPS、拒绝明文重定向，缺失风险数据不伪造低风险', () => {
  const source = readFileSync(new URL('../src-tauri/src/services.rs', import.meta.url), 'utf8');
  const lookup = source.slice(source.indexOf('pub async fn lookup_ip_quality'));
  expect(lookup).not.toContain('http://ip-api.com');
  expect(lookup).toContain('https_only(true)');
  expect(lookup).toContain('https://ipwho.is/');
  expect(lookup).not.toContain('"住宅网络"');
  expect(lookup).not.toContain('"低".to_string()');
  expect(lookup).toContain('resp.status().is_success()');
  expect(lookup).toContain('parse_ip_quality');
});
