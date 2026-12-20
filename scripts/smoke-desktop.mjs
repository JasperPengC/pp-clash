import { createServer } from 'node:http';
import { once } from 'node:events';
import { spawn } from 'node:child_process';
import assert from 'node:assert/strict';

const visited = new Set();
let inFlight = 0, peak = 0;
const server = createServer((req, res) => {
  const url = new URL(req.url,'http://127.0.0.1');
  const match = /^\/proxies\/测试\/(\d+)\/delay$/.exec(decodeURIComponent(url.pathname));
  assert.ok(match);
  assert.equal(url.searchParams.get('timeout'), '3000');
  const i = Number(match[1]);
  assert.ok(!visited.has(i));
  visited.add(i);
  peak = Math.max(++inFlight, peak);
  setTimeout(() => {
    inFlight--;
    res.end(JSON.stringify({ delay: i + 1 }));
  }, 3);
});
server.listen(0,'127.0.0.1');
await once(server,'listening');
const app = spawn(process.argv[2], ['--desktop-smoke', String(server.address().port)], {
  windowsHide: true, stdio: ['ignore','pipe','inherit'],
});
let output = '';
app.stdout.on('data', chunk => { output += chunk; process.stdout.write(chunk); });
const watchdog = setTimeout(() => app.kill(), 60000);
try {
  const [status] = await once(app, 'exit');
  assert.equal(status, 0);
  assert.match(output, /desktop-smoke:restored[\s\S]*desktop-smoke:window-reloaded[\s\S]*desktop-smoke:close[\s\S]*desktop-smoke:reopen[\s\S]*desktop-smoke:done/);
  assert.equal(visited.size, 2000);
  assert.ok(peak > 1 && peak <= 6);
  console.log('Desktop integration passed, 2000 local probes, peak concurrency', peak);
} finally {
  clearTimeout(watchdog);
  server.close();
  server.closeAllConnections();
}
