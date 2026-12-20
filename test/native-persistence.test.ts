// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { open } from '@tauri-apps/plugin-dialog';
import { api } from '../src/core/api';
import { useApp } from '../src/store/app';
import { dispatch, saveProfile, snapshot } from '../src/bootstrap/native-desktop';
import { settingsRows } from '../src/bootstrap/native-config';
import { invoke } from '@tauri-apps/api/core';

vi.mock('@tauri-apps/api/core', async original => ({ ...await original<typeof import('@tauri-apps/api/core')>(), invoke: vi.fn(async()=>undefined) }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));
vi.mock('../src/core/api', async original => {
  const actual = await original<typeof import('../src/core/api')>();
  return { ...actual, isTauri: true, api: Object.fromEntries(Object.keys(actual.api).map(k => [k, vi.fn().mockResolvedValue(undefined)])) };
});

const initial = useApp.getInitialState();
const legacy = {
  settings: { textSize: 'larger', theme:'dark', advancedMode:false, settingsVersion:3, updateCheckOnLaunch:false,
    overrideText:'mixed-port: 7888', overrideMode:'yaml', overrideEnabled:false, customRules:['DOMAIN,a.invalid,DIRECT'] },
  profiles: [
    {id:'a', name:'已保存', url:'https://one.invalid/path?token=private', raw:'proxies: []', updatedAt:10},
    {id:'b', name:'备用', url:'https://two.invalid', raw:'proxies: []', updatedAt:20},
    {id:'f', name:'本地备份', sourceType:'file', url:'', raw:'proxies: []', updatedAt:30},
  ],
  activeId:'a', pinnedNodes:{Main:['one']}, fixedNodes:{a:{Main:'one'}}, selectedNodes:{a:{Main:'one'}},
};
let disk = '';
beforeEach(async()=>{
  vi.clearAllMocks();
  disk=JSON.stringify(legacy);
  vi.mocked(api.loadAppState).mockImplementation(async()=>disk);
  vi.mocked(api.saveAppState).mockImplementation(async raw=>{disk=raw;});
  vi.mocked(api.listBackups).mockResolvedValue([]);
  useApp.setState({...initial,refreshProfile:vi.fn(async()=>true),applyConfig:vi.fn(async()=>true)});
  await useApp.getState().hydrate();
});
afterEach(()=>{useApp.setState(initial);});
function edit(id='a') {
  const profile=snapshot(useApp.getState()).profiles.find(p=>p.id===id)!;
  return {action:'editProfile' as const, request:37, revision:profile.revision, id, name:'更名', proxy:true, hours:48};
}
it('旧状态水合、原生编辑和再次读取保留订阅、策略、覆写与字号',async()=>{
  const before=snapshot(useApp.getState());
  expect(before).toMatchObject({textSize:'larger',theme:'dark',advancedMode:false,activeId:'a'});
  expect(before.profiles[0]).toMatchObject({userinfo:null,sourceLabel:'one.invalid'});
  expect(JSON.stringify(before)).not.toContain('private');
  const stale = edit();
  await dispatch(stale,1);
  expect(invoke).toHaveBeenCalledWith('native_event',{connection:1,event:{event:'profileResult',request:37,error:null}});
  expect(await saveProfile(stale)).toContain('已变化');
  await settingsRows('size:large');
  await useApp.getState().hydrate();
  const after=useApp.getState();
  expect(after.profiles[0]).toMatchObject({...legacy.profiles[0], name:'更名',autoUpdateHours:48,useProxy:true});
  expect(after.settings).toMatchObject({textSize:'large',customRules:[{type:'DOMAIN',payload:'a.invalid',target:'DIRECT'}],
    overrides:[{mode:'yaml',text:'mixed-port: 7888',enabled:false}]});
  expect(after).toMatchObject({pinnedNodes:legacy.pinnedNodes,fixedNodes:legacy.fixedNodes,selectedNodes:legacy.selectedNodes});
  expect(api.setSystemProxy).not.toHaveBeenCalled();
});
it('拒绝重复和无效地址，替换来源不删除最后成功的配置',async()=>{
  const command=edit();
  expect(await saveProfile({...command,replacement:'file:///abc'})).toContain('有效');
  expect(await saveProfile({...command,replacement:'https://two.invalid/'})).toContain('已添加');
  expect(await saveProfile({...command,replacement:'https://new.invalid/'})).toBeNull();
  expect(JSON.parse(disk).profiles[0]).toMatchObject({url:'https://new.invalid/',raw:'proxies: []'});
});
it('取消或过期的文件选择不会覆盖原有数据，成功后可重新关联本地文件',async()=>{
  vi.mocked(open).mockResolvedValueOnce(null);
  const command={...edit('f'),relink:true};
  expect(await saveProfile(command)).toContain('取消');
  vi.mocked(open).mockImplementationOnce(async()=>{
    useApp.getState().updateProfile('f',{name:'刚刚修改'});
    return 'C:/example/old.yaml';
  });
  expect(await saveProfile(command)).toContain('已变化');
  expect(JSON.parse(disk).profiles[2]).toMatchObject({name:'刚刚修改',url:''});
  vi.mocked(open).mockResolvedValueOnce('C:/example/chosen.yaml');
  expect(await saveProfile({...edit('f'),relink:true})).toBeNull();
  expect(JSON.parse(disk).profiles[2].url).toBe('C:/example/chosen.yaml');
  expect(snapshot(useApp.getState()).profiles[2].sourceLabel).toBe('chosen.yaml');
});
it('恢复后旧会话禁止写入，重新水合后读取备份的字号与订阅',async()=>{
  vi.mocked(api.restoreBackup).mockImplementationOnce(async()=>{disk=JSON.stringify({...legacy,settings:{...legacy.settings,textSize:'standard'}});});
  const command=edit();
  await useApp.getState().restoreBackup('test.json');
  expect(await saveProfile(command)).toContain('稍后');
  await useApp.getState().hydrate();
  expect(snapshot(useApp.getState()).textSize).toBe('standard');
  expect(await saveProfile(command)).toContain('已变化');
  expect(JSON.parse(disk).profiles[0].name).toBe('已保存');
});
