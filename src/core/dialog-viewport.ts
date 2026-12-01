export interface DialogViewportInput {
  width: number;
  height: number;
  ime?: number;
  visual?: { left: number; top: number; width: number; height: number };
}

/** VisualViewport 和原生 IME 描述同一块遮挡，取共同边界，避免重复扣除。 */
export function dialogViewport({ width, height, visual, ime = 0 }: DialogViewportInput) {
  const keyboard = Number.isFinite(ime) && ime > 0;
  const left = Math.max(0, Math.min(width, visual?.left ?? 0));
  const top = Math.max(0, Math.min(height, visual?.top ?? 0));
  const right = Math.min(width, left + (visual?.width ?? width));
  const bottom = Math.min(height - (keyboard ? Math.min(ime, height) : 0), top + (visual?.height ?? height));
  return { left, top, width: Math.max(0, right - left), height: Math.max(0, bottom - top), keyboard };
}
