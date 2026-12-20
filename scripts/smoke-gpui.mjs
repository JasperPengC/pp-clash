// Exercise the actual GPUI event loop with an isolated, synthetic host.
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { once } from 'node:events';
import assert from 'node:assert/strict';

const binary = process.argv[2] ?? 'crates/desktop-gpui/target/debug/ppclash-desktop' + (process.platform === 'win32' ? '.exe' : '');
const app = spawn(binary, ['--stdio', '--layout-test'], { windowsHide: false, stdio: ['pipe', 'pipe', 'inherit'] });
const preview = process.argv.includes('--preview');
const watchdog = setTimeout(() => app.kill(), preview ? 320000 : 25000);
const layout = new Map();
let ready = false, shutdown = false, quotaVisible = false;
const send = message => app.stdin.write(JSON.stringify(message) + '\n');
createInterface({ input: app.stdout }).on('line', line => {
  if (process.env.TRACE_LAYOUT) console.log(line.slice(0,160));
  if (line.startsWith('quota:') && !quotaVisible) {
    assert.equal(line, 'quota:true', 'Large text must leave the usage meter and labels visible');
    quotaVisible = true;
    send({event:'focus', page:'profiles'});
    return;
  }
  if (line.startsWith('layout:')) {
    const [, index, count, right, safe] = line.split(':');
    layout.set(index,{count:Number(count),right:Number(right),safe});
    return;
  }
  if (!line.startsWith('ppclash:')) return;
  const command = JSON.parse(line.slice(8));
  if (command.action !== 'ready') return;
  ready = true;
  const nodes = Array.from({length:2000}, (_, i) => ({ name: '测试 ' + i, delay: null, selected: i === 0 }));
  send({event:'state',data:{ phase:'running', theme:'dark', textSize:'large', session:'isolated', activeId:'test', profiles:Array.from({length:120}, (_,i) => ({id:i?String(i):'test', name:i?'本地测试订阅 '+i:'名称很长的订阅'.repeat(15), userinfo:{total:2**32,download:2**30,upload:100,expire:0}})),
    groups:[{name:'开发', type:'Selector', manual:true, now:nodes[0].name, total:nodes.length, nodes}], mode:'rule',
    mixedPort:7890,sysProxy:false,tun:false,busy:false,refreshing:[],errors:{test:"订阅更新失败".repeat(300),1:"失败"},fixed:{},counts:{test:nodes.length} }});
  send({event:'focus', page:'overview'});
  send({event:'rates', up:1024, down:4096});
  setTimeout(() => { if (app.exitCode === null) {shutdown = true; send({event:'shutdown'});} }, preview ? 300000 : 3000);
});
const [status] = await once(app, 'exit');
clearTimeout(watchdog);
assert.equal(status, 0);
assert.ok(quotaVisible, 'Expected an overview frame with quota');
assert.ok(ready && shutdown, 'GPUI must open its window and keep processing state until shutdown');
assert.equal(layout.size,3,'Expected three rendered subscription rows');
for (const [i, row] of layout) {
  assert.equal(row.count, 7, 'Reserved error area keeps every action aligned');
  assert.equal(row.safe,'true','Buttons must be visible and non-overlapping');
  assert.equal(row.right, layout.get('0').right, 'Errors cannot shift the action edge');
}
console.log('GPUI window opened and shut down cleanly');
