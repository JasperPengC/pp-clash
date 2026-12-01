import { useLayoutEffect, useState, type CSSProperties } from 'react';
import { dialogViewport } from '../core/dialog-viewport';

export function useDialogViewport(open: boolean) {
  const [viewport, setViewport] = useState<ReturnType<typeof dialogViewport> | null>(null);
  useLayoutEffect(() => {
    if (!open) return;
    let ime = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--android-ime-height')) || 0;
    const visual = window.visualViewport;
    const update = () => {
      const next = dialogViewport({ width: document.documentElement.clientWidth || window.innerWidth,
        height: document.documentElement.clientHeight || window.innerHeight, ime,
        visual: visual ? { left: visual.offsetLeft, top: visual.offsetTop, width: visual.width, height: visual.height } : undefined });
      setViewport(previous => previous && Object.keys(next).every(key => previous[key as keyof typeof next] === next[key as keyof typeof next]) ? previous : next);
    };
    const keyboard = (event: Event) => {
      const bottom = (event as CustomEvent<{ bottom?: number }>).detail?.bottom;
      ime = Number.isFinite(bottom) ? Math.max(0, bottom!) : 0;
      update();
    };
    update();
    window.addEventListener('resize', update);
    window.addEventListener('ppclash-ime', keyboard);
    visual?.addEventListener('resize', update);
    visual?.addEventListener('scroll', update);
    return () => {
      window.removeEventListener('resize', update);
      window.removeEventListener('ppclash-ime', keyboard);
      visual?.removeEventListener('resize', update);
      visual?.removeEventListener('scroll', update);
    };
  }, [open]);
  const style = viewport ? {
    '--dialog-viewport-left': `${viewport.left}px`, '--dialog-viewport-top': `${viewport.top}px`,
    '--dialog-viewport-width': `${viewport.width}px`, '--dialog-viewport-height': `${viewport.height}px`,
  } as CSSProperties : undefined;
  return { style, keyboard: viewport?.keyboard, compact: viewport ? viewport.height <= 480 : false };
}
