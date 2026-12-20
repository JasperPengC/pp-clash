import { validateOverrideSource } from '../core/override-syntax';
import type { CustomRule, OverrideFile } from '../domain/app';
import { useApp } from '../store/app';
import { apply, type Row, toggle } from './native-config';

// Commands carry the revision of the list the user actually saw. A second
// window editing that list invalidates the transaction, including deletions.
const revisions = new WeakMap<object, string>();
function version(list: object) {
  if (!revisions.has(list)) revisions.set(list, crypto.randomUUID());
  return revisions.get(list)!;
}
export class EditorError extends Error {}
function change<T extends { id: string; enabled: boolean }>(list: T[], key: string, edit: (value: string, previous?: T) => T) {
  const [revision, action, index, ...parts] = key.split(':');
  if (revision !== version(list)) throw new EditorError('配置已改变，请复制草稿后刷新列表');
  const i = Number(index);
  const next = [...list];
  if (!Number.isInteger(i) || i < 0 || i > list.length) throw new EditorError('无效的项目');
  if (action === 'save') {
    next[i] = edit(parts.join(':'), list[i]);
  } else if (!list[i]) throw new EditorError('项目已移除');
  else if (action === 'toggle') next[i] = { ...list[i], enabled: !list[i].enabled };
  else if (action === 'delete') next.splice(i, 1);
  else if (action === 'up' && i > 0) [next[i-1], next[i]] = [next[i], next[i-1]];
  else throw new EditorError('操作已过期，请刷新');
  return next;
}
function actions(list: {enabled: boolean}[], index: number, title: string, detail: string, value: string, input: string, multiline = false): Row {
  const tag = version(list);
  return { ...toggle(title, detail, tag+':toggle:'+index, list[index].enabled),
    editor: { value, input, multiline, save: tag+':save:'+index+':', remove: tag+':delete:'+index,
      up: index ? tag+':up:'+index : undefined } };
}
const hint = '首行填名称，从第二行开始输入覆写内容';
export async function overrideRows(key?: string): Promise<Row[]> {
  if (key) {
    const list = useApp.getState().settings.overrides;
    const overrides = change(list, key, (value, previous): OverrideFile => {
      const [mode, name, ...lines] = value.split('\n');
      if ((mode !== 'yaml' && mode !== 'js') || !name?.trim()) throw new EditorError('请填写覆写名称');
      const text = lines.join('\n');
      check({ mode, text });
      return { id: previous?.id ?? crypto.randomUUID(), enabled: previous?.enabled ?? false, name: name.trim(), mode, text };
    });
    for (const file of overrides) if (file.enabled) check(file);
    await apply({ overrides });
  }
  const files = useApp.getState().settings.overrides;
  return [ ...(['yaml','js'] as const).map(mode => ({title:'新建 '+mode.toUpperCase()+' 覆写',detail:'保存后可手动开启',
    editor:{ value:'', input:hint, multiline:true, save:version(files)+':save:'+files.length+':'+mode+'\n' } })),
    ...files.map((f,i) => {
      const row = actions(files,i,f.name, f.mode.toUpperCase()+' · '+(f.enabled?'已启用':'已关闭'),f.name+'\n'+f.text,hint,true);
      row.editor!.save += f.mode+'\n';
      return row;
    }) ];
}
function check(file: Pick<OverrideFile,'mode'|'text'>) {
  const fault = validateOverrideSource(file.text,file.mode)[0];
  if (fault) throw new EditorError('第 '+fault.line+' 行，第 '+fault.column+' 列 · '+fault.message);
}
const ruleHint = 'DOMAIN-SUFFIX,example.com,DIRECT';
export async function ruleRows(key?:string): Promise<Row[]> {
  if (key) {
    const list = useApp.getState().settings.customRules;
    const customRules = change(list,key,(value,previous): CustomRule => {
      const [type,payload,target,...extra] = value.split(',').map(v=>v.trim());
      if (!['DOMAIN','DOMAIN-SUFFIX','DOMAIN-KEYWORD','IP-CIDR','IP-CIDR6','GEOIP','GEOSITE','PROCESS-NAME','DST-PORT','NETWORK'].includes(type)
        || !payload || !target || extra.length || /[\r\n]/.test(value)) throw new EditorError('请按「类型,匹配内容,策略」填写规则');
      return { id:previous?.id ?? crypto.randomUUID(), enabled:previous?.enabled ?? true, type,payload,target };
    });
    await apply({customRules});
  }
  const rules = useApp.getState().settings.customRules;
  return [{title:'添加自定义规则',detail:'类型,匹配内容,策略',button:'添加',input:ruleHint,key:version(rules)+':save:'+rules.length+':'},
    ...rules.map((r,i)=>actions(rules,i,r.type+'  '+r.payload,r.target,[r.type,r.payload,r.target].join(','),ruleHint))];
}
