import { memo, useMemo, type ReactNode } from 'react';
import { api } from '../core/api';
import { useApp } from '../store/app';

function inline(text: string): ReactNode[] {
  const pieces: ReactNode[] = [];
  const pattern = /(`[^`]+`|\*\*[^*]+\*\*|\[[^\]]+\]\(https?:\/\/[^\s)]+\))/g;
  let end = 0;
  for (const match of text.matchAll(pattern)) {
    const index = match.index!;
    if (index > end) pieces.push(text.slice(end, index));
    const value = match[0];
    if (value.startsWith('`')) pieces.push(<code key={index}>{value.slice(1, -1)}</code>);
    else if (value.startsWith('**')) pieces.push(<strong key={index}>{value.slice(2, -2)}</strong>);
    else {
      const link = /^\[([^\]]+)\]\(([^)]+)\)$/.exec(value)!;
      pieces.push(<a key={index} href={link[2]} onClick={event => {
        event.preventDefault();
        void api.openExternalUrl(link[2]).catch(() => useApp.getState().notify('error', '无法打开更新说明中的链接'));
      }}>{link[1]}</a>);
    }
    end = index + value.length;
  }
  if (end < text.length) pieces.push(text.slice(end));
  return pieces;
}

function blocks(notes: string): ReactNode[] {
  const lines = notes.replace(/\r\n?/g, '\n').split('\n');
  const result: ReactNode[] = [];
  for (let index = 0; index < lines.length;) {
    const line = lines[index];
    if (!line.trim()) { index++; continue; }
    const key = index;
    if (/^\s*```/.test(line)) {
      const code: string[] = []; index++;
      while (index < lines.length && !/^\s*```/.test(lines[index])) code.push(lines[index++]);
      if (index < lines.length) index++;
      result.push(<pre key={key}><code>{code.join('\n')}</code></pre>); continue;
    }
    const heading = /^#{1,6}\s+(.+?)(?:\s+#+)?$/.exec(line);
    if (heading) { result.push(<h3 key={key}>{inline(heading[1])}</h3>); index++; continue; }
    if (/^\s*(?:-{3,}|\*{3,}|_{3,})\s*$/.test(line)) { result.push(<hr key={key} />); index++; continue; }
    const item = /^\s*(?:[-*+]\s+|\d+[.)]\s+)(.*)$/.exec(line);
    if (item) {
      const ordered = /^\s*\d+[.)]/.test(line);
      const items: ReactNode[] = [];
      while (index < lines.length) {
        const next = /^\s*(?:[-*+]\s+|\d+[.)]\s+)(.*)$/.exec(lines[index]);
        if (!next || /^\s*\d+[.)]/.test(lines[index]) !== ordered) break;
        items.push(<li key={index}>{inline(next[1])}</li>); index++;
      }
      result.push(ordered ? <ol key={key}>{items}</ol> : <ul key={key}>{items}</ul>); continue;
    }
    const paragraph: string[] = [line.replace(/^>\s?/, '')]; index++;
    while (index < lines.length && lines[index].trim() && !/^\s*(?:#{1,6}\s|```|[-*+]\s|\d+[.)]\s)/.test(lines[index])) {
      paragraph.push(lines[index++].replace(/^>\s?/, ''));
    }
    result.push(<p key={key}>{inline(paragraph.join('\n'))}</p>);
  }
  return result;
}

export const ReleaseNotes = memo(function ReleaseNotes({ notes }: { notes: string | null }) {
  const content = useMemo(() => notes?.trim() ? blocks(notes) : <p>该版本未提供更新说明，可前往发布页查看。</p>, [notes]);
  return <div className="app-update-notes">{content}</div>;
});
