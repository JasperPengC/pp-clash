// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useApp } from '../src/store/app';
import { changed, dispatch, snapshot } from '../src/bootstrap/native-desktop';
import { overrideRows, ruleRows } from '../src/bootstrap/native-editors';
import { settingsRows } from '../src/bootstrap/native-config';
import { api } from '../src/core/api';
import { GITHUB_LATENCY_URL } from '../src/core/latency';

vi.mock('@tauri-apps/api/core', async original => ({ ...await original<typeof import('@tauri-apps/api/core')>(), invoke: vi.fn(async()=>undefined) }));
const initial = useApp.getInitialState();
beforeEach(() => {
  localStorage.clear();
  useApp.setState({ ...initial, kernelPhase:'running', activeId:'a', connectedAt:42,
    profiles:[{id:'a',name:'本机',url:'secret.url',raw:'secret.raw',updatedAt:0,userinfo:null,updateIntervalHours:null}],
    settings:{ ...initial.settings, controllerSecret:'secret.token', authPass:'secret.pass', customRules:[], overrides:[] },
    groups:[{name:'开发',type:'Selector',now:'A',nodes:[{name:'A',type:'ss',delay:99,delaysByTarget:{[GITHUB_LATENCY_URL]:32}}]}],
    applyRuntimeSettings:vi.fn(async patch=>{
      useApp.setState(s=>({settings:{...s.settings,...patch}}));
      return {status:'saved' as const};
    }),
  });
});
afterEach(()=>{vi.restoreAllMocks(); useApp.setState(initial);});
it('只传展示摘要，保持分组目标和旧订阅字段兼容',()=>{
  const state=useApp.getState(); const data=snapshot(state);
  expect(JSON.stringify(data)).not.toContain('secret.');
  expect(data.profiles[0].useProxy).toBe(false);
  expect(data.groups[0].nodes[0]).toEqual({name:'A',type:'ss',selected:true,delay:32});
  expect(snapshot({...state,runtimeConfigTransition:true}).groups).toEqual([]);
  expect(changed(state,{...state, routeRevision:state.routeRevision+1})).toBe(false);
  expect(changed(state,{...state,connectedAt:43})).toBe(true);
});
it('重连后丢弃旧批次，允许当次结果回写',async()=>{
  const publishDelayBatch=vi.fn(); useApp.setState({publishDelayBatch});
  const command={action:'publish' as const,session:snapshot(useApp.getState()).session,
    results:[{task:{node_id:'A',target:GITHUB_LATENCY_URL},state:{Completed:{latency_ms:22}}}]};
  await dispatch(command,1); useApp.setState({connectedAt:45}); await dispatch(command,1);
  expect(publishDelayBatch).toHaveBeenCalledTimes(1);
  expect(publishDelayBatch).toHaveBeenCalledWith([{node:'A',target:GITHUB_LATENCY_URL,delay:22}]);
});
it('扩展固定偏好独立于应用设置，并可恢复',async()=>{
  const settings=useApp.getState().settings;
  for (const pinned of [false,false,true]) {
    await dispatch({action:'pinExtension',id:'report',pinned},1);
    expect(snapshot(useApp.getState()).hiddenExtensions).toEqual(pinned?[]:['report']);
    expect(useApp.getState().settings).toBe(settings);
  }
});
it('导入使用现有订阅流程，正在更新的订阅禁止删除和修改',async()=>{
  const importProfile=vi.fn(),removeProfile=vi.fn(),updateProfile=vi.fn();
  useApp.setState({importProfile,updateProfile,removeProfile,refreshingIds:['a']});
  await dispatch({action:'import',request:1,url:'https://local.invalid/',proxy:true},1);
  expect(importProfile).toHaveBeenCalledWith('https://local.invalid/',true);
  await dispatch({action:'removeProfile',id:'a'},1);
  await dispatch({action:'editProfile',request:2,revision:snapshot(useApp.getState()).profiles[0].revision,id:'a',name:'XX',hours:0,proxy:true},1);
  expect(updateProfile).not.toHaveBeenCalled();expect(removeProfile).not.toHaveBeenCalled();
});
it('覆写编辑保留多行及冒号，语法错误和过期删除不会覆盖配置',async()=>{
  const create=(await overrideRows())[0].editor!.save;
  await expect(overrideRows(create+'错误\ndns: [')).rejects.toThrow('第 1 行');
  expect(useApp.getState().applyRuntimeSettings).not.toHaveBeenCalled();
  const text='dns:\n  enable: true\n';
  const rows=await overrideRows(create+'我的覆写\n'+text);
  expect(useApp.getState().settings.overrides[0]).toMatchObject({enabled:false,text});
  const edit=rows[2].editor!;
  await overrideRows(edit.save+'新名称\n'+text);
  await expect(overrideRows(edit.remove)).rejects.toThrow('配置已改变');
  expect(useApp.getState().settings.overrides[0].name).toBe('新名称');
});
it('规则顺序、开关、删除及事务的回滚选项',async()=>{
  const first=await ruleRows();
  await expect(ruleRows(first[0].key+'DOMAIN,a,b,c')).rejects.toThrow('类型');
  let rows=await ruleRows(first[0].key+'DOMAIN,a.example,DIRECT');
  rows=await ruleRows(rows[0].key+'DOMAIN,b.example,REJECT');
  rows=await ruleRows(rows[2].editor!.up);
  expect(rows[1].title).toContain('b.example');
  rows=await ruleRows(rows[1].key);
  expect(useApp.getState().settings.customRules[0].enabled).toBe(false);
  await ruleRows(rows[1].editor!.remove);
  expect(useApp.getState().settings.customRules.map(r=>r.payload)).toEqual(['a.example']);
  expect(useApp.getState().applyRuntimeSettings).toHaveBeenCalledWith(expect.anything(),{rollback:{config:true,restart:'always',exception:true}});
});
it('恢复前重新校验备份列表，拒绝已删除的备份',async()=>{
  vi.spyOn(api,'listBackups').mockResolvedValue([]);
  const restoreBackup=vi.fn(); useApp.setState({restoreBackup});
  await expect(settingsRows('restore:missing')).rejects.toThrow('备份不存在');
  expect(restoreBackup).not.toHaveBeenCalled();
});
it('原生外观选项直接选中三档文字与主题，忽略无效选项',async()=>{
  vi.spyOn(api,'listBackups').mockResolvedValue([]);
  const updateSettings=vi.fn((patch:Partial<typeof initial.settings>)=>useApp.setState(s=>({settings:{...s.settings,...patch}})));
  useApp.setState({updateSettings});
  for (const textSize of ['large','standard','larger']) {
    await settingsRows('size:'+textSize);
    expect(snapshot(useApp.getState()).textSize).toBe(textSize);
  }
  await settingsRows('theme:dark');
  await settingsRows('size:invalid');
  await settingsRows('theme:invalid');
  expect(snapshot(useApp.getState())).toMatchObject({textSize:'larger',theme:'dark'});
  expect(updateSettings).toHaveBeenCalledTimes(4);
});

it('概览解析实际子组并同步进阶模式，切换配置时不展示旧出口', () => {
  const s = useApp.getState();
  const primary = { ...s.groups[0], name: '主策略', now: '开发' };
  const state = { ...s, groups: [primary, ...s.groups], settings: { ...s.settings, advancedMode: false } };
  expect(snapshot(state)).toMatchObject({ routeGroup: '开发', advancedMode: false });
  expect(snapshot({ ...state, runtimeConfigTransition: true }).routeGroup).toBeNull();
});
