import { api } from '../core/api';
import { POLICY_META, type SecurityPolicy } from '../core/security';
import { getSubStoreStatus, startSubStore, stopSubStore, requestSubStore, subStoreContracts, type Entry } from '../core/sub-store/service';
import { useApp } from '../store/app';

import { overrideRows, ruleRows } from './native-editors';
import { dnsRows, resourceRows, settingsRows, toggle, type Row } from './native-config';

export async function toolRows(page: string, key?: string): Promise<Row[]> {
  const state = useApp.getState();
  switch (page) {
    case 'kernel': case 'resources': return resourceRows(page,key);
    case 'security': case 'dns': {
      const keys = Object.keys(POLICY_META) as (keyof SecurityPolicy)[];
      if (key && Object.hasOwn(POLICY_META,key)) await state.setPolicy({ [key]: !state.policy[key as keyof SecurityPolicy] });
      const { policy } = useApp.getState();
      const rows = keys.filter(k => page !== 'dns' || ['dnsLeakProtection','fakeIp','ipv6'].includes(k))
        .map(k => toggle(k === 'ipv6' ? '启用内核 IPv6' : POLICY_META[k].label,k === 'ipv6' ? '启用后请检查实际 IPv6 接管范围' : POLICY_META[k].desc,k,policy[k]));
      if (page === 'dns') rows.unshift(...await dnsRows(key));
      return rows;
    }
    case 'settings': return settingsRows(key);
    case 'override': return overrideRows(key);
    case 'rules': {
      const rows = await ruleRows(key);
      if (state.kernelPhase !== 'running') return rows;
      try {
        const data = await api.mihomo('GET','/rules') as {rules:{type:string;payload:string;proxy:string}[]};
        return rows.concat(data.rules.map(r=>({title:r.type+'  '+r.payload,detail:r.proxy})));
      } catch { return rows.concat({title:'运行规则暂时不可用',detail:'请稍后刷新'}); }
    }
    case 'substore': {
      if (key === 'start') await startSubStore();
      if (key === 'stop') await stopSubStore();
      if (key?.startsWith('refresh:')) await state.refreshProfile(key.slice(8));
      const info = await getSubStoreStatus();
      const running = info.phase === 'running';
      const lists = running ? await Promise.all([requestSubStore<Entry[]>(subStoreContracts.subscription.list),
        requestSubStore<Entry[]>(subStoreContracts.collection.list), requestSubStore<Entry[]>(subStoreContracts.file.list)]) : [];
      return [{title:'Sub-Store · '+info.version,detail:info.error || (running?'运行中':'未运行'),button:running?'停止':'启动',key:running?'stop':'start'},
        ...state.profiles.filter(p=>p.sourceType==='substore').map(p=>({title:p.name,detail:'关联订阅',key:'refresh:'+p.id,button:'更新'})),
        ...lists.flatMap((list,i) => list.map(e=>({title:e.displayName || e.name, detail:['订阅','组合','文件'][i]})))];
    }
    default: throw new Error('不支持的页面');
  }
}
