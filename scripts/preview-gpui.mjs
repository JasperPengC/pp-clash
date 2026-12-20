// Render synthetic data through GPUI's own window renderer without accessing the desktop.
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {createInterface} from 'node:readline';
import {mkdirSync,readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
mkdirSync('.cache',{recursive:true});
const appVersion=JSON.parse(readFileSync('package.json','utf8')).version;
const advancedMode=!process.argv.includes('--simple');
const compact=process.argv.includes('--compact');
const theme=process.argv.includes('--dark')?'dark':'light';
const textSize=process.argv.includes('--larger')?'larger':process.argv.includes('--large')||compact?'large':'standard';
const app=spawn('crates/desktop-gpui/target/debug/ppclash-desktop'+(process.platform==='win32'?'.exe':''),['--stdio','--visual-test',...(compact?['--layout-test']:[])],{stdio:['pipe','pipe','inherit']});
const send=data=>app.stdin.write(JSON.stringify(data)+'\n');
const pages=['overview','profiles','proxies','extensions','settings'];
const frames=new Set();
let settingsReady=false;
const tick=setInterval(()=>{if(app.exitCode===null && app.stdin.writable)send({event:'rates',down:1890000,up:76000})},350);
const watchdog=setTimeout(()=>app.kill(),24000);
const names=['东京 02','香港 01','东京 01','香港 02','新加坡 01','洛杉矶 03','伦敦 01','台北 02','大阪 01','首尔 01','法兰克福 01','悉尼 02','巴黎 01','孟买 01','多伦多 01'];
const nodes=names.map((name,i)=>({name,type:['Trojan','Shadowsocks','VLESS'][i%3],delay:[68,36,42,55,86,163,248,54,63,72,268,185,null,167,210][i],selected:i===0}));
createInterface({input:app.stdout}).on('line',line=>{
 if(line.startsWith('captured:') && line.slice(9)===pages[frames.size]) {
   const page=line.slice(9);
   // Wait for the host's settings data and a subsequent rendered frame.
   if(page==='settings' && !settingsReady) return;
   frames.add(page);
   if(frames.size===pages.length) send({event:'shutdown'});
   else send({event:'focus',page:pages[frames.size]});
 }
 if(!line.startsWith('ppclash:'))return;
 const cmd=JSON.parse(line.slice(8));
 if(cmd.action==='tool'&&cmd.page==='settings'){send({event:'tool',page:cmd.page,request:cmd.request,rows:[
 {title:'外观',detail:theme,key:'theme',button:'切换'}, {title:'文字大小',detail:textSize,key:'size',button:'切换'},
 ...['自动更新订阅','自动切换故障节点','托盘显示网速','关闭窗口时驻留托盘','启动时检查更新','登录时启动','保持当前出口（下次连接生效）','进阶模式'].map((title,i)=>({title,detail:'',key:['autoUpdate','autoFailover','traySpeed','closeToTray','updateCheckOnLaunch','launchAtLogin','stableRouting','advancedMode'][i],checked:i===7?advancedMode:i%3!==1})),
 {title:'数据目录',detail:'查看本地配置和日志',key:'folder',button:'打开'},{title:'本地备份',detail:'已有 0 份',key:'backup',button:'创建备份'}]});setTimeout(()=>{settingsReady=true},350);}
 if(cmd.action!=='ready')return;
 const profiles=['Everyday','Atlas Connect','Blue Sky','东京 · 工作线路','家庭备用','本地配置','West Coast','North'].map((name,i)=>({name,id:String(i),updatedAt:Date.now()-3600000*(i+1),sourceLabel:'demo.invalid',revision:'example-'+i,expiryLabel:i%2?'2027-03-16':undefined,sourceType:['url','url','substore','collection','url','file'][i]||'url',userinfo:i===5?null:{total:200*2**30,upload:1.4*2**30,download:(31+i*25)*2**30,expire:i%2?1805155200:0}}));
 send({event:'state',data:{phase:'running',appVersion,advancedMode,connectedAt:Date.now()-2813000,theme,textSize,session:'demo',profiles,activeId:'0',mixedPort:7890,mode:'rule',sysProxy:true,tun:false,busy:false,refreshing:[],errors:{'1':'网络请求超时，请稍后重试。'.repeat(25)},fixed:{'国外媒体':'东京 02'},counts:Object.fromEntries(profiles.map((p,i)=>[p.id,128-12*i])),groups:['国外媒体','自动选择','故障转移','全球直连','美国节点','日本节点','香港节点','新加坡节点','开发','GLOBAL'].map((name,i)=>({name,type:i===1?'URLTest':'Selector',manual:i!==1,now:nodes[0].name,total:nodes.length,nodes}))}});
 for(let i=0;i<40;i++)send({event:'rates',down:2**20*(1.29+0.72*Math.sin(i*.34)+.41*Math.cos(i*.68)+.13*Math.sin(i*1.5)),up:2**10*(95+44*Math.sin(i*.56)+19*Math.cos(i*1.1))});
 send({event:'focus',page:pages[0]});
});
const [code]=await once(app,'exit');clearTimeout(watchdog);clearInterval(tick);assert.equal(code,0);assert.deepEqual([...frames],pages);console.log('GPUI frames',theme,textSize,[...frames]);
